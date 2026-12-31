//! Peças que se encaixam: a folga entre elas, o caminho da montagem, o que nada pode
//! invadir, os cortadores, o cupom de teste e o logo.

pub mod caminho;
pub mod conjunto;
pub mod cortador;
pub mod corte;
pub mod cupom;
pub mod entre;
pub mod fase;
pub mod livre;
pub mod logo;
pub mod projeto;
pub mod propor;

use crate::Arvore;
use glam::DVec3;

/// Um ponto da superfície de uma peça e a área que ele representa.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Amostra {
    pub p: DVec3,
    /// Para fora da peça.
    pub n: DVec3,
    pub area: f64,
}

/// Pontos espalhados pelas faces que passam em `vale`, um a cada `passo` mm. Mesma malha,
/// mesmos pontos.
pub(crate) fn amostras(a: &Arvore, passo: f64, vale: impl Fn(u32) -> bool) -> Vec<Amostra> {
    let mut l = Vec::new();
    for f in (0..a.malha().triangulos.len() as u32).filter(|&f| vale(f)) {
        na_face(a.cantos(f), passo, &mut l);
    }
    l
}

/// Os pontos de um triângulo só, somados em `l`. Triângulo sem área não tem nenhum.
pub(crate) fn na_face([p, q, r]: [DVec3; 3], passo: f64, l: &mut Vec<Amostra>) {
    let v = (q - p).cross(r - p);
    let area = v.length() / 2.0;
    if area <= 0.0 {
        return;
    }
    let n = v / (2.0 * area);
    // Em faixas ao longo do lado maior: uma lasca comprida dá uma fila só de pontos.
    let lados = [(p, q, r), (q, r, p), (r, p, q)];
    let maior = lados
        .into_iter()
        .max_by(|a, b| a.0.distance(a.1).total_cmp(&b.0.distance(b.1)));
    let Some((p, q, r)) = maior else { return };
    let lado = p.distance(q);
    let faixas = (2.0 * area / lado / passo).ceil().max(1.0);
    for i in 0..faixas as u32 {
        // Quanto falta para a ponta, no começo e no fim da faixa.
        let (a, b) = (1.0 - f64::from(i) / faixas, 1.0 - f64::from(i + 1) / faixas);
        let alto = 1.0 - a + (a - b) / 3.0 * (a + 2.0 * b) / (a + b);
        let (de, ate) = (p.lerp(r, alto), q.lerp(r, alto));
        let n_na_faixa = (de.distance(ate) / passo).ceil().max(1.0);
        let cada = area * (a * a - b * b) / n_na_faixa;
        l.extend((0..n_na_faixa as u32).map(|k| Amostra {
            p: de.lerp(ate, (f64::from(k) + 0.5) / n_na_faixa),
            n,
            area: cada,
        }));
    }
}

/// O valor em que a área acumulada chega na parte `t` do total.
pub(crate) fn fatia(l: &mut [(f64, f64)], t: f64) -> f64 {
    l.sort_by(|a, b| a.0.total_cmp(&b.0));
    let alvo = l.iter().map(|x| x.1).sum::<f64>() * t;
    let mut soma = 0.0;
    for (v, area) in l.iter() {
        soma += area;
        if soma >= alvo {
            return *v;
        }
    }
    l.last().map_or(0.0, |x| x.0)
}
