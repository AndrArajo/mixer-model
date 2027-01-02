//! F8: `aceitando parede "por quê"` libera o `exportar`, só para a parede daquela peça.

use crate::{
    entrega::exportar,
    linha::linha,
    problemas::problemas,
    testes::{comum::Pasta, diz, recusa},
    trabalho::{corrigir, desfazer, novo},
};
use serde_json::{Value, json};
use std::{fs, path::Path};

/// Um bloco com uma aleta de 0,5 mm em cima.
fn aleta(peca: &str, x: f64) -> String {
    format!(
        "construir peca={peca} x={x} medidas={{\"a\":12,\"px\":-8}} passos=[{{\"nome\":\"bloco\",\
         \"forma\":{{\"tipo\":\"caixa\",\"lados\":[30,20,7]}}}},{{\"nome\":\"aleta\",\"forma\":\
         {{\"tipo\":\"caixa\",\"lados\":[10,0.5,\"a\"]}},\"posicao\":[\"px\",0,6.9]}}]"
    )
}

const ACEITA: &str = "aceitando parede \"é enfeite\"";

fn vazio(p: &Pasta) -> String {
    let t = p.em("z");
    novo(&["--nome", &t, "--perfil", "fdm"], None).unwrap();
    t
}

#[track_caller]
fn faz(t: &str, l: &str) -> String {
    linha(&[t, l]).unwrap_or_else(|e| panic!("{l}: {e}"))
}

fn le(t: &str, nome: &str) -> Value {
    let b = fs::read(Path::new(t).join(nome));
    b.map_or(Value::Null, |b| serde_json::from_slice(&b).unwrap())
}

#[test]
fn aceitar_a_parede_no_pedido_libera_o_exportar() {
    let p = Pasta::nova("parede-aceita");
    let t = vazio(&p);
    recusa(linha(&[&t, &aleta("a", 0.0)]), "afinou a parede");
    // Simular não grava nada.
    faz(&t, &format!("simular {} {ACEITA}", aleta("a", 0.0)));
    assert_eq!(le(&t, "aceitos.json"), Value::Null);
    assert_eq!(le(&t, "paredes_aceitas.json"), Value::Null);

    faz(&t, &format!("{} {ACEITA}", aleta("a", 0.0)));
    let r = exportar(&[&t, "--formatos", "3mf"]).unwrap();
    diz(&r, &["v01 exportada", "aceito antes: ", "é enfeite"]);
    let l = fs::read_dir(Path::new(&t).join("saida")).unwrap();
    let mut l = l.map(|f| f.unwrap().path());
    let txt = l.find(|f| f.to_string_lossy().ends_with("_cuidados.txt"));
    let txt = fs::read_to_string(txt.unwrap()).unwrap();
    diz(&txt, &["Parede fina de propósito em a: é enfeite."]);
    let diario = fs::read_to_string(Path::new(&t).join("historico.jsonl")).unwrap();
    diz(&diario, &["\"forcada\":\"é enfeite\""]);
    let aceitos = le(&t, "aceitos.json");
    let um = aceitos.as_object().unwrap().values().next().unwrap();
    assert!(um["motivo"] == "é enfeite" && um["versao"] == "v01" && um["da_versao"] == true);

    // Só mudar de lugar, ainda sobre o mesmo canto, continua sem travar.
    faz(&t, "trocar peca=a medida=px valor=-4");
    let r = exportar(&[&t]).unwrap();
    diz(&r, &["v02 exportada", "é enfeite"]);
    // A parede que cresce volta a travar.
    faz(&t, "trocar peca=a medida=a valor=25");
    recusa(exportar(&[&t]), "e piorou");
}

/// Ninguém mediu a versão aceita, e já há outra em cima dela.
#[test]
fn a_versao_de_antes_e_resolvida_quando_a_nova_sai() {
    let p = Pasta::nova("parede-depois");
    let t = vazio(&p);
    let passos = json!({"aceitar": {"parede": "é enfeite"}, "operacoes": [
        {"op": "peca_formula", "nome": "a", "passos": [
            {"nome": "bloco", "forma": {"tipo": "caixa", "lados": [30, 20, 7]}},
            {"nome": "aleta", "forma": {"tipo": "caixa", "lados": [10, 0.5, 12]}, "posicao": [-8, 0, 6.9]}]}]});
    corrigir(&[&t, &passos.to_string()]).unwrap();
    assert_eq!(
        le(&t, "paredes_aceitas.json")["v01"]["pecas"],
        json!(["a"]),
        "o pedido não analisa"
    );
    corrigir(&[
        &t,
        r#"{"operacoes": [{"op": "peca_formula", "nome": "b", "posicao": [60, 0, 0],
            "passos": [{"nome": "c", "forma": {"tipo": "caixa", "lados": [10, 10, 10]}}]}]}"#,
    ])
    .unwrap();
    diz(&exportar(&[&t]).unwrap(), &["v02 exportada", "é enfeite"]);
    assert_eq!(le(&t, "paredes_aceitas.json"), json!({}));
}

