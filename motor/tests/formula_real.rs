//! Prova da etapa 8B com as figuras reais: os pinos da sololeving v215, uma base na eudes47, e o
//! contorno do olho e da sobrancelha, tudo por fórmula. São modelos de cliente: sem eles, os
//! testes daqui passam sem conferir nada.

mod figura;

use figura::{Oficina, cena, em_volta};
use glam::DVec3;
use motor::{
    Arvore, Cena, Malha, Vizinhanca,
    camadas::Config,
    caminho::montar,
    consertar::Medidor,
    contrato::Uso,
    entre::{Entre, Espera, conferir},
    exame::Exame,
    pedir::Atendente,
    plugin::Autorizacao,
    problemas::Lista,
    regiao::{Forma, Regiao, Regioes, gravar_regioes},
};
use serde_json::{Value, json};
use std::time::Instant;

fn uso() -> Uso {
    Uso::padrao().unwrap()
}

fn so(c: &Cena, nomes: &[&str]) -> Cena {
    let l = nomes.iter().map(|n| c.objetos[c.peca(n).unwrap()].clone());
    Cena {
        objetos: l.collect(),
        ..c.clone()
    }
}

fn fechada(m: &Malha) -> bool {
    let v = Vizinhanca::nova(m);
    let l = v.arestas().iter();
    l.filter(|a| a.e_borda() || a.e_ramificada()).count() == 0
}

fn folga(c: &Cena) -> Entre {
    let u = uso();
    let espera = Espera {
        tipo: "pino".into(),
        eixo: Some(DVec3::Z),
    };
    let par = [c.peca("base").unwrap(), c.peca("coluna").unwrap()];
    conferir(c, par, &espera, &u.encaixes, &u.perfil).unwrap()
}

/// Pinos Ø5 × 3 mm no disco e furos cegos de 3,5 mm na coluna, como os que foram impressos.
#[test]
fn os_pinos_da_v215_por_formula_tem_a_mesma_folga() {
    let (Some(antes), Some(feita)) = (cena("sololeving_v214"), cena("sololeving_v215")) else {
        return;
    };
    let t = Instant::now();
    let c = so(&antes, &["base", "coluna"]);
    let mut o = Oficina::nova("pinos", &c, None);
    let lugares = [
        [-35.28, -17.28, 7.78],
        [32.72, 19.47, 8.03],
        [2.47, 43.22, 8.22],
    ];
    let por = |peca: &str, nome: &str, faz: &str, d: &str, de: f64, alto: f64| {
        let l = lugares.iter().enumerate().map(|(i, [x, y, z])| {
            json!({"nome": format!("{nome} {}", i + 1), "faz": faz, "posicao": [x, y, z - de],
                   "forma": {"tipo": if faz == "tirar" {"furo"} else {"cilindro"},
                             "diametro": d, "altura": alto + de}})
        });
        let nome = c.objetos[c.peca(peca).unwrap()].nome.clone();
        json!({"op": "juntar_formula", "peca": nome, "passos": l.collect::<Vec<_>>(),
               "medidas": {"pino": 5, "furo": "pino + 2 * folga(pino)"}})
    };
    o.corrigir(&json!({"operacoes": [
        por("base", "pino", "unir", "pino", 2.0, 3.0),
        por("coluna", "furo", "tirar", "furo", 0.5, 3.5),
    ]}));
    let nova = o.s.cena().clone();
    assert!(nova.objetos.iter().all(|o| fechada(&o.malha)));
    let (a, b) = (folga(&so(&feita, &["base", "coluna"])), folga(&nova));
    println!("entregue: {}\nfórmula: {}", a.em_texto(), b.em_texto());
    assert!(b.motivos.is_empty(), "{:?}", b.motivos);
    let d = a.folga_tipica_mm.unwrap() - b.folga_tipica_mm.unwrap();
    assert!(d.abs() < 0.01, "folga muda {d}");
    let m = montar(&nova, &[0, 1], DVec3::Z, &uso().encaixes.conferir).unwrap();
    assert!(m[0].sai, "{}", m[0].em_texto());
    guardar("sololeving_pinos", &nova);
    // Trocar o pino é um pedido só, nas duas peças de uma vez.
    let r = o.corrigir(&json!({"op": "trocar_medida", "medidas": {"pino": 6}}).plano());
    println!("{:?} ({:.0} s)", r.avisos, t.elapsed().as_secs_f64());
    let c = folga(o.s.cena());
    assert!(
        (c.folga_tipica_mm.unwrap() - 0.3).abs() < 0.02,
        "{}",
        c.em_texto()
    );
}

