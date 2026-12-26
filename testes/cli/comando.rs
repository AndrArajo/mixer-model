//! Roda o `mixer` de verdade: o que sai na tela e o código de saída.

#[path = "../comum.rs"]
mod comum;

use comum::Pasta;
use motor::{Cena, arquivos, formas};
use std::process::Command;

fn mixer(args: &[&str]) -> (bool, String, String) {
    let s = Command::new(env!("CARGO_BIN_EXE_mixer"))
        .args(args)
        .output()
        .unwrap();
    let texto = |b: Vec<u8>| String::from_utf8(b).unwrap();
    (s.status.success(), texto(s.stdout), texto(s.stderr))
}

#[test]
fn ajuda_versao_e_comando_errado() {
    let (certo, ajuda, _) = mixer(&[]);
    assert!(certo && ajuda.contains("mixer analisar ARQUIVO"));
    assert_eq!(mixer(&["--help"]).1, ajuda);
    assert_eq!(
        mixer(&["--version"]).1.trim(),
        concat!("mixer ", env!("CARGO_PKG_VERSION"))
    );
    let (certo, saida, erro) = mixer(&["voar"]);
    assert!(!certo && saida.is_empty() && erro.starts_with("erro: não conheço esse comando"));
}

#[test]
fn cada_comando_chega_no_lugar_certo() {
    for (comando, diz) in [
        ("pre-analisar", "uso: mixer pre-analisar"),
        ("analisar", "uso: mixer analisar"),
        ("rugosidade", "uso: mixer rugosidade"),
        ("frestas", "uso: mixer frestas"),
        ("secao", "uso: mixer secao"),
        ("degrau", "uso: mixer degrau"),
        ("regiao", "uso: mixer regiao"),
        ("render", "uso: mixer render"),
        ("montar", "uso: mixer montar"),
        ("ponto", "uso: mixer ponto"),
        ("regua", "uso: mixer regua"),
    ] {
        let (certo, _, erro) = mixer(&[comando]);
        assert!(!certo && erro.contains(diz), "{comando}: {erro}");
    }
}

#[test]
fn importar_info_e_casos() {
    let p = Pasta::nova("comando");
    let mut m = formas::cubo(20.0);
    m.posicoes.iter_mut().for_each(|p| p[2] *= 2.0);
    let (a, b) = (p.em("a.stl"), p.em("b.mixer"));
    arquivos::gravar(&Cena::de("x", m), a.as_ref()).unwrap();
    // Com o Y para cima, a peça de 40 mm de altura deita.
    let (certo, saida, _) = mixer(&["importar", &a, &b, "--cima", "y"]);
    assert!(certo && saida.contains("20.0 × 40.0 × 20.0 mm"), "{saida}");
    assert!(
        mixer(&["info", &a, "--cima", "z"])
            .1
            .contains("20.0 × 20.0 × 40.0 mm")
    );
    assert!(mixer(&["info", &b]).1.contains("20.0 × 40.0 × 20.0 mm"));
    assert!(
        mixer(&["casos", &p.em("")])
            .1
            .contains("0 casos nesta máquina")
    );
    let s = Command::new(env!("CARGO_BIN_EXE_mixer"))
        .arg("casos")
        .current_dir(&p.0)
        .output()
        .unwrap();
    assert!(s.status.success());
}
