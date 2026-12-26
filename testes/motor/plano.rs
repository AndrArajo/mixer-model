//! Passo 3.2: o plano em JSON, no formato antigo, com `zona` e perfil. E as
//! zonas, a data e a origem das medidas (3.11).

use crate::comum::recusou;
use motor::{
    Cena, Objeto,
    data::{agora, em_texto},
    formas,
    medida::{Fonte, Medida, Medidas, sem_confirmar},
    plano::Plano,
    regiao::{Forma, Regiao, Regioes},
    zona::{Alcance, Zona},
};
use serde_json::{Value, json};

fn duas() -> Cena {
    let mut c = Cena::de("Figura.corpo", formas::cubo(20.0));
    let mut b = Objeto::novo("Figura.braco", formas::cubo(4.0));
    b.posicao = [30.0, 0.0, 0.0];
    c.objetos.push(b);
    c.objetos
        .push(Objeto::novo("Figura.vazia", motor::Malha::default()));
    c
}

#[test]
fn le_o_formato_antigo() {
    let v = json!({
        "rotulo": "cabeca maior", "descricao": "pedido do cliente", "quadro": "a",
        "zona": {"centro": [0, 0, 20], "raio": 8}, "zona_margem_mm": 0.5, "zona_motivo": "x",
        "perfil": "fdm_bico02_petg", "aceitar": {"parede": "é a pena"}, "cor": 1,
        "operacoes": [
            {"op": "escalar", "objeto": "corpo", "fator": 1.1},
            {"op": "escalar", "objeto": ["braco", "corpo"], "zona": "tudo", "fator": 2},
        ],
    });
    let p = Plano::ler(&v).unwrap();
    assert_eq!((p.nome().as_str(), p.margem), ("cabeca maior", 0.5));
    assert_eq!(p.perfil.as_deref(), Some("fdm_bico02_petg"));
    assert_eq!(p.aceitar["parede"], "é a pena");
    assert_eq!(p.avisos, ["o plano tem cor, que não uso"]);
    assert_eq!(p.original, v);
    assert_eq!(p.operacoes[0].parametros, json!({"fator": 1.1}));
    assert_eq!(p.operacoes[1].zona, Some(Zona::Tudo));
    assert_eq!(p.operacoes[0].alvo(&duas()), Ok(vec![0]));
    assert_eq!(p.operacoes[1].alvo(&duas()), Ok(vec![1, 0]));
}

#[test]
fn aceita_uma_operacao_ou_uma_lista() {
    let um = Plano::ler(&json!({"op": "escalar", "fator": 2})).unwrap();
    let lista = Plano::ler(&json!([{"op": "escalar", "fator": 2}, {"op": "b"}, {"op": "b"}]));
    assert_eq!(um.nome(), "escalar");
    assert_eq!(lista.unwrap().nome(), "escalar + b");
    assert_eq!(
        um.operacoes[0].alvo(&duas()),
        Ok(vec![0, 1]),
        "peça vazia não entra"
    );
}

#[test]
fn plano_errado_diz_o_que_falta() {
    let op = json!([{"op": "escalar"}]);
    for (v, diz) in [
        (json!(3), "precisa ser um objeto JSON"),
        (json!({}), "não tem nenhuma operação"),
        (json!({"operacoes": 1}), "precisa ser uma lista"),
        (json!([1]), "cada operação precisa ser um objeto"),
        (json!([{"fator": 1}]), "sem o campo op"),
        (json!([{"op": 1}]), "op precisa ser um texto"),
        (json!([{"op": "a", "objeto": 1}]), "um nome ou uma lista"),
        (
            json!([{"op": "a", "objeto": [1]}]),
            "objeto precisa ser um texto",
        ),
        (json!([{"op": "a", "zona": 1}]), "não entendi a zona 1"),
        (
            json!({"rotulo": 1, "operacoes": op}),
            "rotulo precisa ser um texto",
        ),
        (json!({"zona_margem_mm": 50, "operacoes": op}), "de 0 a 10"),
        (json!({"perfil": "resina9", "operacoes": op}), "resina9"),
        (
            json!({"aceitar": {"furos": "x"}, "operacoes": op}),
            "só vale para a parede",
        ),
        (
            json!({"aceitar": {"parede": " "}, "operacoes": op}),
            "com o motivo",
        ),
    ] {
        recusou(Plano::ler(&v), diz);
    }
}

