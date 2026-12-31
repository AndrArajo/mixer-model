//! Pontos guardados em cubinhos, para achar vizinhos e juntar pontos próximos.

use crate::defeitos::Grupos;
use glam::{DVec3, I64Vec3};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    hash::{BuildHasherDefault, Hasher},
};

pub(crate) struct Grade<'a> {
    pontos: &'a [DVec3],
    lado: f64,
    /// (cubinho, ponto), em ordem.
    itens: Vec<(I64Vec3Ord, u32)>,
    /// Onde começa e termina, em `itens`, cada coluna de cubinhos com o mesmo X e Y.
    colunas: HashMap<[i64; 2], [u32; 2], BuildHasherDefault<Mistura>>,
}

type I64Vec3Ord = [i64; 3];

/// Mistura o X e o Y de uma coluna. Só serve para achar: a ordem do mapa nunca é usada.
#[derive(Default)]
struct Mistura(u64);

impl Hasher for Mistura {
    fn finish(&self) -> u64 {
        self.0 ^ self.0 >> 32
    }

    fn write(&mut self, b: &[u8]) {
        for b in b.chunks(8) {
            let mut n = [0; 8];
            n[..b.len()].copy_from_slice(b);
            self.write_u64(u64::from_le_bytes(n));
        }
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(29) ^ n).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }

    fn write_i64(&mut self, n: i64) {
        self.write_u64(n.cast_unsigned());
    }

    // O tamanho é sempre o mesmo.
    fn write_usize(&mut self, _: usize) {}
}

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
        let mut colunas = HashMap::default();
        let mut de = 0;
        for l in itens.chunk_by(|a, b| a.0[..2] == b.0[..2]) {
            let [x, y, _] = l[0].0;
            let ate = de + l.len() as u32;
            colunas.insert([x, y], [de, ate]);
            de = ate;
        }
        Self {
            pontos,
            lado,
            itens,
            colunas,
        }
    }

    /// O que há numa coluna de `z - 1` a `z + 1`: na lista, um cubinho vem logo depois do outro.
    fn na_coluna(&self, c: [i64; 2], z: i64) -> &[(I64Vec3Ord, u32)] {
        let Some([de, ate]) = self.colunas.get(&c) else {
            return &[];
        };
        let l = &self.itens[*de as usize..*ate as usize];
        let i = l.partition_point(|x| x.0[2] < z - 1);
        let n = l[i..].partition_point(|x| x.0[2] <= z + 1);
        &l[i..i + n]
    }

    /// Pontos até `raio` de `p`, em ordem de cubinho. `raio` não pode passar do lado dele.
    pub fn perto(&self, p: DVec3, raio: f64) -> impl Iterator<Item = u32> + '_ {
        debug_assert!(raio <= self.lado);
        let [x, y, z] = cubinho(p, self.lado).to_array();
        (0..9).flat_map(move |i| {
            self.na_coluna([x + i / 3 - 1, y + i % 3 - 1], z)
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
