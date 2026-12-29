//! A bancada das operações: malha aberta para mexer, polígonos e planos.

use glam::DVec3;
use motor::{
    Cena, Malha, formas,
    obra::{Obra, baricentro, lacos},
    poligono::{normal_do_laco, plano_medio, triangular},
    prontas,
};
use std::collections::{BTreeMap, BTreeSet};

fn v(x: f64, y: f64) -> DVec3 {
    DVec3::new(x, y, 0.0)
}

fn quadrado(a: f64, b: f64) -> Vec<DVec3> {
    vec![v(a, a), v(b, a), v(b, b), v(a, b)]
}

fn soma(p: &[DVec3], t: &[[usize; 3]]) -> f64 {
    let area = |t: &[usize; 3]| (p[t[1]] - p[t[0]]).cross(p[t[2]] - p[t[0]]).z / 2.0;
    assert!(t.iter().all(|t| area(t) > 0.0), "todos olham para cima");
    t.iter().map(area).sum()
}

#[test]
fn o_poligono_com_furos_e_concavo_vira_triangulos() {
    let fora = quadrado(0.0, 10.0);
    let mut furos = vec![quadrado(1.0, 3.0), quadrado(5.0, 9.0)];
    furos.iter_mut().for_each(|f| f.reverse());
    let t = triangular(&fora, &furos, DVec3::Z).unwrap();
    let todos: Vec<DVec3> = fora.iter().chain(furos.iter().flatten()).copied().collect();
    assert!((soma(&todos, &t) - (100.0 - 4.0 - 16.0)).abs() < 1e-9);
    // Um L.
    let l = vec![
        v(0.0, 0.0),
        v(4.0, 0.0),
        v(4.0, 1.0),
        v(1.0, 1.0),
        v(1.0, 4.0),
        v(0.0, 4.0),
    ];
    assert!((soma(&l, &triangular(&l, &[], DVec3::Z).unwrap()) - 7.0).abs() < 1e-9);
    assert!((normal_do_laco(&l) - DVec3::Z * normal_do_laco(&l).z).length() < 1e-9);
    assert!(triangular(&l[..2], &[], DVec3::Z).is_none());
}

#[test]
fn o_plano_medio_passa_pelos_pontos() {
    let n = DVec3::new(0.2, -0.1, 1.0).normalize();
    let l: Vec<(DVec3, f64)> = (0..30)
        .map(|i| {
            let a = f64::from(i);
            let p = v(a.sin() * 5.0, (a * 1.7).cos() * 5.0);
            (p - n * p.dot(n) + n * 3.0, 1.0)
        })
        .collect();
    let (c, m) = plano_medio(&l).unwrap();
    assert!(m.dot(n).abs() > 1.0 - 1e-9 && ((c.dot(n)) - 3.0).abs() < 1e-9);
    assert!(plano_medio(&l[..2]).is_none());
}

#[test]
fn lacos_e_furos_saem_em_ordem() {
    let l = lacos([[1, 2], [3, 1], [2, 3], [7, 8]].into_iter());
    assert_eq!(l.iter().map(Vec::len).collect::<Vec<_>>(), [3]);
    let o = Obra::de(&formas::malha_furada());
    let mut n: Vec<usize> = o.furos().iter().map(Vec::len).collect();
    n.sort_unstable();
    assert_eq!((n.len(), n[0], n[1]), (3, 3, 3));
    let w = baricentro(v(1.0, 1.0), [v(0.0, 0.0), v(4.0, 0.0), v(0.0, 4.0)]);
    assert!((w[0] - 0.5).abs() < 1e-12 && (w[1] - 0.25).abs() < 1e-12);
    let linha = baricentro(v(1.0, 0.0), [v(0.0, 0.0), v(4.0, 0.0), v(2.0, 0.0)]);
    assert!(
        linha.iter().all(|w| w.is_finite()),
        "triângulo sem área não estraga a conta"
    );
}

#[test]
fn a_obra_leva_cor_mascara_e_textura_ao_partir() {
    let mut m = prontas::grade(2.0, 2.0, [1, 1]);
    m.cor = vec![
        [0, 0, 0, 255],
        [100, 0, 0, 255],
        [200, 0, 0, 255],
        [100, 0, 0, 255],
    ];
    m.mascara = vec![0.0, 1.0, 0.0, 1.0];
    m.uv = m
        .triangulos
        .iter()
        .map(|t| {
            t.map(|v| {
                let p = m.posicoes[v as usize];
                [p[0] / 2.0 + 0.5, p[1] / 2.0 + 0.5]
            })
        })
        .collect();
    m.material = vec![0, 0];
    let mut c = Cena::de("Chapa", m.clone());
    let mut o = Obra::abrir(&c, 0);
    let arestas: BTreeSet<[u32; 2]> = o.t.iter().flat_map(motor::obra::lados).collect();
    let novos: BTreeMap<_, _> = arestas
        .into_iter()
        .map(|[a, b]| ([a, b], o.entre(a, b, 0.5)))
        .collect();
    o.partir(&novos);
    o.fechar(&mut c, 0);
    let d = &c.objetos[0].malha;
    assert_eq!(
        (
            d.triangulos.len(),
            d.posicoes.len(),
            d.cor.len(),
            d.uv.len()
        ),
        (8, 9, 9, 8)
    );
    for (t, uv) in d.triangulos.iter().zip(&d.uv) {
        for (v, uv) in t.iter().zip(uv) {
            let p = d.posicoes[*v as usize];
            assert!(
                (uv[0] - (p[0] / 2.0 + 0.5)).abs() < 1e-6
                    && (uv[1] - (p[1] / 2.0 + 0.5)).abs() < 1e-6
            );
        }
    }
    let i = d
        .posicoes
        .iter()
        .position(|p| *p == [0.0, -1.0, 0.0])
        .unwrap();
    let ponta = |x: f32| {
        m.posicoes
            .iter()
            .position(|p| *p == [x, -1.0, 0.0])
            .unwrap()
    };
    let meio = (m.mascara[ponta(-1.0)] + m.mascara[ponta(1.0)]) / 2.0;
    assert!((d.mascara[i] - meio).abs() < 1e-6);

    // Juntar com quem não tem pintura completa o que falta.
    let mut c = Cena::de("a", m);
    let mut a = Obra::abrir(&c, 0);
    a.juntar(&Obra::de(&formas::cubo(1.0)));
    a.fechar(&mut c, 0);
    let j = &c.objetos[0].malha;
    assert_eq!((j.triangulos.len(), j.uv.len(), j.cor.len()), (14, 14, 12));
    assert_eq!(
        (j.uv[13], j.cor[11], j.mascara[11]),
        ([[0.0; 2]; 3], [255; 4], 0.0)
    );
    let mut c = Cena::de("b", formas::cubo(1.0));
    let mut b = Obra::abrir(&c, 0);
    b.juntar(&Obra::de(&prontas::circulo(1.0, 3)));
    b.fechar(&mut c, 0);
    assert_eq!(c.objetos[0].malha.cor, Malha::default().cor);
}
