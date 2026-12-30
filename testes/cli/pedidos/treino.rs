//! Item 8.33: o treino mexe numa cópia e guarda o que se digitou.

use crate::{
    pedidos::{teclado::Ajudante, treino::Treino},
    terminal::{abrir, pedido},
    testes::{boneco, comum::Pasta, diz, recusa},
    trabalho::olhar,
};
use motor::{camadas::Config, contrato::Registro, linha::Saber};
use rustyline::{Context, completion::Completer, history::MemHistory};
use std::{fs, path::Path};

#[test]
fn o_treino_some_e_o_registro_fica() {
    let p = Pasta::nova("treino");
    let (t, a) = (boneco(&p), p.em("treino.txt"));
    let mut s = Vec::new();
    let args = ["--treino", "--registro", &a, &t];
    let linhas = "em tudo: mover z=1\nfaz a cabeça maior\nem tudo ond parede < 1: mover z=1\n";
    abrir(&pedido(&args).unwrap(), linhas.as_bytes(), &mut s).unwrap();
    diz(
        &String::from_utf8(s).unwrap(),
        &["é uma cópia", "3 linha(s), 2 que não entendi", &a],
    );
    let r = fs::read_to_string(&a).unwrap();
    diz(
        &r,
        &[
            "não entendi:\n- faz a cabeça maior\n- em tudo ond parede",
            "> em tudo: mover z=1\n",
            "v00 + 1 passo(s)",
            "quis dizer:",
        ],
    );
    assert!(!Path::new(&p.em("treino.copia")).exists());
    let (tr, v) = olhar(&t).unwrap();
    assert!(v == "v00" && tr.estado.rascunho.is_none());
    recusa(Treino::novo(None, Some(&a)).map(|_| ()), "já existe");
}

#[test]
fn treina_com_o_boneco_com_versao_e_com_arquivo() {
    let p = Pasta::nova("treino-de");
    let a = p.em("b.txt");
    let mut s = Vec::new();
    let args = ["--treino", "--registro", &a];
    abrir(&pedido(&args).unwrap(), &b"nomes\n"[..], &mut s).unwrap();
    diz(
        &String::from_utf8(s).unwrap(),
        &[
            "treino com boneco",
            "braço direito",
            "camisa > gola",
            "0 que não entendi",
        ],
    );
    diz(&fs::read_to_string(&a).unwrap(), &["- nada"]);

    let t = boneco(&p);
    let c = Treino::novo(Some(&format!("{t}/v00")), Some(&p.em("c.txt"))).unwrap();
    assert!(c.alvo().ends_with("/v00") && olhar(&c.alvo()).is_ok());
    diz(&c.fim(), &["sem nenhuma linha"]);
    recusa(
        Treino::novo(None, Some(&p.em("c.txt"))).map(|_| ()),
        "já existe",
    );
    drop(c);
    let c = Treino::novo(Some(&p.em("bola.mixer")), Some(&p.em("d.txt"))).unwrap();
    assert_eq!(olhar(&c.alvo()).unwrap().1, "v00");
    drop(c);
    let r = Treino::novo(Some(&p.em("nada")), Some(&p.em("e.txt")));
    recusa(r.map(|_| ()), "não é um trabalho");
    assert!(!Path::new(&p.em("e.copia")).exists());
}

#[test]
fn a_tecla_tab_completa() {
    let a = Ajudante {
        registro: Registro::de(&Config::padrao()),
        saber: Saber {
            areas: vec!["capa".into()],
            ..Saber::default()
        },
    };
    let h = MemHistory::new();
    let tab = |t: &str| {
        let (de, l) = a.complete(t, t.len(), &Context::new(&h)).unwrap();
        let l: Vec<String> = l.into_iter().map(|p| p.replacement).collect();
        (de, l)
    };
    assert_eq!(tab("desf"), (0, vec!["desfazer ".to_owned()]));
    assert_eq!(
        tab("nom"),
        (0, vec!["nomear ".to_owned(), "nomes".to_owned()])
    );
    assert_eq!(tab("em \"ca"), (4, vec!["capa\"".to_owned()]));
    assert_eq!(tab("json em cap"), (8, vec!["\"capa\"".to_owned()]));
}
