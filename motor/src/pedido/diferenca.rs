//! O que mudou de uma malha para outra: que pontos saíram do lugar, quanto, e que face de
//! antes é igual a cada uma de depois. Quem julga se pode ficar é a `conferencia.rs`.

use super::conferencia::PARADO;
use crate::{Arvore, Malha};
use glam::DVec3;
use rayon::prelude::*;

/// O que mudou numa peça.
pub(super) struct Diferenca {
    /// Pontos da superfície que saíram do lugar, no antes e no depois. Com a mesma
    /// ligação, o de cada posição é o mesmo ponto nos dois.
    pub antes: Vec<DVec3>,
    pub depois: Vec<DVec3>,
    /// Vértices do depois que andaram ou que são novos.
    pub vertices: Vec<u32>,
    pub maior: f64,
    pub onde: DVec3,
    /// Os triângulos ligam os mesmos vértices.
    pub mesma_ligacao: bool,
    /// Face do antes igual a cada face do depois, para comparar a cor.
    pub iguais: Vec<Option<u32>>,
}

pub(super) fn ponto(m: &Malha, v: u32) -> DVec3 {
    DVec3::from(m.posicoes[v as usize].map(f64::from))
}

pub(super) fn meio(m: &Malha, f: u32) -> DVec3 {
    m.cantos(f as usize).map(DVec3::from).iter().sum::<DVec3>() / 3.0
}

/// Número de cada face pelos cantos, sem depender de qual vem primeiro.
fn digitais(m: &Malha) -> Vec<(u64, u32)> {
    let mut l: Vec<(u64, u32)> = (0..m.triangulos.len() as u32)
        .into_par_iter()
        .map(|f| {
            let c = m.triangulos[f as usize].map(|v| m.posicoes[v as usize].map(f32::to_bits));
            let k = (0..3).min_by_key(|&k| c[k]).unwrap_or(0);
            let bits = (0..3).flat_map(|i| c[(k + i) % 3]);
            let h = bits.fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
                let h = (h ^ u64::from(b)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
                h ^ h >> 32
            });
            (h, f)
        })
        .collect();
    l.par_sort_unstable();
    l
}

/// Se `b` é `a` vista num espelho: a peça andou, todas as faces trocaram de lado juntas e
/// cada canto levou a pintura dele.
fn espelhada(a: &Malha, b: &Malha) -> bool {
    let igual = |x: &[u32; 3], y: &[u32; 3]| *x == [y[0], y[2], y[1]];
    a.posicoes != b.posicoes
        && (a.triangulos.len(), a.uv.len()) == (b.triangulos.len(), b.uv.len())
        && (&a.material, &a.cor) == (&b.material, &b.cor)
        && (a.triangulos.par_iter().zip(&b.triangulos)).all(|(x, y)| igual(x, y))
        && (a.uv.par_iter().zip(&b.uv)).all(|(x, y)| *x == [y[0], y[2], y[1]])
}

impl Diferenca {
    pub fn andou(&self) -> bool {
        !self.antes.is_empty() || !self.depois.is_empty()
    }

    /// Os vértices novos e também os cantos das faces novas, mesmo na superfície de antes. A parede reta
    /// de um furo só tem ponto na beira: sem eles, a parede fina que ela deixa não aparece.
    pub(super) fn com_a_beira(&self, b: &Malha) -> Vec<u32> {
        let l = b.triangulos.iter().zip(&self.iguais);
        let l = l.filter(|x| x.1.is_none()).flat_map(|x| x.0);
        let mut l: Vec<u32> = l.chain(&self.vertices).copied().collect();
        l.par_sort_unstable();
        l.dedup();
        l
    }

    pub fn nova(a: &Malha, b: &Malha) -> Self {
        if a.posicoes.len() == b.posicoes.len() && (a.triangulos == b.triangulos || espelhada(a, b))
        {
            Self::por_vertice(a, b)
        } else {
            Self::por_superficie(a, b)
        }
    }

    fn por_vertice(a: &Malha, b: &Malha) -> Self {
        let andou: Vec<f64> = (0..a.posicoes.len() as u32)
            .into_par_iter()
            .map(|v| ponto(a, v).distance(ponto(b, v)))
            .collect();
        let vertices: Vec<u32> = (0..andou.len() as u32)
            .filter(|&v| andou[v as usize] > PARADO)
            .collect();
        // O meio da face conta: uma face grande muda longe dos vértices dela.
        let faces = (0..b.triangulos.len() as u32).filter(|&f| {
            b.triangulos[f as usize]
                .iter()
                .any(|&v| andou[v as usize] > PARADO)
        });
        let (antes, depois) = faces
            .map(|f| (meio(a, f), meio(b, f)))
            .filter(|(p, q)| p.distance(*q) > PARADO)
            .chain(vertices.iter().map(|&v| (ponto(a, v), ponto(b, v))))
            .unzip();
        let mais = vertices.iter().copied().max_by(|&x, &y| {
            andou[x as usize]
                .total_cmp(&andou[y as usize])
                .then(y.cmp(&x))
        });
        Self {
            antes,
            depois,
            maior: mais.map_or(0.0, |v| andou[v as usize]),
            onde: mais.map_or(DVec3::ZERO, |v| ponto(b, v)),
            vertices,
            mesma_ligacao: true,
            // No espelho os cantos vêm em outra ordem, e a pintura já foi comparada.
            iguais: (0..b.triangulos.len() as u32)
                .map(|f| (a.triangulos[f as usize] == b.triangulos[f as usize]).then_some(f))
                .collect(),
        }
    }

