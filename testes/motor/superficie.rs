//! Passo 5.10: alisar, achatar e o sombreado.

use crate::{
    comum::recusou,
    oficina::{arestas, caixa, faces, fazer, fazer_em, perto, recusas},
};
use glam::DVec3;
use motor::{Cena, Malha, Sombra, formas, prontas, sombra::normais_dos_cantos};
use serde_json::json;

/// Esfera com um chiado de até 0,2 mm.
fn aspera() -> Malha {
    let mut m = formas::esfera([0.0; 3], 10.0, 4);
    for (i, p) in m.posicoes.iter_mut().enumerate() {
        let k = 1.0 + 0.02 * ((i as f32 * 12.9898).sin() * 43758.547).fract();
        *p = p.map(|c| c * k);
    }
    m
}

/// Quanto os pontos se afastam do raio médio.
fn chiado(m: &Malha) -> f64 {
    let r: Vec<f64> = m
        .posicoes
        .iter()
        .map(|p| DVec3::from(p.map(f64::from)).length())
        .collect();
    let meio = r.iter().sum::<f64>() / r.len() as f64;
    (r.iter().map(|r| (r - meio).powi(2)).sum::<f64>() / r.len() as f64).sqrt()
}

#[test]
fn suavizar_tira_o_chiado_sem_encolher() {
    let c = Cena::de("Bola", aspera());
    let antes = c.objetos[0].malha.medir().volume;
    let volume = |c: &Cena| c.objetos[0].malha.medir().volume;
    let d = fazer(&c, "suavizar", &json!({"iteracoes": 10})).unwrap();
    assert!(chiado(&d.objetos[0].malha) < chiado(&c.objetos[0].malha) * 0.5);
    assert!(
        (volume(&d) / antes - 1.0).abs() < 0.003,
        "{}",
        volume(&d) / antes
    );
    // Sem o segundo passo, encolhe.
    let murcha = json!({"iteracoes": 10, "taubin": false});
    assert!(volume(&fazer(&c, "suavizar", &murcha).unwrap()) < volume(&d));

    let topo = json!({"tipo": "esfera", "centro": [0, 0, 10], "raio": 5});
    let d = fazer(&c, "suavizar", &json!({"iteracoes": 5, "regiao": topo})).unwrap();
    let l = c.objetos[0]
        .malha
        .posicoes
        .iter()
        .zip(&d.objetos[0].malha.posicoes);
    for (a, b) in l.filter(|(a, _)| a[2] < 4.0) {
        assert_eq!(a, b, "fora da área ninguém anda");
    }
    // A borda aberta não anda.
    let chapa = Cena::de("Chapa", prontas::grade(10.0, 10.0, [4, 4]));
    assert_eq!(
        caixa(
            &fazer(&chapa, "suavizar", &json!({"iteracoes": 9})).unwrap(),
            0
        ),
        caixa(&chapa, 0)
    );
    recusas(
        &c,
        &[
            ("suavizar", json!({"iteracoes": 0}), "fora do limite"),
            (
                "suavizar",
                json!({"iteracoes": 2, "fator": 3}),
                "fora do limite",
            ),
        ],
    );
}