#[test]
fn peca_pelo_nome_ou_pelo_fim_dele() {
    let mut c = duas();
    assert_eq!(c.peca("Figura.braco"), Ok(1));
    assert_eq!(c.peca("braco"), Ok(1));
    recusou(c.peca("raco"), "não há peça raco. Existem: Figura.corpo");
    c.objetos
        .push(Objeto::novo("Outra.braco", formas::cubo(1.0)));
    recusou(c.peca("braco"), "há mais de uma peça braco");
}

#[test]
fn todas_as_formas_de_dizer_a_zona() {
    let esfera = Zona::Forma(Forma::Esfera {
        centro: [1.0, 2.0, 3.0],
        raio: 4.0,
    });
    let caixa = Zona::Forma(Forma::Caixa {
        min: [0.0; 3],
        max: [1.0; 3],
    });
    let pontos = |tolerancia| {
        Zona::Forma(Forma::Pontos {
            pontos: vec![[0.0; 3]],
            tolerancia,
        })
    };
    for (v, z) in [
        (json!("tudo"), Zona::Tudo),
        (json!({"tudo": true}), Zona::Tudo),
        (json!("rosto"), Zona::Nome("rosto".into())),
        (json!({"regiao": "rosto"}), Zona::Nome("rosto".into())),
        (json!({"centro": [1, 2, 3], "raio": 4}), esfera.clone()),
        (
            json!({"tipo": "esfera", "centro": [1, 2, 3], "raio": 4}),
            esfera,
        ),
        (json!({"caixa": [[0, 0, 0], [1, 1, 1]]}), caixa),
        (json!({"pontos": [[0, 0, 0]], "dist_mm": 2}), pontos(2.0)),
        (json!({"pontos": [[0, 0, 0]]}), pontos(0.6)),
    ] {
        let lida = Zona::ler(&v).unwrap();
        assert_eq!(lida, z);
        assert_eq!(Zona::ler(&lida.em_json()), Ok(z));
    }
    for v in [
        json!(""),
        json!({}),
        json!({"raio": 1}),
        json!({"caixa": 1}),
        Value::Null,
    ] {
        recusou(Zona::ler(&v), "não entendi a zona");
    }
}

