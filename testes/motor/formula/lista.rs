//! A lista das medidas das peças por fórmula de uma figura.

use super::com;
use motor::{
    Cena, Malha, Objeto,
    medida::{Fonte, Medida, Medidas},
};
use serde_json::json;

fn cena() -> Cena {
    let mut c = Cena::de("Figura", Malha::default());
    let mut o = Objeto::novo("base", Malha::default());
    let medidas = json!({
        "altura": 8,
        "furo": "tubo + 2 * 0.3",
        "tubo": {"valor": 4, "fonte": "pesquisa", "encaixe": true},
        "vao": {"valor": "altura / 3", "fonte": "medida", "confirmada": true},
        "topo_graus": 30,
    });
    let passo = json!({"forma": {"tipo": "cilindro", "diametro": "tubo", "altura": "altura"}});
    o.formula = Some(Box::new(com(medidas, json!([passo]))));
    c.objetos.push(o);
    c
}

#[test]
fn cada_medida_diz_quanto_vale_e_de_onde_veio() {
    let l = cena().medidas_das_pecas(&Medidas::new()).unwrap();
    let l: Vec<String> = l.iter().map(|m| m.em_texto()).collect();
    assert_eq!(
        l,
        [
            "base: altura: 8 mm, sem origem",
            "base: furo: 4.6 mm = tubo + 2 * 0.3",
            "base: topo_graus: 30 graus, sem origem",
            "base: tubo: 4 mm, achada em pesquisa, sem confirmar, de encaixe",
            "base: vao: 2.667 mm = altura / 3, você mediu, confirmada",
        ]
    );
}

#[test]
fn a_do_trabalho_confirma_so_com_o_mesmo_valor() {
    let c = cena();
    let tubo = |valor_mm: f64| {
        let m = Medida {
            valor_mm,
            fonte: Fonte::Medida,
            confirmada: true,
            encaixe: true,
            nota: String::new(),
            em: String::new(),
        };
        let l = c
            .medidas_das_pecas(&Medidas::from([("tubo".into(), m)]))
            .unwrap();
        l.into_iter().find(|m| m.nome == "tubo").unwrap()
    };
    assert!(tubo(4.0).confirmada && !tubo(4.1).confirmada);
    assert!(
        tubo(4.0)
            .como_confirmar()
            .contains("`trocar peca=\"base\" confirmar=tubo`")
    );
    let l = c.medidas_das_pecas(&Medidas::new()).unwrap();
    assert!(l[0].como_confirmar().contains("não tem origem"));
}

#[test]
fn conta_errada_diz_a_peca() {
    let mut c = cena();
    let ruim = com(json!({"a": "b"}), json!([]));
    c.objetos[1].formula = Some(Box::new(ruim));
    let e = c.medidas_das_pecas(&Medidas::new()).unwrap_err();
    assert!(e.starts_with("base: não há a medida b"), "{e}");
}
