//! Item 8.46: o projeto inteiro num pedido, e o que é recusado antes de abrir malha.

use super::entre::{cilindro, em, rosca, sem};
use crate::comum::{Pasta, consta, recusou};
use motor::{
    Malha,
    camadas::Config,
    formas,
    plugin::Autorizacao,
    projeto::{Conferido, Malhas, PecaDoProjeto, Projeto, conferir_projeto},
};
use serde_json::{Value, json};

fn ler(v: &Value) -> Result<Projeto, String> {
    Projeto::ler(&v.to_string())
}

fn conferir(v: &Value, l: Vec<(&str, Malha)>, c: &Config) -> Result<Conferido, String> {
    let p = Pasta::nova("projeto");
    let malhas = Malhas::com(l.into_iter().map(|(n, m)| (n.to_owned(), m)));
    let nada = Autorizacao::default();
    conferir_projeto(&ler(v)?, &malhas, c, p.em("fora").as_ref(), nada)
}

/// Um bloco com um furo passante de raio 3 e o pino que entra nele.
fn luva(folga: f64) -> Vec<(&'static str, Malha)> {
    let bloco = sem(
        &formas::caixa(20.0, 20.0, 10.0),
        &cilindro(3.0 + folga, -1.0, 11.0),
    );
    let zona = em(formas::cubo(5.0), [0.0, 0.0, 30.0]);
    vec![
        ("bloco", bloco),
        ("pino", cilindro(3.0, -5.0, 15.0)),
        ("zona livre lente", zona),
    ]
}

fn pedido() -> Value {
    json!({
        "formato": 1,
        "perfil": "fdm",
        "pecas": {"bloco": {"stl": "bloco.stl", "graus": [0, 0, 0]}},
        "contrapartes": {"pino": {"stl": "pino.stl"}},
        "zonas_livres": {"lente": {"stl": "lente.stl"}},
        "encaixes": [{
            "peca": "bloco", "contraparte": "pino", "tipo": "deslizante",
            "eixo": [0, 0, 1], "faixa": [0.1, 0.4], "nota": "o pino da lente"
        }]
    })
}

#[test]
fn projeto_bom_passa_e_o_ruim_diz_o_que_impede() {
    let c = Config::padrao();
    let r = conferir(&pedido(), luva(0.25), &c).unwrap();
    assert!(r.passa, "{:?}", r.problemas);
    assert_eq!((r.pecas.len(), r.encaixes.len(), r.zonas.len()), (1, 1, 1));
    assert_eq!(r.encaixes[0].nota, "o pino da lente");
    assert_eq!(r.zonas[0].cruza_mm3, 0.0);
    // O arquivo da resposta traz o veredito e a medida do encaixe no mesmo nível.
    let v = serde_json::to_value(&r).unwrap();
    assert!(v["encaixes"][0]["passa"] == true && v["encaixes"][0]["folga_menor_mm"].is_number());

    let mut l = luva(0.02);
    l[2].1 = em(formas::cubo(5.0), [7.0, 0.0, 3.0]);
    let r = conferir(&pedido(), l, &c).unwrap();
    assert!(!r.passa && !r.encaixes[0].passa && !r.zonas[0].passa);
    let codigos: Vec<&str> = r.problemas.iter().map(|a| a.regra.as_str()).collect();
    assert!(
        codigos.contains(&"apertado") && codigos.contains(&"invade_zona"),
        "{codigos:?}"
    );
    // O que impede vem primeiro.
    assert!(r.problemas.windows(2).all(|p| p[0].impede || !p[1].impede));
}

