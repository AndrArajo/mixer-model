//! Passos 8.15 a 8.17 e 8.34: o plug-in que acrescenta um pedido, outro jeito de um pedido, um
//! detector e um validador, sem mudar uma linha do motor. Os programas são de mentira, em `sh`.

use crate::{
    comum::{Pasta, consta, recusou},
    pedir::Balcao,
    plugin::{escrever, responde},
};
use motor::{
    Cena, Mesa,
    analise::Relatorio,
    camadas::Config,
    contrato::Registro,
    exame::{Exame, examinadores},
    formas,
    guia::Guia,
    imprimir::{Achado, diagnosticar},
    plugin::{Autorizacao, Plugin, Tipo},
    regiao::Regioes,
    revisao::Criterio,
};
use serde_json::{Value, json};
use std::fs;

const FRESTA: &str = r#"{"codigo": "fresta", "peca": "Figura", "texto": "fresta de 0.2 mm",
    "valor": 0.2, "limite": 0.5, "unidade": "mm", "onde": [0, 0, 20], "raio_mm": 4,
    "impede": true, "causa": "duas partes quase juntas", "como": "fechar",
    "conserto": {"op": "inflar", "mm": 0.3}}"#;

fn com_regras(p: &Pasta, regras: Value) -> Config {
    fs::create_dir_all(p.0.join("plugins")).unwrap();
    let c = Config::padrao().com_plugins(&p.0.join("plugins"));
    c.com("projeto", &regras).unwrap()
}

