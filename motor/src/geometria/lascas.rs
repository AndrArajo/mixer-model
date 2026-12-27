//! Lascas: triângulos finos demais que uma conta deixa na emenda. Cada um some juntando
//! dois vértices quase iguais, ou passando para o vizinho o vértice que está em cima da
//! aresta dele. A malha continua fechada, e nenhum ponto anda mais do que o limite.

use crate::obra::{Obra, par};
use glam::DVec3;
use std::collections::BTreeSet;

/// Quantas voltas dar até não sobrar lasca.
const VOLTAS: usize = 12;

/// Tira as lascas mais finas do que `mm` entre as faces dadas e as que nascerem delas.
/// `fica` diz quem não pode sair do lugar: entre dois vértices, some o outro. Devolve as
/// faces que nasceram.
pub fn tirar(o: &mut Obra, faces: &[u32], mm: f64, fica: &dyn Fn(u32) -> bool) -> Vec<u32> {
    o.rodear_perto(faces);
    let inicio = o.t.len() as u32;
    let mut fila: BTreeSet<u32> = faces.iter().copied().collect();
    for _ in 0..VOLTAS {
        let mut proxima = BTreeSet::new();
        for f in std::mem::take(&mut fila) {
            if o.mortas[f as usize] {
                continue;
            }
            let antes = o.t.len() as u32;
            if uma(o, f, mm, fica) {
                proxima.extend(antes..o.t.len() as u32);
            } else if altura(o, f) < mm {
                proxima.insert(f);
            }
        }
        if proxima.is_empty() || proxima == fila {
            break;
        }
        fila = proxima;
    }
    let nasceram = inicio..o.t.len() as u32;
    nasceram.filter(|&f| !o.mortas[f as usize]).collect()
}

fn lado(o: &Obra, f: u32, k: usize) -> f64 {
    let t = o.t[f as usize];
    o.p[t[k] as usize].distance(o.p[t[(k + 1) % 3] as usize])
}

/// A menor altura do triângulo: do lado mais comprido até o vértice em frente.
fn altura(o: &Obra, f: u32) -> f64 {
    let maior = (0..3).map(|k| lado(o, f, k)).fold(0.0, f64::max);
    if maior == 0.0 {
        0.0
    } else {
        o.vetor(f).length() / maior
    }
}

fn uma(o: &mut Obra, f: u32, mm: f64, fica: &dyn Fn(u32) -> bool) -> bool {
    let t = o.t[f as usize];
    let mut lados = [0, 1, 2];
    lados.sort_by(|&a, &b| lado(o, f, a).total_cmp(&lado(o, f, b)));
    for k in lados {
        if lado(o, f, k) >= mm {
            break;
        }
        let (a, b) = (t[k], t[(k + 1) % 3]);
        let ordem = if fica(a) && !fica(b) {
            [(b, a), (a, b)]
        } else {
            [(a, b), (b, a)]
        };
        for (sai, para) in ordem {
            if !fica(sai) && juntar(o, sai, para, mm) {
                return true;
            }
        }
    }
    let k = lados[2];
    altura(o, f) < mm && lado(o, f, lados[0]) >= mm && passar(o, f, t[k], t[(k + 1) % 3])
}

/// Leva o vértice `sai` para cima do `para`, se a malha continuar inteira e sem face virada.
pub fn juntar(o: &mut Obra, sai: u32, para: u32, mm: f64) -> bool {
    let volta = |o: &Obra, v: u32| -> BTreeSet<u32> {
        let l = o.em_volta(v);
        l.iter()
            .flat_map(|&f| o.t[f as usize])
            .filter(|&w| w != v)
            .collect()
    };
    let faces = o.em_volta(sai);
    let (a, b) = (volta(o, sai), volta(o, para));
    let dos_dois = faces
        .iter()
        .filter(|&&f| o.t[f as usize].contains(&para))
        .count();
    // Só os dois vizinhos em comum podem ligar os dois: outro faria a malha dobrar.
    if dos_dois != 2 || a.intersection(&b).count() != 2 {
        return false;
    }
    let mudam: Vec<u32> = faces
        .iter()
        .copied()
        .filter(|&f| !o.t[f as usize].contains(&para))
        .collect();
    let troca = |v: u32| if v == sai { para } else { v };
    for &f in &mudam {
        let [x, y, z] = o.t[f as usize].map(|v| o.p[troca(v) as usize]);
        let n = (y - x).cross(z - x);
        // Face que já era lasca não tem lado para guardar.
        if altura(o, f) >= mm && n.dot(o.vetor(f)) <= 0.0 {
            return false;
        }
    }
    for &f in &mudam {
        o.por(o.t[f as usize].map(troca), Some(f));
    }
    let vivas: Vec<[u32; 2]> = o
        .vivas
        .iter()
        .filter(|e| e.contains(&sai))
        .copied()
        .collect();
    for e in vivas {
        o.vivas.remove(&e);
        let e = e.map(troca);
        if e[0] != e[1] {
            o.vivas.insert(par(e[0], e[1]));
        }
    }
    faces.into_iter().for_each(|f| o.matar(f));
    true
}

/// A face `f` é quase uma reta, com o terceiro vértice em cima do lado `a`-`b`: ela some, e
/// a vizinha desse lado é cortada ali.
fn passar(o: &mut Obra, f: u32, a: u32, b: u32) -> bool {
    let Some(c) = o.t[f as usize].into_iter().find(|&v| v != a && v != b) else {
        return false;
    };
    let l: Vec<u32> = o
        .em_volta(a)
        .into_iter()
        .filter(|&g| o.t[g as usize].contains(&b))
        .collect();
    let Some(&g) = l.iter().find(|&&g| g != f).filter(|_| l.len() == 2) else {
        return false;
    };
    let t = o.t[g as usize];
    let Some(k) = (0..3).find(|&k| par(t[k], t[(k + 1) % 3]) == par(a, b)) else {
        return false;
    };
    let (p, q, r) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
    let ligado = |x: u32| o.em_volta(c).iter().any(|&h| o.t[h as usize].contains(&x));
    let olha = |t: [u32; 3]| -> DVec3 {
        let [x, y, z] = t.map(|v| o.p[v as usize]);
        (y - x).cross(z - x)
    };
    let n = o.vetor(g);
    if r == c || ligado(r) || olha([p, c, r]).dot(n) < 0.0 || olha([c, q, r]).dot(n) < 0.0 {
        return false;
    }
    o.por([p, c, r], Some(g));
    o.por([c, q, r], Some(g));
    if o.vivas.remove(&par(a, b)) {
        o.vivas.extend([par(a, c), par(b, c)]);
    }
    o.matar(f);
    o.matar(g);
    true
}
