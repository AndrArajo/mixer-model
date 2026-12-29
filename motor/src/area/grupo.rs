//! O grupo guardado de uma seleção: o lugar e o peso de cada canto, compactos no arquivo, e
//! como achá-los de novo na malha.

use super::{onde::Pedaco, selecao::Modo};
use crate::{Malha, grade::Grade, obra::par};
use glam::DVec3;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

/// Um grupo guardado: o lugar e o peso de cada canto de cada elemento. Pelo lugar, e não
/// pelo número, ele vale enquanto aquele pedaço da malha não mudar.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Grupo {
    #[serde(with = "compacto")]
    pub pontos: Vec<([f32; 3], f32)>,
}

impl Grupo {
    /// Junta outro, do mesmo modo. No que os dois têm, vale o peso do novo.
    pub fn juntar(&mut self, modo: Modo, novo: &Self) {
        let n = modo.cantos();
        let chave = |c: &[([f32; 3], f32)]| -> Vec<[u32; 3]> {
            c.iter().map(|p| p.0.map(f32::to_bits)).collect()
        };
        let novos: BTreeSet<_> = novo.pontos.chunks(n).map(chave).collect();
        let mut l: Vec<_> = (self.pontos.chunks(n))
            .filter(|c| !novos.contains(&chave(c)))
            .flatten()
            .copied()
            .collect();
        l.extend(&novo.pontos);
        self.pontos = l;
    }

    /// O vértice de cada canto guardado.
    fn achar(&self, m: &Malha) -> Vec<Option<u32>> {
        const EM_CIMA: f64 = 0.002;
        let p: Vec<DVec3> = m
            .posicoes
            .iter()
            .map(|p| DVec3::from(p.map(f64::from)))
            .collect();
        let g = Grade::nova(&p, EM_CIMA);
        let l = self.pontos.par_iter().map(|(q, _)| {
            let q = DVec3::from(q.map(f64::from));
            let d = |v: u32| p[v as usize].distance_squared(q);
            let l = g.perto(q, EM_CIMA);
            l.min_by(|&a, &b| d(a).total_cmp(&d(b)).then(a.cmp(&b)))
        });
        l.collect()
    }

    pub(crate) fn vertices(&self, m: &Malha) -> Result<Vec<bool>, String> {
        let l = self.achar(m);
        let faltam = l.iter().filter(|v| v.is_none()).count();
        if faltam > 0 {
            return Err(format!(
                "a malha mudou onde o grupo estava: {faltam} de {} pontos não existem mais. \
                 Selecione de novo",
                l.len()
            ));
        }
        let mut v = vec![false; m.posicoes.len()];
        l.into_iter().flatten().for_each(|i| v[i as usize] = true);
        Ok(iguais(m).into_iter().map(|i| v[i as usize]).collect())
    }

    /// As faces, as arestas e os pesos do grupo nesta malha.
    pub(crate) fn pedaco(&self, modo: Modo, m: &Malha) -> Pedaco {
        let l = self.achar(m);
        let igual = iguais(m);
        let mut p = Pedaco {
            faces: vec![false; m.triangulos.len()],
            vertices: vec![false; m.posicoes.len()],
            pesos: vec![0.0; m.posicoes.len()],
            arestas: vec![],
        };
        for (v, (_, peso)) in l.iter().zip(&self.pontos) {
            if let Some(v) = *v {
                let w = &mut p.pesos[v as usize];
                *w = w.max(f64::from(*peso));
                p.vertices[v as usize] = true;
            }
        }
        for v in 0..igual.len() {
            p.vertices[v] = p.vertices[igual[v] as usize];
            p.pesos[v] = p.pesos[igual[v] as usize];
        }
        let ordem = |mut t: [u32; 3]| {
            t.sort_unstable();
            t
        };
        match modo {
            Modo::Vertice => {
                for (f, t) in p.faces.iter_mut().zip(&m.triangulos) {
                    *f = t.iter().all(|&v| p.vertices[v as usize]);
                }
            }
            Modo::Aresta => {
                let pares = l.as_chunks::<2>().0.iter();
                let quais: BTreeSet<[u32; 2]> =
                    pares.filter_map(|c| Some(par(c[0]?, c[1]?))).collect();
                let lados = m.triangulos.iter().flat_map(crate::obra::lados);
                let e =
                    |a: &[u32; 2]| quais.contains(&par(igual[a[0] as usize], igual[a[1] as usize]));
                let achadas: BTreeSet<[u32; 2]> = lados.filter(e).collect();
                p.arestas = achadas.into_iter().collect();
            }
            Modo::Face => {
                let quais = l.as_chunks::<3>().0.iter();
                let quais: BTreeSet<[u32; 3]> = quais
                    .filter_map(|c| Some(ordem([c[0]?, c[1]?, c[2]?])))
                    .collect();
                for (f, t) in p.faces.iter_mut().zip(&m.triangulos) {
                    *f = quais.contains(&ordem(t.map(|v| igual[v as usize])));
                }
            }
        }
        p
    }
}

/// O primeiro vértice no mesmo lugar de cada um. Numa malha com os lados soltos, o grupo
/// vale para todos os que estão juntos.
fn iguais(m: &Malha) -> Vec<u32> {
    let mut primeiro: HashMap<[u32; 3], u32> = HashMap::with_capacity(m.posicoes.len());
    let l = m.posicoes.iter().zip(0..);
    // Somar zero junta o -0 com o 0.
    l.map(|(p, i)| *primeiro.entry(p.map(|c| (c + 0.0).to_bits())).or_insert(i))
        .collect()
}

/// Um grupo tem muitos pontos; em números de texto ele encheria o `regioes.json`.
mod compacto {
    use crate::area::amostras::compacta::{em_bytes, em_letras};
    use serde::{Deserialize, Deserializer, Serializer, de::Error as _, ser::Error as _};

    type Ponto = ([f32; 3], f32);

    pub fn serialize<S: Serializer>(l: &[Ponto], s: S) -> Result<S::Ok, S::Error> {
        let b = l
            .iter()
            .flat_map(|([x, y, z], w)| [*x, *y, *z, *w])
            .flat_map(f32::to_le_bytes);
        let b = zstd::encode_all(&b.collect::<Vec<u8>>()[..], 3).map_err(S::Error::custom)?;
        s.serialize_str(&em_letras(&b))
    }

    pub fn deserialize<'d, D: Deserializer<'d>>(d: D) -> Result<Vec<Ponto>, D::Error> {
        let ruim = || D::Error::custom("os pontos do grupo estão estragados");
        let b = em_bytes(&String::deserialize(d)?).ok_or_else(ruim)?;
        let b = zstd::decode_all(&b[..]).map_err(|_| ruim())?;
        let (l, sobra) = b.as_chunks::<16>();
        if !sobra.is_empty() {
            return Err(ruim());
        }
        let numero =
            |a: &[u8; 16], i: usize| f32::from_le_bytes([a[i], a[i + 1], a[i + 2], a[i + 3]]);
        let l = l
            .iter()
            .map(|a| ([numero(a, 0), numero(a, 4), numero(a, 8)], numero(a, 12)));
        Ok(l.collect())
    }
}
