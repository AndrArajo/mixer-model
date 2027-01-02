//! Trocar medida leva de um lugar para outro a parede fina que já existia e foi aceita: ela não
//! é parede nova. A que afinou, a que cresceu e a que apareceu continuam recusadas.

use super::usar::Mesa;
use crate::comum::consta;
use motor::{Cena, formas, plano::Plano};
use serde_json::{Value, json};

const FINA: &str = "afinou a parede: ficou fino demais para imprimir";

/// Uma placa com uma aleta de 0,5 mm enterrada 1 mm nela, e um furo na ponta.
fn peca() -> Value {
    json!({"op": "peca_formula", "nome": "g",
    "medidas": {"h": 7, "x": 0, "sobe": 0, "largo": 12, "grosso": 0.5, "furo": 3},
    "passos": [
        {"nome": "placa", "forma": {"tipo": "caixa", "lados": [40, 20, "h"]}},
        {"nome": "aleta", "forma": {"tipo": "caixa", "lados": ["largo", "grosso", 6]},
         "posicao": ["x", 0, "h - 1 + sobe"]},
        {"nome": "furo", "faz": "tirar", "forma": {"tipo": "furo", "diametro": "furo", "altura": "h"},
         "posicao": [15, 5, 0]},
    ]})
}

fn mesa(nome: &str, op: &Value) -> Mesa {
    let mut c = Cena::de("Figura", formas::caixa(20.0, 20.0, 30.0));
    c.objetos[0].posicao = [200.0, 0.0, 0.0];
    let mut m = Mesa::nova(nome, &c);
    // Sem o motivo escrito, ela nem nasce.
    m.negado(op.clone(), FINA);
    let plano = json!({"aceitar": {"parede": "é de encaixe"}, "operacoes": [op]});
    let r = m.s.corrigir(&Plano::ler(&plano).unwrap()).unwrap();
    assert_eq!(r.motivos, Vec::<String>::new());
    consta(&r.avisos, "parede fina aceita");
    m
}

fn trocar(medidas: &Value) -> Value {
    json!({"op": "trocar_medida", "peca": "g", "medidas": medidas})
}

#[test]
fn a_fina_que_so_mudou_de_lugar_passa() {
    let mut m = mesa("fina-anda", &peca());
    m.certo(trocar(&json!({"h": 4})));
    m.certo(trocar(&json!({"h": 7})));
    m.certo(trocar(&json!({"x": 6})));
    m.certo(trocar(&json!({"x": -3, "h": 5})));
}

#[test]
fn a_que_afina_cresce_ou_aparece_e_recusada() {
    let mut m = mesa("fina-cresce", &peca());
    for medidas in [
        // Mais fina, com e sem mudar de lugar.
        json!({"grosso": 0.4}),
        json!({"grosso": 0.4, "h": 4}),
        // Mais comprida.
        json!({"largo": 20, "h": 4}),
        // Só subiu, e saiu de dentro da placa: 0,9 mm a mais de cada lado.
        json!({"sobe": 0.9, "h": 4}),
        json!({"sobe": 0.9, "h": 4, "x": 5}),
        // Outra parede afina enquanto a aleta anda: 0,3 mm entre o furo e a beira.
        json!({"furo": 9.4, "h": 4}),
    ] {
        println!("{medidas}");
        m.negado(trocar(&medidas), FINA);
    }
    m.certo(trocar(&json!({"h": 4})));
}

#[test]
fn a_nova_nao_se_esconde_atras_da_que_sumiu() {
    let aleta = |nome: &str, x: f64, z: &str| json!({"nome": nome, "forma": {"tipo": "caixa", "lados": [12, 0.5, 6]}, "posicao": [x, 0, z]});
    let p = json!({"op": "peca_formula", "nome": "g", "medidas": {"a": 11, "b": 3},
        "passos": [{"nome": "bloco", "forma": {"tipo": "caixa", "lados": [40, 20, 12]}},
            aleta("uma", -10.0, "a"), aleta("outra", 10.0, "b")]});
    let mut m = mesa("fina-troca", &p);
    m.negado(trocar(&json!({"a": 3, "b": 11})), FINA);
    m.certo(trocar(&json!({"b": 4})));
}

#[test]
fn em_roda_cada_copia_vale_pela_dela() {
    let p = |vezes: &str| {
        json!({"op": "peca_formula", "nome": "g", "medidas": {"h": 4, "n": 3},
            "passos": [{"nome": "disco", "forma": {"tipo": "cilindro", "diametro": 40, "altura": "h"}},
                {"nome": "aletas", "forma": {"tipo": "caixa", "lados": [6, 0.5, 6]},
                 "posicao": [12, 0, "h - 1"], "repetir": {"vezes": vezes, "gira": "360 / n"}}]})
    };
    let mut m = mesa("fina-roda", &p("n"));
    m.certo(trocar(&json!({"h": 6})));
    // Uma aleta a mais é parede nova.
    m.negado(trocar(&json!({"n": 4})), FINA);
}

#[test]
fn na_peca_mista_e_na_peca_levada_tambem() {
    let mut p = peca();
    p["posicao"] = json!([60, 0, 0]);
    let mut m = mesa("fina-mista", &p);
    m.certo(trocar(&json!({"x": 4})));
    m.certo(json!({"op": "esculpir_casca", "peca": "g", "exato": ["aleta", "furo"]}));
    m.certo(trocar(&json!({"x": -4})));
    m.negado(trocar(&json!({"sobe": 0.9, "x": 3})), FINA);
}

#[test]
fn a_parte_que_anda_e_deixa_fino_o_que_nao_era_e_recusada() {
    let mut p = peca();
    p["medidas"]["fundo"] = json!(2.5);
    let vao = json!({"nome": "vão", "faz": "tirar", "posicao": [-13, 0, "fundo"],
        "forma": {"tipo": "caixa", "lados": [8, 8, 2]}});
    p["passos"].as_array_mut().unwrap().push(vao);
    let mut m = mesa("fina-vao", &p);
    m.certo(trocar(&json!({"fundo": 2})));
    // A mesma forma, só mais embaixo: sobram 0,5 mm de chão.
    m.negado(trocar(&json!({"fundo": 0.5})), FINA);
    m.negado(trocar(&json!({"fundo": 0.5, "x": 3})), FINA);
}
