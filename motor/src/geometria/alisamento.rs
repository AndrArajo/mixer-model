//! Alisar com conta: a média dos vizinhos, passo a passo, e o sistema de equações que acha
//! de uma vez a superfície mais lisa entre pontos presos.

use crate::{Vizinhanca, obra::Obra};
use faer::{
    Side,
    prelude::Solve,
    sparse::{SparseColMat, Triplet},
};
use glam::DVec3;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

/// A passada de volta é um pouco maior que a de ida: é o que segura o volume.
const VOLTA: f64 = 0.03;

/// Os vizinhos de cada vértice dado, em ordem.
pub fn vizinhos(o: &Obra, viz: &Vizinhanca, quais: &[u32]) -> Vec<Vec<u32>> {
    let l = quais.par_iter().map(|&v| {
        let l = viz.faces_do_vertice(v).iter();
        let l: BTreeSet<u32> = l
            .flat_map(|&f| o.t[f as usize])
            .filter(|&w| w != v)
            .collect();
        l.into_iter().collect()
    });
    l.collect()
}

/// Quem está em aresta aberta ou com três faces: mexer nele abriria a malha.
pub fn presos(viz: &Vizinhanca, vertices: usize) -> Vec<bool> {
    let mut l = vec![false; vertices];
    for a in viz.arestas().iter().filter(|a| a.faces() != 2) {
        a.vertices.iter().for_each(|&v| l[v as usize] = true);
    }
    l
}

/// Leva cada vértice, conforme o peso dele, até o meio dos vizinhos. Com `sem_encolher`,
/// cada passada é seguida de uma de volta.
pub fn passadas(
    o: &mut Obra,
    viz: &Vizinhanca,
    pesos: &BTreeMap<u32, f64>,
    vezes: u32,
    fator: f64,
    sem_encolher: bool,
) {
    let presos = presos(viz, o.p.len());
    let l = pesos
        .iter()
        .filter(|x| *x.1 > 0.0 && !presos[*x.0 as usize]);
    let (quais, pesos): (Vec<u32>, Vec<f64>) = l.map(|(v, w)| (*v, *w)).unzip();
    let volta = vizinhos(o, viz, &quais);
    let passos = [Some(fator), sem_encolher.then_some(-(fator + VOLTA))];
    for f in (0..vezes).flat_map(|_| passos).flatten() {
        let novos: Vec<DVec3> = (quais.par_iter().zip(&volta).zip(&pesos))
            .map(|((&v, l), w)| {
                let p = o.p[v as usize];
                let soma: DVec3 = l.iter().map(|&w| o.p[w as usize]).sum();
                p + (soma / l.len().max(1) as f64 - p) * f * *w
            })
            .collect();
        quais
            .iter()
            .zip(novos)
            .for_each(|(&v, p)| o.p[v as usize] = p);
    }
}

/// Cada vértice dado e os `voltas` anéis de vizinhos em volta deles.
pub fn crescer(o: &Obra, viz: &Vizinhanca, de: &BTreeSet<u32>, voltas: u32) -> BTreeSet<u32> {
    let mut l = de.clone();
    for _ in 0..voltas {
        let fora: Vec<u32> = (l.iter())
            .flat_map(|&v| viz.faces_do_vertice(v))
            .flat_map(|&f| o.t[f as usize])
            .collect();
        l.extend(fora);
    }
    l
}

/// Quanto pesa cada vizinho na conta do harmônico.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Peso {
    /// Todos iguais: aguenta triângulo ruim.
    Igual,
    /// Pelos ângulos dos triângulos: não depende de como a malha foi cortada.
    Angulo,
}

