use super::{com, entre, extremos, tirada, uma, volume};
use crate::comum::recusou;
use serde_json::json;
use std::f64::consts::PI;

/// Erro padrão da fórmula e a sobra da conta.
const E: f64 = 0.0105;

fn longe(p: [f64; 3]) -> f64 {
    p[0].hypot(p[1])
}

#[test]
fn o_que_se_poe_nao_passa_da_medida_e_o_que_se_tira_nao_fica_menor() {
    let parede = |p: [f64; 3]| (p[2] > 0.1 && p[2] < 9.9).then(|| longe(p));
    let m = uma(json!({"tipo": "cilindro", "diametro": 20, "altura": 10}))
        .unwrap()
        .malha;
    let [a, b] = extremos(&m, |p| parede(p).filter(|r| *r > 9.0));
    entre(a, 10.0 - E, 10.0);
    entre(b, 10.0 - E, 10.0);
    volume(&m);
    let furo = json!({"tipo": "furo", "diametro": 20, "altura": 10});
    let m = tirada(furo).unwrap().malha;
    let [a, b] = extremos(&m, |p| parede(p).filter(|r| *r < 11.0));
    entre(a, 10.0, 10.0 + E);
    entre(b, 10.0, 10.0 + E);
    volume(&m);
    // O furo de um tubo também cai para a folga.
    let m = uma(json!({"tipo": "cilindro", "raio": 10, "furo": 8, "altura": 10}))
        .unwrap()
        .malha;
    let [a, b] = extremos(&m, |p| parede(p).filter(|r| *r < 5.0));
    entre(a, 4.0, 4.0 + E);
    entre(b, 4.0, 4.0 + E);
    entre(volume(&m), PI * 84.0 * 10.0 - 15.0, PI * 84.0 * 10.0);
}

#[test]
fn a_caixa_sai_exata_e_com_canto() {
    let m = uma(json!({"tipo": "caixa", "lados": [10, 20, 5]}))
        .unwrap()
        .malha;
    assert_eq!(m.triangulos.len(), 12);
    assert!((volume(&m) - 1000.0).abs() < 1e-6);
    assert_eq!(m.medir().minimo, [-5.0, -10.0, 0.0]);
    let m = uma(json!({"tipo": "caixa", "lados": [10, 20, 5], "canto": 2, "chanfro_topo": 0.5}));
    let m = m.unwrap().malha;
    assert_eq!(m.medir().maximo, [5.0, 10.0, 5.0]);
    let [_, b] = extremos(&m, |p| (p[2] > 4.999).then(|| p[0].abs()));
    entre(b, 4.5, 4.5);
    let canto = |p: [f64; 3]| {
        let (x, y) = (p[0].abs() - 3.0, p[1].abs() - 8.0);
        (x > 0.01 && y > 0.01 && p[2] < 4.4 && p[2] > 0.1).then(|| x.hypot(y))
    };
    let [a, b] = extremos(&m, canto);
    entre(a, 2.0 - E, 2.0);
    entre(b, 2.0 - E, 2.0);
    // Canto redondo em cima: o perfil é um quarto de volta.
    let m = uma(json!({"tipo": "caixa", "lados": [10, 20, 5], "canto_topo": 1, "canto_base": 0.5}));
    let m = m.unwrap().malha;
    volume(&m);
    let quarto = |p: [f64; 3]| {
        let (x, z) = (p[0].abs() - 4.0, p[2] - 4.0);
        (x > 0.0 && z > 0.0 && p[1].abs() < 8.0).then(|| x.hypot(z))
    };
    let [a, b] = extremos(&m, quarto);
    entre(a, 1.0 - E, 1.0);
    entre(b, 1.0 - E, 1.0);
}

