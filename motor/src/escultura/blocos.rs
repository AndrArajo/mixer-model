//! Busca que se atualiza aos poucos: as faces em blocos de vizinhas, cada um com a sua caixa.
//! Mudou um pedaço da malha, só as caixas dele são refeitas.

use crate::{Perto, ponto_no_triangulo};
use glam::DVec3;
use rayon::prelude::*;

/// Faces por bloco. Menos deixa a lista de caixas comprida; mais faz olhar face à toa.
const FACES: usize = 256;

pub struct Blocos {
    /// As faces, com as vizinhas perto umas das outras.
    ordem: Vec<u32>,
    /// Em que bloco cada face está.
    de: Vec<u32>,
    caixas: Vec<[DVec3; 2]>,
}

/// Espalha 21 bits, deixando dois vazios entre cada um.
fn espalhar(n: u64) -> u64 {
    let mut x = n & 0x1f_ffff;
    for (passo, mascara) in [
        (32, 0x001f_0000_0000_ffff),
        (16, 0x001f_0000_ff00_00ff),
        (8, 0x100f_00f0_0f00_f00f),
        (4, 0x10c3_0c30_c30c_30c3),
        (2, 0x1249_2492_4924_9249),
    ] {
        x = (x | x << passo) & mascara;
    }
    x
}

fn caixa(faces: &[u32], cantos: impl Fn(u32) -> [DVec3; 3]) -> [DVec3; 2] {
    let vazia = [DVec3::INFINITY, DVec3::NEG_INFINITY];
    faces.iter().fold(vazia, |[a, b], &f| {
        let [p, q, r] = cantos(f);
        [a.min(p).min(q).min(r), b.max(p).max(q).max(r)]
    })
}

/// O quadrado da distância do ponto até a caixa.
fn ate(p: DVec3, [a, b]: [DVec3; 2]) -> f64 {
    p.distance_squared(p.clamp(a, b))
}

impl Blocos {
    pub fn novo(faces: usize, cantos: impl Fn(u32) -> [DVec3; 3] + Sync) -> Self {
        let todas: Vec<u32> = (0..faces as u32).collect();
        let [a, b] = caixa(&todas, &cantos);
        let lado = (b - a).max_element().max(1e-9);
        let mut l: Vec<(u64, u32)> = todas
            .into_par_iter()
            .map(|f| {
                let [p, q, r] = cantos(f);
                // Pela curva de Morton, quem está perto no espaço fica perto na lista.
                let c = ((p + q + r) / 3.0 - a) / lado * 2_097_151.0;
                let [x, y, z] = c.to_array().map(|c| espalhar(c as u64));
                (x | y << 1 | z << 2, f)
            })
            .collect();
        l.par_sort_unstable();
        let ordem: Vec<u32> = l.into_iter().map(|x| x.1).collect();
        let mut de = vec![0; faces];
        for (i, &f) in ordem.iter().enumerate() {
            de[f as usize] = (i / FACES) as u32;
        }
        let caixas = ordem.par_chunks(FACES).map(|l| caixa(l, &cantos)).collect();
        Self { ordem, de, caixas }
    }

    pub fn quantos(&self) -> usize {
        self.caixas.len()
    }

    fn faces(&self, bloco: u32) -> &[u32] {
        let i = bloco as usize * FACES;
        &self.ordem[i..(i + FACES).min(self.ordem.len())]
    }

    /// Refaz a caixa dos blocos em que estão as faces dadas. Diz quantos foram.
    pub fn refazer(
        &mut self,
        faces: impl Iterator<Item = u32>,
        cantos: impl Fn(u32) -> [DVec3; 3] + Sync,
    ) -> usize {
        let mut l: Vec<u32> = faces.map(|f| self.de[f as usize]).collect();
        l.sort_unstable();
        l.dedup();
        let novas: Vec<_> = l
            .par_iter()
            .map(|&b| caixa(self.faces(b), &cantos))
            .collect();
        for (&b, c) in l.iter().zip(novas) {
            self.caixas[b as usize] = c;
        }
        l.len()
    }

    /// As faces dos blocos que chegam a `raio` de `p`: todas as que chegam, e outras perto.
    pub fn perto(&self, p: DVec3, raio: f64) -> impl Iterator<Item = u32> + '_ {
        let l = (0..).zip(&self.caixas);
        l.filter(move |x| ate(p, *x.1) <= raio * raio)
            .flat_map(|x| self.faces(x.0))
            .copied()
    }

    /// O ponto da superfície mais perto de `p`, até `alcance` mm. No empate, a face de número
    /// menor.
    pub fn mais_perto(
        &self,
        p: DVec3,
        alcance: f64,
        cantos: impl Fn(u32) -> [DVec3; 3],
    ) -> Option<Perto> {
        let mut l: Vec<(f64, u32)> = (self.caixas.iter().map(|c| ate(p, *c)))
            .zip(0..)
            .filter(|x| x.0 <= alcance * alcance)
            .collect();
        l.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut melhor: Option<Perto> = None;
        for (d2, b) in l {
            if melhor.is_some_and(|m| d2 > m.distancia * m.distancia) {
                break;
            }
            for &face in self.faces(b) {
                let ponto = ponto_no_triangulo(p, cantos(face));
                let distancia = ponto.distance(p);
                let ganha = melhor.is_none_or(|m| {
                    distancia < m.distancia || (distancia == m.distancia && face < m.face)
                });
                if distancia <= alcance && ganha {
                    melhor = Some(Perto {
                        face,
                        distancia,
                        ponto,
                    });
                }
            }
        }
        melhor
    }
}
