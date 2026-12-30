//! Item 8.72: vários valores numa linha só, e o `escolher`.

use crate::{
    linha::linha,
    sessao::sessao,
    terminal::{abrir, pedido},
    testes::{boneco, comum::Pasta, crescer, diz, recusa},
    trabalho::olhar,
};
use std::path::Path;

#[test]
fn ensaia_cada_valor_e_escolhe_um() {
    let p = Pasta::nova("variar");
    let t = boneco(&p);
    recusa(linha(&[&t, "escolher 1"]), "não há opção guardada");
    let l = "em tudo: mover z={1 | 2 | 0}";
    recusa(linha(&[&t, l]), "só com `simular`");
    let r = linha(&[&t, &format!("simular {l} com imagem")]).unwrap();
    diz(
        &r,
        &[
            "1) 1: ",
            "2) 2: ",
            "3) 0: não passou",
            "opcoes.png",
            "escolher 2",
        ],
    );
    assert!(Path::new(&t).join("opcoes.png").exists());
    assert_eq!(olhar(&t).unwrap().1, "v00");
    recusa(linha(&[&t, "escolher 7"]), "não há opção 7");
    diz(&linha(&[&t, "escolher 2"]).unwrap(), &["v00 → v01"]);
    // As opções eram de outra figura.
    recusa(linha(&[&t, "escolher 1"]), "ensaie de novo");
    let a = p.em("x.png");
    let l = r#"{"opcoes": [{"simular": true, "pedido": "mover", "em": "tudo", "z": 1}]}"#;
    diz(&linha(&[&t, l, "--imagem", &a]).unwrap(), &["1) ", "x.png"]);
    let muitas = format!(r#"{{"opcoes": [{}]}}"#, vec!["{}"; 13].join(","));
    recusa(linha(&[&t, &muitas]), "cabem 12");
}

#[test]
fn no_terminal_o_numero_escolhe() {
    let p = Pasta::nova("variar-terminal");
    let t = boneco(&p);
    crescer(&t, 1.1);
    let mut s = Vec::new();
    let l = "simular em tudo: mover z={1 | 2}\n2\ndesfazer\nsimular em tudo: mover z={1 | 2}\n\
             escolher 1\ndesfazer\nonde\nescolher 2\nescolher 9\n";
    abrir(&pedido(&[&t]).unwrap(), l.as_bytes(), &mut s).unwrap();
    diz(
        &String::from_utf8(s).unwrap(),
        &[
            "2) 2: ",
            "em tudo: mover z=2\n",
            "em tudo: mover z=1\n",
            "v01 + 1 passo(s)",
        ],
    );
    let mut s = Vec::new();
    let l = "linha simular em tudo: mover z={1 | 2}\nlinha escolher 2\nsair\n";
    let p = Pasta::nova("variar-sessao");
    let t = boneco(&p);
    sessao(&[&t], l.as_bytes(), &mut s).unwrap();
    diz(
        &String::from_utf8(s).unwrap(),
        &["1) 1: ", "v00 + 1 passo(s)"],
    );
}
