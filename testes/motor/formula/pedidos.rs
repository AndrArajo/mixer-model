//! Os pedidos simples da peça por fórmula, em JSON e na linha curta.

use super::{entre, volume};
use crate::{comum::consta, pedir::Balcao};
use motor::{
    Cena, Malha,
    camadas::Config,
    contrato::Registro,
    formas,
    linha::{Linha, Saber, completar},
};
use serde_json::json;
use std::f64::consts::PI;

fn aberto(nome: &str) -> Balcao {
    Balcao::novo(nome, &Cena::de("Figura", formas::caixa(20.0, 20.0, 30.0)))
}

fn malha(b: &Balcao, peca: &str) -> Malha {
    let c = b.s.cena();
    c.objetos[c.peca(peca).unwrap()].malha.clone()
}

#[test]
fn a_linha_e_o_json_fazem_a_mesma_peca() {
    let mut a = aberto("pedido-linha");
    for l in [
        "construir peca=base forma=cilindro diametro=60 altura=4 x=100",
        "construir peca=base parte=pinos forma=cilindro diametro=5 altura=4 x=100 y=15 z=4",
        "construir peca=base parte=furo forma=furo diametro=\"pinos_diametro + 2 * folga(pino)\" altura=4 x=100",
    ] {
        assert_eq!(a.seguir(l).unwrap().recusa, None, "{l}");
    }
    let mut b = aberto("pedido-json");
    b.certo(json!({"pedido": "construir", "peca": "base", "forma": "cilindro", "diametro": 60, "altura": 4, "x": 100}));
    b.certo(
        json!({"pedido": "construir", "peca": "base", "parte": "pinos", "forma": "cilindro",
        "diametro": 5, "altura": 4, "x": 100, "y": 15, "z": 4}),
    );
    let v = b.certo(
        json!({"pedido": "construir", "peca": "base", "parte": "furo", "forma": "furo",
        "diametro": "pinos_diametro + 2 * folga(pino)", "altura": 4, "x": 100}),
    );
    consta(&v.valores, "furo_diametro pinos_diametro + 2 * folga(pino)");
    assert!(malha(&a, "base") == malha(&b, "base"));
    let certo = PI * (900.0 - 2.8 * 2.8 + 2.5 * 2.5) * 4.0;
    entre(volume(&malha(&a, "base")), certo - 8.0, certo + 0.5);
    // Trocar pelos dois jeitos.
    a.seguir("trocar peca=base medida=diametro valor=70")
        .unwrap();
    let t = b.certo(json!({"pedido": "trocar", "peca": "base", "medida": "diametro", "valor": 70}));
    consta(&t.passos[0].avisos, "base: diametro: de 60 para 70 mm");
    assert!(malha(&a, "base") == malha(&b, "base"));
    entre(malha(&a, "base").medir().maximo[0], 134.99, 135.0);
}

#[test]
fn simular_diz_o_que_muda_e_nao_muda() {
    let mut b = aberto("pedido-simula");
    b.certo(json!({"pedido": "construir", "peca": "base", "forma": "cilindro", "diametro": 60, "altura": 4, "x": 100}));
    let antes = b.s.cena().clone();
    let a = b
        .simular(json!({"pedido": "trocar", "medida": "diametro", "valor": 50}))
        .unwrap();
    assert_eq!(a.recusa, None);
    consta(&a.passos[0].avisos, "diametro: de 60 para 50 mm");
    assert!(*b.s.cena() == antes);
}

#[test]
fn cada_forma_pronta_sai_com_as_medidas_dela() {
    let mut b = aberto("pedido-formas");
    let l = [
        (
            "caixa",
            json!({"largura": 10, "fundo": 6, "altura": 4, "canto": 1}),
            10.0,
        ),
        (
            "cone",
            json!({"diametro": 10, "topo": 4, "altura": 5}),
            10.0,
        ),
        ("esfera", json!({"diametro": 10}), 10.0),
        ("anel", json!({"diametro": 20, "tubo": 3}), 23.0),
        ("rosca", json!({"rosca": "M10x1", "altura": 8}), 10.0),
        (
            "texto",
            json!({"texto": "I", "altura": 10, "espessura": 2}),
            0.0,
        ),
    ];
    for (i, (forma, campos, x)) in l.into_iter().enumerate() {
        let mut p =
            json!({"pedido": "construir", "peca": forma, "forma": forma, "x": 100, "y": 60 * i});
        p.as_object_mut()
            .unwrap()
            .extend(campos.as_object().unwrap().clone());
        b.certo(p);
        let m = malha(&b, forma);
        volume(&m);
        let c = m.medir();
        if x > 0.0 {
            entre(c.maximo[0] - c.minimo[0], x - 0.03, x + 0.03);
        }
    }
    b.certo(
        json!({"pedido": "construir", "peca": "esfera", "parte": "bicos", "forma": "cilindro",
        "diametro": 2, "altura": 8, "x": 3, "vezes": 4, "faz": "unir"}),
    );
}

