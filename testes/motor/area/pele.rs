//! Passo 4.5: a área cresce por cima da pele, nunca pelo ar.

use crate::comum::blocos;
use glam::DVec3;
use motor::{
    Malha, formas,
    pele::{Faces, Pele},
};

/// Palma de 4 mm e dois dedos de 8 mm, com 1 mm de ar entre eles, em Y de 2 a 3.
fn garfo() -> Malha {
    blocos([0, 0, 0], [12, 5, 2], &|[x, y, _]| x < 4 || y != 2)
}

/// Chapa de 20 × 20 mm com 1 mm de grossura.
fn chapa() -> Malha {
    blocos([0, 0, 0], [20, 20, 1], &|_| true)
}

fn onde(p: &Pele, vale: impl Fn(DVec3) -> bool) -> Faces {
    (0..p.faces() as u32).map(|f| vale(p.centro(f))).collect()
}

/// A face que tem o meio mais perto do ponto.
fn em(p: &Pele, q: DVec3) -> u32 {
    let l = 0..p.faces() as u32;
    l.min_by(|&a, &b| {
        let d = |f| p.centro(f).distance(q);
        d(a).total_cmp(&d(b))
    })
    .unwrap()
}

fn mm2(p: &Pele, a: &[bool]) -> f64 {
    let l = (0..a.len()).filter(|&f| a[f]);
    l.map(|f| p.area(f as u32)).sum()
}

fn alguma(p: &Pele, a: &[bool], vale: impl Fn(DVec3) -> bool) -> bool {
    (0..a.len()).any(|f| a[f] && vale(p.centro(f as u32)))
}

#[test]
fn crescer_nao_pega_o_dedo_vizinho() {
    let m = garfo();
    let p = Pele::nova(&m);
    // Na ponta de dentro de um dedo, a 1 mm do outro.
    let aqui = DVec3::new(11.0, 2.0, 1.0);
    let vizinho = |c: DVec3| c.y >= 3.0 && c.x > 4.0;
    assert!(
        alguma(&p, &vec![true; p.faces()], |c| vizinho(c)
            && c.distance(aqui) < 2.0),
        "o outro dedo está mesmo perto"
    );
    let a = p.em_volta(em(&p, aqui), aqui, 5.0);
    assert!(mm2(&p, &a) > 20.0);
    assert!(!alguma(&p, &a, vizinho), "passou pelo ar");

    let ponta = onde(&p, |c| c.x > 10.0 && c.y <= 2.0);
    let maior = p.crescer(&ponta, 4.0, &|_| true);
    assert!(mm2(&p, &maior) > mm2(&p, &ponta) + 20.0);
    assert!(!alguma(&p, &maior, vizinho));
    // Andando o bastante, chega lá dando a volta pela palma.
    let volta = p.crescer(&ponta, 25.0, &|_| true);
    assert!(alguma(&p, &volta, vizinho));
}

#[test]
fn crescer_nao_pega_o_outro_lado_da_parede() {
    let m = chapa();
    let p = Pele::nova(&m);
    let meio = DVec3::new(10.0, 10.0, 1.0);
    let a = p.em_volta(em(&p, meio), meio, 5.0);
    assert!(!alguma(&p, &a, |c| c.z < 0.5), "atravessou 1 mm de parede");
    let disco = std::f64::consts::PI * 25.0;
    let deu = mm2(&p, &a);
    assert!(
        (deu - disco).abs() < disco * 0.1,
        "{deu} no lugar de {disco}"
    );
}

#[test]
fn crescer_para_onde_mandam() {
    let m = chapa();
    let p = Pele::nova(&m);
    let topo = |c: DVec3| c.z == 1.0;
    let a = onde(&p, |c| topo(c) && c.x < 5.0);
    assert!((mm2(&p, &a) - 100.0).abs() < 1e-9);
    let pode = |f: u32| p.centro(f).x < 7.0 && topo(p.centro(f));
    let b = p.crescer(&a, 6.0, &pode);
    assert!((mm2(&p, &b) - 140.0).abs() < 1e-9, "parou na costura");
    // Metade da chapa perde 2 mm dos quatro lados.
    let c = p.encolher(&onde(&p, |c| topo(c) && c.x < 10.0), 2.0);
    assert!((mm2(&p, &c) - 96.0).abs() < 6.0, "{}", mm2(&p, &c));
}

