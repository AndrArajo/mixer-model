//! Peças que se encaixam: a folga entre elas, o caminho da montagem, o que nada pode
//! invadir, os cortadores, o cupom de teste e o logo.

pub mod caminho;
pub mod cortador;
pub mod cupom;
pub mod entre;
pub mod livre;
pub mod logo;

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
        let [p, q, r] = a.cantos(f);
        let v = (q - p).cross(r - p);
        let area = v.length() / 2.0;
        if area <= 0.0 {
            continue;
        }
        let n = v / (2.0 * area);
        // A face vira `k × k` triângulos iguais, e cada um dá o seu meio.
        let lado = p.distance(q).max(q.distance(r)).max(r.distance(p));
        let k = (lado / passo).ceil().clamp(1.0, 400.0) as u32;
        let (u, w) = ((q - p) / f64::from(k), (r - p) / f64::from(k));
        let area = area / f64::from(k * k);
        for i in 0..k {
            for j in 0..k - i {
                let o = p + u * f64::from(i) + w * f64::from(j);
                l.push(Amostra { p: o + (u + w) / 3.0, n, area });
                if i + j + 1 < k {
                    l.push(Amostra { p: o + (u + w) * (2.0 / 3.0), n, area });
                }
            }
        }
    }
    l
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
