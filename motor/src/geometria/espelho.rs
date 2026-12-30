//! O plano do espelho entre duas áreas parecidas, como o olho direito e o esquerdo. Ninguém
//! precisa dizer onde ele fica: sai do encaixe de uma na outra.

use crate::{Arvore, Malha};
use glam::{DMat3, DVec3};
use rayon::prelude::*;

/// Por onde o espelho passa, para onde olha, e o quanto as duas áreas combinam nele.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Espelho {
    pub ponto: DVec3,
    pub normal: DVec3,
    /// A distância, em mm, entre uma área e o reflexo da outra, no meio dos pontos.
    pub longe_mm: f64,
}

/// Quantos pontos de cada área bastam.
const PONTOS: usize = 2000;
const RODADAS: usize = 60;
/// Os pontos que pior combinam não mandam no plano: uma área pode ter um pedaço que a outra
/// não tem.
const FICAM: f64 = 0.8;

/// O reflexo de `p`.
pub fn refletir((c, n): (DVec3, DVec3), p: DVec3) -> DVec3 {
    p - n * (2.0 * (p - c).dot(n))
}

/// O meio de alguns triângulos, espalhados pela área toda.
fn pontos(m: &Malha) -> Vec<DVec3> {
    let l: Vec<[DVec3; 3]> = (0..m.triangulos.len())
        .map(|f| m.cantos(f).map(DVec3::from))
        .collect();
    let area = |t: &[DVec3; 3]| (t[1] - t[0]).cross(t[2] - t[0]).length() / 2.0;
    let total: f64 = l.iter().map(area).sum();
    let passo = total / PONTOS as f64;
    let (mut soma, mut sai) = (0.0, Vec::new());
    for t in &l {
        soma += area(t);
        if soma >= passo {
            soma %= passo.max(1e-12);
            sai.push((t[0] + t[1] + t[2]) / 3.0);
        }
    }
    if sai.is_empty() {
        sai.extend(l.iter().map(|t| (t[0] + t[1] + t[2]) / 3.0));
    }
    sai
}

fn meio(l: &[DVec3]) -> DVec3 {
    l.iter().sum::<DVec3>() / l.len().max(1) as f64
}

/// A direção em que a matriz simétrica `m` tem o menor valor.
fn menor_direcao(mut m: DMat3) -> DVec3 {
    let mut v = DMat3::IDENTITY;
    // Zera um par de cada vez, até só sobrar a diagonal (Jacobi).
    for _ in 0..12 {
        for (p, q) in [(0, 1), (0, 2), (1, 2)] {
            let x = m.col(q)[p];
            if x.abs() < 1e-300 {
                continue;
            }
            let t = (m.col(q)[q] - m.col(p)[p]) / (2.0 * x);
            let t = t.signum() / (t.abs() + (t * t + 1.0).sqrt());
            let c = 1.0 / (t * t + 1.0).sqrt();
            let mut g = DMat3::IDENTITY;
            g.col_mut(p)[p] = c;
            g.col_mut(q)[q] = c;
            g.col_mut(q)[p] = t * c;
            g.col_mut(p)[q] = -t * c;
            m = g.transpose() * m * g;
            v *= g;
        }
    }
    let d = [m.col(0)[0], m.col(1)[1], m.col(2)[2]];
    let i = (0..3).min_by(|a, b| d[*a].total_cmp(&d[*b])).unwrap_or(0);
    v.col(i).normalize()
}

/// O melhor espelho que leva cada ponto ao par dele.
fn ajustar(pares: &[(DVec3, DVec3)]) -> (DVec3, DVec3) {
    let n = pares.len().max(1) as f64;
    let (a, b) = pares
        .iter()
        .fold((DVec3::ZERO, DVec3::ZERO), |s, p| (s.0 + p.0, s.1 + p.1));
    let (a, b) = (a / n, b / n);
    let mut m = DMat3::ZERO;
    for (p, q) in pares {
        let (p, q) = (*p - a, *q - b);
        m += DMat3::from_cols(q * p.x, q * p.y, q * p.z);
    }
    let normal = menor_direcao(m + m.transpose());
    ((a + b) / 2.0, normal)
}

/// Aproxima o espelho até ele parar de mudar.
fn aproximar(a: &[DVec3], b: &Arvore, comeco: (DVec3, DVec3)) -> ((DVec3, DVec3), f64) {
    let (mut e, mut longe) = (comeco, f64::INFINITY);
    for _ in 0..RODADAS {
        let par = |p: &DVec3| {
            let q = b.mais_perto(refletir(e, *p), f64::from(f32::MAX))?;
            Some((*p, q.ponto, q.distancia))
        };
        let mut l: Vec<_> = a.par_iter().filter_map(par).collect();
        l.sort_by(|x, y| x.2.total_cmp(&y.2));
        l.truncate(((l.len() as f64 * FICAM) as usize).max(3));
        let agora = l.iter().map(|x| x.2).sum::<f64>() / l.len().max(1) as f64;
        if agora > longe - 1e-6 {
            break;
        }
        longe = agora;
        let pares: Vec<_> = l.into_iter().map(|x| (x.0, x.1)).collect();
        let novo = ajustar(&pares);
        if !novo.1.is_finite() {
            break;
        }
        e = novo;
    }
    (e, longe)
}

/// O espelho que melhor leva a área `a` até a `b`. `None` se uma delas está vazia.
pub fn achar(a: &Malha, b: &Malha) -> Option<Espelho> {
    if a.triangulos.is_empty() || b.triangulos.is_empty() {
        return None;
    }
    let (pa, pb) = (pontos(a), pontos(b));
    let (ma, mb) = (meio(&pa), meio(&pb));
    let (ta, tb) = (Arvore::nova(a), Arvore::nova(b));
    let entre = mb - ma;
    let deitada = DVec3::new(entre.x, entre.y, 0.0);
    let comecos = [entre, deitada, DVec3::X, DVec3::Y];
    let comecos = comecos.iter().filter_map(|n| n.try_normalize());
    let uma = |n: DVec3| {
        let (e, _) = aproximar(&pa, &tb, ((ma + mb) / 2.0, n));
        // De um lado só, uma área pequena caberia inteira num canto da grande.
        let longe = |l: &[DVec3], t: &Arvore| {
            let perto = |p: &DVec3| t.mais_perto(refletir(e, *p), f64::from(f32::MAX));
            let mut l: Vec<f64> = l
                .par_iter()
                .filter_map(perto)
                .map(|q| q.distancia)
                .collect();
            l.sort_by(f64::total_cmp);
            l.get(l.len() / 2).copied().unwrap_or(f64::INFINITY)
        };
        Espelho {
            ponto: e.0,
            normal: e.1,
            longe_mm: longe(&pa, &tb).max(longe(&pb, &ta)),
        }
    };
    let l: Vec<Espelho> = comecos.map(uma).collect();
    l.into_iter()
        .filter(|e| e.normal.is_finite() && e.longe_mm.is_finite())
        .min_by(|x, y| x.longe_mm.total_cmp(&y.longe_mm))
}
