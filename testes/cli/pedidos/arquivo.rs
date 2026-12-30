//! Itens 8.22, 8.26, 8.31 e 8.81: o comando `figura` e as ordens dele no terminal.

use crate::{
    arquivo::figura,
    entrega::exportar,
    linha::linha,
    testes::{boneco_de, comum::Pasta, diz, recusa},
    trabalho::olhar,
};
use motor::{Cena, formas};
use std::fs;

#[test]
fn do_comeco_ao_arquivo_entregue() {
    let p = Pasta::nova("cli-figura");
    let t = boneco_de(
        &p,
        &Cena::de("Figura", formas::esfera([0.0, 0.0, 14.8], 15.0, 4)),
    );
    let arquivo = std::path::Path::new(&t).join("figura.txt");
    recusa(figura(&[]), "uso: mixer figura");
    recusa(figura(&[&t]), "--novo");
    diz(
        &figura(&[&t, "--novo"]).unwrap(),
        &["pronto para você mudar"],
    );
    recusa(figura(&[&t, "--novo"]), "já existe");
    // O começo que o motor escreve se lê, e já serve para comparar.
    let r = figura(&[&t]).unwrap_or_else(|e| e.to_string());
    diz(&r, &["regra(s)"]);

    let texto = "medidas:\n  final = 40, medida, confirmada\n\
                 regras:\n  altura = final\n  furos = 0\n\
                 entrega:\n  arquivos stl\n  bico 0.4\n  conferir problemas, medidas, montagem\n";
    fs::write(&arquivo, texto).unwrap();
    diz(
        &figura(&[&t, "--completo"]).unwrap(),
        &["altura = final em tudo", "bico 0.4 mm"],
    );
    let e = figura(&[&t]).unwrap_err().to_string();
    diz(
        &e,
        &[
            "falta: altura = 40 mm (final) em tudo",
            "1 de 2 regra(s) passam",
            "--fazer",
        ],
    );
    recusa(linha(&[&t, "conferir figura"]), "altura = 40 mm");
    recusa(exportar(&[&t]), "figura.txt: falta: altura");

    let r = figura(&[&t, "--fazer"]).unwrap_or_else(|e| e.to_string());
    diz(
        &r,
        &[
            "v00 → v01",
            "fiz: preparar altura=40",
            "v01 exportada e conferida",
        ],
    );
    assert_eq!(olhar(&t).unwrap().1, "v01");
    assert_eq!(
        olhar(&t).unwrap().0.medidas().unwrap()["final"].valor_mm,
        40.0
    );
    // De novo, nada muda.
    diz(&figura(&[&t, "--fazer"]).unwrap(), &["nada a fazer"]);
    let r = linha(&[&t, "cumprir figura de_novo=sim"]).unwrap();
    diz(&r, &["a figura está como o arquivo manda"]);
    assert_eq!(olhar(&t).unwrap().1, "v01");
    // A versão de antes se compara sem sair desta.
    recusa(figura(&[&format!("{t}/v00")]), "altura = 40 mm");
    assert_eq!(olhar(&t).unwrap().1, "v01");

    fs::write(&arquivo, "regras:\n  altura >= 50, <= 45\n").unwrap();
    recusa(figura(&[&t, "--fazer"]), "preciso de você");
}
