//! O que uma parte por fórmula mudou longe dela: refazer a peça pode trocar os triângulos em
//! volta, mas fora da caixa da parte a superfície tem de ser a mesma.

use super::mista::{espalhar, so_em};
use crate::{Arvore, Malha, conferencia::PARADO};
use glam::{DAffine3, DVec3};
use rayon::prelude::*;
use std::cmp::Ordering;

/// Em quantas partes se divide o lado maior de cada triângulo que mudou.
const PARTES: f64 = 4.0;

/// Os pontos de fora da caixa em que a superfície andou mais de [`PARADO`]: quantos, e o
/// primeiro. `lugar` leva as malhas para onde a caixa está.
pub fn mudou_fora(
    malhas: [&Malha; 2],
    lugar: &DAffine3,
    [min, max]: [DVec3; 2],
) -> Option<(usize, DVec3)> {
    mudou_onde(malhas, lugar, &|p| p.cmplt(min).any() || p.cmpgt(max).any())
}

/// O mesmo, com o que é fora dito por `fora`. Olha os cantos, as beiras e o miolo dos triângulos
/// que uma malha tem e a outra não.
pub(crate) fn mudou_onde(
    [a, b]: [&Malha; 2],
    lugar: &DAffine3,
    fora: &(dyn Fn(DVec3) -> bool + Sync),
) -> Option<(usize, DVec3)> {
    let folga = PARADO / lugar.matrix3.x_axis.length().max(1e-9);
    let andou = |x: &Malha, y: &Malha| -> Vec<DVec3> {
        let suspeitos: Vec<DVec3> = (so_em(x, y).into_par_iter())
            .flat_map_iter(|f| {
                let c = x.cantos(f as usize).map(DVec3::from);
                let [p, q, r] = c;
                let maior = p.distance(q).max(q.distance(r)).max(r.distance(p));
                espalhar(c, maior.max(1e-9) / PARTES)
            })
            .filter(|p| fora(lugar.transform_point3(*p)))
            .collect();
        if suspeitos.is_empty() {
            return vec![];
        }
        // Só agora: numa figura grande, a árvore é a parte cara.
        let outra = Arvore::nova(y);
        let l = suspeitos.into_par_iter();
        l.filter(|p| outra.mais_perto(*p, folga).is_none())
            .map(|p| lugar.transform_point3(p))
            .collect()
    };
    let mut l = [andou(a, b), andou(b, a)].concat();
    l.sort_by(|p, q| {
        p.to_array()
            .partial_cmp(&q.to_array())
            .unwrap_or(Ordering::Equal)
    });
    l.dedup();
    l.first().map(|p| (l.len(), *p))
}
