//! Do ponto da imagem para o ponto da figura, e medidas entre pontos.

use crate::{Arvore, Batida, Camera, Cena, Corte, desenho::caixa};
use glam::DVec3;

/// O que aparece num ponto da imagem.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Visto {
    Superficie {
        peca: usize,
        batida: Batida,
    },
    /// O miolo aberto pelo corte.
    Miolo {
        peca: usize,
        ponto: DVec3,
    },
}

/// `arvores` tem uma por peça de `cena`, na mesma ordem.
pub fn olhar(
    cena: &Cena,
    arvores: &[Arvore],
    camera: &Camera,
    corte: Option<&Corte>,
    [x, y]: [f64; 2],
) -> Option<Visto> {
    let (min, max) = caixa(cena)?;
    let longe = (max - min).length() + 1.0;
    let (olho, direcao) = camera.raio(x, y);
    // Começar perto da figura: de muito longe a conta em f32 perde precisão.
    let ate_o_meio = ((min + max) / 2.0 - olho).dot(direcao);
    let mut inicio = olho + direcao * (ate_o_meio - longe).max(0.0);
    if let Some(c) = corte {
        let n = DVec3::from(c.normal);
        let some = (inicio - DVec3::from(c.ponto)).dot(n);
        let desce = -direcao.dot(n);
        if some > 0.0 {
            if desce <= 0.0 {
                return None;
            }
            inicio += direcao * (some / desce);
            let peca = arvores.iter().position(|a| a.dentro(inicio));
            if let Some(peca) = peca {
                return Some(Visto::Miolo {
                    peca,
                    ponto: inicio,
                });
            }
        }
    }
    arvores
        .iter()
        .enumerate()
        .filter_map(|(peca, a)| Some((peca, a.raio(inicio, direcao, 3.0 * longe)?)))
        .min_by(|a, b| a.1.distancia.total_cmp(&b.1.distancia))
        .filter(|(_, b)| corte.is_none_or(|c| !c.some(b.ponto)))
        .map(|(peca, batida)| Visto::Superficie { peca, batida })
}

/// Ângulo em `b`, em graus, entre as linhas que vão para `a` e para `c`.
pub fn angulo(a: DVec3, b: DVec3, c: DVec3) -> Option<f64> {
    let (u, v) = ((a - b).try_normalize()?, (c - b).try_normalize()?);
    Some(u.cross(v).length().atan2(u.dot(v)).to_degrees())
}
