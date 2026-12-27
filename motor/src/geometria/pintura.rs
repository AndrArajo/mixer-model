//! A pintura de faces e vértices novos: cor, UV e material vêm do ponto mais perto da
//! malha de antes.

use crate::{
    Arvore,
    obra::{Obra, baricentro, em_f32},
    recorte::{caixa_de, na_caixa, so_estas},
};
use glam::DVec3;
use rayon::prelude::*;
use std::collections::HashMap;

/// A face nova que ficou igual a uma que saiu continua com a textura e o material dela.
pub fn devolver(o: &mut Obra, antes: &Obra) {
    let n = antes.t.len();
    let chave = |o: &Obra, f: usize| {
        let mut c = o
            .cantos(f as u32)
            .map(|p| em_f32(p).map(|x| (x + 0.0).to_bits()));
        c.sort_unstable();
        c
    };
    // Uma sem área não se vê: a nova fica com a pintura de outra que já estava no mesmo ponto.
    let nula = |f: usize| {
        let [a, b, c] = antes.cantos(f as u32).map(em_f32);
        a == b || b == c || a == c
    };
    let saiu = (0..n).filter(|&f| !antes.mortas[f] && (o.mortas[f] || nula(f)));
    let saiu: HashMap<_, usize> = saiu.map(|f| (chave(antes, f), f)).collect();
    for f in n..o.t.len() {
        let Some(&g) = saiu.get(&chave(o, f)).filter(|_| !o.mortas[f]) else {
            continue;
        };
        // Ela volta a começar pelo mesmo canto: quando há duas faces no mesmo lugar, é assim que
        // se sabe qual delas é.
        let (era, e) = (
            antes.cantos(g as u32).map(em_f32),
            o.cantos(f as u32).map(em_f32),
        );
        if let Some(k) = (0..3).find(|k| (0..3).all(|i| e[(k + i) % 3] == era[i])) {
            o.t[f].rotate_left(k);
        }
        if let Some(uv) = antes.uv.get(g) {
            // A mesma face pode começar por outro canto. Numa sem área, dois cantos têm o
            // mesmo lugar, e cada um serve uma vez.
            let mut c = antes.cantos(g as u32).map(|p| Some(em_f32(p)));
            let de = o.cantos(f as u32).map(em_f32);
            o.uv[f] = de.map(|p| {
                let k = c.iter().position(|q| *q == Some(p)).unwrap_or(0);
                c[k] = None;
                uv[k]
            });
        }
        if let Some(m) = antes.material.get(g) {
            o.material[f] = *m;
        }
        if let Some(r) = antes.regiao.get(g) {
            o.regiao[f] = *r;
        }
    }
}

/// Põe em `o` a pintura que `de` tem no ponto mais perto de cada vértice e face dados.
pub fn repintar(o: &mut Obra, de: &Obra, vertices: &[u32], faces: &[u32]) {
    let pontos = vertices
        .iter()
        .chain(faces.iter().flat_map(|&f| &o.t[f as usize]));
    let pontos: Vec<DVec3> = pontos.map(|&v| o.p[v as usize]).collect();
    if pontos.is_empty() {
        return;
    }
    // Quase sempre a malha de antes está logo ali, e procurar só nela é bem mais rápido.
    let c = caixa_de(pontos.iter().copied());
    let perto = ((c.1 - c.0).length() / 2.0).max(1.0);
    let folga = DVec3::splat(perto);
    let quais = na_caixa(de, (c.0 - folga, c.1 + folga));
    if !quais.is_empty() {
        let (m, _) = so_estas(de, &quais);
        let a = Arvore::nova(&m);
        let achou = |p: &DVec3| a.mais_perto(*p, perto).is_some();
        if pontos.par_iter().all(achou) {
            return pintar(o, de, vertices, faces, &a, &quais);
        }
    }
    let quais: Vec<u32> = (0..de.t.len() as u32).collect();
    pintar(o, de, vertices, faces, &Arvore::nova(&de.malha()), &quais);
}

/// `quais` diz que face de `de` é cada uma da árvore.
fn pintar(o: &mut Obra, de: &Obra, vertices: &[u32], faces: &[u32], a: &Arvore, quais: &[u32]) {
    let longe = f64::from(f32::MAX);
    let lugar = |p: DVec3| {
        a.mais_perto(p, longe).map(|b| {
            (
                quais[b.face as usize],
                baricentro(b.ponto, a.cantos(b.face)),
            )
        })
    };
    if !de.cor.is_empty() || !de.mascara.is_empty() {
        let l: Vec<_> = (vertices.par_iter())
            .map(|&v| lugar(o.p[v as usize]))
            .collect();
        o.cor.resize(o.p.len(), [255; 4]);
        o.mascara.resize(o.p.len(), 0.0);
        for (&v, l) in vertices.iter().zip(l) {
            let Some((f, w)) = l else { continue };
            let t = de.t[f as usize];
            let mistura = |x: [f64; 3]| (0..3).map(|k| x[k] * w[k]).sum::<f64>();
            if !de.cor.is_empty() {
                o.cor[v as usize] = [0, 1, 2, 3]
                    .map(|c| mistura(t.map(|v| f64::from(de.cor[v as usize][c]))).round() as u8);
            }
            if !de.mascara.is_empty() {
                o.mascara[v as usize] =
                    mistura(t.map(|v| f64::from(de.mascara[v as usize]))) as f32;
            }
        }
        if de.cor.is_empty() {
            o.cor.clear();
        }
        if de.mascara.is_empty() {
            o.mascara.clear();
        }
    }
    // O meio da face escolhe de quem é a pintura; os três cantos seguem a mesma face,
    // para a textura não se partir na costura.
    let l: Vec<_> = (faces.par_iter())
        .map(|&f| {
            let c = o.cantos(f);
            let meio = a.mais_perto((c[0] + c[1] + c[2]) / 3.0, longe);
            meio.map(|b| {
                (
                    quais[b.face as usize],
                    c.map(|p| baricentro(p, a.cantos(b.face))),
                )
            })
        })
        .collect();
    if !de.uv.is_empty() {
        o.uv.resize(o.t.len(), [[0.0; 2]; 3]);
    }
    if !de.material.is_empty() {
        o.material.resize(o.t.len(), 0);
    }
    for (&f, l) in faces.iter().zip(l) {
        let Some((g, w)) = l else { continue };
        if let Some(uv) = de.uv.get(g as usize) {
            o.uv[f as usize] = w.map(|w| {
                [0, 1].map(|c| (0..3).map(|k| f64::from(uv[k][c]) * w[k]).sum::<f64>() as f32)
            });
        }
        if let Some(&m) = de.material.get(g as usize) {
            o.material[f as usize] = m;
        }
    }
}
