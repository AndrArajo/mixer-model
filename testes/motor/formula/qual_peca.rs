//! `trocar` sem dizer a peça: quando a medida vale coisas diferentes, pergunta em qual.

use super::usar::Mesa;
use crate::pedir::Balcao;
use motor::{Cena, formas};
use serde_json::{Value, json};

fn figura() -> Cena {
    Cena::de("Figura", formas::caixa(20.0, 20.0, 30.0))
}

fn disco(nome: &str, x: f64, medidas: Value) -> Value {
    json!({"op": "peca_formula", "nome": nome, "medidas": medidas, "posicao": [x, 0, 0], "passos": [
        {"nome": "corpo", "forma": {"tipo": "cilindro", "diametro": "diametro", "altura": "altura"}}]})
}

fn trocar(v: &Value) -> Value {
    let mut v = v.clone();
    v["pedido"] = json!("trocar");
    v
}

/// Pede, confere que nada mudou e devolve o motivo e as saídas.
#[track_caller]
fn pergunta(b: &mut Balcao, v: &Value) -> (String, Vec<String>) {
    let antes = b.s.cena().clone();
    let r = b
        .pedir(trocar(v))
        .unwrap()
        .recusa
        .expect("tinha de perguntar");
    assert!(*b.s.cena() == antes);
    (r.motivo, r.saidas)
}

fn balcao(nome: &str) -> Balcao {
    let mut b = Balcao::novo(nome, &figura());
    for (n, d, h, x) in [("s", 60, 4, 100), ("tampa de cima", 40, 4, 200)] {
        b.certo(json!({"pedido": "construir", "peca": n, "forma": "cilindro", "diametro": d, "altura": h, "x": x}));
    }
    b
}

#[test]
fn valores_diferentes_perguntam_em_qual_peca() {
    let mut b = balcao("qual-pedido");
    let (motivo, saidas) = pergunta(&mut b, &json!({"medida": "diametro", "valor": 50}));
    assert_eq!(
        motivo,
        "diametro vale 60 mm em s e 40 mm em tampa de cima: em qual peça trocar?"
    );
    assert_eq!(saidas, ["peca=s", "peca=\"tampa de cima\""]);
    // Várias de uma vez: basta uma discordar.
    let (motivo, _) = pergunta(&mut b, &json!({"medidas": {"altura": 5, "diametro": 50}}));
    assert!(motivo.starts_with("diametro vale"), "{motivo}");
    // Iguais: muda todas.
    b.certo(trocar(&json!({"medida": "altura", "valor": 5})));
    let alto = |b: &Balcao, n: &str| {
        let c = b.s.cena();
        c.objetos[c.peca(n).unwrap()].malha.medir().maximo[2]
    };
    assert_eq!((alto(&b, "s"), alto(&b, "tampa de cima")), (5.0, 5.0));
    // Cada saída, escrita na linha, resolve.
    for s in &saidas {
        let l = format!("trocar {s} medida=diametro valor=50");
        assert_eq!(b.seguir(&l).unwrap().recusa, None, "{l}");
    }
    b.certo(trocar(&json!({"medida": "diametro", "valor": 55})));
    // Só as folgas de agora não têm o que perguntar.
    let r = b.pedir(trocar(&json!({}))).unwrap().recusa.unwrap();
    assert!(r.motivo.contains("não mudou nada"), "{r:?}");
}

#[test]
fn a_operacao_segue_a_mesma_regra_com_a_conta_feita() {
    let mut m = Mesa::nova("qual-op", &figura());
    let com = |h: &str| {
        let cota = |v: Value| json!({"valor": v, "fonte": "medida", "encaixe": true});
        json!({"base": 30, "diametro": cota(json!(h)), "altura": cota(json!(4))})
    };
    m.certo(disco("a", 60.0, com("base * 2")));
    m.certo(disco("b", 160.0, com("20 + base + 10")));
    m.certo(disco("c", 260.0, com("base + 10")));
    m.negado(
        json!({"op": "trocar_medida", "medidas": {"diametro": 50}}),
        "diametro vale 60 mm em a, 60 mm em b e 40 mm em c: em qual peça trocar? Diga com \"peca\": \"a\", \"b\" ou \"c\"",
    );
    m.certo(json!({"op": "trocar_medida", "peca": "c", "medidas": {"diametro": 60}}));
    // Iguais pela conta, com escritas diferentes.
    m.certo(json!({"op": "trocar_medida", "medidas": {"diametro": 50}}));
    // Confirmar sozinho continua valendo para todas.
    m.certo(json!({"op": "trocar_medida", "peca": "c", "medidas": {"altura": 6}}));
    m.certo(json!({"op": "trocar_medida", "confirmar": ["altura"]}));
    let certa = |n: &str| json!(m.peca(n).formula)["medidas"]["altura"]["confirmada"] == true;
    assert!(certa("a") && certa("b") && certa("c"));
}
