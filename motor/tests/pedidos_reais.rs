//! Prova da parte 1 da etapa 8 com as figuras reais: tarefas comuns de quem corrige figura,
//! cada uma com até três pedidos simples. São modelos de cliente: sem eles, os testes daqui
//! passam sem conferir nada.

mod figura;

use figura::{Oficina, cena, em_volta};
use glam::DVec3;
use motor::{
    Cena, Vizinhanca,
    camadas::Config,
    consertar::Medidor,
    exame::Exame,
    guia::Guia,
    pedir::{Atendente, Atendido},
    plugin::Autorizacao,
    problemas::Lista,
};
use serde_json::{Value, json};
use std::time::Instant;

/// Quem pede: uma figura aberta, e quantos pedidos já fez.
struct Cliente {
    o: Oficina,
    pedidos: usize,
}

impl Cliente {
    fn novo(nome: &str, cena: &Cena) -> Self {
        Self {
            o: Oficina::nova(nome, cena, None),
            pedidos: 0,
        }
    }

    fn atender(&mut self, pedido: &Value, simular: bool) -> Atendido {
        let (config, guia, t) = (Config::padrao(), Guia::default(), Instant::now());
        let pasta = self.o.pasta.clone();
        let exame = Exame {
            config: &config,
            perfil: "fdm",
            guia: &guia,
            pasta: &pasta,
            autorizado: Autorizacao::default(),
        };
        let atual = self.o.s.trabalho.estado.atual.clone();
        let cena = self.o.s.trabalho.cena(&atual).unwrap();
        let antes = || {
            let r = exame.fazer(&cena)?;
            let l = exame.achados(&r)?;
            Ok((r, Lista::default().seguinte(&atual, "fdm", l)))
        };
        let a = Atendente {
            medidor: &exame,
            antes: &antes,
            simular,
            imagem: false,
            ensaio: false,
            finais: serde_json::Map::new(),
        };
        let a = a.atender(&mut self.o.s, pedido).unwrap();
        self.pedidos += 1;
        println!("{pedido} ({:.1} s)", t.elapsed().as_secs_f64());
        a.valores.iter().for_each(|v| println!("  {v}"));
        if let Some(c) = &a.conjunto {
            println!("  {}", c.em_texto());
        }
        if let Some(r) = &a.recusa {
            println!("  não fiz: {} / {:?}", r.motivo, r.saidas);
        }
        a
    }

    /// Pede, e precisa dar certo.
    #[track_caller]
    fn pedir(&mut self, pedido: Value) -> Atendido {
        let a = self.atender(&pedido, false);
        assert_eq!(a.recusa, None);
        a
    }

    fn cena(&self) -> &Cena {
        self.o.s.cena()
    }
}

fn abertas(c: &Cena) -> usize {
    let l = c.malhas().map(Vizinhanca::nova);
    l.map(|v| {
        let ruins = v.arestas().iter();
        ruins.filter(|a| a.e_borda() || a.e_ramificada()).count()
    })
    .sum()
}

/// O que a figura tem de errado numa regra, agora.
fn quantos(l: &Lista, regra: &str) -> usize {
    l.itens.iter().filter(|p| p.achado.regra == regra).count()
}

/// A primeira aresta de furo da figura.
fn furo(c: &Cena) -> DVec3 {
    let m = c.malha_no_lugar(0);
    let v = Vizinhanca::nova(&m);
    let a = v.arestas().iter().find(|a| a.e_borda()).unwrap();
    DVec3::from(m.posicoes[a.vertices[0] as usize].map(f64::from))
}