    /// Com triângulos diferentes, mede a distância até a outra superfície.
    fn por_superficie(a: &Malha, b: &Malha) -> Self {
        let (da, db) = (digitais(a), digitais(b));
        let achar = |l: &[(u64, u32)], h: u64| {
            let i = l.partition_point(|x| x.0 < h);
            l.get(i).filter(|x| x.0 == h).map(|x| x.1)
        };
        let mut iguais = vec![None; b.triangulos.len()];
        // Entre faces iguais no mesmo lugar, vale a de mesma pintura.
        let pintura = |m: &Malha, f: u32| {
            let f = f as usize;
            (m.uv.get(f).copied(), m.material.get(f).copied())
        };
        for &(h, f) in &db {
            let i = da.partition_point(|x| x.0 < h);
            let mut gemeas = da[i..].iter().take_while(|x| x.0 == h).map(|x| x.1);
            let primeira = gemeas.clone().next();
            iguais[f as usize] = gemeas
                .find(|&g| pintura(a, g) == pintura(b, f))
                .or(primeira);
        }
        if a.posicoes == b.posicoes && a.triangulos.len() == b.triangulos.len() {
            // Face virada no lugar não é a gêmea que já estava ali, olhando para o outro lado.
            for (i, (x, y)) in iguais
                .iter_mut()
                .zip(a.triangulos.iter().zip(&b.triangulos))
            {
                if x != y {
                    *i = None;
                }
            }
        }
        let novas: Vec<u32> = (0..iguais.len() as u32)
            .filter(|&f| iguais[f as usize].is_none())
            .collect();
        let mut sumidas: Vec<u32> = da
            .iter()
            .filter(|x| achar(&db, x.0).is_none())
            .map(|x| x.1)
            .collect();
        sumidas.sort_unstable();
        let (novos, tirados) = (longe(b, &novas, a), longe(a, &sumidas, b));
        let mais = novos
            .iter()
            .chain(&tirados)
            .rev()
            .max_by(|x, y| x.0.total_cmp(&y.0));
        Self {
            antes: tirados.iter().map(|x| x.1).collect(),
            depois: novos.iter().map(|x| x.1).collect(),
            vertices: novos.iter().filter_map(|x| x.2).collect(),
            maior: mais.map_or(0.0, |x| x.0),
            onde: mais.map_or(DVec3::ZERO, |x| x.1),
            mesma_ligacao: false,
            iguais,
        }
    }
}

/// Vértices e meios das faces que só um lado tem, contra o outro lado, e quanto cada um
/// está longe dele.
pub(super) fn longe(m: &Malha, faces: &[u32], outra: &Malha) -> Vec<(f64, DVec3, Option<u32>)> {
    let mut v: Vec<u32> = faces
        .iter()
        .flat_map(|&f| m.triangulos[f as usize])
        .collect();
    v.sort_unstable();
    v.dedup();
    let arvore = Arvore::nova(outra);
    let vertices = v.par_iter().map(|&v| (ponto(m, v), Some(v)));
    let meios = faces.par_iter().map(|&f| (meio(m, f), None));
    vertices
        .chain(meios)
        .map(|(p, v)| {
            let perto = arvore.mais_perto(p, f64::from(f32::MAX));
            (perto.map_or(f64::MAX, |q| q.distancia), p, v)
        })
        .filter(|x| x.0 > PARADO)
        .collect()
}

/// As faces de `m` que não existem em `outra`: nenhuma, se a peça só trocou de nome.
pub(super) fn sobra(m: &Malha, outra: &Malha) -> Vec<u32> {
    let l = digitais(outra);
    let so_dela = |x: &(u64, u32)| {
        let i = l.partition_point(|y| y.0 < x.0);
        l.get(i).is_none_or(|y| y.0 != x.0)
    };
    let mut faces: Vec<u32> = digitais(m)
        .into_iter()
        .filter(so_dela)
        .map(|x| x.1)
        .collect();
    faces.sort_unstable();
    faces
}
