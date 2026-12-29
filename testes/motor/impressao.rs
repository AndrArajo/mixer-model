//! Item 8.39: a parede medida dentro das faces, com o mesmo número em qualquer triangulação.

use crate::{
    comum::blocos,
    entre::{com, em},
};
use motor::{
    Cena, Malha,
    analise::{Peca, analisar, analisar_com},
    camadas::Config,
    formas,
    guia::Guia,
};
use serde_json::json;

fn peca(m: Malha) -> Peca {
    let (r, _) = analisar(&Cena::de("a", m), "fdm").unwrap();
    r.pecas.into_iter().next().unwrap()
}

#[track_caller]
fn minima(m: Malha, certa: f64) {
    let t = peca(m).parede.minima_mm.unwrap();
    assert!((t - certa).abs() <= 0.02, "{t:.3} devia ser {certa}");
}

/// Placa de 30 × 30 em quadradinhos de 1 mm.
fn placa_miuda(espessura: f32) -> Malha {
    let mut m = blocos([-15, -15, 0], [15, 15, 1], &|_| true);
    m.posicoes.iter_mut().for_each(|p| p[2] *= espessura);
    m
}

#[test]
fn placa_mede_a_espessura_dela_com_poucos_ou_muitos_triangulos() {
    for t in [0.7, 1.0] {
        minima(formas::caixa(30.0, 30.0, t), t);
        minima(placa_miuda(t as f32), t);
    }
}

#[test]
fn anel_fino_mede_a_altura_dele() {
    minima(formas::tubo(7.6, 4.0, 0.7, 96), 0.7);
}

/// A peça fina que passava sem aviso.
#[test]
fn placa_fina_de_8_vertices_impede() {
    let (r, _) = analisar(&Cena::de("a", formas::caixa(30.0, 30.0, 0.7)), "fdm").unwrap();
    crate::comum::consta(&r.impede, "parede abaixo de 1.2 mm");
}

/// A parte da área abaixo de cada limite não muda com a triangulação, e serve de regra.
#[test]
fn a_parte_da_area_e_a_mesma_e_vira_regra() {
    for m in [formas::caixa(30.0, 30.0, 1.0), placa_miuda(1.0)] {
        let p = peca(m.clone()).parede;
        // As duas faces grandes: 1800 dos 1920 mm².
        assert!((p.area_abaixo_do_minimo_pct - 93.75).abs() < 0.5, "{p:?}");
        assert!(p.area_abaixo_do_recomendado_pct >= p.area_abaixo_do_minimo_pct);
        let regra = |limite: f64| {
            let r = json!({"regras": {"fina": {"medida": "parede_abaixo_do_minimo_pct",
                "forca": "impede", "limite": limite}}});
            let c = Config::padrao().com("teste", &r).unwrap();
            let (r, _) =
                analisar_com(&Cena::de("a", m.clone()), "fdm", &c, &Guia::default()).unwrap();
            r.avaliadas
                .iter()
                .find(|a| a.regra == "fina")
                .unwrap()
                .certo
        };
        assert!(regra(95.0) && !regra(50.0));
    }
    let grossa = peca(formas::caixa(30.0, 30.0, 5.0)).parede;
    assert_eq!(grossa.area_abaixo_do_recomendado_pct, 0.0);
}

/// Numa chapa em cunha o ponto mais fino está na borda, longe de qualquer meio de face.
#[test]
fn cunha_mede_a_ponta_mais_fina() {
    let mut m = formas::caixa(30.0, 30.0, 2.0);
    for p in &mut m.posicoes {
        if p[2] > 1.0 && p[0] < 0.0 {
            p[2] = 0.9;
        }
    }
    minima(m, 0.9);
}

/// Canto de 90° não é parede fina, por mais perto da quina que se meça.
#[test]
fn bloco_grosso_nao_tem_parede_fina() {
    let p = peca(formas::caixa(30.0, 30.0, 20.0)).parede;
    assert!(p.regioes_finas.is_empty() && p.quinas.is_empty(), "{p:?}");
    assert!(p.minima_mm.unwrap() > 15.0, "{p:?}");
}

/// Uma letra baixa, mais larga do que alta, não é parede; a nervura alta é.
#[test]
fn relevo_baixo_nao_e_parede() {
    let com_barra = |alto: f64| {
        let barra = em(formas::caixa(20.0, 0.9, alto + 1.0), [0.0, 0.0, 4.0]);
        peca(com(&formas::caixa(30.0, 30.0, 5.0), &barra)).parede
    };
    assert!(com_barra(0.6).regioes_finas.is_empty());
    let alta = com_barra(6.0);
    assert_eq!(alta.regioes_finas.len(), 1);
    assert!((alta.minima_mm.unwrap() - 0.9).abs() < 0.02);
}
