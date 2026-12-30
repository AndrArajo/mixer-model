//! As opções da linha de comando: o que tem valor, o que não tem, e a errada, que é recusada.

use crate::{
    opcoes::{Opcoes, numeros},
    testes::recusa,
};

#[test]
fn separa_soltos_pares_e_chaves() {
    let args = [
        "a.mixer", "--lado", "300", "b.png", "--arame", "--lado", "400",
    ];
    let o = Opcoes::ler(&args, &["lado", "modo"], &["arame", "sem-grade"]).unwrap();
    assert_eq!(o.livres, ["a.mixer", "b.png"]);
    assert!(o.tem("arame") && !o.tem("sem-grade"));
    assert_eq!(o.valor("lado"), Some("400"), "vale o último");
    assert_eq!(o.valor("modo"), None);
    assert_eq!(o.numero::<usize>("lado").unwrap(), Some(400));
    assert_eq!(o.numero::<f64>("modo").unwrap(), None);
}

#[test]
fn valor_que_comeca_com_menos_nao_e_opcao() {
    let o = Opcoes::ler(&["--corte", "-y=0", "--p", "-1,-2,3"], &["corte", "p"], &[]).unwrap();
    assert_eq!(o.valor("corte"), Some("-y=0"));
    assert_eq!(o.numeros("p").unwrap(), Some([-1.0, -2.0, 3.0]));
}

#[test]
fn opcao_errada_e_recusada() {
    let ler = |args: &[&str]| Opcoes::ler(args, &["lado"], &["arame"]).map(|_| ());
    recusa(
        ler(&["--ldo", "3"]),
        "não conheço --ldo. Aceito: --lado --arame",
    );
    recusa(ler(&["--lado"]), "falta o valor de --lado");
    recusa(ler(&["--ldo=3"]), "não conheço --ldo");
    let o = Opcoes::ler(&["--lado", "grande"], &["lado"], &[]).unwrap();
    recusa(o.numero::<usize>("lado"), "--lado: grande não é um número");
    recusa(o.numeros::<3>("lado"), "--lado: esperava 3 número(s)");
}

#[test]
fn lista_de_numeros() {
    assert_eq!(numeros("1, 2.5 ,-3"), Ok([1.0, 2.5, -3.0]));
    for ruim in ["1,2", "1,2,3,4", "1,x,3", "1,,3", "nan,1,2", "inf,1,2", ""] {
        recusa(numeros::<3>(ruim), "esperava 3 número(s)");
    }
    // Um valor estragado não pode sumir e deixar a conta certa.
    recusa(numeros::<3>("1,2,x,3"), "veio 1,2,x,3");
}

#[test]
fn opcao_repetida_guarda_todas() {
    let o = Opcoes::ler(&["--v", "1", "--v", "2"], &["v"], &[]).unwrap();
    assert_eq!(o.valores("v"), ["1", "2"]);
    assert_eq!(o.valor("v"), Some("2"));
    assert!(o.valores("x").is_empty());
}

/// Item 8.45: o valor também pode vir colado, com `=`.
#[test]
fn valor_colado_com_igual() {
    let ler = |a: &'static str| Opcoes::ler(&[a], &["z", "caso"], &["arame"]);
    assert_eq!(
        ler("--z=-2,2").unwrap().numeros("z").unwrap(),
        Some([-2.0, 2.0])
    );
    assert_eq!(ler("--caso=a=b").unwrap().valor("caso"), Some("a=b"));
    assert_eq!(ler("--caso=").unwrap().valor("caso"), Some(""));
    recusa(ler("--arame=1").map(|_| ()), "--arame não leva valor");
    recusa(ler("--cor=1").map(|_| ()), "não conheço --cor. Aceito");
}
