//! As áreas travadas que uma operação precisa respeitar: a quantos mm de cada uma estão os
//! vértices de uma peça. O critério é o da conferência, que confere de novo depois.

use crate::{Malha, zona::Alcance};
use glam::DVec3;
use rayon::prelude::*;

/// Uma área travada, já achada na cena que a operação recebe.
#[derive(Clone, Debug, PartialEq)]
pub struct Travada {
    pub nome: String,
    /// Quem travou e por quê, como `aprovada: motivo`.
    pub por: String,
    pub area: Alcance,
}

impl Travada {
    /// A quantos mm da área está cada vértice em que `perto` diz sim, em ordem de vértice e só
    /// até `ate` mm. `posta` é a peça no lugar dela.
    ///
    /// A conferência também pergunta pelo meio das faces que mudaram. Por isso vale o menor
    /// entre a distância do vértice e a do meio de cada face dele: zero é não poder andar, e
    /// quem anda menos do que isto não entra na área, nem o meio das faces dele.
    pub fn distancias(
        &self,
        peca: &str,
        posta: &Malha,
        perto: &[bool],
        ate: f64,
    ) -> Vec<(u32, f64)> {
        let vertices: Vec<u32> = (0..)
            .zip(perto)
            .filter(|x| *x.1)
            .map(|x: (u32, _)| x.0)
            .collect();
        let toca = |t: &&[u32; 3]| t.iter().any(|&v| perto[v as usize]);
        let faces: Vec<[u32; 3]> = (posta.triangulos.par_iter().filter(toca).copied()).collect();
        let em = |v: u32| DVec3::from(posta.posicoes[v as usize].map(f64::from));
        let meio = |t: &[u32; 3]| t.iter().map(|&v| em(v)).sum::<DVec3>() / 3.0;
        let pontos: Vec<DVec3> = (vertices.iter().map(|&v| em(v)))
            .chain(faces.iter().map(meio))
            .collect();
        let mm = self.area.distancias(peca, &pontos, ate);
        let (dos_vertices, dos_meios) = mm.split_at(vertices.len());
        let mut menor = vec![f64::INFINITY; perto.len()];
        for (&v, &d) in vertices.iter().zip(dos_vertices) {
            menor[v as usize] = d;
        }
        for (t, &d) in faces.iter().zip(dos_meios) {
            for &v in t {
                menor[v as usize] = menor[v as usize].min(d);
            }
        }
        let l = vertices.into_iter().map(|v| (v, menor[v as usize]));
        l.filter(|x| x.1.is_finite()).collect()
    }
}
