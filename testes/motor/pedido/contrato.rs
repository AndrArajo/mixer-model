//! Passo 3.1: contrato, limites e manual saídos do código, e o `escalar`.

use crate::comum::{consta, recusou};
use motor::{
    Cena, Malha, Objeto,
    contrato::{Contrato, Dado, Exigencia, Registro},
    esquema::{conferir, explicar},
    formas,
    operacoes::Area,
    regiao::Forma,
    zona::Zona,
};
use serde_json::{Value, json};

fn cubo() -> Cena {
    Cena::de("Figura", formas::cubo(20.0))
}

fn escalar(cena: &mut Cena, parametros: Value) -> Result<(), String> {
    let r = Registro::default();
    let alvo: Vec<usize> = (0..cena.objetos.len()).collect();
    r.chamar("escalar", &parametros)?.aplicar(cena, &alvo)
}

fn tamanho(m: &Malha) -> [f64; 3] {
    let d = m.medir();
    [0, 1, 2].map(|i| d.maximo[i] - d.minimo[i])
}

#[test]
fn toda_operacao_nasce_com_contrato_completo() {
    let r = Registro::default();
    assert!(r.contratos().count() >= 1);
    for c in r.contratos() {
        assert!(!c.descricao.is_empty() && !c.serve_para.is_empty() && !c.altera.is_empty());
        assert!(c.mudanca_max_mm > 0.0 && c.mudanca_max_mm.is_finite());
        for (nome, campo) in c.parametros["properties"].as_object().unwrap() {
            assert!(
                campo["description"].is_string(),
                "{}.{nome} sem explicação",
                c.nome
            );
        }
        let volta: Contrato = serde_json::from_value(json!(c)).unwrap();
        assert_eq!(&volta, c);
    }
    recusou(
        r.contrato("voar"),
        "não conheço a operação voar. Existem: escalar",
    );
}

#[test]
fn o_manual_sai_do_codigo() {
    let r = Registro::default();
    let m = r.contrato("escalar").unwrap().manual();
    for parte in [
        "escalar: aumenta ou diminui",
        "fator (obrigatório): um número de 0.001 até 1000, ou lista com 3 itens",
        "regiao (opcional): \"tudo\", ou {centro, nucleo, raio, tipo: \"esfera\"}",
        "altera: forma · exige: nada · nenhum ponto anda mais de 1000 mm",
    ] {
        assert!(m.contains(parte), "falta {parte} em:\n{m}");
    }
    assert!(!m.contains("qualquer valor") && m.lines().count() <= 10);
}

#[test]
fn o_contrato_recusa_antes_de_mexer() {
    let mut c = cubo();
    for (p, diz) in [
        (json!({}), "falta fator"),
        (
            json!({"fator": 0}),
            "está fora do limite: de 0.001 até 1000",
        ),
        (json!({"fator": "2"}), "fator precisa ser um número"),
        (json!({"fator": [1, 2]}), "precisa ter 3 itens, veio 2"),
        (
            json!({"fator": 2, "eixo": "x"}),
            "não conheço eixo. Aceito: centro, fator, regiao",
        ),
        (json!({"fator": 2, "regiao": "topo"}), "só aceita \"tudo\""),
        (
            json!({"fator": 2, "regiao": {"tipo": "esfera", "centro": [0, 0, 0]}}),
            "falta regiao.raio",
        ),
        (
            json!({"fator": 2, "regiao": {"tipo": "esfera", "centro": [0, 0, 0], "raio": -1}}),
            "regiao.raio = -1 está fora do limite",
        ),
    ] {
        recusou(escalar(&mut c, p), diz);
    }
    assert_eq!(c, cubo());
}

