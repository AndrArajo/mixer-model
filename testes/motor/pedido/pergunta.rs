//! Itens 8.20, 8.57 e 8.58: a escrita das perguntas, das partes juntas e das medidas de outra área.

use crate::comum::recusou;
use motor::{
    contrato::Registro,
    linha::{Condicao, Conta, Linha, Pergunta},
};
use serde_json::{Value, json};

/// A pergunta escrita, o JSON e a volta dizem o mesmo.
#[track_caller]
fn vai_e_volta(t: &str) -> (Value, String) {
    let p = Pergunta::ler(t).unwrap_or_else(|e| panic!("{t}\n{e}"));
    let (v, escrita) = (p.em_json(), p.escrever());
    let volta = Pergunta::ler(&escrita).unwrap_or_else(|e| panic!("{t}\n{escrita}\n{e}"));
    assert_eq!(volta, p, "{t}\nvirou\n{escrita}");
    assert_eq!(Pergunta::de_json(&v).unwrap(), p, "{t}\nvirou\n{v}");
    (v, escrita)
}

#[test]
fn a_pergunta_vira_json() {
    for (t, v) in [
        (
            "mostrar nome, parede de partes onde parede < 1.2 em ordem de parede decrescente até 5",
            json!({"mostrar": ["nome", "parede"], "de": "partes", "condicao": "parede < 1.2",
                   "ordem": "parede", "decrescente": true, "ate": 5}),
        ),
        (
            "mostrar peca, contar, menor parede de partes por peca",
            json!({"mostrar": ["peca", "contar", "menor parede"], "de": "partes", "por": "peca"}),
        ),
        (
            "mostrar a.nome, folga de (partes onde area > 3) a com partes b onde a perto de b até 0.5 mm e folga > 0.1",
            json!({"mostrar": ["a.nome", "folga"], "de": "pares", "a": "area > 3",
                   "relacao": "perto", "ate_mm": 0.5, "condicao": "folga > 0.1"}),
        ),
        (
            "mostrar parede de \"braço direito\"",
            json!({"mostrar": ["parede"], "area": "braço direito"}),
        ),
    ] {
        assert_eq!(vai_e_volta(t), (v, t.to_owned()));
    }
}

#[test]
fn sem_dizer_as_colunas_vem_as_de_sempre() {
    for (t, tem) in [
        (
            "mostrar problemas até 5",
            "mostrar codigo, tipo, peca, texto, lugar de problemas até 5",
        ),
        (
            "Mostrar PEÇAS",
            "mostrar peca, parede, area, altura de peças",
        ),
        (
            "mostrar versoes",
            "mostrar versao, base, rotulo, descricao de versões",
        ),
        (
            "mostrar \"capa\"",
            "mostrar parede, menor_parede, area, largura, fundo, altura de \"capa\"",
        ),
        (
            "mostrar partes por lado",
            "mostrar lado, contar de partes por lado",
        ),
        (
            "mostrar média parede de partes por lado",
            "mostrar lado, média parede de partes por lado",
        ),
        (
            "mostrar (partes onde furos > 0 unir partes onde parede < 1)",
            "mostrar parte, nome, parede, area de partes onde furos > 0 ou parede < 1",
        ),
        (
            "mostrar partes tirar partes onde em \"rosto\"",
            "mostrar parte, nome, parede, area de partes onde não em \"rosto\"",
        ),
        (
            "mostrar (partes onde x > 0) cruzar (partes onde y > 0) onde z > 1 ou z < 0",
            "mostrar parte, nome, parede, area de partes onde (x > 0 e y > 0) e (z > 1 ou z < 0)",
        ),
        (
            "mostrar partes unir partes onde x > 0",
            "mostrar parte, nome, parede, area de partes",
        ),
    ] {
        assert_eq!(vai_e_volta(t).1, tem);
    }
}

