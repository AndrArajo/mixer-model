//! Passo 8.7: cada problema com código, área, medida, causa e conserto, e o código que não
//! muda de uma versão para a outra.

use crate::{
    comum::{Pasta, blocos, recusou},
    entre::em,
};
use motor::{
    Cena, Malha,
    analise::analisar,
    camadas::Config,
    formas,
    imprimir::{Achado, diagnosticar},
    problemas::Lista,
    regras::unidade,
};
use serde_json::json;

pub fn achados(c: &Cena) -> Vec<Achado> {
    let r = analisar(c, "fdm").unwrap().0;
    diagnosticar(&r, &Config::padrao().perfil("fdm").unwrap(), usize::MAX)
}

/// Uma bola na mesa com um furo no alto, um farelo dentro da altura dela e um ponto solto.
pub fn estragada() -> Malha {
    let mut m = formas::esfera([0.0, 0.0, 14.0], 15.0, 4);
    for p in &mut m.posicoes {
        p[2] = p[2].max(0.0);
    }
    let alto = |m: &Malha, f: usize| m.cantos(f).iter().map(|c| c[2]).fold(0.0, f64::max);
    let f = (0..m.triangulos.len()).max_by(|&a, &b| alto(&m, a).total_cmp(&alto(&m, b)));
    m.triangulos.remove(f.unwrap());
    let farelo = em(formas::cubo(0.2), [20.0, 0.0, 5.0]);
    let mut m = formas::juntar(&[m, farelo]);
    m.posicoes.push([3.0, 3.0, 14.0]);
    m
}

fn um(regra: &str, centro: Option<[f64; 3]>, valor: f64) -> Achado {
    Achado {
        peca: "Figura".into(),
        regra: regra.into(),
        problema: format!("{regra} {valor}"),
        centro,
        raio_mm: centro.map(|_| 1.0),
        valor: Some(valor),
        limite: Some(0.0),
        impede: true,
        ..Achado::default()
    }
}

#[test]
fn cada_problema_vem_pronto_para_consertar() {
    let l = achados(&Cena::de("Figura", estragada()));
    let de = |r: &str| {
        l.iter()
            .find(|a| a.regra == r)
            .unwrap_or_else(|| panic!("falta {r}"))
    };
    let f = de("furos");
    assert!(f.impede && f.seguro && f.centro.unwrap()[2] > 25.0);
    assert_eq!((f.unidade.as_str(), f.limite), ("mm", Some(0.0)));
    assert!(f.valor.unwrap() > 1.0 && f.raio_mm.unwrap() >= 1.0);
    assert!(f.causa.contains("faces apagadas"));
    assert_eq!(f.conserto.as_ref().unwrap()["op"], "reparar_furos");
    assert!(de("farelos").seguro && de("vertices_soltos").seguro);
    assert_eq!(
        de("vertices_soltos").conserto.as_ref().unwrap()["op"],
        "limpar"
    );
    // Todo problema tem causa e o que fazer.
    for a in &l {
        assert!(!a.causa.is_empty() && !a.como.is_empty(), "{a:?}");
    }
    // O que muda a figura à vista não vai sem perguntar.
    let chapa = blocos([-15, -15, 0], [15, 15, 25], &|[x, y, z]| {
        z < 10 || (x == 0 && y.abs() < 10)
    });
    let l = achados(&Cena::de("Figura", chapa));
    let a = l.iter().find(|a| a.regra == "paredes_finas").unwrap();
    assert!(!a.seguro && a.conserto.is_some() && a.valor.unwrap() < 1.2);
    // Uma tampa inteira que falta pode ser uma abertura de propósito.
    let mut copo = formas::cubo(20.0);
    copo.triangulos.truncate(copo.triangulos.len() - 2);
    let l = achados(&Cena::de("Copo", copo));
    assert!(!l.iter().find(|a| a.regra == "furos").unwrap().seguro);
    // A casca do avesso tem conserto próprio.
    let mut m = formas::cubo(20.0);
    m.triangulos.iter_mut().for_each(|t| t.swap(0, 1));
    let l = achados(&Cena::de("Figura", m));
    let a = l.iter().find(|a| a.regra == "avesso").unwrap();
    assert!(a.seguro && a.conserto.as_ref().unwrap()["op"] == "normais");
    assert_eq!(
        ["a_mm2", "a_mm3", "a_mm", "a_pct", "massa_g", "furos"].map(unidade),
        ["mm²", "mm³", "mm", "%", "g", ""]
    );
}

