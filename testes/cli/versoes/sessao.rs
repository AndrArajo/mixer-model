//! `ensaiar` e `sessao` pela linha de comando.

use super::trabalho::{TOPO, inchar_topo};
use crate::{
    sessao::{ensaiar, sessao},
    testes::{agulha, boneco, boneco_de, comum::Pasta, curta, diz, recusa},
    trabalho::{corrigir, descartar, olhar},
};
use serde_json::json;
use std::path::Path;

#[test]
fn ensaiar_compara_opcoes_sem_criar_versao() {
    let p = Pasta::nova("t-ensaiar");
    let t = boneco_de(&p, &agulha(10.0));
    let plano = p.com("p.json", inchar_topo(1.1));
    let plano = plano.to_str().unwrap();
    let outro = p.com("q.json", r#"{"op": "escalar", "fator": 2}"#);
    let img = p.em("e.png");
    let r = ensaiar(&[
        &t,
        plano,
        "--variar",
        "escalar.fator=1.05,1.1,9",
        "--mais",
        outro.to_str().unwrap(),
        "--imagem",
        &img,
    ])
    .unwrap();
    curta(&r);
    diz(
        &r,
        &[
            "A escalar.fator=1.05: aceita: ",
            "B escalar.fator=1.1: aceita: ",
            "C escalar.fator=9: recusada: ",
            "D ",
            "não começou: ",
            "nenhuma versão criada, segue a v00",
        ],
    );
    assert!(Path::new(&img).exists());
    assert_eq!(olhar(&t).unwrap().0.versoes().count(), 1);
    // A opção escolhida já está escrita, é só usar.
    let b = Path::new(&t).join("ensaios/001/B.json");
    diz(
        &corrigir(&[&t, b.to_str().unwrap()]).unwrap(),
        &["v00 → v01"],
    );
    let r = ensaiar(&[
        &t,
        r#"{"op":"escalar","fator":1.1,"zona":"tudo"}"#,
        "--variar",
        "escalar.fator=1.01,1.02",
        "--variar",
        "escalar.zona=tudo",
    ]);
    diz(
        &r.unwrap(),
        &[
            "A escalar.fator=1.01 escalar.zona=tudo: aceita",
            "ensaios/002",
        ],
    );
    recusa(
        ensaiar(&[&t, plano, "--variar", "escalar.fator=1,2,3,4,5,6,7"]),
        "são 7 opções; cabem 6",
    );
    recusa(
        ensaiar(&[&t, plano, "--variar", "escalar.cor=1"]),
        "não achei escalar.cor no plano",
    );
    recusa(
        ensaiar(&[&t, plano, "--variar", "escalar=1"]),
        "não achei escalar no plano",
    );
    recusa(
        ensaiar(&[&t, plano, "--variar", "x"]),
        "--variar é op.campo=v1,v2",
    );
    recusa(ensaiar(&[&t]), "uso: mixer ensaiar");
}

#[test]
fn sessao_recebe_varios_comandos() {
    let p = Pasta::nova("t-sessao");
    let t = boneco(&p);
    let bom = json!({"zona": "tudo", "operacoes": [{"op": "escalar", "fator": 1.1}]});
    let roda = |comandos: &str| {
        let mut s = Vec::new();
        sessao(&[&t], comandos.as_bytes(), &mut s).unwrap();
        String::from_utf8(s).unwrap()
    };
    let r = roda(&format!(
        "info\n\ncorrigir {bom}\ncorrigir {}\ncorrigir {{\ndesfazer\nrefazer\nonde\nvoar\najuda\n",
        json!({"zona": serde_json::from_str::<serde_json::Value>(TOPO).unwrap(), "operacoes": [{"op": "escalar", "fator": 1.1}]})
    ));
    diz(
        &r,
        &[
            "1 peça(s), 5120 triângulos, de Z = 0.0 a 20.0 mm",
            "veredito: aceita",
            "v00 + 1 passo(s) sem gravar",
            "veredito: recusada",
            "erro: JSON errado",
            "erro: não conheço voar",
            "gravar [rótulo]",
            "fica o rascunho: ",
        ],
    );
    recusa(
        corrigir(&[&t, &bom.to_string()]),
        "há um rascunho de 1 passo(s)",
    );
    let r = roda(&format!("corrigir {bom}\ngravar dois passos\nsair\ninfo\n"));
    diz(&r, &["recuperei o rascunho: v00 + 1 passo(s)", "\nv01\n"]);
    assert!(!r.contains("peça(s)"), "nada depois do sair");
    assert_eq!(
        olhar(&t).unwrap().0.versao("v01").unwrap().rotulo,
        "dois passos"
    );
    roda(&format!("corrigir {bom}\n"));
    assert_eq!(
        descartar(&[&t, "rascunho"]).unwrap(),
        "rascunho apagado: 1 passo(s)"
    );
}
