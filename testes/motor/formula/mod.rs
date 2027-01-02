//! Testes da peça por fórmula.

mod apelidos;
mod contas;
mod contorno;
mod dois_caminhos;
mod fina_que_anda;
mod fora;
mod formas;
mod furo_que_atravessa;
mod gerar;
mod letras;
mod lista;
mod modelo;
mod na_pele;
mod parede_sem_fio;
mod pedidos;
mod qual_peca;
mod real;
mod recusas;
mod rosca;
mod usar;

use motor::{
    Malha,
    formula::{Formula, Gerada},
};
use serde_json::{Value, json};

/// A fórmula com estes passos.
pub fn com(medidas: Value, passos: Value) -> Formula {
    serde_json::from_value(json!({"medidas": medidas, "passos": passos})).unwrap()
}

/// Uma forma só.
pub fn uma(forma: Value) -> Result<Gerada, String> {
    com(json!({}), json!([{"forma": forma}])).gerar()
}

/// Uma forma tirada do meio de um bloco de 60 mm que vai de Z = -5 a Z = 45.
pub fn tirada(forma: Value) -> Result<Gerada, String> {
    let bloco = json!({"tipo": "caixa", "lados": [60, 60, 50]});
    com(
        json!({}),
        json!([{"forma": bloco, "posicao": [0, 0, -5]}, {"faz": "tirar", "forma": forma}]),
    )
    .gerar()
}

/// Fechada, com todas as faces viradas para fora. Devolve o volume.
#[track_caller]
pub fn volume(m: &Malha) -> f64 {
    m.verificar().unwrap();
    let ruins = motor::obra::Obra::de(m).arestas_ruins();
    assert!(ruins.is_empty(), "{} arestas ruins", ruins.len());
    let v = m.medir().volume;
    assert!(v > 0.0, "virada do avesso: {v}");
    v
}

/// O maior e o menor resultado de `f` nos vértices, no meio das arestas e no meio das faces.
pub fn extremos(m: &Malha, f: impl Fn([f64; 3]) -> Option<f64>) -> [f64; 2] {
    let mut l = [f64::INFINITY, f64::NEG_INFINITY];
    for t in 0..m.triangulos.len() {
        let [a, b, c] = m.cantos(t).map(glam::DVec3::from);
        for p in [
            a,
            b,
            c,
            a.midpoint(b),
            b.midpoint(c),
            c.midpoint(a),
            (a + b + c) / 3.0,
        ] {
            if let Some(x) = f(p.to_array()) {
                l = [l[0].min(x), l[1].max(x)];
            }
        }
    }
    l
}

/// Está entre `a` e `b`, com o arredondamento do `f32`.
#[track_caller]
pub fn entre(v: f64, a: f64, b: f64) {
    assert!((a - 1e-5..=b + 1e-5).contains(&v), "{v} fora de {a} a {b}");
}
