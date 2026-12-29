//! Passo 4.4: a cor pelo nome que uma pessoa diria.

use motor::cor::{da_palavra, em_rgb, nome, oklab};

fn de([r, g, b]: [u8; 3]) -> &'static str {
    nome(oklab([r, g, b].map(|c| f32::from(c) / 255.0)))
}

#[test]
fn cada_cor_tem_o_nome_que_se_espera() {
    for (rgb, quer) in [
        ([10, 10, 12], "preto"),
        ([128, 128, 128], "cinza"),
        ([250, 250, 248], "branco"),
        ([200, 30, 30], "vermelho"),
        ([245, 170, 190], "rosa"),
        ([240, 130, 30], "laranja"),
        ([110, 65, 35], "marrom"),
        ([228, 190, 160], "bege"),
        ([240, 215, 40], "amarelo"),
        ([40, 140, 60], "verde"),
        ([30, 60, 190], "azul"),
        ([120, 40, 160], "roxo"),
    ] {
        assert_eq!(de(rgb), quer, "{rgb:?}");
    }
    assert_eq!(de([12, 6, 22]), "preto", "tom de sombra não é cor");
}

#[test]
fn a_palavra_vale_no_feminino_e_no_plural() {
    for (p, quer) in [
        ("vermelha", "vermelho"),
        ("vermelhos", "vermelho"),
        ("azuis", "azul"),
        ("roxas", "roxo"),
        ("marrons", "marrom"),
        ("cinza", "cinza"),
    ] {
        assert_eq!(da_palavra(p), Some(quer), "{p}");
    }
    assert_eq!(da_palavra("camisa"), None);
}

#[test]
fn ida_e_volta_dao_a_mesma_cor() {
    for rgb in [[0_u8, 0, 0], [255, 255, 255], [200, 30, 30], [12, 200, 90]] {
        let volta = em_rgb(oklab(rgb.map(|c| f32::from(c) / 255.0)));
        let perto = (0..3).all(|i| rgb[i].abs_diff(volta[i]) <= 1);
        assert!(perto, "{rgb:?} virou {volta:?}");
    }
}
