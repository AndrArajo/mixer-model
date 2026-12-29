//! `decidir`, `ref` e `mapa` (passo 3.1).

use crate::{
    COMANDOS,
    manual::{decidir, decidir_em, mapa, referencia},
    testes::{boneco, comum::Pasta, crescer, curta, diz, recusa},
};

#[test]
fn decidir_acha_a_operacao_e_diz_como_ela_foi() {
    let p = Pasta::nova("s-decidir");
    let r = decidir_em(&["a", "figura", "ficou", "PEQUENA,", "aumentár"], &p.0).unwrap();
    diz(&r, &["escalar: ", "nunca usada aqui"]);
    crescer(&boneco(&p), 1.1);
    let r = decidir_em(&["mudar o tamanho"], &p.0).unwrap();
    diz(&r, &["usada 1×: 1 aceita(s), 0 aprovada(s)"]);
    diz(
        &decidir_em(&["furo na orelha"], &p.0).unwrap(),
        &["preencher_buracos: "],
    );
    recusa(
        decidir(&["pintar cabelo azul"]),
        "nenhuma operação do motor diz que resolve isso. Existem: escalar",
    );
    recusa(decidir(&[]), "uso: mixer decidir");
}

#[test]
fn ref_e_o_manual() {
    diz(&referencia(&[]).unwrap(), &["escalar: "]);
    diz(
        &referencia(&["escalar"]).unwrap(),
        &["fator (obrigatório)", "altera: forma"],
    );
    recusa(referencia(&["voar"]), "não conheço a operação voar");
    recusa(referencia(&["a", "b"]), "uso: mixer ref");
}

#[test]
fn mapa_do_motor() {
    let r = mapa(&[]).unwrap();
    curta(&r);
    diz(&r, &["versões: novo, corrigir", "operações: escalar"]);
    diz(
        &mapa(&["trava"]).unwrap(),
        &["mixer aceitar-zona", "mixer travar"].map(|t| t.trim()),
    );
    diz(&mapa(&["escalar"]).unwrap(), &["operação escalar"]);
    recusa(mapa(&["dragão"]), "nada no mapa com dragão");
    let mut nomes: Vec<&str> = COMANDOS.iter().map(|c| c.nome).collect();
    let n = nomes.len();
    nomes.sort_unstable();
    nomes.dedup();
    assert_eq!(nomes.len(), n, "nome repetido");
}
