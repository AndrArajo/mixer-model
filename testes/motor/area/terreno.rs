//! O que a figura responde sobre um ponto ou uma área: lugar, medida, parede,
//! defeito e lado.

use crate::comum::{blocos, recusou};
use glam::DVec3;
use motor::{
    Cena, Malha, Objeto, formas,
    lado::Lado,
    terreno::{Area, Defeito, Terreno},
};

fn quantas(a: &Area) -> usize {
    a.iter().flatten().filter(|f| **f).count()
}

#[test]
fn o_ponto_cai_na_superficie_mais_perto() {
    let mut c = Cena::de("Figura.corpo", formas::cubo(20.0));
    let braco = formas::esfera([30.0, 0.0, 10.0], 5.0, 3);
    c.objetos.push(Objeto::novo("Figura.braco", braco));
    let t = Terreno::novo(&c);
    assert!((t.meio - 12.5).abs() < 0.1, "{}", t.meio);
    let l = t.lugar(DVec3::new(1.0, 2.0, 20.5)).unwrap();
    assert_eq!(l.peca, 0);
    assert!((l.distancia - 0.5).abs() < 1e-6 && (l.ponto.z - 20.0).abs() < 1e-6);
    assert_eq!(t.lugar(DVec3::new(25.0, 0.0, 10.0)).unwrap().peca, 1);
    assert_eq!(t.perto(DVec3::new(0.0, 0.0, 30.0), 5.0), None);
    recusou(
        t.lugar(DVec3::new(0.0, 0.0, 30.0)),
        "a 10.0 mm da superfície",
    );
}

#[test]
fn medida_e_lado_da_area() {
    let c = Cena::de("Figura", formas::cubo(20.0));
    let t = Terreno::novo(&c);
    let topo = t.onde(|i, f| t.peles[i].centro(f).z > 19.0);
    let m = t.medir(&topo).unwrap();
    assert!((m.area_mm2 - 400.0).abs() < 1e-9);
    assert_eq!((m.vertices, m.minimo[2], m.maximo[2]), (4, 20.0, 20.0));
    assert!((m.centro[2] - 20.0).abs() < 1e-9);
    assert_eq!(t.medir(&t.nada()), None);
    assert_eq!(t.lado(&topo), Lado::Meio);
    let direita = t.onde(|i, f| t.peles[i].normal(f).x < -0.5);
    assert_eq!(t.lado(&direita), Lado::Direita);
    // Triângulo sem área ainda tem lugar.
    let agulha = Malha {
        posicoes: vec![[0.0; 3], [2.0, 0.0, 0.0], [4.0, 0.0, 0.0]],
        triangulos: vec![[0, 1, 2]],
        ..Malha::default()
    };
    let c = Cena::de("Figura", agulha);
    let t = Terreno::novo(&c);
    let m = t.medir(&t.tudo()).unwrap();
    assert_eq!((m.area_mm2, m.centro[0]), (0.0, 2.0));
}

#[test]
fn a_parede_so_se_mede_onde_se_pede() {
    let c = Cena::de("Figura", blocos([0, 0, 0], [20, 20, 2], &|_| true));
    let t = Terreno::novo(&c);
    let topo = t.onde(|i, f| t.peles[i].centro(f).z == 2.0);
    let e = t.paredes(&topo);
    for (f, mm) in e[0].iter().enumerate() {
        if topo[0][f] {
            assert!((mm - 2.0).abs() < 0.01, "{mm}");
        } else {
            assert!(mm.is_infinite());
        }
    }
    assert!(t.paredes(&t.nada())[0].iter().all(|mm| mm.is_infinite()));
}

#[test]
fn cada_defeito_e_uma_area() {
    let ver = |m: Malha, d: Defeito| {
        let c = Cena::de("Figura", m);
        let t = Terreno::novo(&c);
        quantas(&t.defeito(d))
    };
    let todos = [
        Defeito::Furos,
        Defeito::ArestasRuins,
        Defeito::Cruzamentos,
        Defeito::CascasSoltas,
    ];
    for d in todos {
        assert_eq!(ver(formas::cubo(20.0), d), 0, "{d:?} num cubo inteiro");
    }
    assert!(ver(formas::malha_furada(), Defeito::Furos) > 8);
    assert!(ver(formas::duas_esferas(), Defeito::Cruzamentos) > 20);
    assert_eq!(ver(formas::casca_solta(), Defeito::CascasSoltas), 80);
    let dois = blocos([0, 0, 0], [2, 2, 1], &|[x, y, _]| x == y);
    assert_eq!(ver(dois, Defeito::ArestasRuins), 4);
}

#[test]
fn para_onde_a_superficie_olha_sem_as_dobras_miudas() {
    // Um pano nas costas com um degrau de 1 mm a cada 3: ele todo olha para trás.
    let c = Cena::de(
        "Figura",
        blocos([0, 0, 0], [30, 8, 30], &|[_, y, z]| y < 6 || z % 6 < 3),
    );
    let t = Terreno::novo(&c);
    let n = t.lisas();
    for f in 0..t.peles[0].faces() as u32 {
        let c = t.peles[0].centro(f);
        let miolo = (4.0..26.0).contains(&c.x) && (4.0..26.0).contains(&c.z);
        if miolo && t.peles[0].normal(f).y > 0.9 {
            assert!(n[0][f as usize].y > 0.5, "{c}: {}", n[0][f as usize]);
        }
    }
    // Sem cor nem material, a tinta não separa nada.
    assert!(t.cores().unwrap()[0].is_empty());
    assert!(t.tinta(0).unwrap().cores.is_empty());
}
