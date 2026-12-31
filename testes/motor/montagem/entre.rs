//! Etapa 7.4: a folga entre duas peças, medida; encaixe apertado e encaixe frouxo não passam.

use crate::comum::{consta, recusou};
use glam::DVec3;
use motor::{
    Cena, Malha, Objeto,
    camadas::Config,
    contrato::Uso,
    encaixe::Proprio,
    entre::{Entre, Espera, Pronta, codigo, conferir, conferir_prontas, vizinhas},
    formas,
    obra::Obra,
    prontas,
    regra::Forca,
    solidos::{Conta, combinar},
};
use serde_json::{Value, json};

pub fn em(mut m: Malha, d: [f64; 3]) -> Malha {
    for p in &mut m.posicoes {
        (0..3).for_each(|i| p[i] += d[i] as f32);
    }
    m
}

pub fn sem(a: &Malha, b: &Malha) -> Malha {
    let mut f = combinar(&Obra::de(a), &Obra::de(b), Conta::Subtrair).unwrap();
    f.obra.compactar();
    f.obra.malha()
}

pub fn com(a: &Malha, b: &Malha) -> Malha {
    let mut f = combinar(&Obra::de(a), &Obra::de(b), Conta::Unir).unwrap();
    f.obra.compactar();
    f.obra.malha()
}

pub fn cilindro(raio: f64, de: f64, ate: f64) -> Malha {
    em(prontas::cone(raio, raio, ate - de, 96), [0.0, 0.0, de])
}

/// Um bloco com um furo de 6 mm de fundura e o pino dele, com 0,5 mm de sobra no fundo.
pub fn encaixe(folga: f64) -> Cena {
    let bloco = formas::caixa(20.0, 20.0, 10.0);
    let mut c = Cena::de("base", sem(&bloco, &cilindro(3.0 + folga, 4.0, 11.0)));
    c.objetos
        .push(Objeto::novo("pino", cilindro(3.0, 4.5, 18.0)));
    c
}

fn olhar(c: &Cena, tipo: &str) -> Result<Entre, String> {
    let uso = Uso::padrao().unwrap();
    let espera = Espera {
        tipo: tipo.into(),
        eixo: Some(DVec3::Z),
    };
    conferir(c, [0, 1], &espera, &uso.encaixes, &uso.perfil)
}

#[test]
fn mede_a_folga_por_lado() {
    let r = olhar(&encaixe(0.3), "pino").unwrap();
    assert_eq!(r.motivos, Vec::<String>::new());
    // Os lados do furo são retos: no meio deles a folga é um nada menor.
    assert!((r.folga_tipica_mm.unwrap() - 0.3).abs() < 0.01, "{r:?}");
    assert!((r.folga_menor_mm.unwrap() - 0.3).abs() < 0.01, "{r:?}");
    assert!((r.vao_mm.unwrap() - 0.5).abs() < 1e-3);
    // Parede de Ø6 por 5,5 mm.
    assert!((90.0..112.0).contains(&r.parede_mm2), "{}", r.parede_mm2);
    assert_eq!((r.cruza_mm3, r.cascas), (0.0, 0));
    let t = r.em_texto();
    assert!(t.contains("folga menor 0.30, típica 0.30 mm") && t.contains("serve (pino)"));
}

#[test]
fn apertado_e_frouxo_sao_recusados() {
    let r = olhar(&encaixe(0.05), "deslizante").unwrap();
    consta(&r.motivos, "apertado: folga menor 0.05 mm, mínimo 0.1");
    assert!(r.em_texto().contains("RECUSADO"));
    let r = olhar(&encaixe(0.8), "pino").unwrap();
    consta(&r.motivos, "frouxo: folga típica 0.80 mm, máximo 0.45");
    // O mesmo encaixe serve para quem o quer assim.
    assert!(olhar(&encaixe(0.05), "atrito").unwrap().motivos.is_empty());
    assert!(olhar(&encaixe(0.8), "livre").unwrap().motivos.is_empty());
    recusou(olhar(&encaixe(0.3), "rebite"), "rebite");
}

