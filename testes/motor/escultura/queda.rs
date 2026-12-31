//! A queda: as curvas prontas, a própria, o miolo e a projetada.

use super::{aberto, cena, folha, pincel, pontos, traco};
use crate::comum::recusou;
use glam::DVec3;
use motor::escultura::queda::Queda;
use serde_json::{Value, json};

type Conta = fn(f64) -> f64;

fn queda(v: Value) -> Queda {
    serde_json::from_value(v).unwrap()
}

#[test]
fn cada_curva_deixa_a_altura_da_equacao() {
    let c = cena(folha(80, 0.25, 0.0));
    let contas: [(&str, Conta); 7] = [
        ("suave", |d| 3.0 * d * d - 2.0 * d * d * d),
        ("esfera", |d| (2.0 * d - d * d).sqrt()),
        ("raiz", f64::sqrt),
        ("inversa", |d| d * (2.0 - d)),
        ("aguda", |d| d * d),
        ("linear", |d| d),
        ("constante", |_| 1.0),
    ];
    for (nome, conta) in contas {
        for miolo in [0.0, 0.5] {
            let mut b = aberto(&c);
            let p = pincel(4.0, 0.5, json!({"queda": {"curva": nome, "miolo": miolo}}));
            let feito = b
                .tracar(&p, &traco(json!([[0.1, 0.2, 0.0]]), json!({})))
                .unwrap();
            assert!(feito.pontos > 500, "{feito:?}");
            for q in pontos(&b, &c) {
                let d = 1.0 - (q.x - 0.1).hypot(q.y - 0.2) / 4.0;
                let certo = if d > 0.0 {
                    0.5 * conta((d / (1.0 - miolo)).min(1.0))
                } else {
                    0.0
                };
                assert!(
                    (q.z - certo).abs() < 1e-5,
                    "{nome} em {q}: devia ser {certo}"
                );
            }
        }
    }
}

#[test]
fn a_curva_propria_passa_nos_pontos_e_nao_sai_deles() {
    let l = [[0.0, 0.0], [0.2, 0.7], [0.5, 0.7], [0.8, 0.1], [1.0, 1.0]];
    let q = queda(json!({"curva": l})).abrir().unwrap();
    for [d, y] in &l[1..] {
        assert!((q.em(*d) - y).abs() < 1e-12);
    }
    for k in 1..1000 {
        let d = f64::from(k) / 1000.0;
        let i = l.iter().rposition(|p| p[0] <= d).unwrap().min(l.len() - 2);
        let (a, b) = (l[i][1].min(l[i + 1][1]), l[i][1].max(l[i + 1][1]));
        assert!(
            (a - 1e-12..=b + 1e-12).contains(&q.em(d)),
            "em {d}: {}",
            q.em(d)
        );
    }
    // Dois pontos são uma reta, e a parábola certa sai da média harmônica: em 0,5 a
    // inclinação é 2·1,5·0,5 / (1,5 + 0,5) = 0,75 para as secantes 0,5 e 1,5.
    let reta = queda(json!({"curva": [[0, 0.2], [1, 0.8]]}))
        .abrir()
        .unwrap();
    assert!((reta.em(0.25) - 0.35).abs() < 1e-12);
    let p = queda(json!({"curva": [[0, 0], [0.5, 0.25], [1, 1]]}))
        .abrir()
        .unwrap();
    let inclina = (p.em(0.5 + 1e-6) - p.em(0.5 - 1e-6)) / 2e-6;
    assert!((inclina - 0.75).abs() < 1e-4, "{inclina}");
    // A ponta que passaria da conta para em três vezes a secante, ou em zero.
    let q = queda(json!({"curva": [[0, 0.5], [0.1, 0.51], [0.2, 0.0], [1, 1]]}));
    let q = q.abrir().unwrap();
    assert!(((q.em(1e-6) - 0.5) / 1e-6 - 0.3).abs() < 1e-3);
    let q = queda(json!({"curva": [[0, 0], [0.5, 0.01], [1, 1]]}))
        .abrir()
        .unwrap();
    assert!(q.em(0.01) >= 0.0 && q.em(0.01) < 1e-3);
}

#[test]
fn a_projetada_pega_a_frente_ate_o_fundo_e_nao_as_costas() {
    let mut m = folha(40, 0.25, 0.0);
    let n = m.posicoes.len();
    // Uma rampa: a bola de raio 2 não chega a z = 3, e a projetada chega.
    m.posicoes.iter_mut().for_each(|p| p[2] = p[0].abs() * 3.0);
    let atras = folha(40, 0.25, -6.0);
    m.triangulos
        .extend(atras.triangulos.iter().map(|t| t.map(|v| v + n as u32)));
    m.posicoes.extend(atras.posicoes);
    let c = cena(m);
    let andou = |queda: Value, so_ligado: bool| {
        let mut b = aberto(&c);
        let p = pincel(2.0, 0.1, json!({"queda": queda, "so_ligado": so_ligado}));
        b.tracar(&p, &traco(json!([[0, 0, 0]]), json!({}))).unwrap();
        let l = pontos(&b, &c);
        let era = pontos(&aberto(&c), &c);
        let l = l.iter().zip(&era).filter(|x| x.0 != x.1).map(|x| *x.1);
        l.collect::<Vec<DVec3>>()
    };
    let topo = |l: &[DVec3]| l.iter().map(|p| p.z).fold(0.0, f64::max);
    let vista = |fundo: f64| json!({"forma": {"vista": {"de": "topo", "fundo_mm": fundo}}});
    assert!(topo(&andou(json!({}), false)) < 2.0);
    let l = andou(vista(5.0), false);
    assert!(topo(&l) > 4.0 && l.iter().all(|p| p.z >= 0.0));
    assert!(andou(vista(7.0), false).iter().any(|p| p.z < 0.0));
    assert!(andou(vista(7.0), true).iter().all(|p| p.z >= 0.0));
}

#[test]
fn recusa_a_queda_impossivel() {
    let nao = |v: Value, diz: &str| recusou(queda(v).abrir(), diz);
    nao(json!({"miolo": 0.96}), "miolo = 0.96");
    nao(json!({"curva": [[0, 0]]}), "tem 1 pontos");
    nao(json!({"curva": [[0, 0], [1, 1.1]]}), "peso 1.1");
    nao(
        json!({"curva": [[0, 0], [0.5, 1], [0.5, 0], [1, 1]]}),
        "sempre crescendo",
    );
    nao(json!({"curva": [[0.1, 0], [1, 1]]}), "sempre crescendo");
    nao(
        json!({"forma": {"vista": {"de": "frente", "fundo_mm": 0.0}}}),
        "fundo_mm = 0",
    );
    nao(
        json!({"forma": {"vista": {"de": "lua", "fundo_mm": 1.0}}}),
        "não conheço a vista",
    );
    let q = queda(json!({"curva": "constante"})).abrir().unwrap();
    assert!(q.tem_degrau() && !Queda::default().abrir().unwrap().tem_degrau());
    assert_eq!((q.em(f64::NAN), q.em(-1.0), q.em(0.5)), (0.0, 0.0, 1.0));
}
