//! Passos 8.14 e 8.18: a pasta que oferece várias coisas, o registro único e a operação de
//! fora dentro do plano.

use crate::{
    comum::{Pasta, consta, recusou},
    plugin::{escrever, responde},
    versoes::{bola, ficha},
};
use motor::{
    Cena, Objeto,
    camadas::Config,
    conferencia::{Origem, Trava},
    contrato::Registro,
    formas,
    plano::Plano,
    plugin::{Autorizacao, Plugin, Tipo, achar, listar},
    regiao::{Forma, Regiao},
    sessao::{Resultado, Sessao},
    trabalho::{Fim, Trabalho},
};
use serde_json::{Value, json};
use std::fs;

/// Troca o recorte pela bola um pouco maior, já com os mesmos vértices.
fn sobe(p: &Pasta, mm: f32) -> String {
    let mut c = bola();
    for q in &mut c.objetos[0].malha.posicoes {
        q[2] += if q[2] > 19.0 { mm } else { 0.0 };
    }
    let nome = format!("alta_{mm}.ply");
    motor::arquivos::gravar(&c, &p.0.join(&nome)).unwrap();
    format!(
        "cp {} a.ply; {}",
        p.em(&nome),
        responde(r#"{"malha": "a.ply"}"#)
    )
}

fn config(p: &Pasta) -> Config {
    Config::padrao().com_plugins(&p.0.join("plugins"))
}

fn sessao_de(p: &Pasta, cena: &Cena) -> Sessao {
    let t = Trabalho::criar_com(&p.0.join("t"), ficha(), cena, &config(p)).unwrap();
    Sessao::abrir(t).unwrap()
}

fn fazer(s: &mut Sessao, v: Value) -> Result<Resultado, String> {
    s.corrigir(&Plano::ler(&v)?)
}

/// Uma pasta com uma operação, uma medida e um alvo.
fn varias(p: &Pasta, script: &str) {
    let l = json!([
        {"nome": "subir", "tipo": "operacao", "descricao": "sobe o topo da cabeça",
         "serve_para": ["chapéu"], "recebe": ["recorte"], "devolve": ["forma"],
         "exige": ["malha_fechada"], "mudanca_max_mm": 2, "exemplo": {},
         "parametros": {"type": "object", "additionalProperties": false,
             "properties": {"n": {"type": "number", "maximum": 9, "description": "quanto"}}}},
        {"nome": "nota", "tipo": "medida", "descricao": "dá nota"},
        {"nome": "mira", "tipo": "alvo", "descricao": "mira", "recebe": ["recorte"]},
    ]);
    escrever(p, "figuras", "operacao", script, json!({"oferece": l}));
}

#[test]
fn uma_pasta_oferece_varias_coisas() {
    let p = Pasta::nova("ficha-varias");
    varias(&p, "grep oferta pedido.json; exit 1");
    let raiz = p.0.join("plugins");
    let l = listar(&raiz);
    let nomes: Vec<&str> = l.iter().map(|p| p.0.as_str()).collect();
    assert_eq!(nomes, ["figuras.subir", "figuras.nota", "figuras.mira"]);
    let x = achar(&raiz, "figuras.subir").unwrap();
    assert_eq!((x.ficha.tipo, x.nome()), (Tipo::Operacao, x.composto()));
    assert_eq!(x.ficha.mudanca_max_mm, 2.0);
    assert_eq!(x.ficha.versao, "1", "o que é da pasta vale para todas");
    assert!(x.ficha.exige.len() == 1 && x.assinatura(&json!({}))["oferta"] == "subir");
    let nota = achar(&raiz, "figuras.nota").unwrap();
    assert!(nota.ficha.recebe.is_empty() || nota.ficha.tipo == Tipo::Medida);
    recusou(
        Plugin::abrir(&raiz.join("figuras")),
        "diga qual destes: figuras.subir, figuras.nota, figuras.mira",
    );
    // A que oferece uma coisa só continua valendo, com os dois nomes.
    escrever(&p, "so", "medida", "", json!({}));
    assert_eq!(achar(&raiz, "so"), achar(&raiz, "so.so"));

    for (l, diz) in [
        (json!([]), "oferece precisa ser uma lista com itens"),
        (json!({}), "oferece precisa ser uma lista com itens"),
        (json!([1]), "oferece é uma lista de grupos de campos"),
        (json!([{"tipo": "medida"}]), "\"\" não serve de nome"),
        (json!([{"nome": "a.b"}]), "\"a.b\" não serve de nome"),
        (
            json!([{"nome": "a", "licenca": "MIT"}]),
            "oferece.a: licenca é da pasta inteira ou não existe",
        ),
        (
            json!([{"nome": "a", "tipo": "operacao", "devolve": []}]),
            "oferece.a: operação diz o que devolve",
        ),
        (
            json!([{"nome": "a", "tipo": "dança"}]),
            "oferece.a: unknown variant",
        ),
        (
            json!([{"nome": "a", "tipo": "medida", "devolve": []},
                   {"nome": "a", "tipo": "alvo", "devolve": []}]),
            "oferece a duas vezes",
        ),
    ] {
        escrever(&p, "so", "operacao", "", json!({"oferece": l}));
        recusou(Plugin::ofertas(&raiz.join("so")), diz);
    }
}

#[test]
fn operacao_de_fora_dentro_do_plano() {
    let p = Pasta::nova("ficha-plano");
    varias(&p, &sobe(&p, 0.5));
    let mut s = sessao_de(&p, &bola());
    let c = s.registro.contrato("figuras.subir").unwrap();
    let m = c.manual();
    for parte in [
        "figuras.subir: sobe o topo",
        "n (opcional)",
        "altera: forma",
    ] {
        assert!(m.contains(parte), "falta {parte} em {m}");
    }
    // Junto com uma do motor, no mesmo plano.
    let v = json!({"zona": "tudo", "operacoes": [
        {"op": "figuras.subir", "n": 1},
        {"op": "puxar", "vetor": [0, 0, 1]},
    ]});
    let r = fazer(&mut s, v.clone()).unwrap();
    assert!(r.motivos.is_empty(), "{:?}", r.motivos);
    let nomes: Vec<&str> = r.medidas.iter().map(|m| m.0.as_str()).collect();
    assert_eq!(nomes, ["figuras.subir", "puxar"]);
    assert!((r.medidas[0].1.mudanca.maior_mm - 0.5).abs() < 0.01);
    // O histórico sabe quem fez e com que versão.
    let t = s.trabalho.tentativas().last().unwrap();
    assert!(t.plugin.is_none());
    assert_eq!(t.plugins[0]["oferta"], "subir");
    assert_eq!(t.plugins[0]["parametros"], json!({"n": 1}));
    assert_eq!(t.pedido["usa"], json!({"figuras": "1"}));
    let guardado = t.pedido.clone();
    // O pedido que o programa recebeu.
    let a = p.0.join("t/pedidos/001_figuras.subir/pedido.json");
    let pedido: Value = serde_json::from_slice(&fs::read(a).unwrap()).unwrap();
    assert_eq!(
        (&pedido["plugin"], &pedido["oferta"], &pedido["zona"]),
        (&json!("figuras"), &json!("subir"), &json!("tudo"))
    );
    assert_eq!(pedido["perfil"]["parede_min_mm"], 1.2);
    s.desfazer().unwrap();
    assert_eq!(s.cena(), &bola());

    // Ou passa tudo, ou nada muda: a segunda falha e leva a primeira junto.
    let v = json!({"zona": "tudo", "operacoes": [
        {"op": "figuras.subir"}, {"op": "escalar", "fator": 900},
    ]});
    let r = fazer(&mut s, v).unwrap();
    consta(&r.motivos, "escalar: ");
    assert_eq!(s.cena(), &bola());

    // O mesmo plano, com o plug-in de outra versão, não roda sem avisar.
    let plano = Plano::ler(&guardado).unwrap();
    assert!(plano.avisos.is_empty() && plano.usa.len() == 1);
    assert!(s.corrigir(&plano).unwrap().motivos.is_empty());
    let mut velho = guardado;
    velho["usa"]["figuras"] = json!("0.9");
    recusou(
        fazer(&mut s, velho.clone()),
        "o plano foi feito com figuras 0.9, e aqui há o 1. Instale o 0.9",
    );
    velho["usa"] = json!(1);
    recusou(Plano::ler(&velho), "usa é {");
}

#[test]
fn a_de_fora_tem_os_mesmos_limites() {
    let p = Pasta::nova("ficha-limites");
    varias(&p, &sobe(&p, 3.0));
    let mut s = sessao_de(&p, &bola());
    let op = json!({"op": "figuras.subir", "zona": "tudo"});
    consta(
        &fazer(&mut s, op.clone()).unwrap().motivos,
        "figuras.subir: ",
    );
    recusou(
        fazer(&mut s, json!({"op": "figuras.subir"})),
        "falta dizer a zona",
    );
    let mut errada = op.clone();
    errada["n"] = json!(10);
    recusou(fazer(&mut s, errada), "n = 10 está fora do limite");
    let mut errada = op.clone();
    errada["m"] = json!(1);
    recusou(fazer(&mut s, errada), "não conheço m. Quis dizer n?");
    // Área travada.
    varias(&p, &sobe(&p, 0.5));
    let trava = Trava {
        area: Regiao::nova(Forma::Esfera {
            centro: [0.0, 0.0, 20.5],
            raio: 2.0,
        }),
        por: Origem::Mao,
        motivo: "minha".into(),
        versao: "v00".into(),
        em: String::new(),
    };
    s.trabalho.travar("topo", trava).unwrap();
    consta(&fazer(&mut s, op.clone()).unwrap().motivos, "topo");
    // O programa que falha é motivo de recusa, e a pasta dele fica para olhar.
    varias(&p, "echo sem memória; exit 1");
    consta(
        &fazer(&mut s, op).unwrap().motivos,
        "figuras.subir: figuras.subir: o programa falhou: sem memória",
    );
    assert_eq!(s.cena(), &bola());
}

#[test]
fn autorizacao_nao_vem_do_plano() {
    let p = Pasta::nova("ficha-dinheiro");
    escrever(
        &p,
        "nuvem",
        "operacao",
        &sobe(&p, 0.5),
        json!({"manda_para_fora": true}),
    );
    let mut s = sessao_de(&p, &bola());
    let op = json!({"op": "nuvem.nuvem", "zona": "tudo"});
    recusou(
        fazer(&mut s, op.clone()),
        "nuvem não rodou: manda o modelo para fora desta máquina",
    );
    assert!(!p.0.join("t/pedidos").exists(), "nada foi escrito");
    assert_eq!(s.trabalho.tentativas().last().unwrap().resultado, Fim::Erro);
    s.autorizado = Autorizacao {
        mandar_para_fora: true,
        gastar_dinheiro: false,
    };
    assert!(fazer(&mut s, op).unwrap().motivos.is_empty());
}

#[test]
fn so_ve_a_peca_pedida_e_ensaia_sem_mudar() {
    let p = Pasta::nova("ficha-peca");
    varias(&p, &sobe(&p, 0.5));
    let mut c = bola();
    let mut outra = Objeto::novo("Outra", formas::cubo(5.0));
    outra.posicao = [40.0, 0.0, 0.0];
    c.objetos.push(outra);
    let mut s = sessao_de(&p, &c);
    let op = json!({"op": "figuras.subir", "zona": "tudo"});
    let r = fazer(&mut s, op.clone()).unwrap();
    consta(&r.motivos, "a área pega 2 peças");
    let mut uma = op;
    uma["objeto"] = json!("Figura");
    let planos = [Plano::ler(&uma).unwrap(), Plano::ler(&uma).unwrap()];
    for r in s.ensaiar(&planos).unwrap() {
        let r = r.unwrap();
        assert!(r.motivos.is_empty(), "{:?}", r.motivos);
        assert!(r.cena.unwrap().objetos.iter().all(|o| o.visivel));
    }
    assert_eq!(s.cena(), &c);
    let t = s.trabalho.tentativas().last().unwrap();
    assert!(t.ensaio && t.plugins.len() == 1 && t.pedido["usa"]["figuras"] == "1");
}

#[test]
fn nome_repetido_ausente_e_com_defeito_tem_saida() {
    let p = Pasta::nova("ficha-registro");
    varias(&p, "");
    escrever(&p, "outro", "operacao", "", json!({}));
    p.com("plugins/ruim/plugin.json", "{");
    let r = Registro::de(&config(&p));
    assert_eq!(r.plugins(), ["figuras", "outro", "ruim"]);
    assert_eq!(r.defeitos().len(), 1);
    recusou(r.contrato("ruim.x"), "ruim.x não dá para usar: ");
    recusou(
        r.contrato("figuras.subirr"),
        "Esse plug-in tem: figuras.subir",
    );
    recusou(r.contrato("figuras"), "Esse plug-in tem: figuras.subir");
    recusou(
        r.contrato("nada.x"),
        "não há o plug-in nada. Ponha a pasta dele em plugins/",
    );
    recusou(r.contrato("escala"), "Quis dizer escalar?");
    recusou(
        r.chamar("outro.outro", &json!({}))
            .unwrap()
            .aplicar(&mut bola(), &[0]),
        "só roda dentro de um trabalho",
    );
    assert!(r.oferta(Tipo::Medida, "figuras.nota").is_ok());
    recusou(
        r.oferta(Tipo::Medida, "figuras.notas"),
        "não há plug-in figuras.notas do tipo medida. Quis dizer figuras.nota?",
    );
    recusou(r.oferta(Tipo::Arquivo, "x"), "Ponha a pasta dele");
    recusou(r.oferta(Tipo::Medida, "ruim"), "não dá para usar");

    // O mesmo nome em duas pastas: nenhum dos dois vale, e o resto segue.
    let q = Pasta::nova("ficha-registro-2");
    escrever(&q, "outro", "operacao", "", json!({}));
    let c = config(&p)
        .com_plugins(&q.0.join("plugins"))
        .com_plugins(&q.0.join("plugins/../plugins"))
        .com_plugins(&q.0.join("nao-existe"));
    assert_eq!(c.plugins().count(), 2, "a mesma pasta entra uma vez só");
    let r = Registro::de(&c);
    recusou(r.contrato("outro.outro"), "há mais de um plug-in outro: ");
    assert!(r.contrato("figuras.subir").is_ok() && r.contrato("escalar").is_ok());

    // Sem plug-in nenhum, tudo o que é da casa continua.
    let r = Registro::de(&Config::padrao());
    assert!(r.plugins().is_empty() && r.contrato("escalar").is_ok());
}