#[test]
fn o_que_nao_faz_sentido_e_recusado_com_o_lugar() {
    let com = |ponteiro: &str, x: Value| {
        let mut v = pedido();
        *v.pointer_mut(ponteiro).unwrap() = x;
        ler(&v)
    };
    recusou(com("/formato", json!(2)), "formato 2, e este motor lê o 1");
    recusou(com("/pecas", json!({})), "nenhuma peça");
    recusou(
        com("/contrapartes", json!({"bloco": {"stl": "x"}})),
        "nomes diferentes",
    );
    let dois = json!({"stl": "x", "graus": [0, 0, 0], "lado": [0, 0, -1]});
    recusou(com("/pecas/bloco", dois), "graus ou lado");
    recusou(
        com("/pecas/bloco", json!({"stl": "x", "lado": [0, 0, 0]})),
        "lado da mesa é nulo",
    );
    recusou(
        com("/pecas/bloco", json!({"stl": "x", "giro": 1})),
        "unknown field",
    );
    let encaixe = |x: Value| {
        let mut e = pedido()["encaixes"][0].clone();
        e.as_object_mut()
            .unwrap()
            .extend(x.as_object().unwrap().clone());
        com("/encaixes/0", e)
    };
    recusou(
        encaixe(json!({"peca": "x"})),
        "encaixes[0] (x × pino): não há x em pecas",
    );
    recusou(
        encaixe(json!({"contraparte": "y"})),
        "não há y em contrapartes. Existem: pino",
    );
    recusou(
        encaixe(json!({"contraparte": "bloco"})),
        "não encaixa nela mesma",
    );
    recusou(encaixe(json!({"eixo": [0, 0, 0]})), "eixo é nulo");
    recusou(
        encaixe(json!({"passo": 1.0, "eixo": null})),
        "precisa do eixo",
    );
    recusou(
        encaixe(json!({"passo": 1.0, "giro_graus": 60})),
        "e não os dois",
    );

    let c = Config::padrao();
    let mut v = pedido();
    v["encaixes"][0]["tipo"] = json!("inventado");
    recusou(conferir(&v, luva(0.25), &c), "encaixes[0] (bloco × pino)");
    let tipo = json!({"folga_mm": 0.2, "aceita_mm": [0.1, 0.4], "gira": "rosca"});
    let com_tipo = c
        .com("teste", &json!({"encaixes": {"tipos": {"parafuso": tipo}}}))
        .unwrap();
    v["encaixes"][0]["tipo"] = json!("parafuso");
    recusou(
        conferir(&v, luva(0.25), &com_tipo),
        "rosca precisa do passo",
    );
    recusou(
        conferir(&pedido(), vec![], &c),
        "não achei a malha de bloco",
    );
    let mut l = luva(0.25);
    l[2].1.triangulos.iter_mut().for_each(|t| t.swap(0, 1));
    l[2].1 = em(l[2].1.clone(), [0.0, 0.0, -25.0]);
    recusou(
        conferir(&pedido(), l, &c),
        "a zona livre lente está aberta ou do avesso",
    );
}

#[test]
fn os_graus_viram_o_lado_da_mesa() {
    let lado = |graus| {
        PecaDoProjeto {
            graus: Some(graus),
            ..PecaDoProjeto::default()
        }
        .mesa()
        .normal
    };
    assert_eq!(lado([0.0; 3]), [0.0, 0.0, -1.0]);
    assert_eq!(lado([180.0, 0.0, 0.0]), [0.0, 0.0, 1.0]);
    // Girar 90° em X leva -Y... para baixo vai quem olhava para -Y.
    assert_eq!(lado([90.0, 0.0, 0.0]), [0.0, -1.0, 0.0]);
    assert_eq!(lado([0.0, 90.0, 0.0]), [1.0, 0.0, 0.0]);
    // Em volta da vertical, por último, nada muda.
    assert_eq!(lado([90.0, 0.0, 37.0]), [0.0, -1.0, 0.0]);
    // Primeiro X, depois Y.
    assert_eq!(lado([90.0, 90.0, 0.0]), [1.0, 0.0, 0.0]);
    let l = PecaDoProjeto {
        lado: Some([0.0, 2.0, 0.0]),
        ..PecaDoProjeto::default()
    };
    assert_eq!(l.mesa().normal, [0.0, 1.0, 0.0]);
    assert_eq!(PecaDoProjeto::default().mesa().normal, [0.0, 0.0, -1.0]);
}

