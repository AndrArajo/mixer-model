//! O pedaço de uma peça perto de uma caixa. Para a conta de sólidos ele é fechado por fora,
//! com uma tampa que passa longe da caixa: ali dentro nada muda, e a peça inteira não entra
//! na conta.

use crate::{
    Arvore, Malha,
    obra::{Obra, em_f32},
};
use glam::DVec3;
use rayon::prelude::*;
use std::{collections::BTreeMap, f64::consts::PI};

/// Quantas vezes mais longe do que o pedaço a tampa fica.
const LONGE: f64 = 50.0;

pub type Caixa = (DVec3, DVec3);

pub fn caixa_de(pontos: impl Iterator<Item = DVec3>) -> Caixa {
    let vazia = (DVec3::INFINITY, DVec3::NEG_INFINITY);
    pontos.fold(vazia, |s, p| (s.0.min(p), s.1.max(p)))
}

/// As faces que encostam na caixa, em ordem.
pub fn na_caixa(o: &Obra, (min, max): Caixa) -> Vec<u32> {
    let l = (0..o.t.len() as u32).into_par_iter();
    l.filter(|&f| {
        let c = o.cantos(f);
        let (a, b) = (c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]));
        !o.mortas[f as usize] && a.cmple(max).all() && b.cmpge(min).all()
    })
    .collect()
}

/// Uma malha só com as faces dadas, e que vértice era cada um dos dela.
pub fn so_estas(o: &Obra, faces: &[u32]) -> (Malha, Vec<u32>) {
    let mut era: Vec<u32> = faces.iter().flat_map(|&f| o.t[f as usize]).collect();
    era.par_sort_unstable();
    era.dedup();
    let novo = |v: u32| era.partition_point(|&w| w < v) as u32;
    let m = Malha {
        posicoes: era.iter().map(|&v| em_f32(o.p[v as usize])).collect(),
        triangulos: (faces.par_iter())
            .map(|&f| o.t[f as usize].map(novo))
            .collect(),
        ..Malha::default()
    };
    (m, era)
}

/// O pedaço fechado: primeiro as `faces` da peça, depois a tampa.
pub struct Recorte {
    pub faces: Vec<u32>,
    pub p: Vec<DVec3>,
    pub t: Vec<[u32; 3]>,
}

/// Quantas voltas os triângulos dão em `q`. Um sólido fechado dá 1 por dentro e 0 por fora;
/// malha aberta dá um número quebrado.
fn voltas(q: DVec3, l: impl ParallelIterator<Item = [DVec3; 3]>) -> f64 {
    let angulo = |c: [DVec3; 3]| {
        let [a, b, c] = c.map(|p| p - q);
        let (x, y, z) = (a.length(), b.length(), c.length());
        let baixo = x * y * z + a.dot(b) * z + b.dot(c) * x + c.dot(a) * y;
        a.dot(b.cross(c)).atan2(baixo)
    };
    // Em pedaços de tamanho fixo e somados em ordem: a conta não depende dos núcleos.
    let l: Vec<f64> = l.map(angulo).collect();
    l.chunks(4096).map(|l| l.iter().sum::<f64>()).sum::<f64>() / (2.0 * PI)
}

impl Recorte {
    pub fn inteiro(o: &Obra) -> Self {
        let l = (0..o.t.len() as u32).filter(|&f| !o.mortas[f as usize]);
        let faces: Vec<u32> = l.collect();
        Self {
            t: faces.iter().map(|&f| o.t[f as usize]).collect(),
            p: o.p.clone(),
            faces,
        }
    }

    /// A peça precisa estar fechada. Quando o pedaço é quase tudo, ou a tampa passaria pela
    /// caixa, vem a peça inteira.
    pub fn novo(o: &Obra, (min, max): Caixa) -> Self {
        Self::pedaco(o, (min, max)).unwrap_or_else(|| Self::inteiro(o))
    }