/// Tarefas 1 e 2: a malha que veio furada fecha com um pedido, sem defeito novo.
#[test]
fn consertar_os_furos_das_duas() {
    for versao in ["eudes47_v01", "sololeving_v68"] {
        let Some(c) = cena(versao) else { continue };
        let c = em_volta(&c, furo(&c), 9.0);
        let mut p = Cliente::novo(versao, &c);
        let a = p.pedir(json!({"pedido": "consertar", "quais": ["seguros"]}));
        let (c, (_, depois)) = (a.conserto.unwrap(), a.medida.unwrap());
        println!(
            "  {:?}",
            c.feitos.iter().map(|p| &p.codigo).collect::<Vec<_>>()
        );
        assert_eq!(quantos(&depois, "furos"), 0, "{versao}");
        assert_eq!(abertas(p.cena()), 0, "{versao}");
        assert!(!c.feitos.is_empty() && p.pedidos <= 3);
    }
}

/// Tarefa 3: a capa da sololeving ganha a parede recomendada, sem ninguém dizer quanto é.
#[test]
fn engrossar_a_capa_da_sololeving() {
    let Some(c) = cena("sololeving_v147") else {
        return;
    };
    let meio = DVec3::new(7.0, 30.0, 60.0);
    let mut p = Cliente::novo("capa", &em_volta(&c, meio, 12.0));
    let em = json!({"centro": meio.to_array(), "raio": 7});
    let a = p.pedir(json!({"pedido": "engrossar", "em": em}));
    assert!(a.valores[0].contains("do perfil") && !a.passos.is_empty());
}

/// Tarefa 4: a mesma parede, pelos códigos da lista, sem dizer área nem medida.
#[test]
fn consertar_a_parede_pelo_codigo() {
    let Some(c) = cena("sololeving_v147") else {
        return;
    };
    let mut p = Cliente::novo("codigo", &em_volta(&c, DVec3::new(7.0, 30.0, 60.0), 12.0));
    // A lista sai do primeiro pedido, que tenta os seguros.
    let a = p.atender(&json!({"pedido": "consertar", "quais": ["seguros"]}), false);
    let l = a.medida.unwrap().1;
    let finas = l.itens.iter().filter(|p| p.achado.regra == "paredes_finas");
    let finas: Vec<&String> = finas.map(|p| &p.codigo).take(3).collect();
    println!("  {finas:?} de {}", l.itens.len());
    let a = p.pedir(json!({"pedido": "consertar", "quais": finas}));
    let c = a.conserto.unwrap();
    println!("  feitos {}, parte {}", c.feitos.len(), c.parte.len());
    assert!(c.feitos.len() + c.parte.len() > 0 && p.pedidos <= 3);
}

/// Tarefas 5 e 6: alisar um pedaço da camisa e mover a ponta da adaga.
#[test]
fn alisar_e_mover_um_pedaco() {
    let camisa = DVec3::new(8.21, -23.66, 54.3);
    if let Some(c) = cena("eudes47_v06") {
        let mut p = Cliente::novo("alisar", &em_volta(&c, camisa, 10.0));
        let em = json!({"centro": camisa.to_array(), "raio": 5});
        let a = p.atender(&json!({"pedido": "alisar", "em": em}), true);
        assert!(!a.riscos.is_empty() && p.o.s.passos().is_empty());
        p.pedir(json!({"pedido": "alisar", "em": em}));
        assert!(p.pedidos <= 3);
    }
    let adaga = DVec3::new(-48.13, -27.18, 52.78);
    if let Some(c) = cena("sololeving_v215") {
        let mut p = Cliente::novo("mover", &em_volta(&c, adaga, 10.0));
        let em = json!({"centro": adaga.to_array(), "raio": 5});
        let a = p.pedir(json!({"pedido": "mover", "em": em, "z": "0,5mm"}));
        let andou = a.passos[0].medidas[0].1.mudanca.maior_mm;
        assert!((andou - 0.5).abs() < 0.05, "{andou}");
    }
}

/// Tarefa 7: a cabeça da eudes47 sai com dois pinos.
#[test]
fn separar_a_cabeca_da_eudes47() {
    let Some(c) = cena("eudes47_v06") else { return };
    let mut p = Cliente::novo("cabeca", &c);
    let em = json!({"caixa": [[-60, -60, 74], [60, 80, 130]]});
    let a = p.pedir(json!({"pedido": "separar", "em": em, "nome": "Figura.cabeca"}));
    montada(&p, &a, 0.0);
}

