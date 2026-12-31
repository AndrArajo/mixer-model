//! Item 8.46: o comando `conferir-projeto`, com o veredito, o arquivo e os erros dele.

use crate::{
    projeto::conferir,
    saida::Falha,
    testes::{
        comum::{Pasta, diz},
        curta, gravar, recusa,
    },
};
use motor::{Cena, formas};
use serde_json::{Value, json};
use std::fs;

#[test]
fn projeto_inteiro_num_comando_so() {
    let p = Pasta::nova("projeto-cli");
    gravar(
        &p,
        "peca.stl",
        &Cena::de("peca", formas::caixa(20.0, 20.0, 10.0)),
    );
    let arq = p.em("projeto.json");
    let com = |v: Value| fs::write(&arq, v.to_string()).unwrap();
    com(json!({"formato": 1, "perfil": "fdm", "pecas": {"base": {"stl": "peca.stl"}}}));
    let saida = p.em("r.json");
    let t = conferir(&[&arq, "--json", &saida]).unwrap();
    diz(
        &t,
        &["passa: 1 peça(s), 0 encaixe(s)", "avisa: sem contraparte"],
    );
    curta(&t);
    let v: Value = serde_json::from_slice(&fs::read(&saida).unwrap()).unwrap();
    assert!(v["passa"] == true && v["pecas"][0]["nome"] == "base");
    // Ao lado do projeto não nasce nada além do que se pediu.
    assert_eq!(fs::read_dir(p.em("")).unwrap().count(), 3);

    // A mesma peça como zona livre dela: não passa, e o código é 1, não 2.
    com(
        json!({"formato": 1, "perfil": "fdm", "pecas": {"base": {"stl": "peca.stl"}},
               "zonas_livres": {"vaga": {"stl": "peca.stl"}}}),
    );
    let Err(Falha::Nao(t)) = conferir(&[&arq]) else {
        panic!("devia não passar");
    };
    diz(
        &t,
        &["NÃO passa", "impede: base × vaga: invade a zona livre vaga"],
    );

    recusa(conferir(&[]), "uso");
    recusa(
        conferir(&[&arq, "--json", &arq]),
        "é o próprio arquivo do projeto",
    );
    com(json!({"formato": 1, "pecas": {"base": {"stl": "sumiu.stl"}}}));
    assert!(matches!(conferir(&[&arq]), Err(Falha::Erro(_))));
    recusa(conferir(&[&p.em("nada.json")]), "nada.json");
}
