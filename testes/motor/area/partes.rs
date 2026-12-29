//! Passos 4.1 e 4.5: a divisão por casca solta, vinco, afinamento, cor e material,
//! com a borda em cima do vinco ou da troca de cor.

use crate::comum::{AZUL, VERMELHO, blocos, pintar};
use glam::DVec3;
use motor::{
    Arvore, Cena, Malha, formas,
    mapa::Mapa,
    partes::{Ajuste, Retalhos, Tinta, acertar_bordas, dividir},
    pele::Pele,
    terreno::Terreno,
};
use std::f64::consts::PI;

fn partes(c: &Cena) -> (Vec<(f64, DVec3)>, Vec<u32>) {
    let t = Terreno::novo(c);
    let m = Mapa::novo(&t).unwrap();
    let l = m.partes.values().map(|p| (p.area_mm2, p.centro.into()));
    (l.collect(), m.achar(&t).rotulos.concat())
}

/// Superfície de revolução em volta de Z: `raio` para cada altura.
fn torno(altura: f64, raio: impl Fn(f64) -> f64) -> Malha {
    const VOLTA: u32 = 64;
    let andares = (altura * 2.0) as u32;
    let mut m = Malha::default();
    for k in 0..=andares {
        let z = altura * f64::from(k) / f64::from(andares);
        for i in 0..VOLTA {
            let a = 2.0 * PI * f64::from(i) / f64::from(VOLTA);
            let (x, y) = (raio(z) * a.cos(), raio(z) * a.sin());
            m.posicoes.push([x as f32, y as f32, z as f32]);
        }
    }
    for k in 0..andares {
        for i in 0..VOLTA {
            let j = (i + 1) % VOLTA;
            let v = |k: u32, i: u32| k * VOLTA + i;
            m.triangulos.push([v(k, i), v(k, j), v(k + 1, j)]);
            m.triangulos.push([v(k, i), v(k + 1, j), v(k + 1, i)]);
        }
    }
    for (k, chao) in [(0, true), (andares, false)] {
        let meio = m.posicoes.len() as u32;
        let z = altura * f64::from(k) / f64::from(andares);
        m.posicoes.push([0.0, 0.0, z as f32]);
        for i in 0..VOLTA {
            let (a, b) = (k * VOLTA + i, k * VOLTA + (i + 1) % VOLTA);
            m.triangulos
                .push(if chao { [meio, b, a] } else { [meio, a, b] });
        }
    }
    m
}

#[test]
fn casca_solta_separa() {
    let l = [
        formas::esfera([0.0, 0.0, 10.0], 10.0, 4),
        formas::esfera([25.0, 0.0, 8.0], 8.0, 4),
    ];
    let (p, _) = partes(&Cena::de("Figura", formas::juntar(&l)));
    assert_eq!(p.len(), 2);
    assert!((p[1].1.x - 25.0).abs() < 0.1);
}

#[test]
fn vinco_para_dentro_separa_e_forma_lisa_nao() {
    let liso = torno(30.0, |z| 8.0 + z / 30.0);
    let inteira = |m: Malha| partes(&Cena::de("Figura", m)).0;
    // O topo e o fundo são quinas; a volta inteira é uma parte só.
    let volta = 2.0 * PI * 8.5 * 30.0;
    assert!((inteira(liso)[0].0 - volta).abs() < volta * 0.06);
    // Dois corpos redondos com um vinco em Z = 15 onde se encontram.
    let bojo = |z: f64| 6.0 + 4.0 * (PI * (z % 15.0) / 15.0).sin();
    let p = inteira(torno(30.0, bojo));
    let grandes: Vec<_> = p.iter().filter(|p| p.0 > 300.0).collect();
    assert_eq!(grandes.len(), 2, "{p:?}");
    assert!(grandes.iter().any(|p| (p.1.z - 7.5).abs() < 1.0));
}

