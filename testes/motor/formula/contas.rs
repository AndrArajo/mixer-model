use super::com;
use crate::comum::recusou;
use motor::{
    contrato::Uso,
    formula::Valores,
    medida::{Fonte, Medida},
};
use serde_json::json;

#[test]
fn medida_usa_medida_e_folga() {
    let mut f = com(
        json!({"tubo": 25.6, "furo": "tubo + 2 * folga(deslizante)", "lado": "furo + 2 * parede",
               "parede": {"valor": 3, "fonte": "medida", "encaixe": true}}),
        json!([{"forma": {"tipo": "caixa", "lados": ["lado", "lado", 2]}}]),
    );
    recusou(Valores::novos(&f), "não sei a folga do encaixe deslizante");
    let uso = Uso::padrao().unwrap();
    f.abastecer(&uso).unwrap();
    let folga = uso.encaixes.folga("deslizante", &uso.perfil).unwrap();
    let v = Valores::novos(&f).unwrap();
    assert!((v.medidas["furo"] - 25.6 - 2.0 * folga).abs() < 1e-9);
    assert!((v.medidas["lado"] - 31.6 - 2.0 * folga).abs() < 1e-9);
    assert_eq!(
        f.usa(),
        ["folga(deslizante)", "furo", "lado", "parede", "tubo"]
    );
    assert_eq!(f.sem_confirmar(), ["parede = 3 mm (você mediu)"]);
}

#[test]
fn a_medida_do_trabalho_entra_na_formula() {
    let mut uso = Uso::padrao().unwrap();
    let m = Medida {
        valor_mm: 12.0,
        fonte: Fonte::Foto,
        confirmada: false,
        encaixe: true,
        nota: "da foto".into(),
        em: String::new(),
    };
    uso.medidas.insert("olho".into(), m);
    let mut f = com(
        json!({"d": "olho * 2"}),
        json!([{"forma": {"tipo": "esfera", "diametro": "d"}}]),
    );
    f.abastecer(&uso).unwrap();
    assert_eq!(Valores::novos(&f).unwrap().medidas["d"], 24.0);
    assert_eq!(f.sem_confirmar(), ["olho = 12 mm (tirada de foto)"]);
}

#[test]
fn conta_errada_diz_o_nome() {
    let l = json!([{"forma": {"tipo": "esfera", "diametro": "d"}}]);
    let erro = |m| com(m, l.clone()).gerar();
    recusou(erro(json!({})), "não há a medida d");
    recusou(erro(json!({"dd": 3})), "não há a medida d");
    recusou(
        erro(json!({"d": "a", "a": "b + 1", "b": "d"})),
        "conta em círculo",
    );
    recusou(erro(json!({"d": "falta + 1"})), "não há a medida falta");
    recusou(erro(json!({"d": "3 +"})), "medida d:");
    recusou(erro(json!({"d": "1 / 0"})), "não dá um número");
    recusou(erro(json!({"d d": 3})), "não serve de nome de medida");
    recusou(erro(json!({"d": "2 - 2"})), "diametro = 0 mm (d)");
    let mut f = com(json!({"d": "folga(nada)"}), l.clone());
    recusou(f.abastecer(&Uso::padrao().unwrap()), "nada");
}

#[test]
fn numero_novo_perde_a_confirmacao() {
    let c = json!({"valor": 5, "fonte": "medida", "confirmada": true, "encaixe": true});
    let mut f = com(
        json!({"d": c}),
        json!([{"forma": {"tipo": "esfera", "diametro": "d"}}]),
    );
    assert!(f.sem_confirmar().is_empty());
    let d = f.medidas.get_mut("d").unwrap();
    d.trocar(5.0.into());
    assert!(serde_json::json!(d)["confirmada"] == true);
    d.trocar(6.0.into());
    assert_eq!(f.sem_confirmar(), ["d = 6 mm (você mediu)"]);
}
