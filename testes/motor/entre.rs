//! Etapa 7.4: a folga entre duas peças, medida; encaixe apertado e encaixe frouxo não passam.

use crate::comum::{consta, recusou};
use glam::DVec3;
use motor::{
    Cena, Malha, Objeto,
    camadas::Config,
    contrato::Uso,
    entre::{Entre, Espera, conferir, vizinhas},
    formas,
    obra::Obra,
    prontas,
    solidos::{Conta, combinar},
};
use serde_json::json;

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
        eixo: DVec3::Z,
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
        "não têm faces a menos de 1.5 mm",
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
            eixo: DVec3::Z,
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

    let mut c = encaixe(1.2);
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
            eixo,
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
            eixo: DVec3::Z,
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
    let alto = em(formas::caixa(10.0, 10.0, 5.0), [0.0, 0.0, 6.0]);
    c.objetos.push(Objeto::novo("topo", alto));
    for tipo in ["pino", "colado"] {
        let r = olhar(&c, tipo).unwrap();
        assert!(r.so_perto(), "{r:?}");
        consta(&r.motivos, "não se encostam: vão de 1.00 mm");
    }
    // Um vão do tamanho da folga aceita é o de peças cortadas com folga.
    for p in &mut c.objetos[1].malha.posicoes {
        p[2] -= 0.7;
    }
    assert_eq!(olhar(&c, "pino").unwrap().motivos, [""; 0]);
}