#[test]
fn a_distancia_e_a_de_quem_anda_em_cima() {
    let m = chapa();
    let p = Pele::nova(&m);
    let v = |x: f32, y: f32| {
        let i = m.posicoes.iter().position(|p| *p == [x, y, 1.0]);
        i.unwrap() as u32
    };
    let d = p.andar(&[(v(0.0, 0.0), 0.0)], 100.0, &|_| true);
    for (x, y) in [(20.0, 0.0), (20.0, 20.0), (13.0, 4.0), (6.0, 17.0)] {
        let (reto, andou) = (f64::from(x).hypot(f64::from(y)), d[v(x, y) as usize]);
        assert!(
            andou >= reto - 1e-6 && andou < reto * 1.05,
            "{andou} e {reto}"
        );
    }
    let perto = p.andar(&[(v(0.0, 0.0), 0.0)], 3.0, &|_| true);
    assert!(perto[v(20.0, 0.0) as usize].is_infinite());
}

#[test]
fn alisar_tira_a_ponta_e_tapa_a_fresta() {
    let m = chapa();
    let p = Pele::nova(&m);
    let topo = |c: DVec3| c.z == 1.0;
    // Metade da chapa, com um risco de 1 mm para fora e outro para dentro.
    let a = onde(&p, |c| {
        let risco = (5.0..6.0).contains(&c.y) && c.x < 16.0;
        let fresta = (14.0..15.0).contains(&c.y) && c.x > 4.0;
        topo(c) && ((c.x < 10.0 && !fresta) || risco)
    });
    let b = p.alisar_borda(&a, 1.0);
    assert!(!alguma(&p, &b, |c| topo(c) && c.x > 12.0), "sobrou a ponta");
    let fresta = |c: DVec3| topo(c) && (14.0..15.0).contains(&c.y) && (5.0..8.0).contains(&c.x);
    assert!(alguma(&p, &b, fresta), "a fresta continua aberta");
}

#[test]
fn pedacos_e_farelos() {
    let m = chapa();
    let p = Pele::nova(&m);
    let topo = |c: DVec3| c.z == 1.0;
    let grao = |c: DVec3| (15.0..16.0).contains(&c.x) && (15.0..16.0).contains(&c.y);
    let buraco = |c: DVec3| (3.0..4.0).contains(&c.x) && (3.0..4.0).contains(&c.y);
    let mut a = onde(&p, |c| topo(c) && ((c.x < 10.0 && !buraco(c)) || grao(c)));
    let (de, tamanho) = p.pedacos(&a);
    assert_eq!(tamanho.len(), 2);
    assert!((tamanho[0] - 199.0).abs() < 1e-9 && (tamanho[1] - 1.0).abs() < 1e-9);
    assert_eq!(de[em(&p, DVec3::new(5.0, 5.0, 0.0)) as usize], u32::MAX);
    p.limpar(&mut a, &onde(&p, topo), 2.0);
    assert!((mm2(&p, &a) - 200.0).abs() < 1e-9, "{}", mm2(&p, &a));
}

#[test]
fn cascas_que_so_se_encostam_continuam_duas() {
    // O erro da v189: a lasca dividia pontos com o corpo e o corpo veio junto.
    let lasca = blocos([4, 0, 0], [6, 2, 2], &|_| true);
    let corpo = blocos([0, 0, 0], [4, 4, 4], &|_| true);
    let m = formas::juntar(&[corpo, lasca]);
    let p = Pele::nova(&m);
    let (de, tamanho) = p.cascas();
    assert_eq!(tamanho.len(), 2);
    assert!((tamanho[0] - 96.0).abs() < 1e-9 && (tamanho[1] - 24.0).abs() < 1e-9);
    assert_ne!(de[0], de[p.faces() - 1]);
    assert_eq!(
        p.pedacos(&vec![true; p.faces()]).1.len(),
        1,
        "elas se tocam"
    );
    assert!((0..p.faces() as u32).any(|f| p.em_aresta_ruim(f)));
}

#[test]
fn a_costura_da_textura_nao_separa() {
    // Cada triângulo com os três vértices só dele, como sai de alguns programas.
    let c = formas::cubo(10.0);
    let soltos = Malha {
        posicoes: (c.triangulos.iter().flatten())
            .map(|&v| c.posicoes[v as usize])
            .collect(),
        triangulos: (0..c.triangulos.len() as u32)
            .map(|f| [3 * f, 3 * f + 1, 3 * f + 2])
            .collect(),
        ..Malha::default()
    };
    let p = Pele::nova(&soltos);
    assert_eq!(p.cascas().1.len(), 1);
    assert!((0..12).all(|f| !p.na_borda(f) && p.vizinhas(f).count() == 3));
    let furada = formas::malha_furada();
    let p = Pele::nova(&furada);
    assert!((0..p.faces() as u32).any(|f| p.na_borda(f)));
    // Cada furo conta uma vez, seja de um triângulo ou de muitos.
    assert_eq!(p.contornos(0..p.faces() as u32), 3);
    assert_eq!(p.contornos(0..0), 0);
}