#[test]
fn a_boca_do_furo_abre_com_canto_e_com_chanfro() {
    // O furo é tirado do bloco até a face de cima, em Z = 45.
    let passo = |f| {
        let bloco = json!({"tipo": "caixa", "lados": [60, 60, 10]});
        com(
            json!({}),
            json!([{"forma": bloco}, {"faz": "tirar", "forma": f}]),
        )
        .gerar()
        .unwrap()
        .malha
    };
    let m = passo(json!({"tipo": "furo", "diametro": 10, "altura": 10, "chanfro_topo": 1}));
    volume(&m);
    let [a, _] = extremos(&m, |p| (p[2] > 9.999).then(|| longe(p)));
    entre(a, 6.0, 6.0 + E);
    let [a, _] = extremos(&m, |p| (p[2] < 0.001).then(|| longe(p)));
    entre(a, 5.0, 5.0 + E);
    let m = passo(json!({"tipo": "furo", "diametro": 10, "altura": 10, "canto_base": 2}));
    volume(&m);
    // O arco tem o centro no material, a 7 mm do eixo e a 2 mm da face.
    let [a, b] = extremos(&m, |p| {
        let (r, z) = (7.0 - longe(p), 2.0 - p[2]);
        (r > 0.01 && z > 0.01).then(|| r.hypot(z))
    });
    entre(a, 2.0 - 2.0 * E, 2.0);
    entre(b, 2.0 - 2.0 * E, 2.0);
}

#[test]
fn cone_esfera_e_anel_ficam_no_erro() {
    let m = uma(json!({"tipo": "cone", "raio": 10, "raio_topo": 4, "altura": 12}))
        .unwrap()
        .malha;
    let cheio = PI * 12.0 / 3.0 * (100.0 + 40.0 + 16.0);
    entre(volume(&m), cheio * 0.997, cheio);
    let m = uma(json!({"tipo": "cone", "diametro": 20, "altura": 12}))
        .unwrap()
        .malha;
    entre(volume(&m), PI * 400.0 * 0.997, PI * 400.0);
    let bola = |p: [f64; 3]| Some(longe(p).hypot(p[2] - 10.0));
    let m = uma(json!({"tipo": "esfera", "diametro": 20}))
        .unwrap()
        .malha;
    volume(&m);
    let [a, b] = extremos(&m, bola);
    entre(a, 10.0 - E, 10.0);
    entre(b, 10.0 - E, 10.0);
    let m = tirada(json!({"tipo": "esfera", "raio": 10})).unwrap().malha;
    volume(&m);
    let [a, b] = extremos(&m, |p| bola(p).filter(|r| *r < 12.0));
    entre(a, 10.0, 10.0 + E);
    entre(b, 10.0, 10.0 + E);
    let rosquinha = |p: [f64; 3]| Some((longe(p) - 12.0).hypot(p[2] - 3.0));
    let m = uma(json!({"tipo": "anel", "raio": 12, "tubo": 3}))
        .unwrap()
        .malha;
    volume(&m);
    let [a, b] = extremos(&m, rosquinha);
    entre(a, 3.0 - E, 3.0 + E);
    entre(b, 3.0 - E, 3.0 + E);
}

#[test]
fn o_tubo_segue_a_linha() {
    let f = json!({"tipo": "tubo", "pontos": [[0, 0, 2], [10, 0, 2], [10, 10, 2]], "diametro": 2});
    let m = uma(f).unwrap().malha;
    entre(volume(&m), PI * 20.0 * 0.95, PI * 20.0 * 1.01);
    let volta = json!([[0, 0, 5], [10, 0, 5], [10, 10, 5], [0, 10, 5]]);
    let m = tirada(json!({"tipo": "tubo", "pontos": volta, "raio": 1, "volta": true}));
    volume(&m.unwrap().malha);
    recusou(
        uma(json!({"tipo": "tubo", "pontos": [[0, 0, 2], [0, 0, 2]], "raio": 1})),
        "passo 1",
    );
}

#[test]
fn estica_com_furo_e_inclinacao() {
    let c = json!({"fora": {"retangulo": [20, 10]}, "furos": [{"circulo": 4}]});
    let m = uma(json!({"tipo": "esticar", "contorno": c, "altura": 5}))
        .unwrap()
        .malha;
    let certo = (200.0 - PI * 4.0) * 5.0;
    entre(volume(&m), certo - 0.6, certo);
    let f = json!({"tipo": "esticar", "contorno": c, "altura": 5, "inclinacao": 10});
    let m = uma(f).unwrap().malha;
    volume(&m);
    let recua = 5.0 * 10f64.to_radians().tan();
    let [_, b] = extremos(&m, |p| (p[2] > 4.999).then(|| p[0]));
    entre(b, 10.0 - recua, 10.0 - recua);
    let com = |campo: &str, v: f64| {
        let mut f = json!({"tipo": "esticar", "contorno": c, "altura": 5});
        f[campo] = v.into();
        uma(f)
    };
    volume(&com("canto_topo", 1.0).unwrap().malha);
    recusou(com("inclinacao", 85.0), "vai até 80 graus");
    recusou(com("chanfro_topo", 6.0), "somam mais do que a altura");
    recusou(com("chanfro_topo", 4.5), "não cabe no contorno");
    // Os dois lados se encontram: o furo cresce até a borda.
    recusou(com("chanfro_topo", 3.5), "passo 1");
}