/// A parede de outra peça, e o que não é parede, continuam travando.
#[test]
fn so_a_parede_daquela_peca_e_aceita() {
    let p = Pasta::nova("parede-outra");
    let t = vazio(&p);
    faz(&t, &format!("{} {ACEITA}", aleta("a", 0.0)));
    faz(
        &t,
        "aceitar todos porque \"não\""
            .replace("todos", "P1")
            .as_str(),
    );
    desfazer(&[&t]).unwrap();

    faz(&t, &format!("{} {ACEITA}", aleta("b", 60.0)));
    exportar(&[&t]).unwrap();
    // Uma peça ruim que já existia e ninguém aceitou.
    let g = p.em("g");
    let c = motor::Cena::de("velha", motor::formas::chapa_fina(0.4));
    let a = crate::testes::gravar(&p, "velha.mixer", &c);
    novo(&[&a, "--nome", &g, "--perfil", "fdm"], None).unwrap();
    faz(&g, &format!("{} {ACEITA}", aleta("a", 60.0)));
    let Err(e) = exportar(&[&g]) else {
        panic!("a velha é fina e ninguém aceitou");
    };
    diz(&e.to_string(), &["velha", "aceitando uma recusa"]);
    let aceitos = le(&g, "aceitos.json");
    let mut l = aceitos.as_object().unwrap().values();
    assert!(l.all(|a| a["problema"]["peca"] == "a"), "{aceitos}");

    // Num bico de 2 mm a peça tomba: aceitar a parede não aceita isso.
    let t = p.em("bico");
    novo(&["--nome", &t, "--perfil", "fdm"], None).unwrap();
    faz(&t, &format!("{} {ACEITA}", aleta("a", 0.0)));
    faz(
        &t,
        &format!("construir peca=a parte=bico forma=cilindro diametro=2 altura=3 z=-2.9 {ACEITA}"),
    );
    let Err(e) = exportar(&[&t]) else {
        panic!("a peça tomba");
    };
    assert!(!e.to_string().contains("aceitando uma recusa"), "{e}");
}

/// O aceite é da versão: desfeita ela, ele não vale para a mesma parede feita de outro jeito.
#[test]
fn desfazer_leva_o_aceite_junto() {
    let p = Pasta::nova("parede-desfeita");
    let t = vazio(&p);
    faz(&t, &format!("{} {ACEITA}", aleta("a", 0.0)));
    exportar(&[&t]).unwrap();
    // Aceito de novo, maior, em cima do primeiro.
    faz(
        &t,
        "trocar peca=a medida=a valor=25 aceitando parede \"maior\"",
    );
    diz(&exportar(&[&t]).unwrap(), &["v02 exportada", "maior"]);
    desfazer(&[&t]).unwrap();
    fs::remove_dir_all(Path::new(&t).join("saida")).unwrap();
    let r = exportar(&[&t]).unwrap();
    diz(&r, &["v01 exportada", "é enfeite"]);
    assert!(!r.contains("maior"), "{r}");
    // Do mesmo lugar, sem aceitar: o aceite da v02 não serve.
    faz(&t, "trocar peca=a medida=a valor=25");
    recusa(exportar(&[&t]), "e piorou");
}

/// O trabalho de antes só tem a marca, sem a peça: aceitar os problemas basta.
#[test]
fn trabalho_antigo_se_libera_com_aceitar() {
    let p = Pasta::nova("parede-antiga");
    let t = vazio(&p);
    let passos = json!({"aceitar": {"parede": "antiga"}, "operacoes": [
        {"op": "peca_formula", "nome": "a", "passos": [
            {"nome": "chapa", "forma": {"tipo": "caixa", "lados": [30, 20, 0.5]}}]}]});
    corrigir(&[&t, &passos.to_string()]).unwrap();
    fs::remove_file(Path::new(&t).join("paredes_aceitas.json")).unwrap();
    recusa(
        exportar(&[&t]),
        "v01 foi feita aceitando uma recusa: antiga",
    );
    let l = problemas(&[&t]).unwrap().0;
    let codigos: Vec<&str> = l
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| w.starts_with('P') && w[1..].parse::<u32>().is_ok())
        .collect();
    faz(
        &t,
        &format!("aceitar {} porque \"é chapa\"", codigos.join(", ")),
    );
    diz(&exportar(&[&t]).unwrap(), &["v01 exportada", "é chapa"]);
}
