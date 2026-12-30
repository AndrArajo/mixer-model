//! A fórmula fora da peça: na zona livre, no plug-in e na malha que chega de outro programa.

use super::{entre, volume};
use crate::{
    comum::{Pasta, consta, recusou},
    pedir::Balcao,
};
use motor::{
    Cena,
    contrato::Dado,
    formas,
    formula::Formula,
    livre::Livre,
    plano::Plano,
    plugin::{Autorizacao, Chamado, Plugin},
    sessao::Proposta,
    zona::Zona,
};
use serde_json::{Value, json};
use std::path::Path;

fn com_base(nome: &str) -> Balcao {
    let mut b = Balcao::novo(nome, &Cena::de("Figura", formas::caixa(20.0, 20.0, 30.0)));
    b.certo(
        json!({"pedido": "construir", "peca": "base", "forma": "cilindro",
        "diametro": 40, "altura": 8, "x": 100}),
    );
    b.certo(
        json!({"pedido": "construir", "peca": "base", "parte": "furo", "forma": "furo",
        "diametro": 6, "altura": 8, "x": 100}),
    );
    b
}

fn plano(op: Value) -> Plano {
    Plano::ler(&json!({"operacoes": [op]})).unwrap()
}

#[test]
fn a_zona_livre_pode_ser_uma_formula() {
    let mut b = com_base("fora-livre");
    let f = |x: f64| {
        Formula::escrita(
            &json!({"medidas": {"tubo": 10}, "passos": [{
        "forma": {"tipo": "cilindro", "diametro": "tubo", "altura": 40}, "posicao": [x, 0, 0]}]})
            .to_string(),
        )
        .unwrap()
    };
    let livre = |x: f64, folga: f64| Livre {
        de: Zona::Tudo,
        formula: Some(Box::new(f(x))),
        distancia_mm: folga,
        pecas: vec![],
        motivo: "passa o cabo".into(),
    };
    // O tubo encosta em 125 mm; a base vai até 120.
    b.s.trabalho
        .deixar_livre("cabo", Some(livre(130.0, 1.0)))
        .unwrap();
    let troca = |d: f64| plano(json!({"op": "trocar_medida", "medidas": {"diametro": d}}));
    let r = b.s.corrigir(&troca(47.0)).unwrap();
    assert_eq!(r.motivos, Vec::<String>::new());
    let r = b.s.corrigir(&troca(49.0)).unwrap();
    consta(
        &r.motivos,
        "base invadiu a zona livre cabo (passa o cabo): 0.50 mm",
    );
    let r = b.s.corrigir(&troca(54.0)).unwrap();
    consta(&r.motivos, "invadiu a zona livre cabo");
    // Guardada, volta igual; e a de sempre continua sem o campo.
    let volta = b.s.trabalho.livres().unwrap();
    assert_eq!(volta["cabo"].formula, Some(Box::new(f(130.0))));
    let velha: Livre =
        serde_json::from_value(json!({"de": {"centro": [0, 0, 0], "raio": 3}})).unwrap();
    assert!(!serde_json::to_string(&velha).unwrap().contains("formula"));
    let mut duas = livre(0.0, 0.0);
    duas.de = Zona::Area("cabeça".into());
    recusou(duas.verificar(), "a área ou a fórmula");
}

fn chanfrar() -> Plugin {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR"));
    let pasta = raiz
        .ancestors()
        .map(|a| a.join("plugins/chanfrar"))
        .find(|a| a.is_dir());
    Plugin::abrir(&pasta.unwrap_or_else(|| "/projeto/plugins/chanfrar".into())).unwrap()
}

#[test]
fn o_plug_in_recebe_a_formula_e_devolve_outra() {
    let mut b = com_base("fora-plugin");
    let p = chanfrar();
    let chamado = |parametros: Value| Chamado {
        plugin: &p,
        zona: Zona::ler(&json!({"caixa": [[70, -30, -1], [130, 30, 20]]})).unwrap(),
        parametros,
        autorizado: Autorizacao::default(),
        cargas: Default::default(),
    };
    let r = chamado(json!({"mm": 2})).propor(&mut b.s).unwrap();
    assert_eq!(r.motivos, Vec::<String>::new());
    consta(&r.avisos, "base: chanfro: 2 mm, medida nova");
    let c = b.s.cena();
    let o = &c.objetos[c.peca("base").unwrap()];
    volume(&o.malha);
    let topo = super::extremos(&o.malha, |p| {
        (p[2] > 7.99).then(|| (p[0] - 100.0).hypot(p[1]))
    });
    entre(topo[1], 17.98, 18.0);
    // A medida que o plug-in criou se troca como as outras.
    let r =
        b.s.corrigir(&plano(
            json!({"op": "trocar_medida", "medidas": {"chanfro": 1}}),
        ))
        .unwrap();
    consta(&r.avisos, "base: chanfro: de 2 para 1 mm");
    let e = chamado(json!({"mm": 1, "parte": "nada"}))
        .propor(&mut b.s)
        .map(|_| ());
    recusou(e, "não há a parte nada");
    // Numa peça que é malha não há fórmula para entregar.
    let mut na_figura = chamado(json!({"mm": 1}));
    na_figura.zona = Zona::ler(&json!({"caixa": [[-20, -20, -1], [20, 20, 40]]})).unwrap();
    recusou(na_figura.propor(&mut b.s).map(|_| ()), "Figura é malha");
}

#[test]
fn o_teste_do_plug_in_passa() {
    let pasta = Pasta::nova("fora-testar");
    let diz = chanfrar().testar(&pasta.0, Autorizacao::default()).unwrap();
    assert!(diz.contains("a conferência aceitou"), "{diz}");
}

#[test]
fn malha_de_fora_nao_larga_a_formula_calada() {
    let mut b = com_base("fora-malha");
    let mut cena = b.s.cena().clone();
    let i = cena.peca("base").unwrap();
    cena.objetos[i].formula = None;
    cena.objetos[i].malha.posicoes[0][2] += 0.5;
    let r =
        b.s.propor(Proposta {
            nome: "edição à mão".into(),
            cena,
            zona: Zona::Tudo,
            margem: 1.0,
            altera: vec![Dado::Forma, Dado::Triangulos],
            mudanca_max_mm: 10.0,
            pedido: json!({}),
            plugin: None,
        })
        .unwrap();
    consta(&r.motivos, "a malha nova veio sem ela");
}