#[test]
fn esquema_confere_cada_tipo() {
    let e = json!({
        "type": "object", "additionalProperties": false, "required": ["a"],
        "properties": {
            "a": {"type": "integer", "exclusiveMinimum": 0},
            "b": {"type": ["string", "null"], "description": "Um\nnome."},
            "c": {"type": "boolean"},
            "d": {"type": "array", "minItems": 1, "items": {"type": "number", "maximum": 5}},
            "e": {"enum": ["x", "y"]},
            "f": {"type": "array", "maxItems": 2, "items": {"$ref": "#/$defs/G"}},
            "g": {"type": "array", "minItems": 1, "maxItems": 3, "items": {}},
            "h": {"type": "number", "minimum": 1},
            "i": {"type": "estranho"},
        },
        "$defs": {"G": {"type": "object", "properties": {"z": {"type": "null"}}}},
    });
    let bom = json!({
        "a": 1, "b": null, "c": true, "d": [1.5], "e": "x", "f": [{"z": null, "livre": 1}],
        "g": [1, "x"], "h": 1,
    });
    assert_eq!(conferir(&bom, &e), Ok(()));
    for (campo, valor, diz) in [
        (
            "a",
            json!(0),
            "a = 0 está fora do limite: maior que 0 em diante",
        ),
        ("a", json!(1.5), "a precisa ser um número inteiro"),
        ("b", json!(1), "b precisa ser um texto"),
        ("c", json!("sim"), "c precisa ser true ou false"),
        (
            "d",
            json!([]),
            "d precisa ter pelo menos 1 item(ns), veio 0",
        ),
        ("d", json!([9]), "d[0] = 9 está fora do limite: até 5"),
        ("e", json!("z"), "e só aceita \"x\", \"y\""),
        ("f", json!([{"z": 1}]), "f[0].z precisa ser vazio"),
        ("f", json!([1]), "f[0] precisa ser um grupo de campos"),
        ("f", json!([{}, {}, {}]), "f precisa ter até 2 itens"),
        ("g", json!([1, 2, 3, 4]), "g precisa ter de 1 a 3 itens"),
        ("h", json!(0), "a partir de 1"),
        ("i", json!(1), "i precisa ser vazio"),
    ] {
        let mut v = bom.clone();
        v[campo] = valor;
        recusou(conferir(&v, &e), diz);
    }
    recusou(
        conferir(&json!(3), &e),
        "o pedido precisa ser um grupo de campos",
    );
    let l = explicar(&e);
    assert_eq!(
        l[0],
        "a (obrigatório): um número inteiro maior que 0 em diante."
    );
    assert_eq!(l[1], "b (opcional): um texto. Um nome.");
    assert!(l[4].contains("\"x\" | \"y\"") && l[5].contains("até 2 itens: {z}"));
    assert!(l[6].contains("qualquer valor"));
}

#[test]
fn exigencias_do_contrato() {
    let c = |e: Exigencia| Contrato {
        exige: vec![e],
        ..Registro::default().contrato("escalar").unwrap().clone()
    };
    let local = Zona::Forma(Forma::Esfera {
        centro: [0.0; 3],
        raio: 1.0,
    });
    let furada = Cena::de("Furada", formas::malha_furada());
    let mut pintada = cubo();
    pintada.objetos[0].malha.uv = vec![[[0.0; 2]; 3]; 12];
    let zona = c(Exigencia::ZonaLocal);
    assert!(zona.exigir(&cubo(), &[0], &local).is_ok());
    recusou(
        zona.exigir(&cubo(), &[0], &Zona::Tudo),
        "exige uma zona de verdade",
    );
    let fechada = c(Exigencia::MalhaFechada);
    assert!(fechada.exigir(&cubo(), &[0], &Zona::Tudo).is_ok());
    recusou(
        fechada.exigir(&furada, &[0], &Zona::Tudo),
        "malha fechada, e Furada tem",
    );
    let textura = c(Exigencia::Textura);
    assert!(textura.exigir(&pintada, &[0], &Zona::Tudo).is_ok());
    recusou(
        textura.exigir(&cubo(), &[0], &Zona::Tudo),
        "textura, e Figura não tem",
    );
    assert!(zona.manual().contains("exige: zona_local"));
}

#[test]
fn escalar_muda_o_tamanho() {
    let mut c = cubo();
    escalar(&mut c, json!({"fator": 1.5})).unwrap();
    assert_eq!(tamanho(&c.objetos[0].malha), [30.0; 3]);
    assert_eq!(
        c.objetos[0].malha.medir().minimo[2],
        0.0,
        "continua no chão"
    );
    escalar(&mut c, json!({"fator": [1, 1, 2], "centro": [0, 0, 30]})).unwrap();
    let d = c.objetos[0].malha.medir();
    assert_eq!((d.minimo[2], d.maximo[2]), (-30.0, 30.0));
    recusou(
        escalar(&mut c, json!({"fator": 100})),
        "o limite é de 1 a 1000 mm",
    );
    recusou(
        escalar(&mut cubo(), json!({"fator": 0.01})),
        "ficaria com 0.2 mm",
    );
}

