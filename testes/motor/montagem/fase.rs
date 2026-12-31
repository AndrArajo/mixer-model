//! Itens 8.49 e 8.50: a rosca acha a fase dela, conta os fios e desrosqueia girando.

use super::entre::{em, rosca};
use crate::comum::{consta, recusou};
use glam::DVec3;
use motor::{
    Cena,
    camadas::Config,
    caminho::Mao,
    contrato::Uso,
    encaixe::Proprio,
    entre::{Entre, Pronta, codigo},
    fase::{Busca, Filete, achar, conferir_rosca, desrosquear},
    perfil::Rosca,
};
use serde_json::json;

fn prontas(c: &Cena) -> [Pronta<'_>; 2] {
    [0, 1].map(|i| Pronta::nova(&c.objetos[i].nome, &c.objetos[i].malha))
}

/// A lupa fora do lugar por `mm`.
fn andou(mm: f64) -> Cena {
    let mut c = rosca(0.162, 0.0);
    c.objetos[1].malha = em(c.objetos[1].malha.clone(), [0.0, 0.0, mm]);
    c
}

fn ver(c: &Cena, passo_mm: f64, limites: Option<&Rosca>) -> Entre {
    let tipo = json!({"folga_mm": 0.2, "aceita_mm": [0.08, 0.35], "mede": "faces"});
    let t = json!({"encaixes": {"tipos": {"rosca": tipo}}});
    let uso = Uso::novo(&Config::padrao().com("teste", &t).unwrap(), "fdm").unwrap();
    let e = &uso.encaixes;
    let r = e.rigor("rosca", &uso.perfil, &Proprio::default()).unwrap();
    let f = Filete {
        eixo: DVec3::Z,
        passo_mm,
    };
    let [a, b] = prontas(c);
    conferir_rosca([&a, &b], f, &r, &e.conferir, limites)
        .unwrap()
        .0
}

#[test]
fn a_rosca_volta_para_a_fase_certa() {
    // Um passo inteiro adiante a fase é a mesma, e engata menos.
    for (saiu, volta, fios) in [(0.2, -0.2, 3.0), (-0.3, 0.3, 3.0), (0.2 + 0.75, -0.2, 2.6)] {
        let r = ver(&andou(saiu), 0.75, None);
        let fase = r.fase_mm.unwrap();
        assert!((fase - volta).abs() < 0.01, "{saiu}: {r:?}");
        assert!((r.fios.unwrap() - fios).abs() < 0.1, "{r:?}");
        assert!((r.folga_tipica_mm.unwrap() - 0.11).abs() < 0.01, "{r:?}");
        assert_eq!(r.motivos, [""; 0]);
        assert!(r.fase_livre_mm.unwrap() > 0.1 && r.fases_livres.unwrap()[1] == 16);
        assert!(r.em_texto().contains("fio(s)"), "{}", r.em_texto());
    }
}

#[test]
fn rosca_grossa_demais_nao_tem_fase() {
    // Sem tirar nada do macho, e ainda engordando: não cabe em lugar nenhum.
    let c = rosca(-0.25, 0.0);
    let r = ver(&c, 0.75, None);
    consta(&r.motivos, "não entra em posição nenhuma do passo");
    assert!(r.problemas.iter().any(|p| p.regra == codigo::SEM_FASE));
    assert_eq!(r.fase_livre_mm, None);
}

/// Uma faixa mais estreita do que um dezesseis avos do passo ainda é achada.
#[test]
fn faixa_estreita_nao_escapa() {
    let c = andou(0.02);
    let [a, b] = prontas(&c);
    let no_justo = |max: f64| achar([&a, &b], DVec3::Z, 0.75, max).unwrap();
    let Busca::NaoCabe { cruza_mm3, .. } = no_justo(-1.0) else {
        panic!("volume negativo não existe");
    };
    assert!(cruza_mm3 >= 0.0);
    recusou(
        achar([&a, &b], DVec3::ZERO, 0.75, 0.5),
        "eixo da rosca é nulo",
    );
    recusou(achar([&a, &b], DVec3::Z, 0.0, 0.5), "passo da rosca vai de");
}

#[test]
fn poucos_fios_e_passo_fino_vem_do_perfil() {
    let limites = |min: f64, bom: f64, passo: f64| Rosca {
        camada_mm: 0.12,
        passo_min_mm: Some(passo),
        fios_min: Some(min),
        fios_recomendado: Some(bom),
    };
    let ver = |l: Rosca| ver(&andou(0.0), 0.75, Some(&l));
    let r = ver(limites(2.0, 2.5, 0.7));
    assert!(r.problemas.is_empty(), "{r:?}");
    consta(
        &ver(limites(5.0, 6.0, 0.7)).motivos,
        "poucos fios engajados: ",
    );
    let r = ver(limites(2.0, 5.0, 0.8));
    assert!(r.motivos.is_empty());
    consta(&r.avisos, "recomendado 5");
    consta(&r.avisos, "passo fino para imprimir: 0.75 mm, mínimo 0.8");
}

/// Item 8.50: em reta a rosca é presa; girando, sai, e a mão é achada na prova.
#[test]
fn rosca_sai_girando_para_o_lado_certo() {
    let solta = |c: &Cena, passo_mm: f64, mao: Option<Mao>| {
        let [a, b] = prontas(c);
        let f = Filete {
            eixo: DVec3::Z,
            passo_mm,
        };
        let conferir = Uso::padrao().unwrap().encaixes.conferir;
        desrosquear([&a, &b], f, None, mao, &conferir)
    };
    let c = andou(0.2);
    let s = solta(&c, 0.75, None).unwrap().unwrap();
    assert!(s.sai && s.voltas.unwrap() > 3.5, "{s:?}");
    let certa = s.mao.unwrap();
    assert!(s.em_texto().contains("volta(s), rosca"), "{}", s.em_texto());
    let errada = if certa == Mao::Direita {
        Mao::Esquerda
    } else {
        Mao::Direita
    };
    let s = solta(&c, 0.75, Some(errada)).unwrap().unwrap();
    assert!(!s.sai && s.batidas[0].girou_graus.is_some(), "{s:?}");
    // O passo de outra rosca não a solta.
    let s = solta(&c, 1.0, None);
    assert!(s.is_err() || s.is_ok_and(|s| !s.unwrap().sai));
}

/// Com o eixo ao contrário a peça anda o mesmo tanto, para o outro lado.
#[test]
fn eixo_ao_contrario_so_troca_o_sinal() {
    let c = andou(0.2);
    let [a, b] = prontas(&c);
    let onde = |eixo| match achar([&a, &b], eixo, 0.75, 0.5).unwrap() {
        Busca::Cabe(f) => f.mm,
        Busca::NaoCabe { .. } => panic!("devia caber"),
    };
    assert!((onde(DVec3::Z) + onde(DVec3::NEG_Z)).abs() < 0.01);
}
