//! Pontos guardados em cubinhos, para achar vizinhos e juntar pontos próximos.

use crate::defeitos::Grupos;
use glam::{DVec3, I64Vec3};
use serde::{Deserialize, Serialize};

pub(crate) struct Grade<'a> {
    pontos: &'a [DVec3],
    lado: f64,
    /// (cubinho, ponto), em ordem.
    itens: Vec<(I64Vec3Ord, u32)>,
}

type I64Vec3Ord = [i64; 3];

fn cubinho(p: DVec3, lado: f64) -> I64Vec3 {
    (p / lado).floor().as_i64vec3()
}

impl<'a> Grade<'a> {
    pub fn nova(pontos: &'a [DVec3], lado: f64) -> Self {
        let mut itens: Vec<_> = pontos
            .iter()
            .enumerate()
            .map(|(i, &p)| (cubinho(p, lado).to_array(), i as u32))
            .collect();
        itens.sort_unstable();
        Self {
            pontos,
            lado,
            itens,
        }
    }

    fn no_cubinho(&self, c: I64Vec3) -> &[(I64Vec3Ord, u32)] {
        let c = c.to_array();
        let i = self.itens.partition_point(|x| x.0 < c);
        let n = self.itens[i..].partition_point(|x| x.0 == c);
        &self.itens[i..i + n]
    }

    /// Pontos até `raio` de `p`. `raio` não pode passar do lado do cubinho.
    pub fn perto(&self, p: DVec3, raio: f64) -> impl Iterator<Item = u32> + '_ {
        debug_assert!(raio <= self.lado);
        let c = cubinho(p, self.lado);
        em_volta().flat_map(move |d| {
            self.no_cubinho(c + d)
                .iter()
                .map(|x| x.1)
                .filter(move |&i| self.pontos[i as usize].distance_squared(p) <= raio * raio)
        })
    }
}

fn em_volta() -> impl Iterator<Item = I64Vec3> {
    (0..27).map(|i| I64Vec3::new(i / 9 - 1, i / 3 % 3 - 1, i % 3 - 1))
}

/// Um grupo de pontos próximos.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mancha {
    pub pontos: usize,
    pub centro: [f64; 3],
    pub tamanho: [f64; 3],
    pub menor: f64,
    pub soma: f64,
}

/// Junta pontos em cubinhos vizinhos de `lado` mm. Devolve as manchas com pelo
/// menos `minimo` pontos, da maior para a menor.
pub(crate) fn manchas(pontos: &[DVec3], valores: &[f64], lado: f64, minimo: usize) -> Vec<Mancha> {
    let g = Grade::nova(pontos, lado);
    let mut cubinhos: Vec<I64Vec3Ord> = g.itens.iter().map(|x| x.0).collect();
    cubinhos.dedup();
    let mut grupos = Grupos::novo(cubinhos.len());
    for (i, c) in cubinhos.iter().enumerate() {
        for d in em_volta() {
            if let Ok(j) = cubinhos.binary_search(&(I64Vec3::from(*c) + d).to_array()) {
                grupos.unir(i as u32, j as u32);
            }
        }
    }
    let vazia = (
        0,
        DVec3::ZERO,
        DVec3::INFINITY,
        DVec3::NEG_INFINITY,
        f64::INFINITY,
        0.0,
    );
    let mut soma = vec![vazia; cubinhos.len()];
    let mut atual = 0;
    for (c, i) in &g.itens {
        while cubinhos[atual] != *c {
            atual += 1;
        }
        let (p, v) = (pontos[*i as usize], valores[*i as usize]);
        let s = &mut soma[grupos.raiz(atual as u32) as usize];
        *s = (
            s.0 + 1,
            s.1 + p,
            s.2.min(p),
            s.3.max(p),
            s.4.min(v),
            s.5 + v,
        );
    }
    let mut m: Vec<Mancha> = soma
        .into_iter()
        .filter(|s| s.0 >= minimo.max(1))
        .map(|s| Mancha {
            pontos: s.0,
            centro: (s.1 / s.0 as f64).to_array(),
            tamanho: (s.3 - s.2).to_array(),
            menor: s.4,
            soma: s.5,
        })
        .collect();
    m.sort_by_key(|m| std::cmp::Reverse(m.pontos));
    m
}
