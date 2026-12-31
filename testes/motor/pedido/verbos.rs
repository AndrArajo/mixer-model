//! Passos 8.1 a 8.4: os pedidos simples, os campos com unidade, o valor que vem do perfil e o
//! nome errado recusado com sugestão.

use crate::{
    comum::{consta, recusou},
    destacar::pescocudo,
};
use motor::{
    Cena,
    camadas::Config,
    contrato::Registro,
    esquema,
    verbos::{Em, Recusa},
    zona::Zona,
};
use serde_json::{Value, json};

const CASA: [&str; 19] = [
    "consertar",
    "separar",
    "unir",
    "engrossar",
    "alisar",
    "mover",
    "encaixar",
    "preparar",
    "igualar",
    "aumentar",
    "ir_para",
    "como",
    "passar",
    "ligar",
    "deitar",
    "construir",
    "trocar",
    "esculpir",
    "contornar",
];

#[test]
fn os_pedidos_tem_manual() {
    let r = Registro::default();
    let l = r.verbos();
    let nomes: Vec<&str> = l.iter().map(|v| v.nome.as_str()).collect();
    assert_eq!(nomes, CASA);
    for v in &l {
        let m = v.manual();
        assert!(
            m.contains(&format!("exemplo: pedir NOME {}", v.nome)),
            "{m}"
        );
        assert!(m.contains("com (opcional)"), "{m}");
        assert!(!v.serve_para.is_empty());
        // Campo que ninguém explica é campo que ninguém usa.
        for (k, c) in v.parametros["properties"].as_object().unwrap() {
            assert!(c["description"].is_string(), "{}.{k}", v.nome);
        }
    }
    let m = r.verbo("engrossar").unwrap().manual();
    assert!(
        m.contains("ate (opcional): um número de 0.1 até 20 mm"),
        "{m}"
    );
}

#[test]
fn nome_errado_tem_sugestao() {
    let r = Registro::default();
    recusou(r.verbo("engrosar"), "Quis dizer engrossar?");
    recusou(r.verbo("escalar"), "escalar é uma operação: use corrigir");
    recusou(
        r.verbo("figuras.voar"),
        "não há plug-in figuras.voar do tipo pedido",
    );
    let v = r.verbo("engrossar").unwrap();
    recusou(v.conferir(&json!({"em": "braço", "at": 2})), "ate");
    recusou(v.conferir(&json!({"ate": 2})), "em");
    recusou(v.conferir(&json!([1])), "grupo de campos");
}

#[test]
fn o_texto_vira_o_que_o_campo_pede() {
    let r = Registro::default();
    let certo = |verbo: &str, v: Value| r.verbo(verbo).unwrap().conferir(&v);
    for t in ["1.6", "1,6", "1.6mm", "1,6 mm", " 1.6 MM "] {
        let v = certo("engrossar", json!({"em": "a", "ate": t})).unwrap();
        assert_eq!(v["ate"], 1.6, "{t}");
    }
    recusou(
        certo("engrossar", json!({"em": "a", "ate": "2cm"})),
        "é em mm, e veio 2cm",
    );
    recusou(
        certo("engrossar", json!({"em": "a", "ate": "muito"})),
        "precisa ser um número",
    );
    recusou(certo("engrossar", json!({"em": "a", "ate": 90})), "20");
    let v = certo("alisar", json!({"em": "a", "vezes": "20"})).unwrap();
    assert_eq!(v["vezes"], 20);
    recusou(
        certo("alisar", json!({"em": "a", "vezes": "3mm"})),
        "sem unidade",
    );
    recusou(certo("alisar", json!({"em": "a", "vezes": "2,5"})), "vezes");
    let v = certo("unir", json!({"pecas": "corpo, cabeca"})).unwrap();
    assert_eq!(v["pecas"], json!(["corpo", "cabeca"]));
    recusou(certo("unir", json!({"pecas": "corpo"})), "pecas");
    let v = certo("separar", json!({"em": "cabeça", "encaixe": "nenhum"})).unwrap();
    assert_eq!(v["encaixe"], "nenhum");
}

#[test]
fn a_area_vem_em_palavras_ou_em_forma() {
    let ler = |v: Value| serde_json::from_value::<Em>(v).unwrap().zona();
    assert_eq!(ler(json!("tudo")).unwrap(), Zona::Tudo);
    assert_eq!(
        ler(json!("braço - mão")).unwrap(),
        Zona::Area("braço - mão".into())
    );
    let z = ler(json!({"centro": [0, 0, 1], "raio": 2})).unwrap();
    assert!(matches!(z, Zona::Forma(_)));
    recusou(ler(json!("  ")), "está vazia");
}

#[test]
fn sim_nao_e_unidade_no_manual() {
    // Um pedido de fora pode ter campo de sim e não.
    let e = json!({"type": "object", "properties": {
        "oco": {"type": "boolean", "description": "por dentro"},
        "h": {"type": "number", "unidade": "graus", "description": "giro"},
    }});
    let l = esquema::explicar(&e);
    consta(&l, "h (opcional): um número graus. giro");
    let v = motor::verbos::Verbo {
        nome: "x".into(),
        descricao: String::new(),
        serve_para: vec![],
        parametros: e.into(),
        exemplo: "x".into(),
    };
    let certo = |t: &str| v.conferir(&json!({"oco": t}));
    assert_eq!(certo("sim").unwrap()["oco"], true);
    assert_eq!(certo("não").unwrap()["oco"], false);
    recusou(certo("talvez"), "é sim ou não");
    recusou(v.conferir(&json!({"h": "3mm"})), "é em graus");
    assert_eq!(v.conferir(&json!({"h": "3 graus"})).unwrap()["h"], 3.0);
}

#[test]
fn recusa_nasce_de_um_texto() {
    let r: Recusa = "não deu".into();
    assert_eq!((r.motivo.as_str(), r.saidas.len()), ("não deu", 0));
    // O registro de fábrica não tem nada de fora.
    let r = Registro::de(&Config::padrao());
    assert!(r.verbo_de_fora("engrossar").is_none());
    assert_eq!(Cena::de("Figura", pescocudo()).objetos.len(), 1);
}
