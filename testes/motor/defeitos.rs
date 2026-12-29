//! Etapa 7.22: face plana inclinada não vira defeito por causa do arredondamento, e o que
//! se cruza de verdade nela continua sendo.

use motor::{Arvore, Malha, defeitos::cruzamentos, formas::juntar, prontas};

/// Uma grade de pontos fora de ordem, num plano com a inclinação da tampa que deu 155
/// falsos, longe da origem.
fn plano(lado: f64, n: u32, em: [f64; 3], sobe: f64) -> Malha {
    let mut m = prontas::grade(lado, lado, [n, n]);
    let passo = lado / f64::from(n);
    for (i, p) in m.posicoes.iter_mut().enumerate() {
        let treme = |k: usize| ((i * k) as f64 * 0.618).fract() * passo * 0.4;
        let x = f64::from(p[0]) + treme(7) + em[0];
        let y = f64::from(p[1]) + treme(13) + em[1];
        let z = em[2] + (x * 0.8 + y * 0.6) * sobe;
        *p = [x as f32, y as f32, z as f32];
    }
    m
}

fn quantos(m: &Malha) -> usize {
    cruzamentos(&Arvore::nova(m)).len()
}

const SOBE: f64 = 0.007_627;

#[test]
fn face_plana_inclinada_nao_se_cruza_sozinha() {
    let m = plano(30.0, 60, [70.0, 55.0, 7.0], SOBE);
    assert_eq!(quantos(&m), 0);
    // Tiras muito finas, como as da triangulação de uma tampa.
    let mut fina = plano(30.0, 60, [70.0, 55.0, 7.0], 0.0);
    for p in &mut fina.posicoes {
        let x = f64::from(p[0]) * 0.02 + 60.0;
        p[0] = x as f32;
        p[2] = (7.0 + (x * 0.8 + f64::from(p[1]) * 0.6) * SOBE) as f32;
    }
    assert_eq!(quantos(&fina), 0);
}

#[test]
fn o_que_se_sobrepoe_no_plano_inclinado_ainda_conta() {
    let a = plano(30.0, 20, [70.0, 55.0, 7.0], SOBE);
    let b = plano(6.0, 4, [70.3, 55.2, 7.0], SOBE);
    assert!(
        quantos(&juntar(&[a.clone(), b])) > 10,
        "duas no mesmo lugar"
    );
    let mut furando = plano(6.0, 4, [70.3, 55.2, 7.0], 0.3);
    furando.posicoes.iter_mut().for_each(|p| p[2] -= 27.0);
    assert!(quantos(&juntar(&[a, furando])) > 3, "uma atravessa a outra");
}
