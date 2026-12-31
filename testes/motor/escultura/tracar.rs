//! Encostar o traço na superfície, e o que se recusa ali.

use super::{aberto, altura, bits, cena, folha, pincel, pontos, traco};
use crate::comum::recusou;
use motor::formas::esfera;
use serde_json::json;

#[test]
fn o_ponto_fora_da_superficie_encosta_nela_ate_um_raio() {
    let c = cena(folha(80, 0.25, 0.0));
    let p = pincel(2.0, 0.5, json!({}));
    let mut b = aberto(&c);
    b.tracar(&p, &traco(json!([[1, 1, 1.9]]), json!({})))
        .unwrap();
    assert!((altura(&pontos(&b, &c), 1.0, 1.0) - 0.5).abs() < 1e-5);
    let longe = traco(json!([[1, 1, 0], [1, 1, 2.8]]), json!({}));
    recusou(
        b.tracar(&p, &longe),
        "não há superfície a até 2 mm de (1.00, 1.00,",
    );
}

#[test]
fn recusa_a_malha_grossa_e_a_superficie_que_virou() {
    let c = cena(folha(8, 5.0, 0.0));
    let mut b = aberto(&c);
    let t = traco(json!([[1, 1, 0]]), json!({}));
    recusou(
        b.tracar(&pincel(2.0, 0.5, json!({})), &t),
        "subdivida antes",
    );
    let c = cena(esfera([0.0; 3], 10.0, 5));
    let mut b = aberto(&c);
    let p = pincel(2.0, 0.3, json!({}));
    let olhando = |z: f64| traco(json!([{"em": [0, 0, 10], "olha": [0, 3, z]}]), json!({}));
    b.tracar(&p, &olhando(3.0)).unwrap();
    recusou(b.tracar(&p, &olhando(0.0)), "90 graus de diferença");
    let nada = traco(json!([{"em": [0, 0, 10], "olha": [0, 0, 0]}]), json!({}));
    recusou(b.tracar(&p, &nada), "não é uma direção");
    let longe = traco(json!([{"em": [0, 0, 20], "olha": [0, 0, 1]}]), json!({}));
    recusou(b.tracar(&p, &longe), "não há superfície");
    let costas = json!({"queda": {"forma": {"vista": {"de": "baixo", "fundo_mm": 1}}}});
    let r = b.tracar(
        &pincel(2.0, 0.3, costas),
        &traco(json!([[0, 0, 10]]), json!({})),
    );
    recusou(r, "não se vê da vista pedida");
    // Só o raio que a pressão deu, e ele não alcança nenhum vértice.
    let p = pincel(2.0, 0.3, json!({"pressao": "raio"}));
    let fraco = traco(json!([{"em": [0.2, 0.3, 10], "pressao": 0}]), json!({}));
    recusou(b.tracar(&p, &fraco), "não pega nenhum ponto");
}

#[test]
fn o_tremor_muda_o_lugar_e_a_semente_repete() {
    let c = cena(folha(80, 0.25, 0.0));
    let com = |semente: u64| {
        let mut b = aberto(&c);
        let t = json!({"tremor": {"parte": 0.8, "semente": semente}, "tipo": "linha"});
        let t = traco(json!([[-5, 0, 0], [5, 0, 0]]), t);
        b.tracar(&pincel(1.5, 0.3, json!({})), &t).unwrap();
        bits(&b, &c)
    };
    assert_eq!(com(1), com(1));
    assert_ne!(com(1), com(2));
}
