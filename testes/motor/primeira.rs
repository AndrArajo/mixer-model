//! Etapa 7.19: a prévia da primeira camada. O brim por dentro tapa o logo; por fora, não.

use crate::entre::{cilindro, em, sem};
use motor::{
    Malha,
    contrato::Uso,
    formas,
    perfil::{LugarDoBrim, Perfil},
    primeira::{Ponto, Primeira, desenhar},
};

fn perfil(lugar: LugarDoBrim) -> Perfil {
    let mut p = Uso::padrao().unwrap().perfil;
    p.brim.lugar = lugar;
    p
}

/// Uma base de 40 mm com um risco de 1,3 mm e um furo de Ø16 no fundo.
fn marcada() -> Malha {
    let risco = em(formas::caixa(20.0, 1.3, 1.6), [0.0, -14.0, -0.8]);
    let base = sem(&formas::caixa(40.0, 40.0, 6.0), &risco);
    sem(&base, &em(cilindro(8.0, -1.0, 0.8), [0.0, 5.0, 0.0]))
}

#[test]
fn sem_brim_o_rebaixo_fica_aberto() {
    let r = Primeira::medir(&marcada(), &perfil(LugarDoBrim::Nenhum));
    let furos = 26.0 + 96.0 * 64.0 / 2.0 * (std::f64::consts::TAU / 96.0).sin();
    assert!((r.rebaixo_mm2 - furos).abs() < 4.0, "{r:?} para {furos}");
    assert!((r.cheia_mm2 - 1600.0 + furos).abs() < 12.0, "{r:?}");
    assert_eq!(r.aberto_pct, 100.0);
    let fora = Primeira::medir(&marcada(), &perfil(LugarDoBrim::Fora));
    assert_eq!((fora.aberto_pct, fora.rebaixo_mm2), (100.0, r.rebaixo_mm2));
}

#[test]
fn brim_por_dentro_tapa_o_risco() {
    let r = Primeira::medir(&marcada(), &perfil(LugarDoBrim::Dentro));
    // No furo de Ø16 sobra o miolo; no risco, só o vão de 0,1 de cada lado.
    let miolo = std::f64::consts::PI * 9.0 / 227.0 * 100.0;
    assert!(r.aberto_pct < miolo + 6.0 && r.aberto_pct > miolo, "{r:?}");
    let d = desenhar(&marcada(), &perfil(LugarDoBrim::ForaEDentro)).unwrap();
    let conta = |p: Ponto| d.pontos.iter().filter(|x| **x == p).count();
    assert!(conta(Ponto::Brim) > 1000 && conta(Ponto::Tapado) > 1000);
    // O brim largo só do lado de fora não entra no furo.
    let d = desenhar(&marcada(), &perfil(LugarDoBrim::Fora)).unwrap();
    assert!(!d.pontos.contains(&Ponto::Tapado) && d.pontos.contains(&Ponto::Brim));
}

#[test]
fn a_largura_do_brim_vem_do_perfil() {
    let mut p = perfil(LugarDoBrim::Dentro);
    let largo = Primeira::medir(&marcada(), &p).aberto_pct;
    p.brim.largura_mm = 1.0;
    let fino = Primeira::medir(&marcada(), &p).aberto_pct;
    assert!(fino > largo + 30.0, "{fino} e {largo}");
}

#[test]
fn malha_sem_chao_nao_tem_primeira_camada() {
    let vazia = Primeira::medir(&Malha::default(), &perfil(LugarDoBrim::Dentro));
    assert_eq!((vazia.cheia_mm2, vazia.aberto_pct), (0.0, 100.0));
}

/// A compensação do fatiador também fecha ou abre o rebaixo.
#[test]
fn compensacao_muda_o_que_fica_aberto() {
    let mede = |contorno: f64, furo: f64| {
        let mut p = perfil(LugarDoBrim::Nenhum);
        p.compensacao.contorno_mm = contorno;
        p.compensacao.furo_mm = furo;
        Primeira::medir(&marcada(), &p)
    };
    let normal = mede(0.0, 0.0);
    // O furo encolhe 0,3 por lado, menos o 0,1 que a primeira camada já abre.
    let aperta = mede(0.0, -0.3);
    assert!(
        aperta.aberto_pct < 97.0 && aperta.aberto_pct > 85.0,
        "{aperta:?}"
    );
    assert_eq!(aperta.rebaixo_mm2, normal.rebaixo_mm2);
    let cresce = mede(0.6, 0.0);
    assert!(cresce.cheia_mm2 > normal.cheia_mm2 + 60.0, "{cresce:?}");
}
