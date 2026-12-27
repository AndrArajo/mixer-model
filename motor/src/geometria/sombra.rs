//! Para onde cada canto olha no desenho: liso, facetado ou com quina nas arestas vivas.

use crate::{Malha, Sombra, Vizinhanca, defeitos::Grupos, obra::par};
use glam::DVec3;
use std::collections::BTreeSet;

/// A normal de cada canto de cada triângulo. Quem não tem quina entre si divide a mesma.
pub fn normais_dos_cantos(m: &Malha, sombra: Sombra, vivas: &[[u32; 2]]) -> Vec<[DVec3; 3]> {
    let cantos = |f: usize| m.cantos(f).map(DVec3::from);
    let faces: Vec<DVec3> = (0..m.triangulos.len())
        .map(|f| {
            let [a, b, c] = cantos(f);
            (b - a).cross(c - a).normalize_or_zero()
        })
        .collect();
    if sombra == Sombra::Facetado {
        return faces.into_iter().map(|n| [n; 3]).collect();
    }
    let limite = match sombra {
        Sombra::Angulo(g) => g.to_radians().cos(),
        _ => -2.0,
    };
    let vivas: BTreeSet<[u32; 2]> = vivas.iter().map(|e| par(e[0], e[1])).collect();
    let viz = Vizinhanca::nova(m);
    let mut g = Grupos::novo(m.triangulos.len() * 3);
    let canto = |f: u32, v: u32| {
        let k = m.triangulos[f as usize].iter().position(|&x| x == v);
        f * 3 + k.unwrap_or(0) as u32
    };
    for (a, e) in viz.arestas().iter().enumerate() {
        let &[f, h] = viz.faces_da_aresta(a as u32) else {
            continue;
        };
        if faces[f as usize].dot(faces[h as usize]) < limite || vivas.contains(&e.vertices) {
            continue;
        }
        e.vertices
            .iter()
            .for_each(|&v| g.unir(canto(f, v), canto(h, v)));
    }
    let mut soma = vec![DVec3::ZERO; m.triangulos.len() * 3];
    for f in 0..m.triangulos.len() {
        let p = cantos(f);
        for k in 0..3 {
            let (u, v) = (p[(k + 1) % 3] - p[k], p[(k + 2) % 3] - p[k]);
            let angulo = u.cross(v).length().atan2(u.dot(v));
            soma[g.raiz((f * 3 + k) as u32) as usize] += faces[f] * angulo;
        }
    }
    (0..m.triangulos.len() as u32)
        .map(|f| [0, 1, 2].map(|k| soma[g.raiz(f * 3 + k) as usize].normalize_or_zero()))
        .collect()
}