#[test]
fn afinamento_separa_sem_vinco() {
    // De 10 mm de raio para 2,5, numa curva suave: um braço que sai do corpo.
    let curva = |z: f64| {
        let x = ((z - 18.0) / 14.0).clamp(0.0, 1.0);
        10.0 - 7.5 * (0.5 - 0.5 * (PI * x).cos())
    };
    let (p, _) = partes(&Cena::de("Figura", torno(60.0, curva)));
    let fino = p.iter().find(|p| p.1.z > 38.0 && p.0 > 250.0);
    let grosso = p.iter().find(|p| p.1.z < 18.0 && p.0 > 800.0);
    assert!(fino.is_some() && grosso.is_some(), "{p:?}");
}

#[test]
fn cor_e_material_separam_em_cima_da_troca() {
    let base = Cena::de("Figura", formas::esfera([0.0, 0.0, 10.0], 10.0, 5));
    // A mesma cor nos dois materiais: só o material muda.
    for cores in [[AZUL, VERMELHO], [AZUL, AZUL]] {
        let mut c = base.clone();
        pintar(&mut c, &cores, &|p| u16::from(p.z > 13.0));
        let (p, rotulos) = partes(&c);
        assert_eq!(p.len(), 2, "{cores:?}");
        let m = &c.objetos[0].malha;
        let par = |f: usize| (m.material[f], rotulos[f]);
        let (a, b) = (
            par(0),
            (0..rotulos.len()).map(par).find(|x| x.0 != par(0).0),
        );
        let b = b.unwrap();
        assert!((0..rotulos.len()).all(|f| par(f) == a || par(f) == b));
    }
}

#[test]
fn a_borda_vai_para_cima_do_vinco() {
    // Um L: o vinco para dentro está em X = 5, Z = 5.
    let m = blocos([0, 0, 0], [15, 30, 15], &|[x, _, z]| x < 5 || z < 5);
    let p = Pele::nova(&m);
    let lado = |f: u32, corte: f64| u32::from(p.centro(f).x > corte);
    // Longe dos dois lados do L, que são planos e não têm vinco nenhum.
    let dentro = |f: u32| {
        let n = p.normal(f);
        let c = p.centro(f);
        let vinco = (n.x > 0.9 && c.x == 5.0) || (n.z > 0.9 && c.z == 5.0);
        vinco && (10.0..20.0).contains(&c.y)
    };
    // A fronteira começa 2 mm errada, dentro do degrau de baixo.
    let mut l: Vec<u32> = (0..p.faces() as u32).map(|f| lado(f, 7.0)).collect();
    acertar_bordas(&p, Tinta::default(), &mut l, 3.0);
    for f in (0..p.faces() as u32).filter(|&f| dentro(f)) {
        assert_eq!(l[f as usize], lado(f, 5.0), "{}", p.centro(f));
    }
    // Fora da área pedida não se mexe.
    let mut nada = vec![u32::MAX; p.faces()];
    acertar_bordas(&p, Tinta::default(), &mut nada, 3.0);
    assert!(nada.iter().all(|r| *r == u32::MAX));
}

#[test]
fn dividir_so_um_pedaco() {
    let m = formas::esfera([0.0, 0.0, 10.0], 10.0, 4);
    let (p, a) = (Pele::nova(&m), Arvore::nova(&m));
    let onde: Vec<bool> = (0..p.faces() as u32)
        .map(|f| p.centro(f).z > 10.0)
        .collect();
    let r = Retalhos::novos(&p, &onde, Tinta::default(), 3.0);
    assert!(r.lista.len() > 10 && !r.ligas.is_empty());
    let mm2: f64 = r.lista.iter().map(|r| r.area).sum();
    assert!((mm2 - 2.0 * PI * 100.0).abs() < 12.0, "{mm2}");
    assert!(
        r.lista
            .iter()
            .all(|r| r.normal.dot((r.centro - DVec3::Z * 10.0).normalize()) > 0.95)
    );
    let ajuste = Ajuste {
        menor: 1.0,
        total: mm2,
        corte: 0.02,
    };
    let l = dividir(&p, &a, &onde, Tinta::default(), 3.0, ajuste);
    for (f, dentro) in onde.iter().enumerate() {
        assert_eq!(l[f], if *dentro { 0 } else { u32::MAX });
    }
}