/// O que toda separação precisa entregar: duas peças fechadas, com o vão pedido, que somam o
/// volume de antes e que se montam.
fn montada(p: &Cliente, a: &Atendido, vao: f64) {
    let c = a.conjunto.as_ref().unwrap();
    assert_eq!(c.motivos, Vec::<String>::new());
    assert!((c.vao_mm.unwrap() - vao).abs() < 0.03, "{c:?}");
    assert!(c.sai_por.is_some());
    assert_eq!(abertas(p.cena()), 0);
    assert!(p.pedidos <= 3);
}

/// Tarefa 8: a sololeving de uma peça só vira peças fechadas, com a folga pedida.
#[test]
fn separar_a_sololeving_em_pecas() {
    let Some(c) = cena("sololeving_v156") else {
        return;
    };
    let mut p = Cliente::novo("separar", &c);
    let em = json!({"caixa": [[-80, -80, 12], [80, 80, 200]]});
    let pedido = |mais: Value| {
        let mut v = json!({"pedido": "separar", "em": em, "nome": "Figura.cima"});
        let mais = mais.as_object().unwrap().clone();
        v.as_object_mut().unwrap().extend(mais);
        v
    };
    // O pino do perfil não cabe naquelas pernas, e a recusa diz qual cabe.
    let r = p.atender(&pedido(json!({})), false).recusa.unwrap();
    assert!(r.saidas[0].starts_with("diametro="), "{r:?}");
    let a = p.pedir(pedido(json!({"encaixe": "nenhum", "folga": 0.3})));
    montada(&p, &a, 0.3);
}

/// Tarefas 9 e 10: a base e a fumaça da sololeving ganham os três pinos que foram para a
/// impressora, ou viram uma peça só.
#[test]
fn encaixar_e_unir_a_base_da_sololeving() {
    let Some(mut c) = cena("sololeving_v214") else {
        return;
    };
    c.objetos
        .retain(|o| ["Figura.base", "Figura.coluna"].contains(&o.nome.as_str()));
    let pecas = json!(["Figura.base", "Figura.coluna"]);
    let mut p = Cliente::novo("encaixar", &c);
    let a = p.pedir(json!({"pedido": "encaixar", "pecas": pecas, "pinos": 3}));
    montada(&p, &a, 0.0);
    let volume = |c: &Cena| c.malhas().map(|m| m.medir().volume).sum::<f64>();
    let mut p = Cliente::novo("unir", &c);
    p.pedir(json!({"pedido": "unir", "pecas": pecas}));
    assert_eq!((p.cena().objetos.len(), abertas(p.cena())), (1, 0));
    assert!((volume(p.cena()) / volume(&c) - 1.0).abs() < 0.01);
}

/// Tarefas 11 e 12: preparar para imprimir, com a altura pedida e o pé no chão.
#[test]
fn preparar_um_pedaco_das_duas() {
    for (versao, meio) in [
        ("eudes47_v06", DVec3::new(2.27, 13.07, 104.17)),
        ("sololeving_v215", DVec3::new(0.81, -18.91, 90.11)),
    ] {
        let Some(c) = cena(versao) else { continue };
        let mut p = Cliente::novo(versao, &em_volta(&c, meio, 9.0));
        let a = p.pedir(json!({"pedido": "preparar", "altura": 40}));
        let (r, l) = a.medida.unwrap();
        println!("  sobra {} problema(s)", l.itens.len());
        let d = p.cena().toda_no_lugar();
        let (baixo, alto) = d
            .malhas()
            .map(|m| m.medir())
            .fold((f64::INFINITY, f64::NEG_INFINITY), |s, m| {
                (s.0.min(m.minimo[2]), s.1.max(m.maximo[2]))
            });
        assert!(
            baixo.abs() < 0.01 && (alto - 40.0).abs() < 0.5,
            "{baixo} {alto}"
        );
        assert!(!r.pecas.is_empty() && p.pedidos <= 3);
    }
}