#[test]
fn a_pergunta_errada_diz_o_que_cabe() {
    for (t, diz) in [
        ("em tudo: alisar", "começa com `mostrar`"),
        ("mostrar", "esperava uma coluna"),
        ("mostrar nome", "vai `de` e a lista"),
        ("mostrar nome de coisas", "a lista é partes"),
        ("mostrar nome de \" \"", "a área está vazia"),
        ("mostrar cor de partes", "não conheço cor. Existem: parede"),
        (
            "mostrar parede de problemas",
            "não conheço parede. Existem: codigo",
        ),
        ("mostrar nome, contar de partes", "use `por nome`"),
        ("mostrar nome de partes por peca", "peça também contar"),
        ("mostrar menor nome de partes", "nome é texto"),
        (
            "mostrar nome de partes em ordem de contar",
            "a ordem é por um campo",
        ),
        (
            "mostrar contar de partes em ordem de parede",
            "a conta junta várias",
        ),
        ("mostrar partes até 0", "quantas linhas"),
        ("mostrar partes até 1.5", "quantas linhas"),
        ("mostrar partes em fila", "em ordem de COLUNA"),
        ("mostrar partes por 3", "vai uma coluna"),
        ("mostrar partes; alisar", "não entendi `; alisar`"),
        ("mostrar partes tirar partes", "não deixa nenhuma"),
        ("mostrar (\"capa\")", "partes onde em"),
        ("mostrar partes a", "para cruzar"),
        ("mostrar partes a com partes b", "para cruzar"),
        (
            "mostrar partes a com partes b onde a longe de b",
            "a relação é",
        ),
        (
            "mostrar partes a com partes b onde a par em b",
            "termina em `de b`",
        ),
        (
            "mostrar partes a com partes b onde a perto de b",
            "perto até quanto",
        ),
        (
            "mostrar partes a com partes b onde a perto de b até 0 mm",
            "maior que zero",
        ),
        (
            "mostrar nome de partes a com partes b onde a encosta em b",
            "a.nome",
        ),
    ] {
        recusou(Pergunta::ler(t), diz);
    }
    for (v, diz) in [
        (json!([1]), "grupo de campos"),
        (json!({"mostrar": 3}), "lista das colunas"),
        (json!({"mostrar": ["nome x"]}), "não entendi a coluna"),
        (
            json!({"mostrar": [], "de": "nada"}),
            "não conheço a lista nada",
        ),
        (
            json!({"mostrar": [], "de": "partes", "area": "x"}),
            "não os dois",
        ),
        (
            json!({"mostrar": [], "de": "pares"}),
            "não conheço a relação",
        ),
        (
            json!({"mostrar": [], "de": "pares", "relacao": "perto"}),
            "ate_mm",
        ),
        (json!({"mostrar": [], "cor": 1}), "não tem o campo cor"),
        (json!({"mostrar": [], "ate": 0}), "não mostra nada"),
    ] {
        recusou(Pergunta::de_json(&v), diz);
    }
    recusou(
        Linha::ler("em tudo: alisar; mostrar partes", &Registro::default()),
        "vai sozinho",
    );
}

#[test]
fn a_medida_de_outra_area_entra_na_conta() {
    let r = Registro::default();
    for (t, fica) in [
        ("em \"a\": engrossar ate=parede de \"b\"", "parede de \"b\""),
        (
            "em \"a\": engrossar ate=menor parede de \"b\" + 0.2",
            "menor parede de \"b\" + 0.2",
        ),
        (
            "em \"a\": engrossar ate=parede típica de \"b\"",
            "típica parede de \"b\"",
        ),
        (
            "em \"a\": engrossar ate=2 * largura de \"b\"",
            "2 * largura de \"b\"",
        ),
    ] {
        let l = Linha::ler(t, &r).unwrap();
        assert_eq!(l.em_json()["ate"], json!(fica), "{t}");
        assert_eq!(Linha::ler(&l.escrever(&r), &r).unwrap(), l);
        assert_eq!(l.medidas()[0].len(), 1);
    }
    let l = Linha::ler(
        "em partes onde (parede < parede de \"b\" ou não altura entre -x de \"c\" e 9): alisar",
        &r,
    )
    .unwrap();
    let m = l.medidas();
    assert_eq!((m[0].len(), m[0][0].0.as_str()), (2, "onde"));
    for (t, diz) in [
        ("nome de \"b\"", "não é uma medida"),
        ("menor altura de \"b\"", "uma medida só"),
        ("parede fina de \"b\"", "não entendi parede fina"),
        ("parede de \"\"", "de qual área"),
        ("cor de \"b\"", "não conheço cor"),
    ] {
        recusou(Conta::ler(t), diz);
    }
}

