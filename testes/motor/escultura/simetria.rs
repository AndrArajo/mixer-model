//! A simetria, conferida par a par numa esfera.

use super::{aberto, cena, folha, pincel, pontos, traco};
use crate::comum::{recusou, torneada};
use glam::{DQuat, DVec3};
use motor::{
    Cena,
    escultura::simetria::Simetria,
    formas::{esfera, juntar},
};
use serde_json::{Value, json};
use std::f64::consts::TAU;

fn copias(v: Value) -> Result<usize, String> {
    let s: Simetria = serde_json::from_value(v).unwrap();
    Ok(s.copias()?.len())
}

/// Cada ponto levado por `m` precisa cair em cima de outro.
fn conferir(l: &[DVec3], m: impl Fn(DVec3) -> DVec3) {
    for p in l {
        let q = m(*p);
        let d = l
            .iter()
            .map(|x| x.distance(q))
            .fold(f64::INFINITY, f64::min);
        assert!(d < 1e-5, "{p} não tem par: o mais perto está a {d}");
    }
}

fn esculpida(c: &Cena, simetria: Value, em: Value) -> (Vec<DVec3>, usize, f64) {
    let mut b = aberto(c);
    let t = traco(em, json!({"simetria": simetria}));
    let feito = b.tracar(&pincel(3.0, 0.5, json!({})), &t).unwrap();
    (pontos(&b, c), feito.carimbos, feito.maior_mm)
}

#[test]
fn os_espelhos_dao_pares_iguais_e_o_meio_nao_sobe_em_dobro() {
    let c = cena(esfera([0.0; 3], 10.0, 4));
    // Perto do meio: os dois lados se encontram em cima do espelho.
    let em = json!([[1.0, 2.0, 9.7]]);
    let (l, n, maior) = esculpida(&c, json!({"centro": [0, 0, 0], "eixos": ["x"]}), em.clone());
    conferir(&l, |p| p * DVec3::new(-1.0, 1.0, 1.0));
    assert_eq!(n, 2);
    assert!(maior <= 0.5 + 1e-5, "subiu {maior}");
    let era = pontos(&aberto(&c), &c);
    let mut no_plano = 0;
    for (p, q) in l.iter().zip(&era).filter(|x| x.1.x == 0.0) {
        assert!(p.x.abs() < 1e-6);
        no_plano += usize::from(p != q);
    }
    assert!(no_plano > 5);
    let todos = json!({"centro": [0, 0, 0], "eixos": ["x", "y", "z"]});
    let (l, n, _) = esculpida(&c, todos, em);
    assert_eq!(n, 8);
    conferir(&l, |p| p * DVec3::new(1.0, -1.0, 1.0));
    conferir(&l, |p| -p);
}

#[test]
fn a_radial_repete_em_volta_do_eixo() {
    let parede: Vec<[f64; 2]> = (0..=40).map(|k| [10.0, f64::from(k) * 0.5]).collect();
    let c = cena(torneada(&parede, 96));
    let s = json!({"centro": [0, 0, 0], "radial": {"eixo": "z", "vezes": 6}});
    let (l, n, _) = esculpida(&c, s, json!([[10, 1, 8], [9, 4, 12]]));
    assert_eq!(n % 6, 0);
    conferir(&l, |p| DQuat::from_rotation_z(TAU / 6.0) * p);
}

#[test]
fn fora_da_origem_e_com_a_vista_o_outro_lado_e_igual() {
    let c = cena(esfera([20.0, 5.0, 0.0], 10.0, 4));
    let s = json!({"simetria": {"centro": [20, 5, 0], "eixos": ["y"]}});
    let vista = json!({"queda": {"forma": {"vista": {"de": "esquerda", "fundo_mm": 4}}}});
    let mut b = aberto(&c);
    b.tracar(&pincel(3.0, 0.5, vista), &traco(json!([[28, 8, 3]]), s))
        .unwrap();
    conferir(&pontos(&b, &c), |p| DVec3::new(p.x, 10.0 - p.y, p.z));
}

#[test]
fn copia_repetida_conta_uma_vez() {
    let z = [0, 0, 0];
    let radial = |n: u32| json!({"eixo": "z", "vezes": n});
    assert_eq!(
        copias(json!({"centro": z, "eixos": ["x", "x"]})).unwrap(),
        2
    );
    let r = copias(json!({"centro": z, "eixos": ["x", "y"], "radial": radial(2)}));
    assert_eq!(r.unwrap(), 4);
    let r = copias(json!({"centro": z, "eixos": ["x"], "radial": radial(5)}));
    assert_eq!(r.unwrap(), 10);
}

#[test]
fn recusa_a_simetria_sem_sentido() {
    let z = [0, 0, 0];
    recusou(copias(json!({"centro": z})), "nem eixos nem radial");
    recusou(
        copias(json!({"centro": z, "radial": {"eixo": "x", "vezes": 65}})),
        "radial de 65",
    );
    assert!(serde_json::from_value::<Simetria>(json!({"eixos": ["x"]})).is_err());
    let s = Simetria {
        centro: [f64::NAN; 3],
        eixos: vec![],
        radial: None,
    };
    recusou(s.copias(), "centro da simetria");
    // Figura torta: do outro lado não há nada.
    let c = cena(juntar(&[esfera([10.0, 0.0, 0.0], 5.0, 4)]));
    let mut b = aberto(&c);
    let t = traco(
        json!([[15, 0, 0]]),
        json!({"simetria": {"centro": z, "eixos": ["x"]}}),
    );
    let r = b.tracar(&pincel(2.0, 0.3, json!({})), &t);
    recusou(
        r,
        "1 batidas da simetria não têm superfície a até 2 mm; a pior está a 20.00 mm",
    );
    let muitas = json!({"simetria": {"centro": [10, 0, 0], "radial": {"eixo": "z", "vezes": 64}}});
    let t = traco(json!([[15, 0, 0], [15, 0, 40]]), muitas);
    recusou(
        b.tracar(&pincel(2.0, 0.3, json!({})), &t),
        "com a simetria o traço dá",
    );
}

#[test]
fn acumulando_em_cima_do_espelho_a_copia_nao_soma_com_a_irma() {
    let c = cena(folha(80, 0.25, 0.0));
    let com = |muda: Value| {
        let mut b = aberto(&c);
        let p = pincel(2.0, 0.4, json!({"acumular": true}));
        b.tracar(&p, &traco(json!([[0, -6, 0], [0, 6, 0]]), muda))
            .unwrap()
            .maior_mm
    };
    let espelho = json!({"simetria": {"centro": [0, 0, 0], "eixos": ["x"]}});
    let (so, dois) = (com(json!({})), com(espelho));
    assert!((so - dois).abs() < 1e-6, "{so} e {dois}");
}