#[test]
fn escalar_respeita_peca_virada_e_so_a_parte_pedida() {
    let mut c = cubo();
    // Uma peça girada 90° em Z, com a posição dela.
    let r = std::f64::consts::FRAC_1_SQRT_2;
    c.objetos[0].rotacao = [0.0, 0.0, r, r];
    c.objetos[0].posicao = [100.0, 0.0, 0.0];
    escalar(&mut c, json!({"fator": [2, 1, 1], "centro": [100, 0, 0]})).unwrap();
    let t = tamanho(&c.malha_no_lugar(0));
    assert!(
        (t[0] - 40.0).abs() < 1e-4 && (t[1] - 20.0).abs() < 1e-4,
        "{t:?}"
    );

    let bola = || Cena::de("Bola", formas::esfera([0.0, 0.0, 10.0], 10.0, 4));
    let mut c = bola();
    let topo = json!({"tipo": "esfera", "centro": [0, 0, 20], "raio": 6});
    escalar(&mut c, json!({"fator": 1.2, "regiao": topo})).unwrap();
    let pares = bola().objetos[0].malha.posicoes.clone();
    let novos = &c.objetos[0].malha.posicoes;
    assert_ne!(&pares, novos);
    for (a, b) in pares.iter().zip(novos).filter(|(a, _)| a[2] < 14.0) {
        assert_eq!(a, b, "longe da área ninguém se mexe");
    }
}

#[test]
fn a_parte_da_a_propria_zona() {
    let r = Registro::default();
    let zona = |p: Value| r.chamar("escalar", &p).unwrap().zona();
    assert_eq!(zona(json!({"fator": 2})), None);
    assert_eq!(
        zona(json!({"fator": 2, "regiao": "tudo"})),
        Some(Zona::Tudo)
    );
    let esfera = json!({"tipo": "esfera", "centro": [1, 2, 3], "raio": 4});
    assert_eq!(
        zona(json!({"fator": 2, "regiao": esfera})),
        Some(Zona::Forma(Forma::Esfera {
            centro: [1.0, 2.0, 3.0],
            raio: 4.0
        }))
    );
    let caixa = json!({"tipo": "caixa", "min": [0, 0, 0], "max": [1, 1, 1], "borda": 2});
    assert_eq!(
        zona(json!({"fator": 2, "regiao": caixa})),
        Some(Zona::Forma(Forma::Caixa {
            min: [-2.0; 3],
            max: [3.0; 3]
        }))
    );
}

#[test]
fn queda_suave_da_area() {
    let e = Area::Esfera {
        centro: [0.0; 3],
        raio: 10.0,
        nucleo: 0.5,
    };
    let p = |x: f64| e.peso([x, 0.0, 0.0].into());
    assert_eq!(
        (p(0.0), p(5.0), p(7.5), p(10.0), p(99.0)),
        (1.0, 1.0, 0.5, 0.0, 0.0)
    );
    let c = Area::Caixa {
        min: [0.0; 3],
        max: [2.0; 3],
        borda: 2.0,
    };
    let p = |x: f64| c.peso([x, 1.0, 1.0].into());
    assert_eq!((p(1.0), p(2.0), p(3.0), p(4.0)), (1.0, 1.0, 0.5, 0.0));
    assert_eq!((e.centro().x, c.centro().x), (0.0, 1.0));
}

#[test]
fn mesma_saida_com_qualquer_numero_de_nucleos() {
    let rodar = |n: usize| {
        let p = rayon::ThreadPoolBuilder::new()
            .num_threads(n)
            .build()
            .unwrap();
        p.install(|| {
            let mut c = Cena::de("Bola", formas::esfera([0.0, 0.0, 10.0], 10.0, 6));
            let mut torta = Objeto::novo("Torta", formas::esfera([0.0; 3], 3.0, 5));
            torta.posicao = [20.0, 1.0, 3.0];
            torta.rotacao = [0.1, 0.2, 0.3, 0.9];
            c.objetos.push(torta);
            escalar(&mut c, json!({"fator": [1.1, 0.9, 1.3]})).unwrap();
            c
        })
    };
    assert_eq!(rodar(1), rodar(3));
    assert_eq!(
        Registro::default().contrato("escalar").unwrap().altera,
        [Dado::Forma]
    );
}