#[test]
fn gira_a_volta_inteira_ou_uma_parte() {
    let c = json!({"fora": {"pontos": [[5, 0], [8, 0], [8, 4], [5, 4]]}});
    let m = uma(json!({"tipo": "girar", "contorno": c})).unwrap().malha;
    let cheio = PI * (64.0 - 25.0) * 4.0;
    entre(volume(&m), cheio - 2.5, cheio);
    let [a, _] = extremos(&m, |p| {
        (longe(p) < 6.0 && p[2] > 0.1 && p[2] < 3.9).then(|| longe(p))
    });
    entre(a, 5.0, 5.0 + E);
    for g in [90.0, 180.0, 270.0] {
        let m = uma(json!({"tipo": "girar", "contorno": c, "graus": g}))
            .unwrap()
            .malha;
        entre(volume(&m), (cheio - 2.5) * g / 360.0, cheio * g / 360.0);
    }
    let eixo = json!({"fora": {"pontos": [[0, 0], [8, 0], [0, 4]]}});
    let m = uma(json!({"tipo": "girar", "contorno": eixo, "graus": 400}))
        .unwrap()
        .malha;
    entre(
        volume(&m),
        PI * 64.0 * 4.0 / 3.0 - 1.0,
        PI * 64.0 * 4.0 / 3.0,
    );
    let fora = json!({"fora": {"pontos": [[-1, 0], [8, 0], [0, 4]]}});
    recusou(
        uma(json!({"tipo": "girar", "contorno": fora})),
        "passa do eixo",
    );
}

#[test]
fn liga_dois_contornos() {
    let quadro = |l: f64| json!({"fora": {"retangulo": [l, l]}});
    let f = json!({"tipo": "ligar", "de": quadro(10.0), "ate": quadro(6.0), "altura": 9});
    let m = uma(f).unwrap().malha;
    entre(
        volume(&m),
        3.0 * (100.0 + 60.0 + 36.0),
        3.0 * (100.0 + 60.0 + 36.0),
    );
    // De quadrado para círculo os pontos não casam um a um.
    let f =
        json!({"tipo": "ligar", "de": quadro(10.0), "ate": {"fora": {"circulo": 8}}, "altura": 9});
    let v = volume(&uma(f).unwrap().malha);
    assert!(v > 9.0 * PI * 16.0 && v < 900.0, "{v}");
    let furado = json!({"fora": {"retangulo": [10, 10]}, "furos": [{"circulo": 4}]});
    let f = json!({"tipo": "ligar", "de": furado, "ate": quadro(6.0), "altura": 9});
    recusou(uma(f), "1 furo(s) e o outro, 0");
}

#[test]
fn medida_impossivel_e_recusada_com_o_nome() {
    let cil = |v| {
        let mut f = json!({"tipo": "cilindro", "altura": 10});
        for (k, x) in serde_json::Map::from_iter([v]) {
            f[k] = x;
        }
        uma(f)
    };
    recusou(
        cil(("diametro".into(), json!(0))),
        "passo 1, diametro = 0 mm",
    );
    recusou(cil(("raio".into(), json!(-2))), "maior que zero");
    recusou(
        cil(("furo".into(), json!(2))),
        "diga diametro ou raio, um dos dois",
    );
    let f = json!({"tipo": "cilindro", "raio": 5, "altura": 10, "furo": 10});
    recusou(uma(f), "o furo de 10 mm não cabe no cilindro de 10 mm");
    let f =
        json!({"tipo": "cilindro", "raio": 5, "altura": 10, "canto_topo": 1, "chanfro_topo": 1});
    recusou(uma(f), "diga canto_topo ou chanfro_topo");
    let f = json!({"tipo": "cilindro", "raio": 5, "altura": 10, "canto_topo": -1});
    recusou(uma(f), "é negativo");
    recusou(
        uma(json!({"tipo": "anel", "raio": 3, "tubo": 3})),
        "se cruzaria no meio",
    );
    recusou(uma(json!({"tipo": "cone", "altura": 3})), "precisa de raio");
    recusou(
        uma(json!({"tipo": "caixa", "lados": [1, 2, 5000]})),
        "até 1000",
    );
}