#[test]
fn volume_dividido_e_casca_no_meio_sao_recusados() {
    let r = olhar(&encaixe(-0.2), "atrito").unwrap();
    // Um anel de 0,2 mm por 6 de altura, menos o meio milímetro do fundo.
    assert!((15.0..26.0).contains(&r.cruza_mm3), "{}", r.cruza_mm3);
    consta(&r.motivos, "as peças dividem");
    assert!(r.folga_menor_mm.unwrap() < -0.1);
    let mut c = encaixe(0.3);
    let lixo = em(formas::cubo(0.2), [0.0, 0.0, 4.2]);
    c.objetos[0].malha = formas::juntar(&[c.objetos[0].malha.clone(), lixo]);
    consta(
        &olhar(&c, "pino").unwrap().motivos,
        "1 casca(s) solta(s) entre as peças",
    );
    // Uma inteira dentro da outra, sem face nenhuma por perto.
    let mut c = Cena::de("base", formas::cubo(40.0));
    let dentro = em(formas::cubo(4.0), [0.0, 0.0, 18.0]);
    c.objetos.push(Objeto::novo("pino", dentro));
    let r = olhar(&c, "livre").unwrap();
    assert!((r.cruza_mm3 - 64.0).abs() < 0.01, "{r:?}");
}

#[test]
fn faces_encostadas_e_pecas_longe() {
    let mut c = Cena::de("base", formas::caixa(20.0, 20.0, 5.0));
    let alto = em(formas::caixa(10.0, 10.0, 5.0), [0.0, 0.0, 5.0]);
    c.objetos.push(Objeto::novo("topo", alto));
    let r = olhar(&c, "colado").unwrap();
    assert!((r.contato_mm2 - 100.0).abs() < 3.0, "{r:?}");
    assert_eq!((r.folga_menor_mm, r.motivos.len()), (None, 0));
    assert!(r.em_texto().contains("contato 10"));
    for p in &mut c.objetos[1].malha.posicoes {
        p[2] += 30.0;
    }
    consta(
        &olhar(&c, "colado").unwrap().motivos,
        "não têm faces a menos de 0.70 mm",
    );
    let (a, b) = (c.malha_no_lugar(0), c.malha_no_lugar(1));
    assert!(!vizinhas(&a, &b, 1.5) && vizinhas(&a, &b, 31.0));
}

/// Num cone nenhuma face está ao longo do encaixe: a folga é a de qualquer face de frente.
/// E um lugar vago só quer saber se alguém entrou nele.
#[test]
fn o_tipo_diz_onde_a_folga_vale() {
    let mede = |c: &Cena, m: &str| {
        let t = json!({"encaixes": {"tipos": {"teste":
            {"folga_mm": 0.2, "aceita_mm": [0.1, 0.3], "mede": m}}}});
        let uso = Uso::novo(&Config::padrao().com("teste", &t).unwrap(), "fdm").unwrap();
        let espera = Espera {
            tipo: "teste".into(),
            eixo: Some(DVec3::Z),
        };
        conferir(c, [0, 1], &espera, &uso.encaixes, &uso.perfil).unwrap()
    };
    let cone = |raio: f64| prontas::cone(raio + 6.0, raio, 6.0, 64);
    let bloco = formas::caixa(40.0, 40.0, 6.0);
    // Paredes a 45°: 0,283 mm de lado são 0,2 mm de folga.
    let mut c = Cena::de("base", sem(&bloco, &cone(5.283)));
    c.objetos.push(Objeto::novo("cone", cone(5.0)));
    let r = mede(&c, "faces");
    assert!((r.folga_tipica_mm.unwrap() - 0.2).abs() < 0.01, "{r:?}");
    assert_eq!(r.motivos, [""; 0]);
    assert!(mede(&c, "paredes").folga_tipica_mm.is_none());

    let mut c = encaixe(0.7);
    assert_eq!(mede(&c, "volume").motivos, [""; 0]);
    consta(&mede(&c, "paredes").motivos, "frouxo");
    for p in &mut c.objetos[1].malha.posicoes {
        p[2] += 300.0;
    }
    assert_eq!(mede(&c, "volume").motivos, [""; 0]);
    for p in &mut c.objetos[1].malha.posicoes {
        p[2] -= 303.0;
    }
    consta(&mede(&c, "volume").motivos, "as peças dividem");
}