#[test]
fn o_codigo_continua_o_mesmo_e_nunca_e_reusado() {
    let a = um("furos", Some([0.0, 0.0, 10.0]), 5.0);
    let b = um("furos", Some([30.0, 0.0, 10.0]), 4.0);
    let c = um("tomba", None, 1.0);
    let l = Lista::default().seguinte("v00", "fdm", vec![a.clone(), b.clone(), c.clone()]);
    let codigos = |l: &Lista| -> Vec<String> { l.itens.iter().map(|p| p.codigo.clone()).collect() };
    assert_eq!(codigos(&l), ["P1", "P2", "P3"]);
    // Outra ordem, um pouco para o lado, e um que não havia.
    let perto = um("furos", Some([30.5, 0.0, 10.0]), 4.0);
    let novo = um("furos", Some([0.0, 0.0, 40.0]), 2.0);
    let m = l.seguinte("v01", "fdm", vec![c.clone(), perto, novo]);
    assert_eq!(codigos(&m), ["P3", "P2", "P4"]);
    recusou(m.achar("P1"), "P1 não existe mais na v01");
    assert_eq!(m.achar(" p2 ").unwrap().codigo, "P2");
    recusou(m.achar("P9"), "não conheço P9. Existem: P3, P2, P4");
    recusou(m.achar("X"), "não é código de problema. É como P");
    recusou(
        Lista::default().seguinte("v02", "fdm", vec![]).achar("P1"),
        "não há problema nenhum na v02",
    );
    // O P1 voltou no mesmo lugar depois de sumir: é outro problema, com outro código.
    assert_eq!(codigos(&m.seguinte("v02", "fdm", vec![a.clone()])), ["P5"]);
    // De outra peça ou de outra regra nunca é o mesmo.
    let outra = Achado {
        peca: "Base".into(),
        ..a.clone()
    };
    assert_eq!(codigos(&l.seguinte("v01", "fdm", vec![outra])), ["P4"]);
    assert_eq!(l.contar(), (3, 0));

    let p = Pasta::nova("lista-problemas");
    assert_eq!(Lista::ler(&p.0).unwrap(), Lista::default());
    m.gravar(&p.0).unwrap();
    assert_eq!(Lista::ler(&p.0).unwrap(), m);
    p.com("problemas.json", "{");
    assert!(Lista::ler(&p.0).is_err());
}

#[test]
fn sabe_o_que_e_novo_e_o_que_melhorou() {
    let a = um("furos", Some([0.0, 0.0, 10.0]), 5.0);
    let l = Lista::default().seguinte("v00", "fdm", vec![a.clone()]);
    let com = |valor: f64, x: f64| {
        let a = um("furos", Some([x, 0.0, 10.0]), valor);
        l.seguinte("v00", "fdm", vec![a])
    };
    let p1 = &l.itens[0];
    let menor = com(2.0, 0.0);
    assert!(menor.novos(&l).is_empty() && menor.melhorou(p1));
    let igual = com(5.1, 0.0);
    assert!(
        igual.novos(&l).is_empty() && !igual.melhorou(p1),
        "é só arredondamento"
    );
    let pior = com(9.0, 0.0);
    assert_eq!(pior.novos(&l).len(), 1);
    let longe = com(1.0, 50.0);
    assert!(longe.novos(&l).len() == 1 && longe.melhorou(p1));
    // Dois pedaços do mesmo furo: o segundo código é novo, o problema não.
    let dois = [0.2, 0.8].map(|x| um("furos", Some([x, 0.0, 10.0]), 1.0));
    let dois = l.seguinte("v00", "fdm", dois.to_vec());
    assert!(dois.itens.len() == 2 && dois.novos(&l).is_empty());
    // A lista vai e volta em JSON com tudo o que cada problema tem.
    let v = json!(l);
    assert_eq!(v["itens"][0]["id"], "P1");
    assert_eq!(v["itens"][0]["codigo"], "furos");
    assert_eq!(serde_json::from_value::<Lista>(v).unwrap(), l);
}
