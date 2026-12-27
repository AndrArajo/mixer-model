//! O que as operações de malha escolhem dentro da área: faces planas juntas, arestas
//! com quina e a prova de que nenhuma face virou.

use crate::{SEM_ARESTA, defeitos::Grupos, obra::Obra, onde::Pedaco};
use glam::DVec3;
use std::collections::BTreeSet;

/// Duas faces com menos do que isto entre elas, em graus, são a mesma face plana.
const PLANA: f64 = 0.01;

/// Número da face plana de cada triângulo de `sel`: dois que se encostam e estão no mesmo
/// plano ficam juntos.
pub fn planas(o: &Obra, sel: &[bool]) -> Vec<u32> {
    let viz = o.vizinhanca();
    let mut g = Grupos::novo(sel.len());
    let junto = PLANA.to_radians().cos();
    for a in 0..viz.arestas().len() as u32 {
        if let &[f, h] = viz.faces_da_aresta(a)
            && sel[f as usize]
            && sel[h as usize]
            && o.normal(f).dot(o.normal(h)) >= junto
        {
            g.unir(f, h);
        }
    }
    (0..sel.len() as u32).map(|f| g.raiz(f)).collect()
}

/// As arestas do grupo guardado ou, sem ele, as da área com mais de `graus` entre as
/// duas faces.
pub fn arestas_da_area(o: &Obra, area: &Pedaco, graus: f64) -> BTreeSet<[u32; 2]> {
    if !area.arestas.is_empty() {
        return area.arestas.iter().copied().collect();
    }
    let viz = o.vizinhanca();
    let mut l = BTreeSet::new();
    for (a, e) in viz.arestas().iter().enumerate() {
        if let &[f, h] = viz.faces_da_aresta(a as u32)
            && area.faces[f as usize]
            && area.faces[h as usize]
            && angulo(o, f, h) > graus
        {
            l.insert(e.vertices);
        }
    }
    l
}

/// Quantos graus a superfície dobra de uma face para a outra.
pub fn angulo(o: &Obra, f: u32, h: u32) -> f64 {
    let (a, b) = (o.normal(f), o.normal(h));
    a.cross(b).length().atan2(a.dot(b)).to_degrees()
}

/// Recusa se alguma das faces dadas virou em relação a como olhava antes.
pub fn sem_viradas(o: &Obra, faces: &[u32], antes: &[DVec3], mm: f64) -> Result<(), String> {
    if faces
        .iter()
        .zip(antes)
        .any(|(&f, n)| o.vetor(f).dot(*n) < -1e-9)
    {
        return Err(format!(
            "{mm} mm é mais do que cabe nesta área: há face que viraria do avesso"
        ));
    }
    Ok(())
}

/// As faces do outro lado de cada lado de `f`.
pub fn vizinhas(viz: &crate::Vizinhanca, f: u32) -> impl Iterator<Item = u32> + '_ {
    let l = viz
        .arestas_da_face(f)
        .into_iter()
        .filter(|&a| a != SEM_ARESTA);
    l.flat_map(|a| viz.faces_da_aresta(a))
        .copied()
        .filter(move |&g| g != f)
}