#[test]
fn pedido_sem_sentido_e_recusado() {
    let (c, uso) = (encaixe(0.3), Uso::padrao().unwrap());
    let com = |eixo, pecas| {
        let e = Espera {
            tipo: "pino".into(),
            eixo: Some(eixo),
        };
        conferir(&c, pecas, &e, &uso.encaixes, &uso.perfil)
    };
    recusou(com(DVec3::Z, [1, 1]), "duas peças diferentes");
    recusou(com(DVec3::ZERO, [0, 1]), "eixo do encaixe é nulo");
}

/// Malha aberta ou do avesso não tem dentro: o volume dividido não se mede, e o motor diz isso
/// em vez de dizer que não há nenhum.
#[test]
fn peca_aberta_ou_do_avesso_nao_passa_calada() {
    let vago = |c: &Cena| {
        let t = json!({"encaixes": {"tipos": {"vago":
            {"folga_mm": 0.2, "aceita_mm": [0.1, 0.3], "mede": "volume"}}}});
        let uso = Uso::novo(&Config::padrao().com("teste", &t).unwrap(), "fdm").unwrap();
        let espera = Espera {
            tipo: "vago".into(),
            eixo: Some(DVec3::Z),
        };
        conferir(c, [0, 1], &espera, &uso.encaixes, &uso.perfil).unwrap()
    };
    let mut c = Cena::de("base", formas::cubo(20.0));
    let dentro = em(formas::cubo(8.0), [0.0, 0.0, 9.0]);
    c.objetos.push(Objeto::novo("oculos", dentro));
    consta(&vago(&c).motivos, "as peças dividem");
    let mut avesso = c.clone();
    let l = &mut avesso.objetos[1].malha.triangulos;
    l.iter_mut().for_each(|t| t.swap(1, 2));
    consta(&vago(&avesso).motivos, "oculos está aberta ou do avesso");
    let mut aberta = c.clone();
    let m = &mut aberta.objetos[0].malha;
    let tampa: Vec<bool> = (0..m.triangulos.len())
        .map(|f| m.cantos(f).iter().all(|p| p[2] > 19.9))
        .collect();
    let mut f = tampa.iter();
    m.triangulos.retain(|_| !f.next().unwrap());
    consta(&vago(&aberta).motivos, "base está aberta ou do avesso");
}

#[test]
fn faces_so_com_vao_nao_sao_encaixe() {
    let mut c = Cena::de("base", formas::caixa(20.0, 20.0, 5.0));
    let alto = em(formas::caixa(10.0, 10.0, 5.0), [0.0, 0.0, 5.6]);
    c.objetos.push(Objeto::novo("topo", alto));
    for tipo in ["pino", "colado"] {
        let r = olhar(&c, tipo).unwrap();
        assert!(r.so_perto(), "{r:?}");
        consta(&r.motivos, "não se encostam: vão de 0.60 mm");
    }
    // Um vão do tamanho da folga aceita é o de peças cortadas com folga.
    for p in &mut c.objetos[1].malha.posicoes {
        p[2] -= 0.3;
    }
    assert_eq!(olhar(&c, "pino").unwrap().motivos, [""; 0]);
}

/// Malha de revolução: anéis com os mesmos pontos, de baixo para cima por fora, com um leque
/// fechando o primeiro e o último.
fn girada(aneis: &[Vec<DVec3>]) -> Malha {
    let n = aneis[0].len() as u32;
    let mut m = Malha::default();
    let mut pontos: Vec<DVec3> = aneis.iter().flatten().copied().collect();
    let meio = |l: &Vec<DVec3>| DVec3::Z * (l.iter().map(|p| p.z).sum::<f64>() / f64::from(n));
    pontos.extend([meio(&aneis[0]), meio(aneis.last().unwrap())]);
    m.posicoes = pontos.iter().map(|p| p.as_vec3().to_array()).collect();
    let k = aneis.len() as u32;
    for i in 0..n {
        let j = (i + 1) % n;
        for a in 0..k - 1 {
            let (b, c) = (a * n, (a + 1) * n);
            m.triangulos
                .extend([[b + i, b + j, c + j], [b + i, c + j, c + i]]);
        }
        let topo = (k - 1) * n;
        m.triangulos
            .extend([[j, i, k * n], [topo + i, topo + j, k * n + 1]]);
    }
    m
}

