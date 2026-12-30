//! Itens 8.32 e 8.55: o terminal da linha, com desfazer, imagem e a opção pelo número.

use crate::{
    pedidos::treino::Treino,
    terminal::{Pedido, abrir, pedido},
    testes::{boneco, comum::Pasta, diz, recusa},
    trabalho::olhar,
};
use std::path::Path;

fn digita(args: &[&str], linhas: &str) -> String {
    let mut s = Vec::new();
    abrir(&pedido(args).unwrap(), linhas.as_bytes(), &mut s).unwrap();
    String::from_utf8(s).unwrap()
}

/// Um trabalho com o boneco e os nomes dele.
fn pintado(p: &Pasta) -> String {
    let registro = p.em("x.txt");
    let t = Treino::novo(None, Some(&registro)).unwrap();
    let nome = p.em("pintado");
    std::fs::rename(t.alvo(), &nome).unwrap();
    nome
}

#[test]
fn sabe_quando_abrir() {
    let p = |a: &[&'static str]| pedido(a).map(|p| (p.alvo, p.treino));
    assert_eq!(p(&["a"]), Some((Some("a"), false)));
    assert_eq!(p(&["--treino"]), Some((None, true)));
    assert_eq!(p(&["a", "--treino"]), Some((Some("a"), true)));
    for a in [
        &[][..],
        &["a", "em tudo: mover z=1"],
        &["--json", "a"],
        &["--voar"],
    ] {
        assert_eq!(p(a), None, "{a:?}");
    }
    let mut s = Vec::new();
    let so_json = Pedido {
        alvo: Some("p.json"),
        treino: false,
        registro: None,
        autorizar: None,
    };
    recusa(abrir(&so_json, &b""[..], &mut s), "antes do pedido");
    // Entrada que não é texto é erro, e não uma linha perdida.
    let p = Pasta::nova("terminal-entrada");
    let t = boneco(&p);
    let r = abrir(&pedido(&[&t]).unwrap(), &b"onde\n\xff\xfe\n"[..], &mut s);
    recusa(r, "UTF-8");
}

#[test]
fn cada_linha_vale_na_hora() {
    let p = Pasta::nova("terminal");
    let t = boneco(&p);
    let r = digita(
        &[&t],
        "ajuda\najuda engrossar\n\nnomes\njson\nem tudo: mover z=1; escalar fator=1.1\nonde\n\
         desfazer\nonde\nrefazer\njson\nsimular em tudo: mover z=5\n\
         em tudo: mover z=1 com imagem\nimagem\nmostrar altura de peças\ninfo\n\
         json em tudo: mover z=7\njson em tudo\n3\nsair\nonde\n",
    );
    diz(
        &r,
        &[
            "Tab completa",
            "seta para cima",
            "ate (",
            "nenhuma área tem nome",
            "ainda não há linha",
            "1 mover: ",
            "2 escalar: ",
            "v00 + 2 passo(s) sem gravar",
            "\nv00\n",
            r#""fator":1.1"#,
            "só simulei: nada mudou",
            "v00 + 3 passo(s) sem gravar",
            "linha_v00_agora.png",
            "pecas[1]{altura}:",
            "1 peça(s)",
            r#""z":7"#,
            "erro: ",
            "não há opção para escolher",
            "fica o rascunho: v00 + 3 passo(s)",
        ],
    );
    assert!(Path::new(&t).join("linha_v00_agora.png").exists());
    let r = digita(
        &[&t],
        "gravar meu teste\ndesfazer\nrefazer\nrefazer\ngravar\n",
    );
    diz(
        &r,
        &[
            "recuperei o rascunho: v00 + 3 passo(s)",
            "gravei a v01, em ",
            "\nv00\n",
            "\nv01\n",
            "erro: não há",
        ],
    );
    let (tr, v) = olhar(&t).unwrap();
    assert_eq!(tr.versao(&v).unwrap().rotulo, "meu teste");
}

#[test]
fn o_rascunho_de_antes_volta_um_passo_por_vez() {
    let p = Pasta::nova("terminal-rascunho");
    let t = boneco(&p);
    digita(&[&t], "em tudo: mover z=1; mover x=1\n");
    let r = digita(&[&t], "desfazer\nrefazer\ndesfazer\ndesfazer\n");
    diz(&r, &["v00 + 1 passo(s)", "v00 + 2 passo(s)", "\nv00\n"]);
}

#[test]
fn a_opcao_se_escolhe_pelo_numero() {
    let p = Pasta::nova("terminal-opcao");
    let t = pintado(&p);
    // Serve para as duas mãos.
    let r = digita(
        &[&t],
        "em \"mão\": mover z=0.1\n9\n2\nem camisa: mover z=0.1\n1\nem tudo: voar\nmostrar \"mão\"\n1\n",
    );
    diz(
        &r,
        &[
            "  1) ",
            "  2) ",
            "escolha pelo número",
            "não há opção 9: são ",
            "em \"mão, opção 2\": mover z=0.1",
            "quis dizer:\n  1) em \"camisa\": mover z=0.1",
            "erro: ",
            "mostrar \"mão, opção 1\"",
        ],
    );
    // A recusa que tem número menor que passa.
    let r = digita(
        &[&t],
        "em \"cabeça\": engrossar ate=100\nem \"braço direito\": engrossar ate=6\n1\nem \"camisa + calça\": separar corte=plano\n",
    );
    diz(&r, &["não fiz: ", "a figura continua como estava"]);
}
