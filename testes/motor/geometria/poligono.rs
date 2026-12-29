//! Passo 7.2: tampar um contorno grande sem demorar, com furos, e recusar o que se cruza.

use glam::DVec3;
use motor::poligono::triangular;
use std::{f64::consts::TAU, time::Instant};

fn roda(n: usize, raio: f64, onda: f64, [x, y]: [f64; 2], volta: f64) -> Vec<DVec3> {
    let p = |i: usize| {
        let a = volta * TAU * i as f64 / n as f64;
        let r = raio + onda * (a * 40.0).sin();
        DVec3::new(x + r * a.cos(), y + r * a.sin(), 3.0)
    };
    (0..n).map(p).collect()
}

fn area(p: &[DVec3], t: &[[usize; 3]]) -> f64 {
    let uma = |t: &[usize; 3]| (p[t[1]] - p[t[0]]).cross(p[t[2]] - p[t[0]]).z / 2.0;
    assert!(
        t.iter().all(|t| uma(t) > 0.0),
        "todas olham para o mesmo lado"
    );
    t.iter().map(uma).sum()
}

fn do_laco(l: &[DVec3]) -> f64 {
    let c = l.iter().zip(l.iter().cycle().skip(1));
    c.map(|(a, b)| a.cross(*b).z).sum::<f64>() / 2.0
}

#[test]
fn contorno_de_milhares_de_pontos_com_furos_sai_logo() {
    let fora = roda(6000, 50.0, 2.0, [0.0; 2], 1.0);
    let furos = [[-20.0, 0.0], [20.0, 5.0], [0.0, -25.0]];
    let furos: Vec<_> = furos.map(|c| roda(1500, 8.0, 0.5, c, -1.0)).into();
    let t0 = Instant::now();
    let t = triangular(&fora, &furos, DVec3::Z).unwrap();
    assert!(t0.elapsed().as_secs_f64() < 5.0, "levou {:?}", t0.elapsed());
    // Um disco com três furos: vértices + 2 × furos − 2 triângulos.
    assert_eq!(t.len(), 6000 + 4500 + 2 * 3 - 2);
    let todos: Vec<DVec3> = fora.iter().chain(furos.iter().flatten()).copied().collect();
    let certa = do_laco(&fora) + furos.iter().map(|f| do_laco(f)).sum::<f64>();
    assert!((area(&todos, &t) - certa).abs() < 1e-6 * certa);
}

#[test]
fn contorno_grande_que_se_cruza_ou_se_repete_e_recusado() {
    let oito = |i: usize| {
        let a = TAU * (i as f64 + 0.3) / 400.0;
        DVec3::new(10.0 * a.sin(), 10.0 * (2.0 * a).sin(), 0.0)
    };
    let l: Vec<DVec3> = (0..400).map(oito).collect();
    assert_eq!(triangular(&l, &[], DVec3::Z), None);
    let mut l = roda(300, 10.0, 0.0, [0.0; 2], 1.0);
    l[150] = l[0];
    assert_eq!(
        triangular(&l, &[], DVec3::Z),
        None,
        "o mesmo ponto duas vezes"
    );
    // Um lado reto que passa por cima de outro ponto do contorno.
    let mut l = roda(300, 10.0, 0.0, [0.0; 2], 1.0);
    l[0] = DVec3::new(20.0, 0.0, 3.0);
    l[1] = DVec3::new(-20.0, 0.0, 3.0);
    l[100] = DVec3::new(0.0, 0.0, 3.0);
    assert_eq!(triangular(&l, &[], DVec3::Z), None);
    // Número quase zero não atrapalha.
    let mut l = roda(300, 10.0, 0.0, [0.0; 2], 1.0);
    l[0].y = 1e-200;
    assert_eq!(triangular(&l, &[], DVec3::Z).unwrap().len(), 298);
}
