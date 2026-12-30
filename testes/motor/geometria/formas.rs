//! Cada forma de teste tem de ter mesmo a propriedade que o nome promete.

use motor::{Malha, formas};
use std::{collections::HashMap, f64::consts::PI};

struct Topologia {
    /// Arestas com um triângulo só.
    borda: usize,
    /// Arestas com três ou mais triângulos, ou com dois virados para lados opostos.
    ruins: usize,
    partes: usize,
    furos: usize,
    /// Vértices - arestas + faces: 2 para uma esfera, 0 para um túnel.
    euler: i64,
}

fn topologia(m: &Malha) -> Topologia {
    m.verificar().unwrap();
    let mut arestas: HashMap<(u32, u32), (i32, i32)> = HashMap::new();
    for &[a, b, c] in &m.triangulos {
        for (p, q) in [(a, b), (b, c), (c, a)] {
            let e = arestas.entry((p.min(q), p.max(q))).or_default();
            if p < q { e.0 += 1 } else { e.1 += 1 }
        }
    }
    let borda: Vec<_> = arestas
        .iter()
        .filter(|(_, (i, v))| i + v == 1)
        .map(|(e, _)| *e)
        .collect();
    let n = m.posicoes.len();
    let usados = |arestas: &[(u32, u32)]| {
        let mut v: Vec<u32> = arestas.iter().flat_map(|e| [e.0, e.1]).collect();
        v.sort_unstable();
        v.dedup();
        v.len()
    };
    let todas: Vec<_> = arestas.keys().copied().collect();
    assert_eq!(usados(&todas), n, "vértice sem uso");
    Topologia {
        ruins: arestas
            .values()
            .filter(|&&(i, v)| i + v > 1 && (i, v) != (1, 1))
            .count(),
        partes: grupos(n, &todas),
        furos: grupos(n, &borda) - (n - usados(&borda)),
        euler: n as i64 - arestas.len() as i64 + m.triangulos.len() as i64,
        borda: borda.len(),
    }
}

/// Quantos grupos de vértices as arestas formam. Vértice sozinho conta como um.
fn grupos(n: usize, arestas: &[(u32, u32)]) -> usize {
    fn raiz(pai: &mut [usize], mut v: usize) -> usize {
        while pai[v] != v {
            pai[v] = pai[pai[v]];
            v = pai[v];
        }
        v
    }
    let mut pai: Vec<usize> = (0..n).collect();
    for &(a, b) in arestas {
        let (a, b) = (raiz(&mut pai, a as usize), raiz(&mut pai, b as usize));
        pai[a] = b;
    }
    (0..n).filter(|&v| pai[v] == v).count()
}

fn fechada(m: &Malha, partes: usize, euler: i64) {
    let t = topologia(m);
    assert_eq!(
        (t.borda, t.ruins, t.partes, t.euler),
        (0, 0, partes, euler),
        "(borda, ruins, partes, euler)"
    );
}

fn perto(a: f64, b: f64, folga: f64) {
    assert!((a - b).abs() <= folga, "{a} longe de {b}");
}

#[test]
fn o_cubo_e_fechado_e_tem_a_medida_pedida() {
    let m = formas::cubo(10.0);
    fechada(&m, 1, 2);
    let d = m.medir();
    assert_eq!((d.area, d.volume), (600.0, 1000.0));
    assert_eq!((d.minimo, d.maximo), ([-5.0, -5.0, 0.0], [5.0, 5.0, 10.0]));
}

#[test]
fn a_esfera_e_fechada_e_tem_o_volume_certo() {
    let m = formas::esfera([0.0, 0.0, 10.0], 10.0, 4);
    fechada(&m, 1, 2);
    assert_eq!(m.triangulos.len(), 20 * 256);
    let certo = 4.0 / 3.0 * PI * 1000.0;
    perto(m.medir().volume, certo, certo * 0.005);
}

#[test]
fn tubo_tem_tunel() {
    let m = formas::tubo(10.0, 8.0, 30.0, 96);
    fechada(&m, 1, 0);
    let certo = PI * (100.0 - 64.0) * 30.0;
    perto(m.medir().volume, certo, certo * 0.001);
}

#[test]
fn duas_esferas_se_cruzam() {
    let m = formas::duas_esferas();
    fechada(&m, 2, 4);
    // Um lado passa do meio nas duas: a da esquerda chega a x > 0 e a da direita a x < 0.
    let metade = m.posicoes.len() / 2;
    assert!(m.posicoes[..metade].iter().any(|p| p[0] > 3.0));
    assert!(m.posicoes[metade..].iter().any(|p| p[0] < -3.0));
}

#[test]
fn a_chapa_fina_tem_a_espessura_pedida() {
    let m = formas::chapa_fina(0.3);
    fechada(&m, 1, 2);
    let d = m.medir();
    perto(d.maximo[2] - d.minimo[2], 0.3, 1e-6);
    perto(d.volume, 40.0 * 40.0 * 0.3, 1e-4);
}

#[test]
fn malha_furada_tem_tres_furos() {
    let t = topologia(&formas::malha_furada());
    assert_eq!((t.furos, t.ruins, t.partes), (3, 0, 1));
    assert!(t.borda > 9, "falta o furo maior: {} arestas", t.borda);
}

#[test]
fn a_casca_solta_e_uma_segunda_parte() {
    let m = formas::casca_solta();
    fechada(&m, 2, 4);
    let sobra = m.medir().volume - 8000.0;
    assert!(sobra > 0.0 && sobra < 1.0, "sobra de {sobra} mm³");
}

#[test]
fn malha_irregular_mantem_a_forma() {
    let m = formas::malha_irregular();
    fechada(&m, 1, 2);
    let lisa = formas::esfera([0.0, 0.0, 10.0], 10.0, 2).medir();
    perto(m.medir().volume, lisa.volume, 1e-2);
    let areas: Vec<f64> = (0..m.triangulos.len())
        .map(|t| {
            let so = Malha {
                posicoes: m.posicoes.clone(),
                triangulos: vec![m.triangulos[t]],
                ..Malha::default()
            };
            so.medir().area
        })
        .collect();
    let (menor, maior) = areas
        .iter()
        .fold((f64::MAX, 0.0_f64), |(a, b), &x| (a.min(x), b.max(x)));
    assert!(menor > 0.0, "triângulo sem área");
    assert!(maior / menor > 100.0, "só {} vezes", maior / menor);
}

#[test]
fn mesma_entrada_mesma_saida() {
    assert_eq!(formas::malha_irregular(), formas::malha_irregular());
    assert_eq!(formas::duas_esferas(), formas::duas_esferas());
}

#[test]
fn malha_estragada_e_recusada() {
    let mut m = formas::cubo(1.0);
    m.triangulos[3][1] = 8;
    assert!(m.verificar().is_err());
    let mut m = formas::cubo(1.0);
    m.posicoes[2][0] = f32::NAN;
    assert!(m.verificar().is_err());
}
