//! Passos 8.7 a 8.9 pela linha de comando.

use crate::{
    pedir::Partida,
    problemas::{consertar, contar},
    testes::{boneco_de, comum::Pasta, curta, diz, problemas, recusa},
    trabalho::olhar,
};
use motor::{
    Cena,
    consertar::Conserto,
    formas,
    imprimir::Achado,
    plugin::Autorizacao,
    problemas::{Lista, Problema},
};
use serde_json::{Value, json};
use std::fs;

/// Uma bola com um furo no alto e um ponto solto.
fn furada(p: &Pasta) -> String {
    let mut m = formas::esfera([0.0, 0.0, 9.5], 10.0, 4);
    for q in &mut m.posicoes {
        q[2] = q[2].max(0.0);
    }
    let alto = (0..m.triangulos.len()).find(|&f| m.cantos(f).iter().all(|c| c[2] > 18.0));
    m.triangulos.remove(alto.unwrap());
    m.posicoes.push([0.0, 0.0, 9.0]);
    boneco_de(p, &Cena::de("Figura", m))
}

#[test]
fn lista_conserta_e_a_lista_encolhe() {
    let p = Pasta::nova("pr-lista");
    let t = furada(&p);
    let r = problemas(&[&t]).unwrap();
    curta(&r);
    diz(
        &r,
        &[
            "v00: ",
            "P1 impede · Figura: furo de ",
            "→ reparar_furos",
            "seguros",
        ],
    );
    let um = problemas(&[&t, "p1"]).unwrap();
    curta(&um);
    diz(
        &um,
        &[
            "medida: ",
            " mm, limite 0 mm (regra furos)",
            "área: {\"centro\"",
            "causa provável: faces apagadas",
            "o motor conserta sozinho",
        ],
    );
    let json = p.em("l.json");
    problemas(&[&t, "--json", &json, "--tudo"]).unwrap();
    let v: Value = serde_json::from_slice(&fs::read(&json).unwrap()).unwrap();
    let item = &v["itens"][0];
    assert_eq!(item["conserto"]["op"], "reparar_furos");
    // Os mesmos campos que todo motivo vai ter: o código não muda, e o P1 é desta figura.
    assert_eq!(
        (&item["id"], &item["codigo"]),
        (&json!("P1"), &json!("furos"))
    );
    assert!(item["valor"].is_number() && item["limite"].is_number());
    assert!(item["onde"].is_array() && item["texto"].is_string());

    let r = consertar(&[&t, "seguros", "--simular"]).unwrap();
    diz(&r, &["2 consertado(s): P1, ", "só simulei", "segue a v00"]);
    assert_eq!(olhar(&t).unwrap().1, "v00");
    let r = consertar(&[&t, "P1"]).unwrap();
    curta(&r);
    diz(&r, &["1 consertado(s): P1", "v00 → v01"]);
    let r = problemas(&[&t]).unwrap();
    assert!(!r.contains("P1 "), "{r}");
    recusa(consertar(&[&t, "P1"]), "P1 não existe mais na v01");
    // A análise da versão nova já ficou pronta.
    let a = p.0.join("boneco/analise/v01/analise_fdm.json");
    let quando = fs::metadata(&a).unwrap().modified().unwrap();
    problemas(&[&t]).unwrap();
    assert_eq!(fs::metadata(&a).unwrap().modified().unwrap(), quando);
    let r = consertar(&[&t, "seguros", "--rotulo", "limpa"]).unwrap();
    diz(&r, &["v01 → v02"]);
    let (t2, v) = olhar(&t).unwrap();
    assert_eq!(t2.versao(&v).unwrap().rotulo, "limpa");
    let r = consertar(&[&t, "seguros"]).unwrap();
    diz(&r, &["nada mudou, segue a v02"]);
}

#[test]
fn sem_problema_e_uso_errado() {
    let p = Pasta::nova("pr-boa");
    let t = boneco_de(&p, &Cena::de("Figura", formas::caixa(30.0, 30.0, 10.0)));
    assert_eq!(
        problemas(&[&t]).unwrap(),
        "v00: nenhum problema com o perfil fdm"
    );
    recusa(problemas(&[&t, "P1"]), "não há problema nenhum na v00");
    recusa(problemas(&[]), "uso: mixer problemas");
    recusa(consertar(&[]), "uso: mixer consertar");
    recusa(consertar(&[&t]), "uso: mixer consertar");
}

/// Muita coisa de uma vez continua cabendo na tela, e cada grupo é dito.
#[test]
fn o_resumo_do_conserto_cabe_na_tela() {
    let p = Pasta::nova("pr-resumo");
    let t = boneco_de(&p, &Cena::de("Figura", formas::caixa(30.0, 30.0, 10.0)));
    let (t, versao) = olhar(&t).unwrap();
    let partida = Partida::de(&t, &versao, None, Autorizacao::default()).unwrap();
    let (relatorio, limpa) = partida.lista().unwrap();
    let novo = |n: usize, conserto: Option<Value>, seguro| Problema {
        codigo: format!("P{n}"),
        achado: Achado {
            peca: "Figura".into(),
            problema: "parede fina".into(),
            como: "engrossar".into(),
            conserto,
            seguro,
            ..Default::default()
        },
    };
    let op = || Some(json!({"op": "engrossar"}));
    let l = |de: usize, ate: usize| (de..=ate).map(|n| novo(n, op(), true)).collect::<Vec<_>>();
    let mut c = Conserto {
        feitos: l(1, 2),
        parte: l(3, 3),
        recusados: l(4, 7).into_iter().map(|p| (p, "afinou".into())).collect(),
        novos: l(8, 8),
        faltou_tentar: l(9, 9),
        lista: Lista {
            itens: [l(4, 7), vec![novo(10, op(), false), novo(11, None, false)]].concat(),
            ..limpa.clone()
        },
        relatorio,
        medidas: 3,
        passos: vec![],
    };
    let r = contar(&c, "boneco");
    assert!(r.len() <= 9, "{r:?}");
    diz(
        &r.join("\n"),
        &[
            "2 consertado(s): P1, P2 (medi de novo 3 vez(es))",
            "diminuíram, mas continuam: P3",
            "não deu P5: afinou",
            "e mais 2 que não deram",
            "no lugar, só avisa: P8 avisa",
            "parei no limite de medições, faltou tentar: P9. Peça de novo",
            "sobra: 0 impede(m) e 6 avisa(m)",
            "você decide: consertar boneco P10 (engrossar)",
        ],
    );
    c.faltou_tentar.clear();
    diz(
        &contar(&c, "boneco").join("\n"),
        &["só você resolve: engrossar"],
    );
    c.lista = limpa;
    assert_eq!(
        contar(&c, "boneco").last().unwrap(),
        "não sobrou problema nenhum"
    );
}