#[test]
fn o_que_falta_ou_sobra_e_dito() {
    let mut b = aberto("pedido-recusa");
    for (p, diz) in [
        (
            json!({"peca": "a", "forma": "cilindro", "diametro": 5}),
            "para cilindro, diga altura",
        ),
        (
            json!({"peca": "a", "forma": "caixa", "altura": 5}),
            "para caixa, diga largura",
        ),
        (
            json!({"peca": "a", "forma": "esfera", "diametro": 5, "tubo": 2}),
            "tubo não serve para esfera",
        ),
        (
            json!({"peca": "a", "forma": "esfera", "diametro": 5, "texto": "a"}),
            "texto não serve para esfera",
        ),
        (
            json!({"peca": "a", "forma": "texto", "altura": 5, "espessura": 1}),
            "para texto, diga texto",
        ),
        (json!({"peca": "a"}), "diga a forma, ou os passos"),
        (
            json!({"peca": "a", "altura": 3, "passos": [{"forma": {"tipo": "esfera", "raio": 3}}]}),
            "vai dentro de medidas",
        ),
        (
            json!({"peca": "Figura", "forma": "esfera", "diametro": 5}),
            "já há a peça Figura",
        ),
    ] {
        let mut p = p;
        p["pedido"] = json!("construir");
        b.negado(p, diz);
    }
    let trocar = |v: serde_json::Value| {
        let mut v = v;
        v["pedido"] = json!("trocar");
        v
    };
    b.negado(
        trocar(json!({"medida": "a", "valor": 2})),
        "não há peça por fórmula aqui",
    );
    b.negado(
        json!({"pedido": "esculpir", "peca": "Figura"}),
        "já é malha",
    );
    b.certo(json!({"pedido": "construir", "peca": "base", "x": 100, "forma": "cilindro", "diametro": 30, "altura": 4}));
    let nega = |b: &mut Balcao, p, diz: &str| {
        let r = b.pedir(p).unwrap().recusa.expect(diz);
        assert!(r.motivo.contains(diz), "{r:?}");
        r.saidas
    };
    nega(
        &mut b,
        trocar(json!({"medida": "diametr", "valor": 2})),
        "não há a medida diametr",
    );
    nega(
        &mut b,
        trocar(json!({"medida": "diametro"})),
        "diga o valor novo",
    );
    nega(&mut b, trocar(json!({"valor": 3})), "diga qual medida");
    nega(
        &mut b,
        trocar(json!({"peca": "Figura", "medida": "diametro", "valor": 3})),
        "Figura é malha",
    );
    let s = nega(
        &mut b,
        json!({"pedido": "esculpir", "peca": "base"}),
        "o que continua exato em base?",
    );
    consta(&s, "exato=nada");
    b.certo(json!({"pedido": "construir", "peca": "base", "parte": "pino", "x": 100, "z": 4, "forma": "cilindro", "diametro": 6, "altura": 4}));
    let s = nega(
        &mut b,
        json!({"pedido": "esculpir", "peca": "base"}),
        "o que continua exato",
    );
    consta(&s, "exato=pino");
    let e = b.certo(json!({"pedido": "esculpir", "peca": "base", "exato": ["pino"]}));
    consta(&e.valores, "margem 1 mm");
    b.certo(json!({"pedido": "esculpir", "peca": "base", "exato": ["nada"]}));
    let c = b.s.cena();
    assert!(c.objetos[c.peca("base").unwrap()].formula.is_none());
}

/// Cada pedido da fórmula vai de linha para JSON e volta igual, e o Tab oferece os campos dele.
#[test]
fn ida_e_volta_e_tab_dos_pedidos_da_formula() {
    let r = Registro::de(&Config::padrao());
    for t in [
        "construir peca=base forma=cilindro diametro=60 altura=4",
        "construir peca=base parte=furo forma=furo diametro=\"d + 2 * folga(pino)\" altura=4",
        "trocar peca=base medida=diametro valor=70",
        "esculpir peca=base exato=pinos,furo,apoio",
        "em \"olho direito\": contornar marca=sulco comprimento=8 altura=4 largura=0.8 profundidade=0.4",
    ] {
        let l = Linha::ler(t, &r).unwrap();
        let v = l.em_json();
        let volta = Linha::de_json(&v).unwrap();
        assert_eq!(volta.em_json(), v, "{t}");
        let escrita = volta.escrever(&r);
        assert_eq!(Linha::ler(&escrita, &r).unwrap().em_json(), v, "{escrita}");
    }
    let tab = |t: &str| completar(t, &r, &Saber::default()).opcoes.join(" ");
    for (t, tem) in [
        ("cons", "construir"),
        ("construir forma=ci", "cilindro"),
        ("construir dia", "diametro="),
        ("trocar med", "medida="),
        ("em \"olho direito\": contornar marca=su", "sulco"),
    ] {
        assert!(tab(t).contains(tem), "{t}: {}", tab(t));
    }
}
