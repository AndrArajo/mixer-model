//! `insumos` pela linha de comando (passo 3.12).

use super::plugin::TOPO;
use crate::{
    insumos::insumos,
    testes::{boneco, comum::Pasta, curta, diz, recusa},
};
use std::fs;

#[test]
fn insumos_monta_o_pacote() {
    let p = Pasta::nova("p-insumos");
    let t = boneco(&p);
    let saida = p.em("pacote");
    let r = insumos(&[
        &t, "--zona", TOPO, "--saida", &saida, "--vistas", "topo", "--lado", "64",
    ])
    .unwrap();
    curta(&r);
    diz(
        &r,
        &[
            "Figura: ",
            "na borda que não pode se mexer",
            "parede mínima ",
            "arquivos em ",
        ],
    );
    let n: usize = r
        .lines()
        .last()
        .unwrap()
        .split(' ')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(
        fs::read_dir(&saida).unwrap().count(),
        n,
        "o número dito é o que está lá"
    );
    let r = insumos(&[&t, "--zona", TOPO, "--partes", "recorte"]).unwrap();
    diz(&r, &["3 arquivos em ", "insumos/v00_001"]);
    recusa(insumos(&[&t]), "diga a área");
    recusa(
        insumos(&[&t, "--zona", TOPO, "--partes", "alma"]),
        "recorte, textura, vistas, mapas, fisica e formula",
    );
    recusa(
        insumos(&[&t, "--zona", TOPO, "--lado", "9"]),
        "entre 64 e 4000",
    );
    recusa(insumos(&[]), "uso: mixer insumos");
}
