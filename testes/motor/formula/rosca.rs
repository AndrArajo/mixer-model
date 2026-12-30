use super::{entre, extremos, tirada, uma, volume};
use crate::comum::recusou;
use motor::formula::rosca::{FILETE, achar, tabela};
use serde_json::json;

const E: f64 = 0.0105;

fn longe(p: [f64; 3]) -> f64 {
    p[0].hypot(p[1])
}

#[test]
fn a_tabela_tem_as_comuns_com_a_norma() {
    assert!(tabela().len() > 40);
    for (n, r) in tabela() {
        assert!(
            r.diametro > r.passo && r.passo > 0.0 && !r.norma.is_empty(),
            "{n}"
        );
        assert_eq!(achar(n).unwrap().0, n);
    }
    assert_eq!(achar("m10 X 1").unwrap().1.passo, 1.0);
    assert_eq!(achar("M10x1.5").unwrap().0, "M10");
    recusou(achar("M9000"), "diga diametro e passo");
}

#[test]
fn barra_e_furo_ficam_cada_um_do_seu_lado() {
    let meio = |p: [f64; 3]| (p[2] > 1.5 && p[2] < 8.5).then(|| longe(p));
    let f = json!({"tipo": "rosca", "norma": "M10", "comprimento": 10});
    let m = uma(f.clone()).unwrap().malha;
    volume(&m);
    let [a, b] = extremos(&m, meio);
    entre(b, 5.0 - E, 5.0);
    entre(a, 5.0 - FILETE * 1.5 - E, 5.0 - FILETE * 1.5);
    assert_eq!(m.medir().maximo[2], 10.0);
    let mut com_folga = f.clone();
    com_folga["folga"] = json!(0.1);
    let m = uma(com_folga.clone()).unwrap().malha;
    entre(extremos(&m, meio)[1], 4.9 - E, 4.9);
    let m = tirada(com_folga).unwrap().malha;
    volume(&m);
    let dentro = |p: [f64; 3]| meio(p).filter(|r| *r < 6.0);
    let [a, b] = extremos(&m, dentro);
    entre(a, 5.1 - FILETE * 1.5, 5.1 - FILETE * 1.5 + E);
    entre(b, 5.1, 5.1 + E);
}

/// Em que altura fica a crista perto de um lado da barra.
fn crista(mao: &str, y: f64) -> f64 {
    let f = json!({"tipo": "rosca", "diametro": 10, "passo": 2, "comprimento": 8, "mao": mao});
    let m = uma(f).unwrap().malha;
    volume(&m);
    let l = m.posicoes.iter().map(|p| p.map(f64::from));
    let l = l.filter(|p| longe(*p) > 4.98 && p[0].abs() < 0.2 && p[1] * y > 0.0 && p[2] > 2.0);
    l.map(|p| p[2]).fold(f64::INFINITY, f64::min)
}

#[test]
fn a_mao_diz_para_que_lado_sobe() {
    // Um quarto de volta depois de +X, a direita já subiu e a esquerda ainda não.
    entre(crista("direita", 1.0) - crista("esquerda", -1.0), 0.0, 0.0);
    assert!((crista("direita", 1.0) - crista("esquerda", 1.0)).abs() > 0.9);
}

#[test]
fn a_entrada_afina_a_barra_e_abre_o_furo() {
    let f = json!({"tipo": "rosca", "norma": "M10x1", "comprimento": 10,
                   "entrada_topo": 1, "entrada_base": 0.5});
    let m = uma(f.clone()).unwrap().malha;
    volume(&m);
    let em = |z: f64| move |p: [f64; 3]| ((p[2] - z).abs() < 1e-4).then(|| longe(p));
    entre(extremos(&m, em(10.0))[1], 4.0 - E, 4.0);
    entre(extremos(&m, em(0.0))[1], 4.5 - E, 4.5);
    let bloco =
        json!([{"forma": {"tipo": "caixa", "lados": [30, 30, 10]}}, {"faz": "tirar", "forma": f}]);
    let m = super::com(json!({}), bloco).gerar().unwrap().malha;
    volume(&m);
    let menor = 5.0 - FILETE;
    entre(extremos(&m, em(10.0))[0], menor + 1.0, menor + 1.0 + E);
    entre(extremos(&m, em(0.0))[0], menor + 0.5, menor + 0.5 + E);
}

#[test]
fn rosca_errada_e_recusada() {
    let erro = |f| uma(f);
    recusou(
        erro(json!({"tipo": "rosca", "comprimento": 5})),
        "diga a norma da rosca",
    );
    recusou(
        erro(json!({"tipo": "rosca", "diametro": 4, "passo": 4, "comprimento": 5})),
        "o passo de 4 mm é grande demais",
    );
    recusou(
        erro(json!({"tipo": "rosca", "norma": "M77x9", "comprimento": 5})),
        "não conheço a rosca",
    );
    recusou(
        erro(json!({"tipo": "rosca", "norma": "M4", "comprimento": 5, "entrada_topo": 3})),
        "entrada_topo de 3 mm não cabe",
    );
}
