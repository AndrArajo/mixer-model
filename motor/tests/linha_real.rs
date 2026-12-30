//! Prova da linha com os pedidos reais salvos: cada um vira linha e volta igual. São de
//! cliente: sem o arquivo deles, o teste passa sem conferir nada.

mod figura;

use figura::raiz;
use motor::{contrato::Registro, linha::Linha, plano::Plano, zona::Zona};
use serde_json::{Value, json};
use std::fs;

/// O que um plano manda fazer, com a zona e a espera de cada operação já resolvidas.
fn sentido(v: &Value) -> Result<Value, String> {
    let p = Plano::ler(v)?;
    let espera = |a: &Value, b: &Value| -> Value {
        let l: Vec<&str> = [a, b].into_iter().filter_map(Value::as_str).collect();
        json!(l.join(", "))
    };
    let crus = match v {
        Value::Array(l) => l.clone(),
        v => v["operacoes"]
            .as_array()
            .cloned()
            .unwrap_or(vec![v.clone()]),
    };
    let ops = p.operacoes.iter().zip(&crus).map(|(o, cru)| {
        let zona = o.zona.as_ref().or(p.zona.as_ref());
        json!([
            o.op,
            o.objetos,
            zona,
            espera(&v["espera"], &cru["espera"]),
            o.parametros
        ])
    });
    let ops: Vec<Value> = ops.collect();
    Ok(json!([
        ops,
        p.rotulo,
        p.descricao,
        p.margem,
        p.perfil,
        p.config,
        p.aceitar,
        p.usa,
        p.avisos
    ]))
}

/// O pedido simples com a área num formato só: a mesma caixa se escreve de dois jeitos.
fn pedido(v: &Value) -> Value {
    let mut v = v.clone();
    if v["em"].is_object() {
        v["em"] = json!(Zona::ler(&v["em"]).unwrap());
    }
    v
}

/// O começo do pedido, para achar qual foi.
fn curto(v: &Value) -> String {
    v.to_string().chars().take(400).collect()
}

#[test]
fn os_pedidos_salvos_vao_e_voltam_sem_perda() {
    let Ok(t) = fs::read(raiz("trabalhos").join("planos_reais.json")) else {
        println!("sem os pedidos reais nesta máquina: nada a provar");
        return;
    };
    let todos: Vec<Value> = serde_json::from_slice(&t).unwrap();
    let r = Registro::default();
    let (mut planos, mut pedidos, mut fora) = (0, 0, Vec::new());
    for v in &todos {
        let l = match Linha::de_json(v) {
            Ok(l) => l,
            // Só fica de fora o que o motor também não lê.
            Err(e) => {
                assert!(sentido(v).is_err(), "{e}: {}", curto(v));
                fora.push(e);
                continue;
            }
        };
        let escrita = l.escrever(&r);
        let volta = Linha::ler(&escrita, &r).unwrap_or_else(|e| panic!("{e}: {}", curto(v)));
        assert!(volta == l, "{}", curto(v));
        let json = volta.em_json();
        assert_eq!(Linha::de_json(&json).unwrap(), l);
        if v["pedido"].is_string() {
            assert!(pedido(&json) == pedido(v), "{}", curto(v));
            pedidos += 1;
        } else if let Ok(s) = sentido(v) {
            assert!(sentido(&json).unwrap() == s, "{}", curto(v));
            planos += 1;
        } else {
            fora.push(format!("o motor não lê: {}", sentido(v).unwrap_err()));
        }
    }
    println!(
        "{} salvos: {planos} planos e {pedidos} pedidos iguais, {} fora",
        todos.len(),
        fora.len()
    );
    fora.sort();
    fora.dedup();
    fora.iter()
        .take(12)
        .for_each(|e| println!("  fora: {}", e.chars().take(160).collect::<String>()));
    assert!(planos > 0);
}
