//! Itens 8.24, 8.29, 8.30, 8.59, 8.62, 8.72, 8.78, 8.82, 8.84 e 8.85, só a escrita: as ordens,
//! os vários valores numa linha, as áreas sem palavras e as ações em frase.

use crate::comum::recusou;
use motor::{
    contrato::Registro,
    linha::{Linha, MAIOR, MOLDES, Ordem, separar, variantes},
};
use serde_json::{Value, json};

/// A linha dá este JSON, o JSON dá a mesma linha, e a escrita volta igual.
#[track_caller]
fn vale(t: &str, v: Value) {
    let r = Registro::default();
    let l = Linha::ler(t, &r).unwrap_or_else(|e| panic!("{t}\n{e}"));
    assert_eq!(l.em_json(), v, "{t}");
    assert_eq!(Linha::de_json(&v).unwrap(), l, "{t}");
    assert_eq!(l.escrever(&r), t);
}

#[track_caller]
fn nega(t: &str, diz: &str) {
    recusou(Linha::ler(t, &Registro::default()), diz);
}

#[test]
fn toda_ordem_da_tabela_vai_e_volta() {
    for m in MOLDES {
        assert!(Ordem::e_uma(m.exemplo), "{}", m.exemplo);
        let o = Ordem::ler(m.exemplo).unwrap_or_else(|e| panic!("{}\n{e}", m.exemplo));
        assert_eq!(o.nome, m.nome, "{}", m.exemplo);
        let escrita = o
            .escrever()
            .unwrap_or_else(|e| panic!("{}\n{e}", m.exemplo));
        assert_eq!(Ordem::ler(&escrita).unwrap(), o, "{escrita}");
        assert_eq!(Ordem::de_json(&o.em_json()).unwrap(), o, "{}", m.exemplo);
    }
}

#[test]
fn a_ordem_errada_diz_o_que_ia_ali() {
    recusou(Ordem::ler("ir para casa"), "uma versão, como v03");
    recusou(Ordem::ler("ver \"capa\" saida=/tmp/a.png"), "entre aspas");
    recusou(Ordem::ler("dançar"), "não conheço essa ordem");
    recusou(Ordem::de_json(&json!({"campo": 1})), "falta o campo ordem");
    recusou(
        Ordem::de_json(&json!({"ordem": "voar"})),
        "não entendi a ordem",
    );
    recusou(Ordem::de_json(&json!({"ordem": 3})), "ordem é um texto");
    assert!(!Ordem::e_uma("em \"capa\": engrossar ate=1.6"));
}

#[test]
fn as_ordens_do_fim_saem_da_linha() {
    let (linha, ordens) = separar("em \"capa\": engrossar ate=1.6; exportar stl");
    assert_eq!(linha, "em \"capa\": engrossar ate=1.6");
    assert_eq!(ordens, ["exportar stl"]);
}

#[test]
fn as_chaves_viram_uma_linha_para_cada_valor() {
    let l = variantes("simular em \"capa\": engrossar ate={1.2 | 1.6}").unwrap();
    assert_eq!(
        l,
        [
            (
                "1.2".to_owned(),
                "simular em \"capa\": engrossar ate=1.2".to_owned()
            ),
            (
                "1.6".to_owned(),
                "simular em \"capa\": engrossar ate=1.6".to_owned()
            ),
        ]
    );
    let l = variantes("em \"a\": x a={1|2} b={3|4|5}").unwrap();
    assert_eq!(l.len(), 6);
    assert_eq!(l[5], ("2, 5".into(), "em \"a\": x a=2 b=5".into()));
    // Sem escolha, e o JSON não é uma.
    assert!(variantes("em \"a\": x b=1").unwrap().is_empty());
    assert!(variantes("x v={\"a\": \"b|c\"}").unwrap().is_empty());
    recusou(variantes("x a={1 | }"), "valor vazio");
    recusou(
        variantes("x a={1|2|3|4} b={1|2|3|4}"),
        &format!("cabem {MAIOR}"),
    );
}

#[test]
fn a_area_pode_ser_codigo_ponto_numero_ou_clique() {
    vale(
        "em A3: alisar",
        json!({"pedido": "alisar", "em": {"curta": 3}}),
    );
    vale(
        "em ponto 10,5,-30: mover z=0.5",
        json!({"pedido": "mover", "em": {"modo": "vertice", "ponto": [10.0, 5.0, -30.0]}, "z": 0.5}),
    );
    vale(
        "em face 1,2,3: alisar",
        json!({"pedido": "alisar", "em": {"modo": "face", "ponto": [1.0, 2.0, 3.0]}}),
    );
    vale(
        "em vértice 1234 de v03: alisar",
        json!({"pedido": "alisar", "em": {"modo": "vertice", "numero": 1234, "de": "v03"}}),
    );
    vale(
        "em aresta 12: alisar",
        json!({"pedido": "alisar", "em": {"modo": "aresta", "numero": 12}}),
    );
    vale(
        "em clique 350,420 de \"frente.png\": alisar",
        json!({"pedido": "alisar", "em": {"clique": [350.0, 420.0], "de": "frente.png"}}),
    );
    nega(
        "em vértice 1.5: alisar",
        "vai com o número dela ou com x,y,z",
    );
    nega(
        "em vértice 3 de ontem: alisar",
        "a versão em que o número foi lido",
    );
    nega("em clique 3,4: alisar", "faltou a imagem");
    nega("em clique 3,4 de \"\": alisar", "entre aspas");
    for ruim in [
        json!({"curta": "x"}),
        json!({"numero": -1}),
        json!({"clique": 3}),
        json!({"modo": "x", "ponto": [1, 2, 3]}),
    ] {
        recusou(
            Linha::de_json(&json!({"pedido": "alisar", "em": ruim})),
            "não entendi a área",
        );
    }
}

#[test]
fn o_plano_b_vai_e_volta() {
    vale(
        "em \"capa\": engrossar ate=1.6 senão ate=1.2 senão perguntar",
        json!({"passos": [{"pedido": "engrossar", "em": "capa", "ate": 1.6,
                           "senao": [{"ate": 1.2}, "perguntar"]}]}),
    );
}

#[test]
fn as_acoes_em_frase_viram_pedidos() {
    vale(
        "em \"olho direito\": igual a \"olho esquerdo\" com cor",
        json!({"pedido": "igualar", "em": "olho direito", "de": "olho esquerdo", "cor": true}),
    );
    vale(
        "em \"olho direito\": igual a \"olho esquerdo\"",
        json!({"pedido": "igualar", "em": "olho direito", "de": "olho esquerdo"}),
    );
    vale(
        "em \"nariz\": aumentar 10%",
        json!({"pedido": "aumentar", "em": "nariz", "porcento": 10}),
    );
    vale(
        "em \"nariz\": aumentar 0.5 mm",
        json!({"pedido": "aumentar", "em": "nariz", "mm": 0.5}),
    );
    vale(
        "em vértice 5: ir para 10,5,30",
        json!({"pedido": "ir_para", "em": {"modo": "vertice", "numero": 5}, "ponto": [10.0, 5.0, 30.0]}),
    );
    vale(
        "em \"queixo\": como em v120",
        json!({"pedido": "como", "em": "queixo", "versao": "v120"}),
    );
    nega("em \"nariz\": aumentar muito", "diga quanto");
    nega("em \"nariz\": aumentar 10", "diga quanto");
    nega("em \"a\": igual a", "a outra área, entre aspas");
    nega("em \"a\": como em ontem", "vai a versão");
    nega("consertar problemas", "vai `onde`");
}