/// Duas peças no mesmo projeto, só uma com rosca: cada uma com a camada dela.
#[test]
fn so_quem_tem_rosca_usa_a_camada_de_rosca() {
    let c = rosca(0.162, 0.0);
    let l = || {
        let [a, b] = [0, 1].map(|i| c.objetos[i].malha.clone());
        vec![("macho", a), ("lupa", b), ("tampa", formas::cubo(10.0))]
    };
    let v = json!({
        "formato": 1,
        "pecas": {"macho": {"stl": "a"}, "tampa": {"stl": "b"}},
        "contrapartes": {"lupa": {"stl": "c"}},
        "encaixes": [{"peca": "macho", "contraparte": "lupa", "tipo": "rosca", "passo": 0.75,
                      "eixo": [0, 0, 1], "faixa": [0.05, 0.4]}]
    });
    let tipo = json!({"folga_mm": 0.2, "aceita_mm": [0.08, 0.35], "mede": "faces"});
    let com = |t: Value| Config::padrao().com("teste", &t).unwrap();
    let sem_bloco = com(json!({"encaixes": {"tipos": {"rosca": tipo}}}));
    let r = conferir(&v, l(), &sem_bloco).unwrap();
    let avisos: Vec<&str> = r.problemas.iter().map(|a| a.problema.as_str()).collect();
    assert!(
        avisos
            .iter()
            .any(|t| t.contains("não diz a camada de rosca")),
        "{avisos:?}"
    );
    let bloco = json!({"camada_mm": 0.12, "fios_min": 2.0});
    let com_bloco = com(json!({
        "encaixes": {"tipos": {"rosca": tipo}},
        "perfis": {"fdm": {"rosca": bloco}}
    }));
    let r = conferir(&v, l(), &com_bloco).unwrap();
    let camadas: Vec<(f64, bool)> = r.pecas.iter().map(|p| (p.camada_mm, p.com_rosca)).collect();
    assert!(
        camadas[0] == (0.12, true) && !camadas[1].1 && camadas[1].0 != 0.12,
        "{camadas:?}"
    );
    let e = &r.encaixes[0];
    assert!(e.passa && e.medida.fios.unwrap() > 2.5, "{:?}", e.medida);
    let s = e.montagem.as_ref().unwrap();
    assert!(s.sai && s.mao.is_some(), "{s:?}");
}

#[test]
fn perfil_vem_da_peca_do_projeto_ou_do_material() {
    let c = Config::padrao();
    let com = |peca: Value| {
        let mut v = pedido();
        v.as_object_mut().unwrap().remove("perfil");
        v["pecas"]["bloco"] = peca;
        conferir(&v, luva(0.25), &c).map(|r| r.pecas[0].perfil.clone())
    };
    assert_eq!(com(json!({"stl": "x"})).unwrap(), c.perfil_padrao());
    assert_eq!(com(json!({"stl": "x", "perfil": "fdm"})).unwrap(), "fdm");
    recusou(
        com(json!({"stl": "x", "material": "queijo"})),
        "nenhum perfil é de queijo",
    );
}

/// Contraparte que ninguém confere é avisada, e baioneta sem ângulo também.
#[test]
fn o_que_ficou_sem_conferir_e_dito() {
    let mut v = pedido();
    v["encaixes"] = json!([]);
    let r = conferir(&v, luva(0.25), &Config::padrao()).unwrap();
    let l: Vec<String> = r.problemas.iter().map(|a| a.problema.clone()).collect();
    consta(&l, "a contraparte pino não está em encaixe nenhum");
    v["contrapartes"] = json!({});
    let r = conferir(&v, luva(0.25), &Config::padrao()).unwrap();
    assert!(r.passa && r.problemas.iter().any(|a| a.regra == "sem_contraparte"));

    let tipo = json!({"folga_mm": 0.2, "aceita_mm": [0.1, 0.4], "gira": "baioneta"});
    let c = Config::padrao().com("teste", &json!({"encaixes": {"tipos": {"trava": tipo}}}));
    let mut v = pedido();
    v["encaixes"][0]["tipo"] = json!("trava");
    let r = conferir(&v, luva(0.25), c.as_ref().unwrap()).unwrap();
    consta(
        &r.encaixes[0].medida.avisos,
        "a montagem não foi conferida: diga em giro_graus",
    );
    v["encaixes"][0]["giro_graus"] = json!(60);
    let r = conferir(&v, luva(0.25), &c.unwrap()).unwrap();
    assert!(r.encaixes[0].montagem.as_ref().unwrap().sai);
}