fn detector(p: &Pasta, tipo: &str, nome: &str, problemas: &str) {
    let r = format!(r#"{{"problemas": [{problemas}]}}"#).replace('\n', " ");
    escrever(p, nome, tipo, &responde(&r), json!({"recebe": []}));
}

fn examinar(p: &Pasta, c: &Config, cena: &Cena) -> Result<Relatorio, String> {
    let e = Exame {
        config: c,
        perfil: "fdm",
        guia: &Guia::default(),
        pasta: &p.0,
        autorizado: Autorizacao::default(),
    };
    e.fazer(cena)
}

fn lista(c: &Config, r: &Relatorio) -> Vec<Achado> {
    diagnosticar(r, &c.perfil("fdm").unwrap(), usize::MAX)
}

fn cubo() -> Cena {
    Cena::de("Figura", formas::cubo(20.0))
}

#[test]
fn o_detector_entra_na_lista_e_no_criterio() {
    let p = Pasta::nova("exa-detector");
    detector(&p, "detector", "olheiro", FRESTA);
    let sem = Config::padrao().com_plugins(&p.0.join("plugins"));
    // Instalado não basta: só vale quando alguém o escolhe.
    assert!(examinar(&p, &sem, &cubo()).unwrap().achados.is_empty());

    let c = com_regras(&p, json!({"detectores": ["olheiro"]}));
    let r = examinar(&p, &c, &cubo()).unwrap();
    consta(&r.impede, "Figura: fresta de 0.2 mm (olheiro.olheiro)");
    let l = lista(&c, &r);
    let a = l.iter().find(|a| a.regra == "olheiro.fresta").unwrap();
    assert_eq!(
        (a.de.as_str(), a.seguro, a.impede),
        ("olheiro", false, true)
    );
    assert_eq!(
        (a.valor, a.limite, a.raio_mm),
        (Some(0.2), Some(0.5), Some(4.0))
    );
    assert!(a.lugar.contains("100% da altura"));
    let conserto = a.conserto.as_ref().unwrap();
    assert_eq!(conserto["objeto"], "Figura");
    assert_eq!(
        conserto["zona"],
        json!({"centro": [0.0, 0.0, 20.0], "raio": 4.0})
    );
    // As regras do motor continuam lá, e a dele entra junto.
    let regras = Criterio::default().revisar(&r, None);
    let dele = regras.iter().find(|r| r.nome == "olheiro.olheiro").unwrap();
    assert!(!dele.certo && dele.valor == 1.0);
    assert!(regras.iter().any(|r| r.nome == "furos"));

    // Nada achado é uma regra que passou.
    detector(&p, "detector", "olheiro", "");
    let r = examinar(&p, &c, &cubo()).unwrap();
    let regras = Criterio::default().revisar(&r, None);
    assert!(
        regras
            .iter()
            .any(|r| r.nome == "olheiro.olheiro" && r.certo)
    );
}

#[test]
fn o_que_o_plugin_viu_se_confere() {
    let p = Pasta::nova("exa-confere");
    let c = com_regras(&p, json!({"detectores": ["olheiro"]}));
    let com = |troca: &[(&str, &str)]| {
        let mut t = FRESTA.to_owned();
        for (a, b) in troca {
            assert!(t.contains(a), "{a}");
            t = t.replace(a, b);
        }
        detector(&p, "detector", "olheiro", &t);
        examinar(&p, &c, &cubo())
    };
    let l: &[(&[(&str, &str)], &str)] = &[
        (&[("\"Figura\"", "\"Outra\"")], "não há a peça \"Outra\""),
        (&[("\"fresta\"", "\"a b\"")], "não serve de nome"),
        (&[(", \"raio_mm\": 4", "")], "onde e raio_mm juntos"),
        (
            &[("\"raio_mm\": 4", "\"raio_mm\": 0")],
            "onde e raio_mm juntos",
        ),
        (&[("\"fechar\"", "\"\"")], "o que o resolve"),
        (
            &[("\"op\": \"inflar\"", "\"faz\": \"x\"")],
            "o conserto é uma operação",
        ),
        (
            &[(
                "\"op\": \"inflar\"",
                "\"op\": \"inflar\", \"zona\": \"tudo\"",
            )],
            "não diz zona",
        ),
        (&[("\"impede\"", "\"trava\"")], "resposta.json"),
    ];
    for (troca, diz) in l {
        let r = com(troca);
        recusou(r.clone(), diz);
        // Resposta errada nunca é "passou", e a saída vem junto.
        recusou(r, "Sem olheiro não dá para dizer se a figura passa");
    }
    // Da peça inteira: sem área, o conserto vale para ela toda.
    let r = com(&[("\"onde\": [0, 0, 20], \"raio_mm\": 4,", "")]).unwrap();
    let a = &r.achados[0];
    assert_eq!(
        (a.centro, a.conserto.as_ref().unwrap()["zona"].clone()),
        (None, json!("tudo"))
    );
}

#[test]
fn quem_falta_trava_ou_responde_errado_nunca_passou() {
    let p = Pasta::nova("exa-falha");
    let c = com_regras(&p, json!({"validadores": ["fiscal"]}));
    recusou(
        examinar(&p, &c, &cubo()),
        "não há plug-in fiscal do tipo validador",
    );
    recusou(
        examinar(&p, &c, &cubo()),
        "tire o nome dele de validadores, em regras.json",
    );
    let com = |script: &str, muda: Value| {
        let mut m = json!({"recebe": []});
        m.as_object_mut()
            .unwrap()
            .extend(muda.as_object().unwrap().clone());
        escrever(&p, "fiscal", "validador", script, m);
        examinar(&p, &c, &cubo())
    };
    recusou(com("exit 3", json!({})), "o programa falhou");
    recusou(
        com("sleep 30", json!({"tempo_limite_s": 1})),
        "passou de 1 s",
    );
    recusou(
        com("true", json!({})),
        "terminou sem deixar o resposta.json",
    );
    recusou(
        com(&responde(r#"{"nota": 10}"#), json!({})),
        "não trouxe problemas",
    );
    recusou(
        com(
            &responde(r#"{"problemas": []}"#),
            json!({"manda_para_fora": true}),
        ),
        "--autorizar fora",
    );
    recusou(
        com("true", json!({"recebe": ["recorte"]})),
        "deixe recebe vazio",
    );
    let r = com(&responde(r#"{"problemas": []}"#), json!({})).unwrap();
    assert!(r.impede.is_empty() && r.achados.is_empty());
}

#[test]
fn o_validador_ve_a_peca_deitada_o_perfil_e_as_regras() {
    let p = Pasta::nova("exa-deitada");
    let regras = json!({
        "validadores": [{"nome": "fiscal", "parametros": {"n": 3}}],
        "regras": {"balanco_pct": {"forca": "desligada"}},
    });
    let c = com_regras(&p, regras);
    let mut cena = Cena::de("Figura", formas::caixa(20.0, 20.0, 40.0));
    // Deitada de lado: o -X da figura vai para a mesa.
    cena.objetos[0].mesa = Some(Mesa {
        normal: [-1.0, 0.0, 0.0],
    });
    detector(&p, "validador", "fiscal", FRESTA);
    let r = examinar(&p, &c, &cena).unwrap();
    // Na mesa, Z = 20 é o +X da figura: o lugar voltou para ela.
    let centro = r.achados[0].centro.unwrap();
    assert!((centro[0] - 10.0).abs() < 1e-3, "{centro:?}");
    let pedidos = fs::read_dir(p.0.join("pedidos")).unwrap();
    let mut pedidos: Vec<_> = pedidos.map(|x| x.unwrap().path()).collect();
    pedidos.sort();
    let b = fs::read(pedidos.last().unwrap().join("pedido.json")).unwrap();
    let v: Value = serde_json::from_slice(&b).unwrap();
    assert_eq!(
        (&v["tipo"], &v["deitadas"]),
        (&json!("validador"), &json!(true))
    );
    assert_eq!(v["parametros"]["n"], 3);
    assert!(v["perfil"]["parede_min_mm"].is_number());
    assert_eq!(v["regras"]["balanco_pct"]["forca"], "desligada");
    let alto = v["pecas"][0]["maximo"][2].as_f64().unwrap();
    assert!((alto - 20.0).abs() < 1e-3, "{alto}");
}

#[test]
fn a_escolha_dos_examinadores_se_confere_e_soma() {
    let c = Config::padrao();
    for (v, diz) in [
        (json!({"detectores": "olheiro"}), "precisa ser uma lista"),
        (json!({"detectores": [3]}), "o nome do plug-in"),
        (json!({"detectores": [""]}), "o nome do plug-in"),
        (
            json!({"detectores": [{"nome": "a", "x": 1}]}),
            "o nome do plug-in",
        ),
        (
            json!({"detectores": [{"nome": "a", "parametros": 1}]}),
            "o nome do plug-in",
        ),
        (json!({"validadores": ["a", "a"]}), "a está duas vezes"),
        (json!({"validadore": ["a"]}), "Quis dizer validadores?"),
    ] {
        recusou(c.com("projeto", &v), diz);
    }
    // As que protegem a malha não se desligam, com ou sem validador.
    let v = json!({"validadores": ["a"], "regras": {"furos": {"forca": "desligada"}}});
    recusou(c.com("projeto", &v), "protege a malha");

    let antiga = c.com("projeto", &json!({"validadores": ["a"]})).unwrap();
    let hoje = c
        .com(
            "projeto",
            &json!({"validadores": ["b"], "detectores": ["d"]}),
        )
        .unwrap();
    let nomes = |c: &Config, g: &str| -> Vec<String> {
        c.examinadores(g)
            .unwrap()
            .into_iter()
            .map(|x| x.nome)
            .collect()
    };
    let juntas = antiga.com_examinadores_de(&hoje).unwrap();
    assert_eq!(nomes(&juntas, "validadores"), ["a", "b"]);
    assert_eq!(nomes(&juntas, "detectores"), ["d"]);
    assert_ne!(
        antiga.digital("fdm").unwrap(),
        juntas.digital("fdm").unwrap()
    );
    // Sem escolher nenhum, a configuração guardada é a de sempre.
    assert!(c.guardada("fdm").unwrap()["validadores"].is_null());
    let volta = c.de_guardada(&juntas.guardada("fdm").unwrap()).unwrap();
    assert_eq!(nomes(&volta, "validadores"), ["a", "b"]);
    assert!(examinadores(&c).unwrap().is_empty());
    let so = c.com_arquivo(
        "projeto",
        "regras",
        json!({"formato": 1, "detectores": ["x"]}),
    );
    assert_eq!(nomes(&so.unwrap(), "detectores"), ["x"]);
}

/// Um plug-in com um pedido novo e um jeito de consertar.
fn completo(p: &Pasta, script: &str) {
    let area = json!({"type": "object", "additionalProperties": false, "properties": {
        "mm": {"type": "number", "minimum": 0.1, "maximum": 3, "unidade": "mm",
            "description": "quanto cresce"}}});
    let l = json!([
        {"nome": "crescer", "tipo": "pedido", "descricao": "engorda uma área e a alisa",
         "serve_para": ["gordo"], "recebe": ["recorte"], "parametros": area},
        {"nome": "remendo", "tipo": "operacao", "descricao": "tapa o furo de outro jeito",
         "recebe": ["recorte"], "devolve": ["forma", "triangulos"], "jeito_de": "consertar",
         "resolve": ["furos"], "parametros": {"type": "object", "properties": {}}},
        {"nome": "polir", "tipo": "operacao", "descricao": "alisa de outro jeito",
         "recebe": ["recorte"], "devolve": ["forma"], "jeito_de": "alisar",
         "parametros": {"type": "object", "properties": {"vezes": {"type": "integer"}}}},
    ]);
    escrever(
        p,
        "figuras",
        "pedido",
        script,
        json!({"oferece": l, "devolve": []}),
    );
}

fn balcao(nome: &str, cena: &Cena, script: &str, mais: Value) -> Balcao {
    let p = Pasta::nova(nome);
    completo(&p, script);
    let c = com_regras(&p, mais);
    Balcao::com(p, cena, &c, &Regioes::new())
}

fn bola() -> Cena {
    Cena::de("Figura", formas::esfera([0.0, 0.0, 10.0], 10.0, 4))
}

#[test]
fn um_pedido_novo_vira_operacoes_do_motor() {
    let plano = r#"{"plano": {"operacoes": [{"op": "inflar", "mm": 0.5,
        "regiao": {"tipo": "esfera", "centro": [0, 0, 20], "raio": 6}}]}}"#;
    let mut b = balcao(
        "exa-pedido",
        &bola(),
        &responde(&plano.replace('\n', " ")),
        json!({}),
    );
    let v = b.s.registro.verbo("figuras.crescer").unwrap();
    assert!(
        v.manual()
            .contains("mm (opcional): um número de 0.1 até 3 mm. quanto cresce")
    );
    assert!(v.manual().contains("em (obrigatório)"));
    recusou(b.s.registro.verbo("figuras.cresce"), "figuras.crescer");
    recusou(b.pedir(json!({"pedido": "figuras.crescer", "mm": 1})), "em");
    recusou(
        b.pedir(json!({"pedido": "figuras.crescer", "em": "tudo", "mm": 9})),
        "mm",
    );

    let em = json!({"centro": [0, 0, 20], "raio": 7});
    let a = b.certo(json!({"pedido": "figuras.crescer", "em": em, "mm": "0,5mm"}));
    consta(&a.valores, "montado por figuras.crescer 1");
    assert_eq!(a.passos[0].medidas[0].0, "inflar");
    assert!(b.s.cena().objetos[0].malha.medir().maximo[2] > 20.3);
    // O histórico diz de quem veio o plano.
    let t = b.s.trabalho.tentativas().last().unwrap();
    assert_eq!(t.pedido["pedido"]["plugin"]["nome"], "figuras");
    assert_eq!(t.pedido["pedido"]["plugin"]["versao"], "1");
}

#[test]
fn o_plano_de_fora_nao_passa_por_cima_do_motor() {
    let em = json!({"centro": [0, 0, 20], "raio": 5});
    let pedido = json!({"pedido": "figuras.crescer", "em": em, "peca": "Figura"});
    let casos = [
        (
            r#"{"plano": {"operacoes": [], "aceitar": {"parede": "x"}}}"#,
            "traz aceitar",
        ),
        (
            r#"{"plano": {"operacoes": [], "config": {}}}"#,
            "traz config",
        ),
        (r#"{"plano": 3}"#, "precisa ser um objeto"),
        (r#"{"nota": 3}"#, "não trouxe o plano"),
        (
            r#"{"plano": [{"op": "voar"}]}"#,
            "não conheço a operação voar",
        ),
        // Uma operação com zona própria, longe da área que a pessoa disse.
        (
            r#"{"plano": [{"op": "inflar", "mm": 0.5, "zona": "tudo"}]}"#,
            "saiu da área pedida",
        ),
    ];
    for (i, (r, diz)) in casos.iter().enumerate() {
        let mut b = balcao(&format!("exa-plano-{i}"), &bola(), &responde(r), json!({}));
        b.negado(pedido.clone(), diz);
    }
}

#[test]
fn outro_jeito_so_quando_escolhido() {
    let mut furada = bola();
    let alto = |f: usize| {
        let m = &bola().objetos[0].malha;
        m.cantos(f).iter().all(|c| c[2] > 19.0)
    };
    let m = &mut furada.objetos[0].malha;
    let f = (0..m.triangulos.len()).find(|&f| alto(f)).unwrap();
    m.triangulos.remove(f);
    let script = "exit 1";

    // O do motor é o padrão, mesmo com o outro instalado.
    let mut b = balcao("exa-jeito-1", &furada, script, json!({}));
    let a = b.certo(json!({"pedido": "consertar", "quais": ["P1"]}));
    assert_eq!(a.passos[0].medidas[0].0, "reparar_furos");

    // Pedido pelo nome, é ele quem faz, e a falha dele volta como recusa.
    let mut b = balcao("exa-jeito-2", &furada, script, json!({}));
    let com = |nome: &str| json!({"pedido": "consertar", "quais": ["P1"], "com": nome});
    b.negado(com("figuras.remendo"), "o programa falhou");
    recusou(b.pedir(com("figuras.nada")), "figuras.");
    recusou(
        b.pedir(com("figuras.polir")),
        "é outro jeito de alisar, e não de consertar",
    );
    b.certo(com("motor"));

    // Escolhido no perfil do trabalho, também.
    let perfil = json!({"perfis": {"fdm": {"jeitos": {"consertar": "figuras.remendo"}}}});
    let mut b = balcao("exa-jeito-3", &furada, script, perfil);
    b.negado(
        json!({"pedido": "consertar", "quais": ["P1"]}),
        "o programa falhou",
    );

    // Um jeito de pedido comum recebe a área e os campos que ele conhece.
    let em = json!({"centro": [0, 0, 20], "raio": 6});
    let mut b = balcao("exa-jeito-4", &bola(), script, json!({}));
    let p = json!({"pedido": "alisar", "em": em, "vezes": 3, "com": "figuras.polir"});
    b.negado(p, "o programa falhou");
    let t = b.s.trabalho.tentativas().last().unwrap();
    assert_eq!(t.pedido["operacoes"][0]["op"], "figuras.polir");
    assert_eq!(t.pedido["operacoes"][0]["vezes"], 3);
    let p = json!({"pedido": "unir", "pecas": ["a", "b"], "com": "figuras.polir"});
    b.negado(p, "e não de unir");
}

#[test]
fn a_ficha_diz_o_que_o_jeito_e() {
    let p = Pasta::nova("exa-ficha");
    let ruim = |muda: Value, diz: &str| {
        escrever(&p, "a", "medida", "true", muda);
        recusou(Plugin::abrir(&p.0.join("plugins/a")), diz);
    };
    ruim(json!({"jeito_de": "alisar"}), "jeito_de é do tipo operacao");
    ruim(
        json!({"tipo": "operacao", "devolve": ["forma"], "resolve": ["furos"]}),
        "resolve vale com jeito_de: consertar",
    );
    escrever(&p, "a", "detector", "true", json!({"recebe": []}));
    let r = Registro::de(&Config::padrao().com_plugins(&p.0.join("plugins")));
    assert_eq!(r.ofertas(Tipo::Detector).count(), 1);
    assert_eq!(r.verbos().len(), 19, "sem pedido de fora, só os da casa");
}

/// O `plugin testar` roda também o pedido, o detector e o validador.
#[test]
fn testar_roda_os_tipos_novos() {
    let p = Pasta::nova("exa-testar");
    let abrir = || Plugin::abrir(&p.0.join("plugins/x")).unwrap();
    let ninguem = Autorizacao::default();
    let plano = r#"{"plano": [{"op": "inflar", "mm": 0.3, "regiao": {"tipo": "esfera", "centro": [0, 0, 20], "raio": 3}}]}"#;
    escrever(&p, "x", "pedido", &responde(plano), json!({}));
    let r = abrir().testar(&p.0.join("a"), ninguem).unwrap();
    assert_eq!(r, "montou um plano que passa: inflar");
    let plano = r#"{"plano": [{"op": "inflar", "mm": 0.3, "zona": "tudo"}, {"op": "voar"}]}"#;
    escrever(&p, "x", "pedido", &responde(plano), json!({}));
    recusou(abrir().testar(&p.0.join("b"), ninguem), "voar");
    let plano = r#"{"plano": [{"op": "puxar", "vetor": [0, 0, -9]}]}"#;
    escrever(&p, "x", "pedido", &responde(plano), json!({}));
    recusou(
        abrir().testar(&p.0.join("c"), ninguem),
        "o plano dele não passa",
    );
    for tipo in ["detector", "validador"] {
        detector(&p, tipo, "x", FRESTA);
        let r = abrir().testar(&p.0.join(tipo), ninguem).unwrap();
        assert_eq!(r, "olhou a bola e achou 1 problema(s)");
    }
}