/// Uma rosca M52 × 0,75 rosqueada até perto do ombro: `raio` é quanto se tira do macho, e
/// `ponta`, quanto se devolve no último meio fio. O ombro plano fica a 0,37 mm.
pub fn rosca(raio: f64, ponta: f64) -> Cena {
    const PASSO: f64 = 0.75;
    const LADOS: usize = 180;
    const FUNDO: f64 = 0.406;
    let onda = |z: f64, i: usize| {
        let f = (z / PASSO - i as f64 / LADOS as f64).rem_euclid(1.0);
        26.0 - FUNDO * (2.0 * f - 1.0).abs()
    };
    let anel = |z: f64, r: &dyn Fn(usize) -> f64| -> Vec<DVec3> {
        let volta = (0..LADOS).map(|i| {
            let (s, c) = (i as f64 / LADOS as f64 * std::f64::consts::TAU).sin_cos();
            DVec3::new(r(i) * c, r(i) * s, z)
        });
        volta.collect()
    };
    let alturas = |de: f64| (0..=48).map(move |k| de + f64::from(k) / 16.0 * PASSO);
    let macho = alturas(2.37).map(|z| {
        let menos = if z < 2.37 + PASSO / 2.0 {
            raio - ponta
        } else {
            raio
        };
        anel(z, &|i| onda(z, i) - menos)
    });
    let macho = girada(&macho.collect::<Vec<_>>());
    let mut femea = vec![anel(0.0, &|_| 29.0), anel(4.25, &|_| 29.0)];
    let dentro: Vec<f64> = alturas(2.0).collect();
    femea.extend(dentro.iter().rev().map(|&z| anel(z, &|i| onda(z, i))));
    let mut c = Cena::de("adaptador", girada(&femea));
    c.objetos.push(Objeto::novo("lupa", macho));
    c
}

fn com_tipo(c: &Cena, tipo: Value) -> Entre {
    let t = json!({"encaixes": {"tipos": {"teste": tipo}}});
    let uso = Uso::novo(&Config::padrao().com("teste", &t).unwrap(), "fdm").unwrap();
    let espera = Espera {
        tipo: "teste".into(),
        eixo: Some(DVec3::Z),
    };
    conferir(c, [0, 1], &espera, &uso.encaixes, &uso.perfil).unwrap()
}

/// Item 8.40: a ponta plana da rosca não é folga dela.
#[test]
fn a_ponta_plana_nao_entra_na_folga_da_rosca() {
    let tipo = || json!({"folga_mm": 0.2, "aceita_mm": [0.08, 0.35], "mede": "faces"});
    let r = com_tipo(&rosca(0.162, 0.0), tipo());
    assert!((r.folga_tipica_mm.unwrap() - 0.11).abs() < 0.01, "{r:?}");
    assert_eq!(r.motivos, [""; 0]);
    // O aperto só no último meio fio continua aparecendo na folga menor.
    let r = com_tipo(&rosca(0.162, 0.1), tipo());
    assert!(r.folga_menor_mm.unwrap() < 0.06, "{r:?}");
    consta(&r.motivos, "apertado");
}

/// Item 8.41: o alcance acompanha a faixa do tipo.
#[test]
fn o_alcance_vem_da_faixa_do_encaixe() {
    let largo = json!({"folga_mm": 2.0, "aceita_mm": [0.3, 3.5]});
    let r = com_tipo(&encaixe(2.0), largo);
    assert!((r.folga_tipica_mm.unwrap() - 2.0).abs() < 0.01, "{r:?}");
    assert_eq!(r.motivos, [""; 0]);
    // Baioneta: 2 mm de parede com folga 0,20 e, ao lado, 6 mm com um vão de 1,4.
    let furo = com(&cilindro(3.2, 2.0, 4.0), &cilindro(4.4, 4.0, 11.0));
    let base = sem(&formas::caixa(20.0, 20.0, 10.0), &furo);
    let mut c = Cena::de("anel", base);
    c.objetos
        .push(Objeto::novo("camera", cilindro(3.0, 2.2, 10.0)));
    let baioneta = json!({"folga_mm": 0.2, "aceita_mm": [0.1, 0.35]});
    let r = com_tipo(&c, baioneta);
    assert!((r.folga_tipica_mm.unwrap() - 0.2).abs() < 0.01, "{r:?}");
    assert_eq!(r.motivos, [""; 0]);
}