/// Para olhar: `GUARDAR=PASTA` guarda a figura de cada prova.
fn guardar(nome: &str, c: &Cena) {
    if let Ok(pasta) = std::env::var("GUARDAR") {
        let a = std::path::Path::new(&pasta).join(format!("{nome}.mixer"));
        let _ = std::fs::remove_file(&a);
        motor::arquivos::gravar(c, &a).unwrap();
    }
}

trait EmPlano {
    fn plano(self) -> Value;
}

impl EmPlano for Value {
    /// Uma operação sozinha vira um plano.
    fn plano(self) -> Value {
        json!({"operacoes": [self]})
    }
}

/// Os vértices de uma malha acima de `z`, em ordem.
fn acima(m: &Malha, z: f32) -> Vec<[u32; 3]> {
    let l = m.posicoes.iter().filter(|p| p[2] > z);
    let mut l: Vec<_> = l.map(|p| p.map(f32::to_bits)).collect();
    l.sort_unstable();
    l.dedup();
    l
}

#[test]
fn a_eudes47_ganha_base_e_troca_de_diametro_sem_mudar() {
    let Some(c) = cena("eudes47_v06") else { return };
    let t = Instant::now();
    let nome = c.objetos[0].nome.clone();
    let d = c.malha_no_lugar(0).medir();
    let meio = |k: usize| (d.minimo[k] + d.maximo[k]) / 2.0;
    let lado = (d.maximo[0] - d.minimo[0]).max(d.maximo[1] - d.minimo[1]);
    println!("{nome}: {:?} a {:?}", d.minimo, d.maximo);
    let (z, maior) = (d.minimo[2], (lado * 1.1).round());
    let mut o = Oficina::nova("base", &c, None);
    let r = o.corrigir(&json!({"op": "juntar_formula", "peca": nome,
        "medidas": {"diametro": maior, "altura": 4},
        "passos": [{"nome": "base", "posicao": [meio(0), meio(1), z - 3.0],
            "forma": {"tipo": "cilindro", "diametro": "diametro", "altura": "altura", "canto_topo": 0.8}}]})
        .plano());
    println!("base: {:?} ({:.0} s)", r.avisos, t.elapsed().as_secs_f64());
    let de = |o: &Oficina| o.s.cena().objetos[0].clone();
    let antes = de(&o);
    assert!(fechada(&antes.malha));
    let r =
        o.corrigir(&json!({"op": "trocar_medida", "medidas": {"diametro": maior + 10.0}}).plano());
    println!("troca: {:?} ({:.0} s)", r.avisos, t.elapsed().as_secs_f64());
    let depois = de(&o);
    assert!(
        depois.casca == antes.casca && depois.casca.as_ref().unwrap().malha == c.objetos[0].malha
    );
    let alto = z as f32 + 1.01;
    let era = acima(&c.objetos[0].malha, alto);
    println!("{} vértices da figura acima da base", era.len());
    assert!(era == acima(&antes.malha, alto) && era == acima(&depois.malha, alto));
    let x = depois.malha.medir();
    let d = x.maximo[0] - x.minimo[0];
    guardar("eudes47_base", o.s.cena());
    assert!((d - maior - 10.0).abs() < 0.02, "diâmetro {d}");
}

/// Marca uma área por um pedido simples e devolve a figura.
fn contornar(o: &mut Oficina, area: (DVec3, f64), pedido: Value) {
    let nome = "alvo".to_owned();
    let bola = Forma::Esfera {
        centro: area.0.to_array(),
        raio: area.1,
    };
    let r = Regioes::from([(nome, Regiao::nova(bola))]);
    gravar_regioes(&o.pasta.join("regioes.json"), &r).unwrap();
    let (config, guia) = (Config::padrao(), o.s.trabalho.guia().unwrap());
    let pasta = o.pasta.clone();
    let exame = Exame {
        config: &config,
        perfil: "fdm",
        guia: &guia,
        pasta: &pasta,
        autorizado: Autorizacao::default(),
    };
    let atual = o.s.trabalho.estado.atual.clone();
    let cena = o.s.trabalho.cena(&atual).unwrap();
    let antes = || {
        let r = exame.fazer(&cena)?;
        let l = exame.achados(&r)?;
        Ok((r, Lista::default().seguinte(&atual, "fdm", l)))
    };
    let a = Atendente {
        medidor: &exame,
        antes: &antes,
        simular: false,
        imagem: false,
        ensaio: false,
        finais: serde_json::Map::new(),
    };
    let a = a.atender(&mut o.s, &pedido).unwrap();
    println!("{:?}", a.valores);
    assert_eq!(a.recusa, None);
}