#[test]
fn qualquer_pergunta_vai_e_volta() {
    let mut semente = 11_u64;
    let mut um = |l: &[&'static str]| {
        semente = semente
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963);
        l[(semente >> 33) as usize % l.len()]
    };
    let campo = ["parede", "area", "furos", "x"];
    let cond = [
        "parede < 1",
        "não em \"a\"",
        "(x > 1 ou nome = \"b\")",
        "area > menor parede de \"c\" - 1",
        "furos = 0 ou z entre 1 e 2",
    ];
    for _ in 0..3000 {
        let c = um(&campo);
        let par = um(&["", "", "a."]);
        let (colunas, por) = match um(&["1", "2", "3"]) {
            "1" => (format!("{par}{c}, {par}nome"), String::new()),
            "2" => (
                format!(
                    "contar, {} {par}{c}",
                    um(&["menor", "maior", "média", "somar"])
                ),
                String::new(),
            ),
            _ => (format!("contar, maior {par}{c}"), format!(" por {par}lado")),
        };
        let ordem = match (por.is_empty(), colunas.contains("contar")) {
            (true, false) => format!(" em ordem de {par}{c}"),
            (false, _) => " em ordem de contar".into(),
            _ => String::new(),
        };
        let lista = match (par, um(&["1", "2", "3"])) {
            ("", "1") => format!("partes onde {}", um(&cond)),
            ("", "2") => format!(
                "(partes onde {}) {} (partes onde {}) onde {}",
                um(&cond),
                um(&["unir", "cruzar", "tirar"]),
                um(&cond),
                um(&cond)
            ),
            ("", _) => um(&["peças", "partes", "\"braço\""]).into(),
            _ => format!(
                "(partes onde {}) a com partes b onde a {}{}",
                um(&cond),
                um(&[
                    "encosta em b",
                    "par de b",
                    "na mesma peça de b",
                    "perto de b até 2 mm"
                ]),
                um(&["", " e folga > 1", " e (b.x > 1 ou a.nome = \"z\")"])
            ),
        };
        let fim = um(&["", " até 3"]);
        let desce = if ordem.is_empty() {
            ""
        } else {
            um(&["", " decrescente"])
        };
        vai_e_volta(&format!(
            "mostrar {colunas} de {lista}{por}{ordem}{desce}{fim}"
        ));
    }
    // A condição de outra lista tem os campos dela.
    recusou(
        Condicao::ler_com("parede < 1", &motor::linha::DA_VERSAO),
        "não conheço parede",
    );
}

#[test]
fn a_conta_vale_em_campo_que_aceita_mais_de_um_tipo() {
    let r = Registro::default();
    let nomes = motor::linha::Nomes::default();
    for (t, v) in [
        ("em \"a\": escalar fator=1 + 0.2", json!(1.2)),
        ("em \"a\": escalar fator=1.5", json!(1.5)),
        ("em \"a\": escalar fator=1,2,1", json!([1, 2, 1])),
    ] {
        let l = Linha::ler(t, &r).unwrap().ajustar(&r, &nomes).unwrap().0;
        assert_eq!(l.passos[0].campos["fator"], v, "{t}");
    }
}
