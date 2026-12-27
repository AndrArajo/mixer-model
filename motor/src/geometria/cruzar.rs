//! Faces que se atravessam só onde a malha mudou, e o recuo de quem atravessou.

use crate::{
    Arvore, Vizinhanca,
    alisamento::{crescer, vizinhos},
    defeitos::cruzamentos,
    obra::Obra,
    recorte::{caixa_de, na_caixa, so_estas},
};
use glam::DVec3;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// Os pares de faces que se atravessam em que ao menos uma é das `tocadas`.
pub fn pares(o: &Obra, tocadas: &BTreeSet<u32>) -> Vec<[u32; 2]> {
    let mut perto: Vec<u32> = tocadas
        .iter()
        .copied()
        .filter(|&f| !o.mortas[f as usize])
        .collect();
    if perto.is_empty() {
        return vec![];
    }
    let caixa = |f: u32| caixa_de(o.cantos(f).into_iter());
    // Só o que está na caixa de todas elas: montar a árvore da figura inteira demora.
    let vizinhas = na_caixa(o, caixa_de(perto.iter().flat_map(|&f| o.cantos(f))));
    let (m, _) = so_estas(o, &vizinhas);
    let arvore = Arvore::nova(&m);
    let l: Vec<u32> = (perto.par_iter())
        .flat_map_iter(|&f| {
            let (min, max) = caixa(f);
            arvore
                .na_caixa(min, max)
                .map(|g| vizinhas[g as usize])
                .collect::<Vec<_>>()
        })
        .collect();
    perto.extend(l);
    perto.sort_unstable();
    perto.dedup();
    let (m, _) = so_estas(o, &perto);
    let l = cruzamentos(&Arvore::nova(&m)).into_iter();
    let l = l.map(|x| x.map(|f| perto[f as usize]));
    l.filter(|x| x.iter().any(|f| tocadas.contains(f)))
        .collect()
}

/// As faces vivas em que há algum dos vértices.
fn faces_de(o: &Obra, vertices: &HashSet<u32>) -> BTreeSet<u32> {
    (0..o.t.len() as u32)
        .filter(|&f| !o.mortas[f as usize] && o.t[f as usize].iter().any(|v| vertices.contains(v)))
        .collect()
}

/// Dos vértices que `andou`, os que estão numa face das `tocadas` que não atravessava outra
/// em `antes` e agora atravessa.
fn novos(
    o: &mut Obra,
    antes: &[DVec3],
    tocadas: &BTreeSet<u32>,
    pode: &dyn Fn(&Obra, u32) -> bool,
) -> BTreeSet<u32> {
    let mut l = pares(o, tocadas);
    if l.is_empty() {
        return BTreeSet::new();
    }
    let destas: BTreeSet<u32> = l.iter().flatten().copied().collect();
    let agora = std::mem::replace(&mut o.p, antes.to_vec());
    let ja: HashSet<[u32; 2]> = pares(o, &destas).into_iter().collect();
    o.p = agora;
    l.retain(|x| !ja.contains(x) && !x.iter().any(|&f| pode(o, f)));
    (l.iter().flatten())
        .flat_map(|&f| o.t[f as usize])
        .filter(|&v| o.p[v as usize] != antes[v as usize])
        .collect()
}

fn andou(o: &Obra, antes: &[DVec3]) -> HashSet<u32> {
    (0..antes.len() as u32)
        .filter(|&v| o.p[v as usize] != antes[v as usize])
        .collect()
}

/// Traz de volta, aos poucos, os vértices que ao sair de `antes` fizeram uma face
/// atravessar outra. O que já se atravessava continua como estava.
pub fn recuar(o: &mut Obra, antes: &[DVec3]) {
    recuar_menos(o, antes, &|_, _| false);
}

/// O mesmo, mas as faces em que `pode` diz sim podem ser atravessadas.
pub fn recuar_menos(o: &mut Obra, antes: &[DVec3], pode: &dyn Fn(&Obra, u32) -> bool) {
    let mut tocadas = faces_de(o, &andou(o, antes));
    let mut vezes: BTreeMap<u32, u32> = BTreeMap::new();
    for _ in 0..16 {
        let quem = novos(o, antes, &tocadas, pode);
        if quem.is_empty() {
            return;
        }
        for &v in &quem {
            let n = vezes.entry(v).or_default();
            *n += 1;
            let v = v as usize;
            // Na quarta vez ele volta de todo para onde estava.
            o.p[v] = if *n > 3 {
                antes[v]
            } else {
                (o.p[v] + antes[v]) / 2.0
            };
        }
        // Só quem acabou de andar pode ter mudado: o resto já foi visto.
        tocadas = faces_de(o, &quem.into_iter().collect());
    }
}

/// Faz andar como os vizinhos quem ao sair de `antes` dobrou a malha: juntos, eles não
/// se atravessam, e não fica farpa. Só o que ainda sobra recua.
pub fn acompanhar(o: &mut Obra, antes: &[DVec3], viz: &Vizinhanca) {
    let mut tocadas = faces_de(o, &andou(o, antes));
    for vez in 0..8 {
        let quem = novos(o, antes, &tocadas, &|_, _| false);
        if quem.is_empty() {
            return;
        }
        let l = crescer(o, viz, &quem, 1 + vez / 2);
        como_os_vizinhos(o, antes, viz, &l);
        tocadas = faces_de(o, &l.into_iter().collect());
    }
    recuar(o, antes);
}

/// O caminho de cada vértice dado vira a média do caminho dos vizinhos.
pub fn como_os_vizinhos(o: &mut Obra, antes: &[DVec3], viz: &Vizinhanca, quais: &BTreeSet<u32>) {
    let quais: Vec<u32> = quais.iter().copied().collect();
    let volta = vizinhos(o, viz, &quais);
    for _ in 0..6 {
        let anda = |w: u32| o.p[w as usize] - antes[w as usize];
        let novo: Vec<DVec3> = (volta.iter())
            .map(|l| l.iter().map(|&w| anda(w)).sum::<DVec3>() / l.len().max(1) as f64)
            .collect();
        for (&v, d) in quais.iter().zip(novo) {
            o.p[v as usize] = antes[v as usize] + d;
        }
    }
}
