//! Quem é vizinho de quem na malha: arestas e as faces de cada uma.

use crate::Malha;
use rayon::prelude::*;

/// Valor de `arestas_da_face` para o triângulo que repete vértice.
pub const SEM_ARESTA: u32 = u32::MAX;

/// Quem encosta em quem. É montada só quando a operação pede, e vale para a
/// malha como ela estava: mudou a malha, monte de novo.
///
/// Triângulo que repete um vértice não tem superfície e fica fora da conta.
#[derive(Debug)]
pub struct Vizinhanca {
    arestas: Vec<Aresta>,
    faces_das_arestas: Vec<u32>,
    arestas_da_face: Vec<[u32; 3]>,
    inicio_do_vertice: Vec<u32>,
    faces_dos_vertices: Vec<u32>,
}

#[derive(Clone, Copy, Debug)]
pub struct Aresta {
    /// Do menor para o maior.
    pub vertices: [u32; 2],
    inicio: u32,
    quantas: u32,
}

impl Aresta {
    /// Quantas faces usam a aresta.
    pub fn faces(&self) -> usize {
        self.quantas as usize
    }

    pub fn e_borda(&self) -> bool {
        self.quantas == 1
    }

    /// Três ou mais faces na mesma aresta: a superfície se abre em ramos.
    pub fn e_ramificada(&self) -> bool {
        self.quantas > 2
    }
}

impl Vizinhanca {
    /// # Panics
    /// Se a malha não passar em [`Malha::verificar`].
    #[allow(clippy::cast_possible_truncation)]
    pub fn nova(m: &Malha) -> Self {
        let inteiro = |[a, b, c]: [u32; 3]| a != b && b != c && c != a;

        // Cada lado de triângulo vira (vértices em ordem, face, lado). Como não
        // há dois iguais, a ordem final não depende do número de núcleos.
        let mut lados: Vec<(u64, u32, u8)> = m
            .triangulos
            .par_iter()
            .enumerate()
            .filter(|(_, t)| inteiro(**t))
            .flat_map_iter(|(f, t)| {
                (0..3_u8).map(move |k| {
                    let (a, b) = (t[usize::from(k)], t[usize::from(k + 1) % 3]);
                    let chave = u64::from(a.min(b)) << 32 | u64::from(a.max(b));
                    (chave, f as u32, k)
                })
            })
            .collect();
        lados.par_sort_unstable();

        let mut arestas = Vec::with_capacity(lados.len() / 2 + 1);
        let mut arestas_da_face = vec![[SEM_ARESTA; 3]; m.triangulos.len()];
        let mut inicio = 0;
        for grupo in lados.chunk_by(|a, b| a.0 == b.0) {
            let chave = grupo[0].0;
            for &(_, face, lado) in grupo {
                arestas_da_face[face as usize][usize::from(lado)] = arestas.len() as u32;
            }
            arestas.push(Aresta {
                vertices: [(chave >> 32) as u32, chave as u32],
                inicio,
                quantas: grupo.len() as u32,
            });
            inicio += grupo.len() as u32;
        }

        let mut inicio_do_vertice = vec![0_u32; m.posicoes.len() + 1];
        let faces = || {
            m.triangulos
                .iter()
                .enumerate()
                .filter(|(_, t)| inteiro(**t))
        };
        for (_, t) in faces() {
            for &v in t {
                inicio_do_vertice[v as usize + 1] += 1;
            }
        }
        for i in 1..inicio_do_vertice.len() {
            inicio_do_vertice[i] += inicio_do_vertice[i - 1];
        }
        let mut proximo = inicio_do_vertice.clone();
        let mut faces_dos_vertices = vec![0; lados.len()];
        for (f, t) in faces() {
            for &v in t {
                let onde = &mut proximo[v as usize];
                faces_dos_vertices[*onde as usize] = f as u32;
                *onde += 1;
            }
        }
        Self {
            arestas,
            faces_das_arestas: lados.into_iter().map(|l| l.1).collect(),
            arestas_da_face,
            inicio_do_vertice,
            faces_dos_vertices,
        }
    }

    pub fn arestas(&self) -> &[Aresta] {
        &self.arestas
    }

    /// Faces que usam a aresta, em ordem crescente.
    pub fn faces_da_aresta(&self, aresta: u32) -> &[u32] {
        let a = self.arestas[aresta as usize];
        &self.faces_das_arestas[a.inicio as usize..][..a.quantas as usize]
    }

    /// Arestas dos lados 0-1, 1-2 e 2-0, ou [`SEM_ARESTA`].
    pub fn arestas_da_face(&self, face: u32) -> [u32; 3] {
        self.arestas_da_face[face as usize]
    }

    /// Faces que usam o vértice, em ordem crescente.
    pub fn faces_do_vertice(&self, vertice: u32) -> &[u32] {
        let v = vertice as usize;
        &self.faces_dos_vertices
            [self.inicio_do_vertice[v] as usize..self.inicio_do_vertice[v + 1] as usize]
    }

    /// Faces que dividem uma aresta com esta, em ordem crescente e sem repetir.
    pub fn faces_vizinhas(&self, face: u32) -> Vec<u32> {
        let mut v: Vec<u32> = self
            .arestas_da_face(face)
            .into_iter()
            .filter(|&a| a != SEM_ARESTA)
            .flat_map(|a| self.faces_da_aresta(a))
            .copied()
            .filter(|&f| f != face)
            .collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    /// Vértices ligados a este por uma aresta, em ordem crescente.
    pub fn vertices_vizinhos(&self, m: &Malha, vertice: u32) -> Vec<u32> {
        let mut v: Vec<u32> = self
            .faces_do_vertice(vertice)
            .iter()
            .flat_map(|&f| m.triangulos[f as usize])
            .filter(|&v| v != vertice)
            .collect();
        v.sort_unstable();
        v.dedup();
        v
    }
}
