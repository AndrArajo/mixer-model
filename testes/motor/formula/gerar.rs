use super::{com, entre, volume};
use crate::comum::recusou;
use serde_json::json;
use std::f64::consts::PI;

#[test]
fn passo_poe_tira_cruza_e_repete() {
    let f = com(
        json!({"lado": 20, "furo": 4, "borda": "furo + 1"}),
        json!([
            {"nome": "placa", "forma": {"tipo": "caixa", "lados": ["lado", "lado", 3]}},
            {"nome": "furos", "faz": "tirar", "forma": {"tipo": "furo", "diametro": "furo", "altura": 3},
             "posicao": ["lado / 2 - borda", 0, 0], "repetir": {"vezes": 4, "gira": 90}},
        ]),
    );
    let g = f.gerar().unwrap();
    assert_eq!(g.valores.medidas["borda"], 5.0);
    let certo = 1200.0 - 4.0 * PI * 4.0 * 3.0;
    entre(volume(&g.malha), certo - 1.0, certo);
    // O vazado passa de um lado ao outro, sem película.
    assert_eq!(g.malha.medir().maximo, [10.0, 10.0, 3.0]);
    let l = json!([
        {"forma": {"tipo": "caixa", "lados": [10, 10, 10]}},
        {"faz": "cruzar", "forma": {"tipo": "caixa", "lados": [4, 40, 4]}},
        {"forma": {"tipo": "caixa", "lados": [1, 1, 1]}, "posicao": [0, 0, 4],
         "repetir": {"vezes": 3, "anda": [0, 3, 0]}},
    ]);
    entre(
        volume(&com(json!({}), l).gerar().unwrap().malha),
        163.0,
        163.0,
    );
}

#[test]
fn giro_de_quarto_de_volta_e_exato() {
    let l = json!([{"forma": {"tipo": "caixa", "lados": [2, 4, 6]}, "giro": [90, 0, 90], "posicao": [1, 2, 3]}]);
    let m = com(json!({}), l).gerar().unwrap().malha;
    assert_eq!(m.medir().minimo, [1.0, 1.0, 1.0]);
    assert_eq!(m.medir().maximo, [7.0, 3.0, 5.0]);
    let l = json!([{"forma": {"tipo": "caixa", "lados": [2, 4, 6]}, "giro": [0, 30, 0]}]);
    entre(
        volume(&com(json!({}), l).gerar().unwrap().malha),
        48.0 - 1e-4,
        48.0 + 1e-4,
    );
}

#[test]
fn conjunto_conta_como_uma_forma() {
    // Um pino com furo, tirado: o miolo do conjunto volta a ser material.
    let anel = json!({"tipo": "conjunto", "passos": [
        {"forma": {"tipo": "cilindro", "raio": 6, "altura": 5}},
        {"nome": "miolo", "faz": "tirar", "forma": {"tipo": "cilindro", "raio": 3, "altura": 5}},
    ]});
    let l = json!([
        {"forma": {"tipo": "caixa", "lados": [20, 20, 5]}},
        {"nome": "canal", "faz": "tirar", "forma": anel, "posicao": [0, 0, 2]},
    ]);
    let m = com(json!({}), l).gerar().unwrap().malha;
    let certo = 2000.0 - PI * 27.0 * 3.0;
    entre(volume(&m), certo - 2.0, certo + 0.01);
    // O pino que ficou no meio não passa de 3 mm de raio, e a parede de fora não entra em 6.
    let anel = |de, ate| {
        super::extremos(&m, move |p| {
            let r = p[0].hypot(p[1]);
            (p[2] > 2.1 && p[2] < 4.9 && r > de && r < ate).then_some(r)
        })
    };
    assert!(anel(1.0, 4.0)[1] <= 3.00001);
    assert!(anel(5.0, 7.0)[0] >= 5.99999);
}

#[test]
fn a_mesma_formula_da_os_mesmos_triangulos() {
    let f = com(
        json!({"d": 9}),
        json!([
            {"forma": {"tipo": "esfera", "diametro": "d"}},
            {"faz": "tirar", "forma": {"tipo": "cilindro", "diametro": "d / 3", "altura": "d"}, "giro": [20, 30, 0]},
        ]),
    );
    let a = f.gerar().unwrap().malha;
    volume(&a);
    let um = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .unwrap();
    assert!(a == um.install(|| f.gerar().unwrap().malha));
    // O lugar para onde a peça foi levada entra na conta.
    let mut g = f.clone();
    g.lugar = Some([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 100.0, 0.0, 0.0]);
    let b = g.gerar().unwrap().malha;
    assert_eq!(b.triangulos.len(), a.triangulos.len());
    entre(b.medir().maximo[0] - a.medir().maximo[0], 100.0, 100.0);
}

#[test]
fn passo_errado_diz_qual_e() {
    let caixa = json!({"tipo": "caixa", "lados": [10, 10, 10]});
    let pino = json!({"tipo": "cilindro", "raio": 1, "altura": 5});
    let erro = |l| com(json!({}), l).gerar();
    recusou(
        erro(json!([{"nome": "furo", "faz": "tirar", "forma": pino}])),
        "use unir",
    );
    recusou(
        erro(
            json!([{"forma": caixa}, {"nome": "furo", "faz": "tirar", "forma": pino, "posicao": [50, 0, 0]}]),
        ),
        "passo 2 (furo): não tirou nada",
    );
    recusou(
        erro(json!([{"forma": pino}, {"faz": "tirar", "forma": caixa}])),
        "passo 2: não sobrou nada",
    );
    let vezes = |r| erro(json!([{"forma": pino, "repetir": r}]));
    recusou(
        vezes(json!({"vezes": 2.5, "gira": 90})),
        "número inteiro de 1 a 500",
    );
    recusou(vezes(json!({"vezes": 3})), "diga anda ou gira");
    recusou(com(json!({}), json!([])).gerar(), "não tem nenhum passo");
    let mut f = com(json!({}), json!([{"forma": pino}]));
    f.erro_mm = 5.0;
    recusou(f.gerar(), "erro_mm = 5");
}