/// O menor e o maior fundo, em mm até a pele de antes, em volta de toda a linha.
fn fundo(antes: &Malha, depois: &Malha, pedido: f64) -> [f64; 3] {
    let a = Arvore::nova(antes);
    let era: std::collections::HashSet<_> =
        antes.posicoes.iter().map(|p| p.map(f32::to_bits)).collect();
    let l = depois
        .posicoes
        .iter()
        .filter(|p| !era.contains(&p.map(f32::to_bits)));
    let l = l.filter_map(|p| Some(a.mais_perto(DVec3::from(p.map(f64::from)), 3.0)?.distancia));
    let l: Vec<f64> = l.filter(|d| *d > pedido * 0.2).collect();
    let menor = l.iter().copied().fold(f64::INFINITY, f64::min);
    [menor, l.iter().copied().fold(0.0, f64::max), l.len() as f64]
}

fn prova_do_contorno(versao: &str, area: (DVec3, f64), pedido: Value, larguras: [f64; 2]) {
    let Some(c) = cena(versao) else { return };
    let t = Instant::now();
    let c = em_volta(&c, area.0, area.1 + 6.0);
    let fundo_mm = pedido["profundidade"].as_f64().unwrap();
    let fazer = |nome: &str, l: f64| {
        let mut p = pedido.clone();
        p["largura"] = json!(l);
        let mut o = Oficina::nova(&format!("{versao}-{nome}-{fundo_mm}"), &c, None);
        contornar(&mut o, area, p);
        o
    };
    let i = |o: &Oficina| {
        let c = o.s.cena();
        let i = c.objetos.iter().position(|o| o.formula.is_some()).unwrap();
        (c.objetos[i].clone(), i)
    };
    let mut o = fazer("primeiro", larguras[0]);
    let (feita, peca) = i(&o);
    let [x, y, n] = fundo(&c.objetos[peca].malha, &feita.malha, fundo_mm);
    println!("{versao}: fundo de {x:.4} a {y:.4} mm em {n} pontos, pedido {fundo_mm}");
    assert!(n > 20.0 && (x - fundo_mm).abs() <= 0.02 && (y - fundo_mm).abs() <= 0.02);
    let r = o.corrigir(
        &json!({"op": "trocar_medida", "medidas": {"contorno_largura": larguras[1]}}).plano(),
    );
    println!("{:?}", r.avisos);
    let direto = fazer("direto", larguras[1]);
    assert!(i(&o).0.malha == i(&direto).0.malha, "a troca deixou marca");
    guardar(&format!("{versao}_contorno"), o.s.cena());
    println!("{versao}: {:.0} s", t.elapsed().as_secs_f64());
}

/// O olho à vista, abaixo da pálpebra: ela é um degrau, e a volta que passa por cima dela é
/// recusada.
#[test]
fn contorno_do_olho_direito_da_sololeving() {
    prova_do_contorno(
        "sololeving_v218",
        (DVec3::new(-1.185, -27.305, 81.926), 1.2),
        json!({"pedido": "contornar", "em": "alvo", "marca": "sulco", "comprimento": 1.3,
               "altura": 0.45, "profundidade": 0.1, "y": -0.4, "giro": -14}),
        [0.12, 0.16],
    );
}

/// Aqui a faixa encosta nela mesma num vértice só, e a parede saía com aresta de três faces.
#[test]
fn contorno_fino_no_olho_da_sololeving() {
    prova_do_contorno(
        "sololeving_v218",
        (DVec3::new(-1.185, -27.305, 81.926), 1.2),
        json!({"pedido": "contornar", "em": "alvo", "marca": "sulco", "comprimento": 1.2,
               "altura": 0.3, "profundidade": 0.05, "y": -0.35, "giro": -14}),
        [0.1, 0.12],
    );
}

#[test]
fn contorno_da_sobrancelha_da_eudes47() {
    prova_do_contorno(
        "eudes47_v07",
        (DVec3::new(-10.0, 17.0, 110.5), 1.9),
        json!({"pedido": "contornar", "em": "alvo", "marca": "sulco", "comprimento": 2.4,
               "altura": 0.6, "profundidade": 0.1, "giro": 17}),
        [0.2, 0.25],
    );
}