/// Quem já escreve o alcance continua sendo obedecido, e o do tipo vale mais que o de todos.
#[test]
fn o_alcance_escrito_vale() {
    let com = |v: Value| {
        let c = Config::padrao().com("teste", &json!({"encaixes": v}));
        let u = Uso::novo(&c.unwrap(), "fdm").unwrap();
        u.encaixes.alcance("pino", &u.perfil).unwrap()
    };
    assert!((com(json!({})) - 0.95).abs() < 1e-9);
    assert!((com(json!({"conferir": {"alem_mm": 1.0}})) - 1.45).abs() < 1e-9);
    assert_eq!(com(json!({"conferir": {"alcance_mm": 1.5}})), 1.5);
    let no_tipo = json!({"conferir": {"alcance_mm": 1.5}, "tipos": {"pino": {"alcance_mm": 3}}});
    assert_eq!(com(no_tipo), 3.0);
}

/// Sem o eixo dito, a rosca é medida como antes: ninguém sabe qual face é a ponta.
#[test]
fn sem_o_eixo_a_ponta_conta() {
    let t = json!({"encaixes": {"tipos": {"teste":
        {"folga_mm": 0.2, "aceita_mm": [0.08, 0.35], "mede": "faces"}}}});
    let u = Uso::novo(&Config::padrao().com("teste", &t).unwrap(), "fdm").unwrap();
    let espera = Espera {
        tipo: "teste".into(),
        eixo: None,
    };
    let c = rosca(0.162, 0.0);
    let r = conferir(&c, [0, 1], &espera, &u.encaixes, &u.perfil).unwrap();
    consta(&r.motivos, "frouxo: folga típica 0.37");
}

/// Um pino de Ø10 que entra 10 mm num furo de fundo livre.
fn aperto(folga: f64) -> Cena {
    let bloco = formas::caixa(30.0, 30.0, 20.0);
    let mut c = Cena::de("base", sem(&bloco, &cilindro(5.0 + folga, 9.5, 21.0)));
    c.objetos
        .push(Objeto::novo("pino", cilindro(5.0, 10.0, 30.0)));
    c
}

/// Item 8.42: o aperto que a faixa aceita não é recusado pelo volume.
#[test]
fn aperto_dentro_da_faixa_passa() {
    let r = olhar(&aperto(-0.04), "atrito").unwrap();
    assert!((r.cruza_mm3 - 12.5).abs() < 0.3, "{}", r.cruza_mm3);
    assert_eq!(r.motivos, [""; 0]);
    // A folga dos lados está na faixa, mas o pino passa 3 mm do fundo do furo.
    let mut fundo = aperto(-0.04);
    fundo.objetos[1].malha = cilindro(5.0, 6.5, 30.0);
    let r = olhar(&fundo, "atrito").unwrap();
    consta(&r.motivos, "as peças dividem");
    // Fora da faixa, recusa pelos dois motivos.
    let r = olhar(&aperto(-0.08), "atrito").unwrap();
    consta(&r.motivos, "apertado");
    consta(&r.motivos, "as peças dividem");
}

