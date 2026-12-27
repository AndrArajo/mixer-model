//! `ver`, `diario`, `historico`, `decidir`, `ref` e `mapa` (passos 3.1, 3.9 e 3.13).

use super::{boneco, comum::Pasta, crescer, curta, diz, recusa};
use crate::{
    COMANDOS,
    saber::{decidir, decidir_em, diario, historico, mapa, referencia, ver},
    trabalho::{corrigir, descartar},
};
use serde_json::{Value, json};
use std::fs;

#[test]
fn ver_mostra_um_pedaco_do_json() {
    let p = Pasta::nova("s-ver");
    let v = json!({
        "nome": "x", "lista": [1, 2, 3, 4, 5, {"a": 1}], "curta": [1, 2],
        "grande": {"a": 1, "b": 2, "c": 3, "d": 4, "e": 5}, "longo": "y".repeat(3000),
        "muitos": vec![7; 30],
    });
    let a = p.com("v.json", v.to_string());
    let a = a.to_str().unwrap();
    let r = ver(&[a]).unwrap();
    curta(&r);
    diz(
        &r,
        &[
            "nome: \"x\"",
            "lista: lista de 6",
            "curta: [1,2]",
            "grande: {a, b, c, d, e}",
            "…",
        ],
    );
    assert_eq!(ver(&[a, "lista.5.a"]).unwrap(), "1");
    assert_eq!(ver(&[a, "nome"]).unwrap(), "x");
    assert_eq!(ver(&[a, "longo"]).unwrap().chars().count(), 1001);
    let r = ver(&[a, "muitos"]).unwrap();
    curta(&r);
    diz(&r, &["0: 7", "e mais 21 (diga o número)"]);
    recusa(ver(&[a, "pe"]), "não há pe aí. Existe: curta, grande");
    recusa(ver(&[a, "lista.9"]), "Existe: de 0 a 5");
    recusa(ver(&[a, "nome.x"]), "Existe: nada");
    recusa(ver(&[]), "uso: mixer ver");
}

#[test]
fn diario_anota_e_lista_do_mais_novo() {
    let p = Pasta::nova("s-diario");
    let t = boneco(&p);
    assert_eq!(diario(&[&t]).unwrap(), "diário vazio");
    for i in 0..12 {
        diario(&[&t, &format!("dia {i}"), "o cliente pediu"]).unwrap();
    }
    let r = diario(&[&t]).unwrap();
    curta(&r);
    assert!(r.starts_with("dia 11\ndia 10"));
    diz(&r, &["e mais 3 (em "]);
    recusa(diario(&[&t, "só título"]), "uso: mixer diario");
}

#[test]
fn historico_serve_para_treinar_por_fora() {
    let p = Pasta::nova("s-historico");
    let t = boneco(&p);
    crescer(&t, 1.1);
    crescer(&t, 1.2);
    let _ = corrigir(&[&t, r#"{"op": "voar"}"#]);
    descartar(&[&format!("{t}/v02"), "grande demais"]).unwrap();
    let saida = p.em("h.jsonl");
    let r = historico(&[&t, "--saida", &saida]).unwrap();
    diz(
        &r,
        &[
            "3 tentativa(s). Conferência: 2 aceita(s), 1 recusada(s). Você: 0 aprovada(s), 1 reprovada(s)",
        ],
    );
    let l: Vec<Value> = fs::read_to_string(&saida)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(l.len(), 3);
    assert_eq!(
        (&l[0]["aprovada"], &l[1]["aprovada"]),
        (&Value::Null, &json!(false))
    );
    assert_eq!(l[0]["pedido"]["operacoes"][0]["fator"], 1.1);
    assert!(
        l[0]["medidas"][0][1]["mudanca"]["maior_mm"]
            .as_f64()
            .unwrap()
            > 1.0
    );
    assert_eq!(l[2]["resultado"], "erro");
    recusa(historico(&[]), "uso: mixer historico");
}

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
