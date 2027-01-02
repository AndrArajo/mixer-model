//! Os nomes da linha dentro de `passos`: viram os de sempre antes de tudo, e o erro fala com o
//! nome que a pessoa escreveu.

use super::usar::Mesa;
use crate::{
    comum::{consta, recusou},
    pedir::Balcao,
};
use motor::{Cena, camadas::Config, contrato::Registro, formas, formula::Formula, plano::Plano};
use serde_json::{Value, json};

/// Cada forma com os nomes da linha e com os de sempre.
fn pares() -> [(&'static str, Value, Value); 9] {
    [
        (
            "caixa",
            json!({"forma": {"tipo": "caixa", "largura": 10, "fundo": "f", "altura": 4, "chanfro": 1, "canto": 2}, "x": 3, "z": "f"}),
            json!({"forma": {"tipo": "caixa", "lados": [10, "f", 4], "chanfro_topo": 1, "canto": 2}, "posicao": [3, 0, "f"]}),
        ),
        (
            "quadrada",
            json!({"forma": {"tipo": "caixa", "largura": 10, "altura": 4}}),
            json!({"forma": {"tipo": "caixa", "lados": [10, 10, 4]}}),
        ),
        (
            "cilindro",
            json!({"forma": {"tipo": "cilindro", "diametro": 9, "altura": 4, "canto": 1}}),
            json!({"forma": {"tipo": "cilindro", "diametro": 9, "altura": 4, "canto_topo": 1}}),
        ),
        (
            "cone",
            json!({"forma": {"tipo": "cone", "diametro": 10, "topo": 5, "altura": 3}}),
            json!({"forma": {"tipo": "cone", "diametro": 10, "diametro_topo": 5, "altura": 3}}),
        ),
        (
            "anel",
            json!({"forma": {"tipo": "anel", "diametro": "f + 14", "tubo": 2}}),
            json!({"forma": {"tipo": "anel", "raio": "(f + 14) / 2", "tubo": 2}}),
        ),
        (
            "anel_numero",
            json!({"forma": {"tipo": "anel", "diametro": 20, "tubo": 2}}),
            json!({"forma": {"tipo": "anel", "raio": "20 / 2", "tubo": 2}}),
        ),
        (
            "rosca",
            json!({"forma": {"tipo": "rosca", "rosca": "M10x1", "altura": 6, "chanfro": 1}}),
            json!({"forma": {"tipo": "rosca", "norma": "M10x1", "comprimento": 6, "entrada_topo": 1}}),
        ),
        (
            "roda",
            json!({"forma": {"tipo": "cilindro", "raio": 5, "altura": 2}, "x": 4, "vezes": 6}),
            json!({"forma": {"tipo": "cilindro", "raio": 5, "altura": 2}, "posicao": [4, 0, 0],
                "repetir": {"vezes": 6, "gira": "360 / 6"}}),
        ),
        (
            "conjunto",
            json!({"forma": {"tipo": "conjunto", "passos": [
                {"forma": {"tipo": "cone", "diametro": 10, "topo": 5, "altura": 3}, "y": 2}]}}),
            json!({"forma": {"tipo": "conjunto", "passos": [
                {"forma": {"tipo": "cone", "diametro": 10, "diametro_topo": 5, "altura": 3}, "posicao": [0, 2, 0]}]}}),
        ),
    ]
}

fn vazia() -> Cena {
    let mut c = Cena::de("Figura", formas::caixa(20.0, 20.0, 30.0));
    c.objetos[0].posicao = [200.0, 0.0, 0.0];
    c
}

fn peca(nome: &str, passos: &Value) -> Value {
    json!({"op": "peca_formula", "nome": nome, "medidas": {"f": 6}, "passos": passos})
}

/// Com um passo só, no plano, no pedido e na fórmula de um arquivo.
#[test]
fn os_dois_nomes_dao_a_mesma_peca_e_a_mesma_formula_guardada() {
    let mut m = Mesa::nova("apelidos-op", &vazia());
    let mut b = Balcao::novo("apelidos-pedido", &vazia());
    for (nome, da_linha, de_sempre) in pares() {
        let velho = format!("{nome}_velho");
        m.certo(peca(&velho, &json!([de_sempre])));
        m.certo(peca(nome, &json!([da_linha])));
        let (a, c) = (m.peca(&velho).clone(), m.peca(nome).clone());
        assert!(a.malha == c.malha, "{nome}");
        let guardada = |o: &motor::Objeto| serde_json::to_string(&o.formula).unwrap();
        assert_eq!(guardada(&a), guardada(&c), "{nome}");
        b.certo(
            json!({"pedido": "construir", "peca": nome, "medidas": {"f": 6}, "passos": [da_linha]}),
        );
        let s = b.s.cena();
        assert_eq!(guardada(&s.objetos[s.peca(nome).unwrap()]), guardada(&a));
        let f =
            |p: &Value| Formula::escrita(&json!({"medidas": {"f": 6}, "passos": [p]}).to_string());
        assert_eq!(f(&da_linha).unwrap(), f(&de_sempre).unwrap(), "{nome}");
    }
    // O que se grava também só tem os nomes de sempre, e o plano sem eles não muda em nada.
    let velho = json!({"operacoes": [peca("a", &json!([pares()[0].2]))]});
    let novo = json!({"operacoes": [peca("a", &json!([pares()[0].1]))]});
    let de = |v: &Value| Plano::ler(v).unwrap().guardado(&Registro::default());
    assert_eq!(
        de(&novo)["operacoes"][0]["passos"][0]["forma"],
        velho["operacoes"][0]["passos"][0]["forma"]
    );
    assert_eq!(de(&velho).to_string(), velho.to_string());
}

fn erro(forma: Value) -> String {
    erro_do_passo(json!({"forma": forma}))
}

fn erro_do_passo(passo: Value) -> String {
    let p = json!({"nome": "k", "passos": [passo]});
    Registro::default()
        .chamar("peca_formula", &p)
        .map(|_| ())
        .unwrap_err()
}

#[test]
fn nome_novo_com_o_antigo_e_recusado_dizendo_os_dois() {
    for (forma, a, b) in [
        (
            json!({"tipo": "caixa", "lados": [1, 2, 3], "altura": 4}),
            "altura",
            "lados",
        ),
        (
            json!({"tipo": "cone", "diametro": 3, "altura": 4, "topo": 1, "diametro_topo": 1}),
            "topo",
            "diametro_topo",
        ),
        (
            json!({"tipo": "rosca", "rosca": "M10x1", "norma": "M10x1", "altura": 4}),
            "rosca",
            "norma",
        ),
        (
            json!({"tipo": "rosca", "rosca": "M10x1", "comprimento": 3, "altura": 4}),
            "altura",
            "comprimento",
        ),
        (
            json!({"tipo": "anel", "raio": 3, "diametro": 4, "tubo": 1}),
            "diametro",
            "raio",
        ),
        (
            json!({"tipo": "furo", "raio": 3, "altura": 4, "canto": 1, "canto_topo": 1}),
            "canto",
            "canto_topo",
        ),
    ] {
        recusou::<()>(
            Err(erro(forma)),
            &format!("passos[0].forma: diga {a} ou {b}, um dos dois"),
        );
    }
    let bola = json!({"tipo": "esfera", "raio": 1});
    for (p, diz) in [
        (
            json!({"forma": bola, "x": 1, "posicao": [0, 0, 0]}),
            "passos[0]: diga x ou posicao, um dos dois",
        ),
        (
            json!({"forma": bola, "vezes": 2, "repetir": {"vezes": 2}}),
            "passos[0]: diga vezes ou repetir",
        ),
    ] {
        recusou::<()>(Err(erro_do_passo(p)), diz);
    }
    let texto = json!({"passos": [{"forma": bola, "x": 1, "posicao": [0, 0, 0]}]}).to_string();
    recusou(
        Formula::escrita(&texto),
        "fórmula: passos[0]: diga x ou posicao",
    );
}

#[test]
fn o_erro_fala_com_o_nome_que_a_pessoa_escreveu() {
    for (forma, diz) in [
        (
            json!({"tipo": "cone", "diametro": 9, "topo": true, "altura": 3}),
            "passos[0].forma.topo precisa ser",
        ),
        (
            json!({"tipo": "caixa", "largura": 9, "altura": []}),
            "passos[0].forma.altura precisa ser",
        ),
        (
            json!({"tipo": "caixa", "largura": 9, "fundo": 3}),
            "falta passos[0].forma.altura",
        ),
        (
            json!({"tipo": "caixa", "altura": 9}),
            "falta passos[0].forma.largura",
        ),
        (
            json!({"tipo": "caixa"}),
            "falta passos[0].forma.lados (ou largura, fundo, altura)",
        ),
        (
            json!({"tipo": "rosca", "rosca": "M10x1"}),
            "falta passos[0].forma.comprimento (ou altura)",
        ),
        (
            json!({"tipo": "anel", "diametro": true, "tubo": 1}),
            "passos[0].forma.diametro precisa ser",
        ),
        (
            json!({"tipo": "cone", "diametro": 9, "topoo": 1, "altura": 3}),
            "Quis dizer topo?",
        ),
    ] {
        let e = erro(forma);
        assert!(e.contains(diz), "{e}");
    }
    // Num cilindro não há topo, e quem já disse o tipo não o errou.
    let e = erro(json!({"tipo": "cilindro", "diametro": 9, "topo": 1, "altura": 3}));
    assert!(
        !e.contains("Quis dizer tipo") && e.contains("canto_topo (ou canto)"),
        "{e}"
    );
    let e = erro_do_passo(json!({"forma": {"tipo": "esfera", "raio": 1}, "x": 1, "y": true}));
    assert!(e.contains("passos[0].y precisa ser"), "{e}");
    // O de fora não toma o nome do de dentro.
    let e = erro_do_passo(json!({"x": 1, "forma": {"tipo": "conjunto", "passos": [
        {"forma": {"tipo": "esfera", "raio": 1}, "posicao": [true, 0, 0]}]}}));
    assert!(e.contains("forma.passos[0].posicao[0] precisa ser"), "{e}");
}

/// O erro da conta só aparece quando a peça é feita.
#[test]
fn o_erro_da_conta_tambem_fala_com_o_nome_escrito() {
    let caixa = |h: f64| json!([{"forma": {"tipo": "caixa", "largura": 9, "altura": h}}]);
    let cone = json!([{"forma": {"tipo": "cone", "diametro": 9, "altura": 3, "topo": -1}}]);
    let longe = json!([{"forma": {"tipo": "esfera", "raio": 1}, "x": 2000}]);
    let mut m = Mesa::nova("apelidos-conta", &vazia());
    let mut b = Balcao::novo("apelidos-conta-pedido", &vazia());
    for (passos, diz) in [
        (caixa(-2.0), "passo 1, altura = -2 mm"),
        (cone, "passo 1, topo = -1 mm"),
        (longe, "passo 1, x = 2000"),
    ] {
        m.negado(peca("a", &passos), diz);
        b.negado(
            json!({"pedido": "construir", "peca": "a", "passos": passos}),
            diz,
        );
        let mut junta = passos.clone();
        junta[0]["nome"] = json!("p");
        let diz = diz.replace("passo 1", "passo 1 (p)");
        m.negado(
            json!({"op": "juntar_formula", "peca": "Figura", "passos": junta}),
            &diz,
        );
    }
    // Com os dois jeitos no mesmo pedido, não dá para saber de qual se fala: fica o de sempre.
    let dois = json!([{"forma": {"tipo": "cone", "diametro": 9, "altura": 3, "topo": 1}},
        {"forma": {"tipo": "cone", "diametro": 9, "altura": 3, "diametro_topo": -1}}]);
    m.negado(peca("a", &dois), "passo 2, diametro_topo = -1 mm");
}

#[test]
fn o_manual_mostra_os_dois_nomes() {
    let r = Registro::de(&Config::padrao());
    for t in [
        r.contrato("peca_formula").unwrap().manual(),
        r.contrato("juntar_formula").unwrap().manual(),
        r.verbo("construir").unwrap().manual(),
    ] {
        assert!(
            t.contains("posicao (ou x, y, z), repetir (ou vezes)"),
            "{t}"
        );
        assert!(
            t.contains("caixa: lados (ou largura, fundo, altura), chanfro_topo (ou chanfro)"),
            "{t}"
        );
        assert!(t.contains("anel: raio (ou diametro, o dobro dele)"), "{t}");
        assert!(
            t.contains("rosca: norma (ou rosca), comprimento (ou altura)"),
            "{t}"
        );
    }
}

/// Plug-in com um campo `passos` dele não tem nada a ver com a fórmula.
#[test]
fn so_a_formula_tem_os_apelidos() {
    let v =
        json!({"op": "outro.passos", "passos": [{"x": 1, "forma": {"tipo": "cone", "topo": 1}}]});
    let g = Plano::ler(&v).unwrap().guardado(&Registro::default());
    assert_eq!(g, v);
}

#[test]
fn raio_na_linha() {
    let mut b = Balcao::novo("apelidos-raio", &vazia());
    for (forma, resto) in [
        ("cilindro", "altura=4"),
        ("cone", "altura=4 topo=2"),
        ("esfera", ""),
        ("anel", "tubo=2"),
    ] {
        for (nome, campo) in [("r", "raio=6"), ("d", "diametro=12")] {
            let l = format!("construir peca={forma}_{nome} forma={forma} {campo} {resto}");
            assert_eq!(b.seguir(&l).unwrap().recusa, None, "{l}");
        }
        let c = b.s.cena();
        let m = |n: &str| {
            c.objetos[c.peca(&format!("{forma}_{n}")).unwrap()]
                .malha
                .clone()
        };
        assert!(m("r") == m("d"), "{forma}");
    }
    let furo = b
        .seguir("construir peca=cilindro_r parte=f forma=furo raio=2 altura=4")
        .unwrap();
    assert_eq!(furo.recusa, None);
    assert_eq!(
        b.seguir("trocar peca=cilindro_r medida=raio valor=7")
            .unwrap()
            .recusa,
        None
    );
    let p = |v: Value| {
        let mut p = json!({"pedido": "construir", "peca": "n", "altura": 4});
        p.as_object_mut()
            .unwrap()
            .extend(v.as_object().unwrap().clone());
        p
    };
    let mut b = Balcao::novo("apelidos-raio-nao", &vazia());
    b.negado(
        p(json!({"forma": "cilindro", "raio": 3, "diametro": 6})),
        "diga diametro ou raio, um dos dois",
    );
    b.negado(
        p(json!({"forma": "cilindro"})),
        "para cilindro, diga diametro ou raio",
    );
    b.negado(
        p(json!({"forma": "caixa", "largura": 3, "raio": 6})),
        "raio não serve para caixa",
    );
}

#[test]
fn os_valores_da_linha_nao_mudam() {
    let mut b = Balcao::novo("apelidos-linha", &vazia());
    let a = b.certo(json!({"pedido": "construir", "peca": "n", "forma": "anel", "diametro": 20, "tubo": 3, "x": 1, "vezes": 2}));
    consta(&a.valores, "tubo 3 mm");
    let c = b.s.cena();
    let f = c.objetos[c.peca("n").unwrap()].formula.clone().unwrap();
    assert_eq!(
        json!(f.passos),
        json!([{"nome": "corpo", "forma": {"tipo": "anel", "raio": "diametro / 2", "tubo": "tubo / 2"},
            "posicao": ["x", 0.0, 0.0], "repetir": {"vezes": "vezes", "gira": "360 / vezes"}}])
    );
}