#[test]
fn achatar_leva_a_area_ao_plano() {
    let c = Cena::de("Bola", formas::esfera([0.0; 3], 10.0, 4));
    let topo = json!({"tipo": "caixa", "min": [-3, -3, 5], "max": [3, 3, 12], "borda": 0.05});
    let z = |c: &Cena| -> (f64, f64) {
        let l = c.objetos[0].malha.posicoes.iter();
        let l = l.filter(|p| p[2] > 5.0 && p[0].abs() < 3.0 && p[1].abs() < 3.0);
        l.fold((f64::INFINITY, 0.0), |s, p| {
            (s.0.min(p[2].into()), s.1.max(p[2].into()))
        })
    };
    let (a, b) = z(&c);
    assert!(b - a > 0.5);
    let plano = json!({"regiao": topo, "normal": [0, 0, 1], "ponto": [0, 0, 9]});
    let (a, b) = z(&fazer(&c, "achatar", &plano).unwrap());
    assert!((a - 9.0).abs() < 1e-4 && (b - 9.0).abs() < 1e-4);
    // Sem dizer o plano, vale o da própria área; meia força chega na metade.
    let (a, b) = z(&fazer(&c, "achatar", &json!({"regiao": topo})).unwrap());
    assert!(b - a < 1e-3 && a > 9.0);
    let meia = json!({"regiao": topo, "normal": [0, 0, 1], "ponto": [0, 0, 9], "intensidade": 0.5});
    let (_, b) = z(&fazer(&c, "achatar", &meia).unwrap());
    assert!((b - 9.5).abs() < 0.01, "{b}");
    recusas(
        &c,
        &[
            ("achatar", json!({}), "diga a área a achatar"),
            (
                "achatar",
                json!({"regiao": topo, "normal": [0, 0, 0]}),
                "a normal não pode ser 0,0,0",
            ),
            (
                "achatar",
                json!({"regiao": topo, "intensidade": 2}),
                "fora do limite",
            ),
        ],
    );
    let fino = json!({"tipo": "esfera", "centro": [0, 0, 10], "raio": 0.2});
    recusou(
        fazer(&c, "achatar", &json!({"regiao": fino})),
        "a área é pequena demais",
    );
}

#[test]
fn o_sombreado_segue_o_angulo_e_a_aresta_viva() {
    let c = Cena::de("Lata", prontas::cone(5.0, 5.0, 10.0, 24));
    let olha = |c: &Cena| {
        let o = &c.objetos[0];
        normais_dos_cantos(&o.malha, o.sombra.unwrap(), &o.arestas_vivas)
    };
    let reto = |l: &[[DVec3; 3]], c: &Cena| {
        let faces = c.objetos[0].malha.normais_das_faces();
        let igual = |(n, f): (&[DVec3; 3], &[f32; 3])| {
            n.iter()
                .all(|n| n.distance(DVec3::from(f.map(f64::from))) < 1e-5)
        };
        l.iter().zip(&faces).filter(|x| igual(*x)).count()
    };
    let n = c.objetos[0].malha.triangulos.len();
    let faceta = fazer(&c, "sombrear", &json!({"como": "facetado"})).unwrap();
    assert_eq!(
        (faceta.objetos[0].sombra, reto(&olha(&faceta), &c)),
        (Some(Sombra::Facetado), n)
    );
    let liso = fazer(&c, "sombrear", &json!({"como": "liso"})).unwrap();
    assert_eq!(reto(&olha(&liso), &c), 0);
    // Com 40 graus as tampas ficam retas e o lado liso.
    let angulo = fazer(&c, "sombrear", &json!({"como": "angulo", "graus": 40})).unwrap();
    let tampas = 2 * 22;
    assert_eq!(reto(&olha(&angulo), &c), tampas);

    let aro = arestas(&c, |p| p.z > 9.9 && p.x.hypot(p.y) > 4.9);
    let viva = fazer_em(&liso, "aresta_viva", &json!({}), &aro).unwrap();
    assert_eq!(viva.objetos[0].arestas_vivas.len(), 24);
    assert_eq!(reto(&olha(&viva), &c), 22, "só a tampa de cima");
    // Pelo ângulo, pega os dois aros; desmarcar tira.
    let todas = fazer(&liso, "aresta_viva", &json!({"angulo_graus": 60})).unwrap();
    assert_eq!(todas.objetos[0].arestas_vivas.len(), 48);
    let topo = faces(&c, |p| p.z > 0.1);
    let menos = fazer_em(
        &todas,
        "aresta_viva",
        &json!({"marcar": false, "angulo_graus": 60}),
        &topo,
    );
    assert_eq!(menos.unwrap().objetos[0].arestas_vivas.len(), 24);
    recusou(
        fazer(
            &Cena::de("Chapa", prontas::grade(5.0, 5.0, [2, 2])),
            "aresta_viva",
            &json!({}),
        ),
        "não há aresta para marcar",
    );
    recusas(&c, &[("sombrear", json!({"como": "brilhante"}), "como")]);
    perto(caixa(&viva, 0)[1], caixa(&c, 0)[1]);
}
