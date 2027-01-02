//! Item 8.46: o comando `conferir-projeto`, com o veredito, o arquivo e os erros dele.

use crate::{
    linha::linha,
    projeto::conferir,
    saida::Falha,
    testes::{
        comum::{Pasta, diz},
        curta, gravar, recusa,
    },
    trabalho::novo,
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

/// A peça vem do trabalho: a resposta diz a versão usada, e o problema diz de que peça é.
#[test]
fn a_peca_do_trabalho_diz_de_que_versao_veio() {
    let p = Pasta::nova("projeto-lido");
    let t = p.em("z");
    novo(&["--nome", &t, "--perfil", "fdm"], None).unwrap();
    let faz = |l: &str| linha(&[&t, l]).unwrap();
    faz("construir peca=base forma=cilindro diametro=30 altura=10");
    let arq = p.em("projeto.json");
    let v = json!({"formato": 1, "perfil": "fdm", "pecas": {"apoio": {"trabalho": "z", "peca": "base"}}});
    fs::write(&arq, v.to_string()).unwrap();
    let deu = conferir(&[&arq]).unwrap();
    let lida = |deu: &str| {
        let l = deu.lines().find(|l| l.starts_with("lido: "));
        l.unwrap_or_else(|| panic!("não disse o que leu: {deu}"))
            .to_owned()
    };
    let l = lida(&deu);
    assert!(l.contains("apoio de ") && l.contains("v01"), "{l}");

    // A versão nova do trabalho é a que se confere, e o motivo vem com o nome do projeto.
    faz("construir peca=base parte=furo forma=furo diametro=10");
    let v = json!({"formato": 1, "perfil": "fdm", "pecas": {"apoio": {"trabalho": "z", "peca": "base"}},
                   "zonas_livres": {"vaga": {"trabalho": "z", "peca": "base"}}});
    fs::write(&arq, v.to_string()).unwrap();
    let Err(Falha::Nao(deu)) = conferir(&[&arq]) else {
        panic!("devia não passar");
    };
    diz(&deu, &["NÃO passa", "impede: apoio × vaga: "]);
    assert!(lida(&deu).contains("v02"), "{deu}");
}
