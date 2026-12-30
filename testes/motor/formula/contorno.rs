use super::{entre, extremos, uma, volume};
use crate::comum::recusou;
use motor::formula::{Contorno, Curva};
use serde_json::{Value, json};
use std::f64::consts::PI;

fn esticado(fora: Value) -> Result<motor::Malha, String> {
    let f = json!({"tipo": "esticar", "contorno": {"fora": fora}, "altura": 1});
    uma(f).map(|g| g.malha)
}

#[test]
fn arcos_por_tres_pontos_e_cantos_redondos() {
    // Uma pílula: duas retas e dois arcos.
    let p = json!({"pontos": [[-5, -3], [5, -3], {"em": [5, 3], "por": [8, 0]}, [-5, 3],
    ]});
    let m = esticado(p).unwrap();
    entre(volume(&m), 60.0 + PI * 4.5 - 0.1, 60.0 + PI * 4.5);
    // Na ordem dos ponteiros do relógio dá na mesma.
    let p = json!({"pontos": [[-5, 3], [5, 3], {"em": [5, -3], "por": [8, 0]}, [-5, -3]]});
    entre(
        volume(&esticado(p).unwrap()),
        60.0 + PI * 4.5 - 0.1,
        60.0 + PI * 4.5,
    );
    let p = json!({"pontos": [[0, 0], {"em": [10, 0], "canto": 2}, {"em": [10, 10], "chanfro": 3}, [0, 10]],
                   "em": [1, 1]});
    let m = esticado(p).unwrap();
    let certo = 100.0 - (4.0 - PI) - 4.5;
    entre(volume(&m), certo - 0.05, certo);
    assert_eq!(m.medir().maximo, [11.0, 11.0, 1.0]);
}

#[test]
fn canto_para_dentro_cai_para_a_folga() {
    // Um L: o canto de dentro é côncavo, e o material não passa do arco.
    let p =
        json!({"pontos": [[0, 0], [10, 0], [10, 4], {"em": [4, 4], "canto": 3}, [4, 10], [0, 10]]});
    let m = esticado(p).unwrap();
    volume(&m);
    let [a, b] = extremos(&m, |p| {
        let (x, y) = (7.0 - p[0], 7.0 - p[1]);
        let r = x.hypot(y);
        (x > 0.01 && y > 0.01 && r < 3.5 && p[2] > 0.1 && p[2] < 0.9).then_some(r)
    });
    entre(a, 3.0, 3.0105);
    entre(b, 3.0, 3.0105);
}

#[test]
fn contorno_que_se_cruza_e_recusado() {
    recusou(
        esticado(json!({"pontos": [[0, 0], [10, 10], [10, 0], [0, 10]]})),
        "não tem área",
    );
    recusou(
        esticado(json!({"pontos": [[0, 0], [10, 10], [10, 0], [1, 9]]})),
        "se cruza perto",
    );
    recusou(
        esticado(json!({"pontos": [[0, 0], [10, 10]]})),
        "faltam pontos",
    );
    recusou(
        esticado(json!({"pontos": [[0, 0], [0, 0], [10, 10]]})),
        "está repetido",
    );
    recusou(esticado(json!({})), "um dos três");
    recusou(
        esticado(json!({"retangulo": [4, 4], "canto": 3})),
        "o canto não cabe",
    );
    let p = json!({"pontos": [[0, 0], [10, 0], {"em": [10, 10], "por": [10, 5]}]});
    recusou(esticado(p), "na mesma reta");
    let p =
        json!({"pontos": [[0, 0], {"em": [10, 0], "canto": 1}, {"em": [10, 10], "por": [14, 5]}]});
    recusou(esticado(p), "só entre duas retas");
}

#[test]
fn furo_fica_dentro_e_nao_bate_em_outro() {
    let com = |furos| {
        let c = json!({"fora": {"retangulo": [20, 20]}, "furos": furos});
        uma(json!({"tipo": "esticar", "contorno": c, "altura": 1})).map(|g| g.malha)
    };
    volume(
        &com(json!([{"circulo": 4, "em": [5, 0]}, {"retangulo": [4, 4], "em": [-5, 0]}])).unwrap(),
    );
    recusou(
        com(json!([{"circulo": 4, "em": [9, 0]}])),
        "o furo 1 sai do contorno",
    );
    recusou(
        com(json!([{"circulo": 4}, {"circulo": 4, "em": [1, 0]}])),
        "se cruza",
    );
}

#[test]
fn ligar_casa_os_cantos() {
    let c = |r: f64| {
        Contorno::de(Curva {
            canto: Some(r.into()),
            ..Curva::retangulo(20.0, 10.0)
        })
    };
    let f = json!({"tipo": "ligar", "de": c(1.0), "ate": c(4.0), "altura": 5});
    let m = uma(f).unwrap().malha;
    volume(&m);
    assert_eq!(m.medir().maximo, [10.0, 5.0, 5.0]);
}