/// O erro inteiro de um pedido por fórmula com este campo trocado.
fn da_formula(op: &str, v: Value) -> String {
    let r = Registro::default();
    let e = r.chamar(op, &v).map(|_| ()).unwrap_err();
    assert!(
        !e.contains("untagged") && !e.contains("variant") && !e.contains("vazio"),
        "{e}"
    );
    e
}

#[test]
fn medida_mal_escrita_diz_o_que_vale_e_da_exemplo() {
    let com = |m: Value| {
        let p = json!([{"forma": {"tipo": "cilindro", "diametro": "d", "altura": 3}}]);
        da_formula(
            "peca_formula",
            json!({"nome": "k", "passos": p, "medidas": {"d": m}}),
        )
    };
    const EXEMPLO: &str = r#"Exemplo: {"valor": 25.5, "fonte": "medida", "encaixe": true}"#;
    for fonte in ["usuario", "padrao", "derivada"] {
        let e = com(json!({"valor": 9, "fonte": fonte, "encaixe": true}));
        let diz = r#"medidas.d.fonte só aceita "medida", "foto", "pesquisa" ou "estimada""#;
        assert!(e.contains(diz) && e.contains(EXEMPLO), "{e}");
    }
    for (m, diz) in [
        (json!({"valor": 9}), "falta medidas.d.fonte"),
        (
            json!({"valor": 9, "fonte": "foto", "encaixe": "sim"}),
            "medidas.d.encaixe precisa ser true ou false",
        ),
        (
            json!(null),
            "medidas.d precisa ser um número, uma conta entre aspas ou um grupo com ",
        ),
    ] {
        let e = com(m);
        assert!(e.contains(diz) && e.contains(EXEMPLO), "{e}");
    }
    let e = da_formula("trocar_medida", json!({"medidas": {"d": true}}));
    assert_eq!(
        e,
        "trocar_medida: medidas.d precisa ser um número ou uma conta entre aspas"
    );
    // O exemplo do erro roda, e a origem que só o motor escreve continua lida.
    let r = Registro::default();
    let p = json!([{"forma": {"tipo": "esfera", "diametro": "d"}}]);
    for m in [
        json!({"valor": 25.5, "fonte": "medida", "encaixe": true}),
        json!({"valor": 25.5, "fonte": "calculada"}),
        json!("5 + 5"),
        json!(5),
    ] {
        let v = json!({"nome": "k", "passos": p, "medidas": {"d": m}});
        assert!(r.chamar("peca_formula", &v).is_ok(), "{m}");
    }
}

#[test]
fn o_erro_da_forma_fala_so_dela() {
    let com = |f: Value| {
        da_formula(
            "peca_formula",
            json!({"nome": "k", "passos": [{"forma": f}]}),
        )
    };
    let e = com(json!({"tipo": "cilindro", "diametro": 5}));
    assert_eq!(e, "peca_formula: falta passos[0].forma.altura");
    let e = com(json!({"tipo": "cone", "diametro": 10, "ponta": 5, "altura": 3}));
    assert!(
        e.starts_with("peca_formula: não conheço passos[0].forma.ponta."),
        "{e}"
    );
    assert!(e.contains("diametro_topo") && !e.contains("lados"), "{e}");
    let e = com(json!({"tipo": "cilindro", "diametro": true, "altura": 3}));
    assert!(
        e.ends_with("passos[0].forma.diametro precisa ser um número ou uma conta entre aspas"),
        "{e}"
    );
    let e = com(json!({"tipo": "cilindr", "altura": 3}));
    assert!(
        e.contains("passos[0].forma.tipo só aceita \"caixa\", \"cilindro\""),
        "{e}"
    );
    assert!(e.ends_with("Quis dizer cilindro?"), "{e}");
    let e = com(json!({"altura": 3}));
    assert!(e.contains("falta passos[0].forma.tipo: \"caixa\""), "{e}");
    let faz =
        json!({"nome": "k", "passos": [{"faz": "cortar", "forma": {"tipo": "esfera", "raio": 1}}]});
    let e = da_formula("peca_formula", faz);
    assert!(
        e.contains("passos[0].faz só aceita \"unir\", \"tirar\", \"cruzar\""),
        "{e}"
    );
    // O canto de um contorno, que pode ser só o lugar ou o lugar com jeito.
    let e = com(json!({"tipo": "esticar", "altura": 2,
        "contorno": {"fora": {"pontos": [[0, 0], {"em": [5, 0], "raio": 1}, "x"]}}}));
    assert!(e.contains("pontos[1].raio"), "{e}");
}

