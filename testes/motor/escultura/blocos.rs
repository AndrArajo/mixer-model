//! A busca por blocos contra a busca que olha todas as faces.

use super::{aberto, cena, pincel, traco};
use glam::DVec3;
use motor::{escultura::blocos::Blocos, formas, ponto_no_triangulo};
use serde_json::json;

#[test]
fn acha_o_mesmo_que_olhar_todas_as_faces() {
    let m = formas::esfera([1.0, 2.0, 3.0], 5.0, 4);
    let cantos = |f: u32| {
        m.triangulos[f as usize].map(|v| DVec3::from(m.posicoes[v as usize].map(f64::from)))
    };
    let n = m.triangulos.len();
    let b = Blocos::novo(n, cantos);
    assert_eq!(b.quantos(), n.div_ceil(256));
    for k in 0..60 {
        let a = f64::from(k);
        let p = DVec3::new(
            1.0 + 7.0 * a.sin(),
            2.0 + 6.0 * (a * 1.7).cos(),
            3.0 + a.cos() * 5.0,
        );
        let certo = (0..n as u32)
            .map(|f| (ponto_no_triangulo(p, cantos(f)).distance(p), f))
            .fold((f64::INFINITY, 0), |m, x| if x.0 < m.0 { x } else { m });
        let q = b.mais_perto(p, 100.0, cantos).unwrap();
        assert_eq!((q.distancia, q.face), certo);
        assert!(b.mais_perto(p, certo.0 * 0.99, cantos).is_none());
        let perto: Vec<u32> = b.perto(p, 3.0).collect();
        for f in 0..n as u32 {
            if cantos(f).iter().any(|c| c.distance(p) < 3.0) {
                assert!(perto.contains(&f), "faltou a face {f}");
            }
        }
    }
}

#[test]
fn as_caixas_seguem_a_malha_depois_de_muitos_tracos() {
    let c = cena(formas::esfera([0.0; 3], 10.0, 5));
    let mut b = aberto(&c);
    let p = pincel(3.0, 0.4, json!({}));
    for k in 0..100 {
        let a = f64::from(k) * 0.7;
        let em = DVec3::new(a.cos(), a.sin(), (a * 0.3).sin()).normalize() * 10.5;
        b.tracar(&p, &traco(json!([em.to_array()]), json!({})))
            .unwrap();
        if k % 7 == 0 {
            b.desfazer();
        }
    }
    let mut feita = c.clone();
    b.fechar(&mut feita);
    let nova = aberto(&feita);
    for k in 0..200 {
        let a = f64::from(k);
        let p = DVec3::new(a.sin(), (a * 1.3).cos(), (a * 0.7).sin()) * 14.0;
        let (x, y) = (
            b.mais_perto(p, 50.0).unwrap(),
            nova.mais_perto(p, 50.0).unwrap(),
        );
        assert_eq!((x.ponto, x.distancia), (y.ponto, y.distancia));
    }
}

#[test]
fn desfazer_devolve_tambem_a_busca() {
    let c = cena(formas::esfera([0.0; 3], 10.0, 5));
    let mut b = aberto(&c);
    let topo = DVec3::new(0.0, 0.0, 10.02);
    let acha = |b: &motor::escultura::barro::Barro| b.mais_perto(topo, 0.05).is_some();
    let fundo = pincel(6.0, -0.5, json!({}));
    b.tracar(&fundo, &traco(json!([[0, 0, 10]]), json!({})))
        .unwrap();
    assert!(!acha(&b));
    b.desfazer();
    assert!(acha(&b));
    b.refazer();
    assert!(!acha(&b));
}
