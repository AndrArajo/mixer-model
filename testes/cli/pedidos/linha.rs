//! Itens 8.19, 8.21, 8.55 e 8.57 pela linha de comando.

use crate::{
    linha::linha,
    sessao::sessao,
    testes::{boneco, comum::Pasta, curta, diz, recusa},
    trabalho::{desfazer, olhar},
};
use std::path::Path;

#[test]
fn faz_e_grava_uma_versao() {
    let p = Pasta::nova("linha-faz");
    let t = boneco(&p);
    let r = linha(&[
        &t,
        "em bola 0,0,20 raio 4: mover z=0.1 + 0.2; em tudo: escalar fator=1.1",
        "--rotulo",
        "dois",
    ])
    .unwrap();
    curta(&r);
    diz(
        &r,
        &[
            "z=0.3 (0.1 + 0.2)",
            "1 mover: ",
            "2 escalar: ",
            "v00 → v01, em ",
        ],
    );
    let (tr, v) = olhar(&t).unwrap();
    assert_eq!(
        (v.as_str(), tr.versao(&v).unwrap().rotulo.as_str()),
        ("v01", "dois")
    );
    // O mesmo a partir do JSON.
    let j = r#"{"pedido": "mover", "em": "tudo", "z": 1}"#;
    diz(&linha(&[&t, j]).unwrap(), &["mover: z 1 mm", "v01 → v02"]);
    let a = p.com("p.json", j);
    diz(
        &linha(&[&t, a.to_str().unwrap(), "--simular"]).unwrap(),
        &["risco: ", "só simulei", "segue a v02"],
    );
    desfazer(&[&t]).unwrap();
    let r = linha(&[&t, "simular em tudo: mover z=2 com imagem"]).unwrap();
    diz(
        &r,
        &[
            "risco: ",
            "nenhuma versão criada",
            "imagem ",
            "linha_v01_simulada.png",
        ],
    );
    let destino = p.em("x.png");
    let r = linha(&[&t, "em tudo: mover z=2", "--imagem", &destino]).unwrap();
    diz(&r, &["v01 → v03", &destino]);
    assert!(Path::new(&destino).exists());
}

#[test]
fn a_recusa_nao_muda_nada() {
    let p = Pasta::nova("linha-recusa");
    let t = boneco(&p);
    let e = linha(&[
        &t,
        "em bola 0,0,20 raio 4: mover z=0.1 + 0.1; em bola 90,0,0 raio 1: mover z=1",
    ])
    .unwrap_err()
    .to_string();
    curta(&e);
    diz(
        &e,
        &[
            "não fiz: passo 2 (mover)",
            "opções:",
            "a figura continua como estava: v00",
            "li antes: z=0.2 (0.1 + 0.1)",
        ],
    );
    recusa(linha(&[&t, "mover z=1"]), "em");
    recusa(linha(&[&t, "em", "tudo:", "alisar"]), "entre aspas simples");
    recusa(linha(&[&t]), "uso: mixer linha");
    recusa(linha(&["--json"]), "uso: mixer linha");
    recusa(linha(&[&t, "em tudo: engrossar ate=1,2"]), "ate=1.2");
    recusa(
        linha(&[&t, "faz o nariz maior"]),
        "não conheço a operação faz",
    );
    // Palavra errada: o erro já traz a linha certa.
    recusa(
        linha(&[&t, "em tudo ond parede < 9: mover z=1"]),
        "quis dizer: em tudo onde parede < 9: mover z=1",
    );
    recusa(
        linha(&[&t, "mostrar parede de partez"]),
        "quis dizer: mostrar parede de partes",
    );
    let r = linha(&[&t, "consertar seguros"]).unwrap();
    diz(&r, &["nada mudou, segue a v00"]);
    diz(&linha(&[&t, "separar"]).unwrap(), &["corte"]);
    assert_eq!(olhar(&t).unwrap().1, "v00");
}

#[test]
fn mostra_o_json_e_a_escrita() {
    let texto = "em \"capa\": engrossar ate=1.6";
    let json = r#"{"ate":1.6,"em":"capa","pedido":"engrossar"}"#;
    let v: serde_json::Value = serde_json::from_str(&linha(&["--json", texto]).unwrap()).unwrap();
    assert_eq!(v, serde_json::from_str::<serde_json::Value>(json).unwrap());
    assert_eq!(linha(&["--escrita", json]).unwrap(), texto);
}

#[test]
fn na_sessao_tambem() {
    let p = Pasta::nova("linha-sessao");
    let t = boneco(&p);
    let mut saida = Vec::new();
    let entrada = "linha em tudo: mover z=1; escalar fator=1.1\nlinha em tudo: mover z=1 com imagem\n\
                   linha em bola 90,0,0 raio 1: mover z=1\nlinha separar\ngravar\nsair\n";
    sessao(&[&t], entrada.as_bytes(), &mut saida).unwrap();
    let s = String::from_utf8(saida).unwrap();
    diz(
        &s,
        &[
            "1 mover: ",
            "2 escalar: ",
            "não faz imagem",
            "não fiz: ",
            "v01",
        ],
    );
}

#[test]
fn a_pergunta_so_responde() {
    let p = Pasta::nova("linha-mostrar");
    let t = boneco(&p);
    let r = linha(&[&t, "mostrar peca, altura de peças"]).unwrap();
    curta(&r);
    diz(&r, &["pecas[1]{peca,altura}:", "altura em mm"]);
    let j = r#"{"mostrar": ["versao", "atual"], "de": "versoes"}"#;
    diz(
        &linha(&[&t, j]).unwrap(),
        &["versoes[1]{versao,atual}:", "v00,sim"],
    );
    assert_eq!(olhar(&t).unwrap().1, "v00");
    recusa(
        linha(&[&t, "mostrar peças", "--imagem", "x.png"]),
        "só responde",
    );
    recusa(linha(&[&t, "mostrar cor de peças"]), "não conheço cor");
    let texto = "mostrar nome de partes até 3";
    let v = linha(&["--json", texto]).unwrap();
    assert_eq!(linha(&["--escrita", &v]).unwrap(), texto);

    let mut saida = Vec::new();
    let entrada = "linha em tudo: escalar fator=2\nlinha mostrar altura de peças\nsair\n";
    sessao(&[&t], entrada.as_bytes(), &mut saida).unwrap();
    diz(&String::from_utf8(saida).unwrap(), &["pecas[1]{altura}:"]);
}