#[test]
fn numero_que_nao_cabe_no_tipo_e_recusado_com_o_limite() {
    let e = json!({"properties": {"n": {"type": "integer", "format": "uint32"},
        "b": {"type": "integer", "format": "uint8"}, "c": {"type": "integer", "format": "uint16"},
        "i": {"type": "integer", "format": "int32"}, "z": {"type": "integer", "format": "uint"}}});
    let ok = json!({"n": u32::MAX, "b": 255, "c": 9, "i": -1, "z": 5e9 as u64});
    assert_eq!(conferir(&ok, &e), Ok(()));
    recusou(
        conferir(&json!({"n": 5_000_000_000_u64}), &e),
        "até 4294967295",
    );
    recusou(conferir(&json!({"b": 256}), &e), "até 255");
    recusou(conferir(&json!({"c": 70000}), &e), "até 65535");
    recusou(
        conferir(&json!({"i": 3_000_000_000_u64}), &e),
        "até 2147483647",
    );
}

#[test]
fn a_uniao_diz_so_o_que_interessa() {
    let ponto = json!({"type": "object", "required": ["em"], "exemplo": "{\"em\": 1}",
        "properties": {"em": {"type": "number"}}});
    let e = json!({"properties": {
        "livre": {"anyOf": [{"type": "null"}, {"type": "number"}, ponto]},
        "solto": {"anyOf": [{"type": "object", "properties": {"tipo": {"const": "a"}}},
            {"type": "object", "required": ["q"], "properties": {"q": {}}}]},
        "mapa": {"type": "object", "additionalProperties": {"type": "number"}},
        "grupo": {"type": "object"},
        "lista": {"type": "array", "items": {"type": "string"}},
    }});
    assert_eq!(
        conferir(&json!({"livre": null, "mapa": {"x": 1}, "solto": {}}), &e),
        Ok(())
    );
    for (v, diz) in [
        (
            json!({"livre": "a"}),
            "livre precisa ser um número ou um grupo com em. Exemplo: {\"em\": 1}",
        ),
        (json!({"livre": {}}), "falta livre.em. Exemplo: {\"em\": 1}"),
        (
            json!({"solto": {"tipo": "outro"}}),
            "solto.tipo só aceita \"a\"",
        ),
        (json!({"mapa": {"x": "a"}}), "mapa.x precisa ser um número"),
    ] {
        assert_eq!(conferir(&v, &e), Err(diz.into()));
    }
    let l = explicar(&e);
    consta(&l, "mapa (opcional): {NOME: um número}.");
    consta(&l, "grupo (opcional): um grupo de campos.");
    consta(&l, "lista (opcional): lista: um texto.");
    let m = Registro::default().verbo("construir").unwrap().manual();
    for parte in [
        "faz (opcional): \"unir\" | \"tirar\" | \"cruzar\"",
        "altura (opcional): um número, ou uma conta entre aspas",
        "passos (opcional): lista: {",
        "medidas (opcional): {NOME: um número, ou uma conta entre aspas, ou {",
        "soltas (opcional): true ou false",
    ] {
        assert!(m.contains(parte), "falta {parte} em:\n{m}");
    }
}

/// A dica que já é uma pergunta não ganha ponto depois.
#[test]
fn o_exemplo_vem_depois_de_um_sinal_so() {
    let r = Registro::default();
    let pede = |v: Value| r.verbo("construir").unwrap().conferir(&v).unwrap_err();
    let e = pede(json!({"peca": "a", "forma": "furp", "diametro": 5}));
    assert!(e.contains("Quis dizer furo? Exemplo: construir"), "{e}");
    let e = pede(json!({"peca": "a", "forma": "furo", "diametro": 5, "vezes": []}));
    assert!(e.contains(". Exemplo: ") && !e.contains("?."), "{e}");
}
