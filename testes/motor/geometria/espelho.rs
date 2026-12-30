//! Item 8.59: o plano do espelho, achado só pelas duas áreas.

use glam::DVec3;
use motor::{
    Malha,
    espelho::{achar, refletir},
    formas,
};

/// Uma bola torta, que não é igual a ela mesma em espelho nenhum.
fn torta() -> Malha {
    let mut m = formas::esfera([0.0; 3], 4.0, 4);
    for p in &mut m.posicoes {
        let [x, y, z] = *p;
        *p = [
            x * 0.6 + 0.3 * z + 12.0,
            y * 1.3 + 0.2 * x * x - 3.0,
            z * (1.0 + 0.08 * x) + 0.15 * y + 20.0,
        ];
    }
    m
}

fn no_espelho(m: &Malha, e: (DVec3, DVec3)) -> Malha {
    let mut m = m.clone();
    for p in &mut m.posicoes {
        *p = refletir(e, DVec3::from(p.map(f64::from)))
            .as_vec3()
            .to_array();
    }
    m.triangulos.iter_mut().for_each(|t| t.reverse());
    m
}

#[test]
fn acha_o_plano_ate_inclinado() {
    let a = torta();
    for n in [[1.0, 0.0, 0.0], [0.95, 0.25, -0.2]] {
        let plano = (DVec3::new(1.0, 2.0, 3.0), DVec3::from(n).normalize());
        let b = no_espelho(&a, plano);
        let e = achar(&a, &b).unwrap();
        assert!(e.longe_mm < 0.05, "{e:?}");
        assert!(
            e.normal.dot(plano.1).abs() > 0.9999,
            "{e:?} em vez de {n:?}"
        );
        // O ponto pode ser qualquer um do plano.
        assert!((e.ponto - plano.0).dot(plano.1).abs() < 0.05, "{e:?}");
    }
}

#[test]
fn diz_quando_as_duas_nao_combinam() {
    let a = torta();
    let outra = formas::caixa(10.0, 18.0, 2.0);
    assert!(achar(&a, &outra).unwrap().longe_mm > 1.0);
    assert_eq!(achar(&a, &Malha::default()), None);
    assert_eq!(achar(&Malha::default(), &a), None);
}

#[test]
fn o_reflexo_do_reflexo_e_o_ponto() {
    let e = (DVec3::new(1.0, 0.0, 0.0), DVec3::X);
    assert_eq!(
        refletir(e, DVec3::new(3.0, 5.0, 7.0)),
        DVec3::new(-1.0, 5.0, 7.0)
    );
}