#[test]
fn a_zona_diz_o_que_esta_dentro() {
    let c = duas().toda_no_lugar();
    let mut regioes = Regioes::new();
    let mut braco = Regiao::nova(Forma::Esfera {
        centro: [30.0, 0.0, 2.0],
        raio: 9.0,
    });
    braco.peca = Some("Figura.braco".into());
    regioes.insert("braco".into(), braco);
    let casca = Forma::Casca {
        centro: [30.0, 0.0, 0.0],
    };
    regioes.insert("casca".into(), Regiao::nova(casca));
    let perto = [[30.0, 0.0, 0.0].into(), [0.0, 0.0, 0.0].into()];
    let achar = |z: &Zona| z.achar(&c, &regioes, 1.0);

    assert!(achar(&Zona::Tudo).unwrap().e_tudo() && Alcance::tudo().e_tudo());
    assert_eq!(Alcance::tudo().dentro("x", &perto), [true, true]);
    let a = achar(&Zona::Nome("braco".into())).unwrap();
    assert!(!a.e_tudo());
    assert_eq!(a.dentro("Figura.braco", &perto), [true, false]);
    assert_eq!(
        a.dentro("Figura.corpo", &perto),
        [false, false],
        "é de outra peça"
    );
    let a = achar(&Zona::ler(&json!({"caixa": [[-10, -10, 0], [10, 10, 20]]})).unwrap()).unwrap();
    assert_eq!(
        a.dentro("x", &[[10.9, 0.0, 0.0].into(), [11.1, 0.0, 0.0].into()]),
        [true, false]
    );
    // Casca vale pelos vértices que ela pegou, com a margem.
    let a = achar(&Zona::Nome("casca".into())).unwrap();
    assert_eq!(
        a.dentro("x", &[[28.0, -2.0, 0.5].into(), [0.0; 3].into()]),
        [true, false]
    );
    recusou(
        achar(&Zona::Nome("pe".into())),
        "não há região pe. Existem: braco, casca",
    );
    recusou(
        achar(&Zona::ler(&json!({"centro": [99, 99, 99], "raio": 1})).unwrap()),
        "zona: ",
    );

    let s = Zona::Tudo.marcar(&c, &regioes).unwrap();
    assert_eq!(s.vertices, [vec![true; 8], vec![true; 8]]);
    let s = Zona::Nome("braco".into()).marcar(&c, &regioes).unwrap();
    assert_eq!(s.vertices, [vec![false; 8], vec![true; 8]]);
    recusou(
        Zona::Tudo.marcar(&Cena::default(), &regioes),
        "a figura está vazia",
    );
}

#[test]
fn zona_que_mudou_desde_que_foi_criada_e_recusada() {
    let c = duas().toda_no_lugar();
    let mut r = Regiao::nova(Forma::Esfera {
        centro: [30.0, 0.0, 2.0],
        raio: 9.0,
    });
    r.criada_com = Some(r.achar(&c).unwrap().tamanho);
    let mut regioes = Regioes::new();
    regioes.insert("braco".into(), r);
    let z = Zona::Nome("braco".into());
    assert!(z.achar(&c, &regioes, 1.0).is_ok());
    let mut outra = c.clone();
    outra.objetos[1].malha = formas::esfera([30.0, 0.0, 2.0], 5.0, 4);
    assert!(z.achar(&outra, &regioes, 1.0).is_err());
    assert!(z.marcar(&outra, &regioes).is_err());
}

#[test]
fn data_em_texto() {
    for (s, t) in [
        (0, "1970-01-01T00:00:00Z"),
        (951_782_399, "2000-02-28T23:59:59Z"),
        (951_782_400, "2000-02-29T00:00:00Z"),
        (1_798_761_599, "2026-12-31T23:59:59Z"),
        (4_107_542_400, "2100-03-01T00:00:00Z"),
    ] {
        assert_eq!(em_texto(s), t);
    }
    assert!(agora().starts_with("20") && agora().len() == 20);
}

#[test]
fn medida_diz_de_onde_veio() {
    let m = |fonte: &str, confirmada, encaixe| Medida {
        valor_mm: 5.0,
        fonte: Fonte::ler(fonte).unwrap(),
        confirmada,
        encaixe,
        nota: String::new(),
        em: agora(),
    };
    let l: Medidas = [
        ("a", m("medida", true, true)),
        ("b", m("foto", false, true)),
        ("c", m("pesquisa", false, false)),
        ("d", m("estimada", false, true)),
        ("e", m("calculada", true, true)),
    ]
    .map(|(n, m)| (n.to_owned(), m))
    .into();
    assert_eq!(
        sem_confirmar(&l),
        ["b = 5 mm (tirada de foto)", "d = 5 mm (estimada)"]
    );
    let textos = l.values().map(|m| m.fonte.em_texto()).collect::<Vec<_>>();
    assert_eq!(textos[0], "você mediu");
    assert!(textos[2].contains("pesquisa") && textos[4].contains("motor"));
    recusou(Fonte::ler("chute"), "a origem é medida, foto, pesquisa");
}
