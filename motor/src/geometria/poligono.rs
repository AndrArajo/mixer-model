//! Corta em triângulos um polígono quase plano, com furos ou não.

use glam::{DVec2, DVec3};
use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation, handles::FixedVertexHandle};
use std::collections::{HashMap, VecDeque};

/// Com mais pontos do que isto, tirar uma ponta de cada vez leva tempo demais.
const POUCOS: usize = 120;

/// Dois eixos do plano de normal `n`.
pub fn eixos(n: DVec3) -> [DVec3; 2] {
    let x = n.any_orthonormal_vector();
    [x, n.cross(x)]
}

/// Para onde o laço olha, com o dobro da área dele.
pub fn normal_do_laco(p: &[DVec3]) -> DVec3 {
    let o = p.first().copied().unwrap_or_default();
    let l = p.iter().zip(p.iter().cycle().skip(1));
    l.map(|(a, b)| (*a - o).cross(*b - o)).sum()
}

/// O plano que passa mais perto dos pontos, cada um com o seu peso: o meio deles e a
/// normal. `None` se eles cabem numa reta.
pub fn plano_medio(l: &[(DVec3, f64)]) -> Option<(DVec3, DVec3)> {
    let peso: f64 = l.iter().map(|x| x.1).sum();
    let meio = l.iter().map(|x| x.0 * x.1).sum::<DVec3>() / peso;
    let mut m = [[0.0; 3]; 3];
    for (p, w) in l {
        let d = (*p - meio).to_array();
        (0..3).for_each(|i| (0..3).for_each(|j| m[i][j] += d[i] * d[j] * w / peso));
    }
    // Giros que vão zerando o que está fora da diagonal, até sobrarem os três eixos.
    let mut e = [DVec3::X, DVec3::Y, DVec3::Z];
    for (i, j) in [(0, 1), (0, 2), (1, 2)].into_iter().cycle().take(60) {
        if m[i][j].abs() < 1e-18 {
            continue;
        }
        let a = 0.5 * (2.0 * m[i][j]).atan2(m[i][i] - m[j][j]);
        let (s, c) = a.sin_cos();
        for l in &mut m {
            (l[i], l[j]) = (c * l[i] + s * l[j], c * l[j] - s * l[i]);
        }
        let (x, y) = (m[i], m[j]);
        for k in 0..3 {
            (m[i][k], m[j][k]) = (c * x[k] + s * y[k], c * y[k] - s * x[k]);
        }
        (e[i], e[j]) = (e[i] * c + e[j] * s, e[j] * c - e[i] * s);
    }
    let mut l = [(m[0][0], e[0]), (m[1][1], e[1]), (m[2][2], e[2])];
    l.sort_by(|a, b| a.0.total_cmp(&b.0));
    (l[1].0 > 1e-12 && peso > 0.0).then_some((meio, l[0].1))
}

fn vira(a: DVec2, b: DVec2, c: DVec2) -> f64 {
    (b - a).perp_dot(c - a)
}

/// Corta o polígono `fora`, no sentido anti-horário visto de onde `normal` aponta, com
/// os furos no sentido contrário. Devolve posições na lista formada pelo laço de fora
/// seguido dos furos. `None` se o contorno se cruza.
pub fn triangular(fora: &[DVec3], furos: &[Vec<DVec3>], normal: DVec3) -> Option<Vec<[usize; 3]>> {
    let [x, y] = eixos(normal.try_normalize()?);
    let todos: Vec<DVec2> = (fora.iter().chain(furos.iter().flatten()))
        .map(|p| DVec2::new(p.dot(x), p.dot(y)))
        .collect();
    if todos.len() > POUCOS {
        let mut lacos = vec![(0, fora.len())];
        for f in furos {
            let inicio = lacos.last().map_or(0, |l| l.1);
            lacos.push((inicio, inicio + f.len()));
        }
        return por_dentro(&todos, &lacos);
    }
    let mut l: Vec<usize> = (0..fora.len()).collect();
    // Cada furo entra no contorno por uma ponte até o vértice mais perto que ele vê.
    let mut inicio = fora.len();
    let mut entradas = Vec::new();
    for f in furos {
        entradas.push((inicio..inicio + f.len()).collect::<Vec<_>>());
        inicio += f.len();
    }
    let direita = |f: &Vec<usize>| f.iter().map(|&i| todos[i].x).fold(f64::MIN, f64::max);
    entradas.sort_by(|a, b| direita(b).total_cmp(&direita(a)));
    while !entradas.is_empty() {
        let furo = entradas.remove(0);
        let mut pontes: Vec<(f64, usize, usize)> = Vec::new();
        for i in 0..l.len() {
            for j in 0..furo.len() {
                pontes.push((todos[l[i]].distance_squared(todos[furo[j]]), i, j));
            }
        }
        pontes.sort_by(|a, b| a.0.total_cmp(&b.0));
        let livre = |i: usize, j: usize| {
            let (a, b) = (todos[l[i]], todos[furo[j]]);
            let lados = |c: &[usize]| -> bool {
                (0..c.len()).all(|k| {
                    let (p, q) = (todos[c[k]], todos[c[(k + 1) % c.len()]]);
                    p == a || q == a || p == b || q == b || !cruza(a, b, p, q)
                })
            };
            let n = l.len();
            let (antes, depois) = (todos[l[(i + n - 1) % n]], todos[l[(i + 1) % n]]);
            no_canto(antes, a, depois, b)
                && lados(&l)
                && lados(&furo)
                && entradas.iter().all(|f| lados(f))
        };
        let &(_, i, j) = pontes.iter().find(|p| livre(p.1, p.2))?;
        let volta: Vec<usize> = (0..=furo.len())
            .map(|k| furo[(j + k) % furo.len()])
            .collect();
        let fim = l[i];
        l.splice(i + 1..i + 1, volta.into_iter().chain([fim]));
    }
    orelhas(&todos, l)
}