    fn pedaco(o: &Obra, (min, max): Caixa) -> Option<Self> {
        let meio = (min + max) / 2.0;
        let raio = (max - min).length() / 2.0;
        let folga = DVec3::splat(raio * 0.02 + 0.01);
        let faces = na_caixa(o, (min - folga, max + folga));
        if faces.len() * 2 > o.t.len() {
            return None;
        }
        let (m, era) = so_estas(o, &faces);
        let mut p: Vec<DVec3> = era.iter().map(|&v| o.p[v as usize]).collect();
        let mut t = m.triangulos;
        // Os lados que ficaram sem a face vizinha.
        let mut lados: BTreeMap<[u32; 2], i32> = BTreeMap::new();
        for c in &t {
            for (a, b) in [(c[0], c[1]), (c[1], c[2]), (c[2], c[0])] {
                *lados.entry([a.min(b), a.max(b)]).or_default() += if a < b { 1 } else { -1 };
            }
        }
        lados.retain(|_, n| *n != 0);
        let borda: Vec<[u32; 2]> = (lados.into_iter())
            .flat_map(|([a, b], n)| {
                let e = if n > 0 { [a, b] } else { [b, a] };
                std::iter::repeat_n(e, n.unsigned_abs() as usize)
            })
            .collect();
        let da_peca = t.len();
        let mut fora: BTreeMap<u32, u32> = BTreeMap::new();
        let dir = |p: DVec3| (p - meio).normalize();
        let mut r = raio;
        for &v in borda.iter().flatten() {
            r = r.max(p[v as usize].distance(meio));
        }
        let r = r * LONGE;
        for &v in borda.iter().flatten() {
            let novo = p.len() as u32;
            let q = meio + dir(p[v as usize]) * r;
            if *fora.entry(v).or_insert(novo) == novo {
                p.push(q);
            }
        }
        // Da borda a tampa sai para longe, sempre para fora da caixa, e lá fecha num ponto.
        for [a, b] in &borda {
            let (x, y) = (fora[a], fora[b]);
            t.extend([[*b, *a, x], [*b, x, y]]);
        }
        if !borda.is_empty() {
            let quina = p.len() as u32;
            let para = oposto(
                &fora
                    .values()
                    .map(|&v| dir(p[v as usize]))
                    .collect::<Vec<_>>(),
            );
            p.push(meio + para * r);
            t.extend(borda.iter().map(|[a, b]| [fora[b], fora[a], quina]));
        }
        let longe = Malha {
            posicoes: p.iter().map(|q| em_f32(*q - meio)).collect(),
            triangulos: t[da_peca + borda.len() * 2..].to_vec(),
            ..Malha::default()
        };
        // Perto do meio só pode passar a peça: nem o fundo da tampa, nem a beira dela.
        let passa = |m: &Malha| {
            Arvore::nova(m)
                .mais_perto(DVec3::ZERO, r / LONGE * 1.5)
                .is_some()
        };
        if !borda.is_empty() && passa(&longe) {
            return None;
        }
        // Uma tampa por outro caminho pode trocar o dentro pelo fora: conta e compensa.
        let da_tampa = voltas(
            meio,
            t[da_peca..].par_iter().map(|c| c.map(|v| p[v as usize])),
        );
        let mut perto = vec![false; o.t.len()];
        faces.iter().for_each(|&f| perto[f as usize] = true);
        let resto = (0..o.t.len() as u32).into_par_iter();
        let resto = resto.filter(|&f| !perto[f as usize] && !o.mortas[f as usize]);
        let falta = voltas(meio, resto.map(|f| o.cantos(f))) - da_tampa;
        if (falta - falta.round()).abs() > 0.01 || falta.abs() > 3.5 {
            return None;
        }
        for k in 0..falta.round().abs() as u32 {
            em_volta(&mut p, &mut t, meio, r * f64::from(k + 4), falta > 0.0);
        }
        (!t.is_empty()).then_some(Self { faces, p, t })
    }
}

/// A direção mais longe do contrário de todas as dadas: a tampa que fecha ali não volta
/// passando pelo meio.
fn oposto(dirs: &[DVec3]) -> DVec3 {
    let mut melhor = (f64::MIN, DVec3::Z);
    for k in 0..27 {
        let d = DVec3::new(
            f64::from(k % 3) - 1.0,
            f64::from(k / 3 % 3) - 1.0,
            f64::from(k / 9) - 1.0,
        );
        let Some(d) = d.try_normalize() else { continue };
        let pior = dirs.iter().map(|x| x.dot(d)).fold(f64::MAX, f64::min);
        if pior > melhor.0 {
            melhor = (pior, d);
        }
    }
    melhor.1
}

/// Um cubo em volta de tudo. Virado para fora ele soma uma volta; virado para dentro, tira.
fn em_volta(p: &mut Vec<DVec3>, t: &mut Vec<[u32; 3]>, meio: DVec3, r: f64, fora: bool) {
    let base = p.len() as u32;
    p.extend((0..8).map(|k| {
        let s = |i: u32| if k >> i & 1 == 0 { -r } else { r };
        meio + DVec3::new(s(0), s(1), s(2))
    }));
    for [a, b, c, d] in [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ] {
        for mut f in [[a, b, c], [a, c, d]] {
            if !fora {
                f.swap(1, 2);
            }
            t.push(f.map(|v| v + base));
        }
    }
}