/// Item 8.48: cada motivo tem código, valor, limite e lugar, e o texto é o mesmo.
#[test]
fn cada_motivo_do_par_tem_codigo() {
    let ver = |c: &Cena, tipo: &str| {
        let r = olhar(c, tipo).unwrap();
        let l: Vec<&str> = r.problemas.iter().map(|p| p.problema.as_str()).collect();
        assert_eq!(l, r.motivos);
        assert!(r.problemas.iter().all(|p| p.impede && p.com.is_some()));
        r
    };
    let codigos = |r: &Entre| -> Vec<String> {
        let l = r.problemas.iter();
        l.map(|p| p.regra.clone()).collect()
    };
    let r = ver(&encaixe(0.05), "pino");
    assert_eq!(codigos(&r), [codigo::APERTADO]);
    let p = &r.problemas[0];
    assert_eq!((p.limite, p.unidade.as_str()), (Some(0.15), "mm"));
    assert_eq!((p.valor, p.centro), (r.folga_menor_mm, r.onde));
    assert_eq!((p.peca.as_str(), p.com.as_deref()), ("base", Some("pino")));
    assert_eq!(codigos(&ver(&encaixe(0.6), "pino")), [codigo::FROUXO]);
    // Um pino maior que o furo.
    let r = ver(&encaixe(-0.3), "pino");
    assert_eq!(codigos(&r), [codigo::APERTADO, codigo::INTERFERENCIA]);
    // Aqui, folga demais recusa em qualquer tipo.
    let r = ver(&encaixe(1.2), "livre");
    assert_eq!(codigos(&r), [codigo::FROUXO]);
    let mut c = encaixe(0.3);
    c.objetos[1].malha = em(formas::cubo(2.0), [90.0, 0.0, 0.0]);
    assert_eq!(codigos(&ver(&c, "pino")), [codigo::SEM_CONTATO]);
    let e = Entre::sem_medida(["a".into(), "b".into()], "pino", [0.0, 1.0], "nada perto");
    assert_eq!(codigos(&e), [codigo::SEM_PAR]);
    let e = Entre::sem_medida(["a".into(), "b".into()], "pino", [0.0, 1.0], "");
    assert!(e.motivos.is_empty() && e.problemas.is_empty());
}

/// Item 8.47: num projeto, o encaixe diz a faixa, o alcance e se frouxo recusa.
#[test]
fn o_rigor_do_encaixe_vale_so_para_ele() {
    let uso = Uso::padrao().unwrap();
    let ver = |folga: f64, tipo: &str, dele: Proprio| {
        let c = encaixe(folga);
        let l = [0, 1].map(|i| Pronta::nova(&c.objetos[i].nome, &c.objetos[i].malha));
        let r = uso.encaixes.rigor(tipo, &uso.perfil, &dele).unwrap();
        conferir_prontas([&l[0], &l[1]], None, &r, &uso.encaixes.conferir).unwrap()
    };
    // Em `livre`, o tipo já diz que frouxo só avisa.
    let r = ver(1.2, "livre", Proprio::default());
    assert_eq!(r.motivos, [""; 0]);
    consta(&r.avisos, "frouxo: folga típica");
    assert!(
        r.em_texto().contains("serve (livre); aviso: frouxo"),
        "{}",
        r.em_texto()
    );
    assert!(!r.problemas[0].impede);
    let forte = Proprio {
        frouxo: Some(Forca::Impede),
        ..Proprio::default()
    };
    consta(&ver(1.2, "livre", forte).motivos, "frouxo");
    let fraco = Proprio {
        frouxo: Some(Forca::Avisa),
        ..Proprio::default()
    };
    assert!(ver(0.6, "pino", fraco).motivos.is_empty());
    // Apertado nunca se rebaixa.
    consta(&ver(0.05, "pino", fraco).motivos, "apertado");
    let faixa = Proprio {
        aceita_mm: Some([0.5, 0.7]),
        ..Proprio::default()
    };
    let r = ver(0.6, "pino", faixa);
    assert_eq!((r.motivos.len(), r.aceita_mm), (0, [0.5, 0.7]));
    let recusa = |dele: Proprio, diz: &str| {
        let e = uso.encaixes.rigor("pino", &uso.perfil, &dele).unwrap_err();
        assert!(e.contains(diz), "{e}");
    };
    let com = |a: [f64; 2], alcance: f64, frouxo: Forca| Proprio {
        aceita_mm: Some(a),
        alcance_mm: Some(alcance),
        frouxo: Some(frouxo),
        sem_contato: None,
    };
    recusa(com([0.5, 0.1], 1.0, Forca::Avisa), "da menor à maior");
    recusa(com([0.1, 0.5], 90.0, Forca::Avisa), "alcance vai de");
    recusa(com([0.1, 0.5], 1.0, Forca::Desligada), "não desligada");
}