/// A triangulação dos pontos todos, com os lados presos, e só o que fica dentro deles.
/// `None` se um lado cruza outro ou passa por cima de um ponto.
fn por_dentro(p: &[DVec2], lacos: &[(usize, usize)]) -> Option<Vec<[usize; 3]>> {
    let mut d: ConstrainedDelaunayTriangulation<Point2<f64>> = Default::default();
    // Número pequeno demais a biblioteca recusa; aqui ele é zero.
    let certo = |x: f64| if x.abs() < 1e-30 { 0.0 } else { x };
    let mut v: Vec<FixedVertexHandle> = Vec::with_capacity(p.len());
    let mut numero = HashMap::with_capacity(p.len());
    for (i, q) in p.iter().enumerate() {
        let h = d.insert(Point2::new(certo(q.x), certo(q.y))).ok()?;
        if numero.insert(h, i).is_some() {
            return None;
        }
        v.push(h);
    }
    for &(a, b) in lacos {
        for i in a..b {
            let (x, y) = (v[i], v[if i + 1 == b { a } else { i + 1 }]);
            if !d.can_add_constraint(x, y) {
                return None;
            }
            d.add_constraint(x, y);
            // Passou por cima de outro ponto: o lado virou dois, e a tampa não casaria.
            if !d.exists_constraint(x, y) {
                return None;
            }
        }
    }
    // De fora para dentro: cada lado preso que se atravessa troca de vez.
    let mut dentro = vec![None; d.num_all_faces()];
    let mut fila = VecDeque::from([d.outer_face().fix()]);
    dentro[d.outer_face().fix().index()] = Some(false);
    let mut vistas: Vec<Vec<usize>> = vec![vec![]; dentro.len()];
    let mut presas: Vec<Vec<bool>> = vec![vec![]; dentro.len()];
    for e in d.directed_edges() {
        let (f, g) = (e.face().fix().index(), e.rev().face().fix());
        vistas[f].push(g.index());
        presas[f].push(e.is_constraint_edge());
    }
    let outras: HashMap<usize, _> = d.all_faces().map(|f| (f.fix().index(), f.fix())).collect();
    while let Some(f) = fila.pop_front() {
        let eu = dentro[f.index()]?;
        for (&g, &presa) in vistas[f.index()].iter().zip(&presas[f.index()]) {
            if dentro[g].is_none() {
                dentro[g] = Some(eu != presa);
                fila.push_back(*outras.get(&g)?);
            }
        }
    }
    let l = d
        .inner_faces()
        .filter(|f| dentro[f.fix().index()] == Some(true));
    Some(l.map(|f| f.vertices().map(|v| numero[&v.fix()])).collect())
}

/// Se a reta de `b` até `p` sai para dentro do canto `a`-`b`-`c`.
fn no_canto(a: DVec2, b: DVec2, c: DVec2, p: DVec2) -> bool {
    if vira(a, b, c) >= 0.0 {
        vira(a, b, p) > 0.0 && vira(b, c, p) > 0.0
    } else {
        vira(a, b, p) > 0.0 || vira(b, c, p) > 0.0
    }
}

fn cruza(a: DVec2, b: DVec2, p: DVec2, q: DVec2) -> bool {
    vira(a, b, p) * vira(a, b, q) <= 0.0 && vira(p, q, a) * vira(p, q, b) <= 0.0
}

/// Tira uma ponta de cada vez, sempre a de melhor formato.
fn orelhas(p: &[DVec2], mut l: Vec<usize>) -> Option<Vec<[usize; 3]>> {
    let mut saida = Vec::with_capacity(l.len());
    while l.len() > 3 {
        let n = l.len();
        let melhor = (0..n)
            .filter_map(|i| {
                let t = [l[(i + n - 1) % n], l[i], l[(i + 1) % n]];
                let [a, b, c] = t.map(|i| p[i]);
                let area = vira(a, b, c);
                let maior = (a.distance_squared(b)).max(b.distance_squared(c));
                let maior = maior.max(c.distance_squared(a));
                if area <= maior * 1e-12 {
                    return None;
                }
                let dentro = |&&i: &&usize| {
                    let q = p[i];
                    q != a
                        && q != b
                        && q != c
                        && vira(a, b, q) >= 0.0
                        && vira(b, c, q) >= 0.0
                        && vira(c, a, q) >= 0.0
                };
                let livre = !l.iter().any(|i| dentro(&i));
                livre.then_some((area / maior, i, t))
            })
            .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
        if let Some((_, i, t)) = melhor {
            saida.push(t);
            l.remove(i);
        } else {
            // Só sobraram pontos em linha reta: o do meio sai num triângulo sem área.
            let i = (0..n).find(|&i| {
                let [a, b, c] = [(i + n - 1) % n, i, (i + 1) % n].map(|k| p[l[k]]);
                vira(a, b, c).abs() <= a.distance_squared(c).max(b.distance_squared(a)) * 1e-9
            })?;
            saida.push([l[(i + n - 1) % n], l[i], l[(i + 1) % n]]);
            l.remove(i);
        }
    }
    saida.push([l[0], l[1], *l.get(2)?]);
    Some(saida)
}