/// Leva os vértices `livres` para a superfície mais lisa que emenda no resto, que fica
/// parado. Ordem 1 é película esticada, 2 segue a inclinação em volta e 3, a curvatura.
/// `preso` puxa cada um de leve para onde ele estava.
pub fn harmonico(
    o: &mut Obra,
    viz: &Vizinhanca,
    livres: &BTreeSet<u32>,
    ordem: u32,
    peso: Peso,
    preso: f64,
) -> Result<(), String> {
    if livres.is_empty() {
        return Ok(());
    }
    let todos: Vec<u32> = crescer(o, viz, livres, ordem).into_iter().collect();
    let numero: BTreeMap<u32, usize> = todos.iter().copied().zip(0..).collect();
    // Só as linhas que ainda chegam num livre: as de fora não entram na conta.
    let mut linhas: Vec<BTreeMap<usize, f64>> = Vec::with_capacity(todos.len());
    let volta = vizinhos(o, viz, &todos);
    for (&v, l) in todos.iter().zip(&volta) {
        let mut linha: BTreeMap<usize, f64> = BTreeMap::new();
        for &w in l {
            let Some(&j) = numero.get(&w) else { continue };
            let x = match peso {
                Peso::Igual => 1.0,
                Peso::Angulo => cotangentes(o, viz, v, w).clamp(0.01, 100.0),
            };
            linha.insert(j, x);
        }
        let soma: f64 = linha.values().sum();
        linha.values_mut().for_each(|x| *x /= -soma.max(1e-12));
        linha.insert(numero[&v], 1.0);
        linhas.push(linha);
    }
    let coluna: BTreeMap<usize, usize> = livres.iter().map(|v| numero[v]).zip(0..).collect();
    let n = livres.len();
    let mut a: BTreeMap<(usize, usize), f64> = BTreeMap::new();
    let mut b = vec![DVec3::ZERO; n];
    let mut somar = |linha: &BTreeMap<usize, f64>, w: f64| {
        let presos = linha.iter().filter(|x| !coluna.contains_key(x.0));
        let presos: DVec3 = presos.map(|(&j, x)| o.p[todos[j] as usize] * *x).sum();
        for (j, x) in linha {
            let Some(&i) = coluna.get(j) else { continue };
            b[i] -= presos * *x * w;
            for (k, y) in linha {
                if let Some(&c) = coluna.get(k)
                    && c <= i
                {
                    *a.entry((i, c)).or_default() += x * y * w;
                }
            }
        }
    };
    // Todas somam quadrados: na ordem 1, do comprimento das arestas; na 2, da curvatura; na
    // 3, de quanto a curvatura muda de um vértice para o vizinho.
    let perto = crescer(o, viz, livres, 1);
    if ordem == 2 {
        let l = todos.iter().zip(&linhas).filter(|x| perto.contains(x.0));
        l.for_each(|(_, linha)| somar(linha, 1.0));
    } else {
        for ((v, l), i) in todos.iter().zip(&volta).zip(0..) {
            let meus = l.iter().filter(|w| *w > v || !numero.contains_key(w));
            for (w, &j) in meus.filter_map(|w| Some((w, numero.get(w)?))) {
                if ordem == 1 && (livres.contains(v) || livres.contains(w)) {
                    let peso = -(linhas[i][&j] + linhas[j][&i]) / 2.0;
                    somar(&BTreeMap::from([(i, 1.0), (j, -1.0)]), peso);
                } else if ordem == 3 && (perto.contains(v) || perto.contains(w)) {
                    let mut linha = linhas[i].clone();
                    for (&k, x) in &linhas[j] {
                        *linha.entry(k).or_default() -= x;
                    }
                    somar(&linha, 1.0);
                }
            }
        }
    }
    for (i, &v) in livres.iter().enumerate() {
        *a.entry((i, i)).or_default() += preso.max(1e-12);
        b[i] += o.p[v as usize] * preso.max(1e-12);
    }
    let l: Vec<_> = a
        .into_iter()
        .map(|((i, j), x)| Triplet::new(i, j, x))
        .collect();
    let falhou = |_| "não há uma superfície lisa só para esta área: diminua a área".to_owned();
    let a = SparseColMat::<usize, f64>::try_new_from_triplets(n, n, &l)
        .map_err(|_| "a área é grande demais para esta conta")?;
    let b = faer::Mat::from_fn(n, 3, |i, k| b[i][k]);
    let x = a.sp_cholesky(Side::Lower).map_err(falhou)?.solve(&b);
    for (i, &v) in livres.iter().enumerate() {
        let p = DVec3::new(x[(i, 0)], x[(i, 1)], x[(i, 2)]);
        if !p.is_finite() {
            return Err("não há uma superfície lisa só para esta área: diminua a área".into());
        }
        o.p[v as usize] = p;
    }
    Ok(())
}

/// A soma das cotangentes dos ângulos em frente à aresta.
fn cotangentes(o: &Obra, viz: &Vizinhanca, v: u32, w: u32) -> f64 {
    let l = viz.faces_do_vertice(v).iter().map(|&f| o.t[f as usize]);
    let l = l.filter(|t| t.contains(&w)).filter_map(|t| {
        let c = t.into_iter().find(|&x| x != v && x != w)?;
        let (a, b) = (
            o.p[v as usize] - o.p[c as usize],
            o.p[w as usize] - o.p[c as usize],
        );
        Some(a.dot(b) / a.cross(b).length().max(1e-12))
    });
    l.sum::<f64>() / 2.0
}
