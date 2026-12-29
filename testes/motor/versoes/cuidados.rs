//! Etapa 7.20: os cuidados do fatiador são só os que valem para aquela peça.

use crate::entre::{em, sem};
use motor::{
    Cena,
    analise::analisar,
    contrato::Uso,
    cuidados::{LINHAS, cuidados},
    formas,
    perfil::LugarDoBrim,
};

fn de(c: &Cena, lugar: LugarDoBrim, deitada: bool) -> Vec<String> {
    let mut p = Uso::padrao().unwrap().perfil;
    p.brim.lugar = lugar;
    let (r, _) = analisar(c, "fdm").unwrap();
    cuidados(&r, &p, deitada)
}

#[test]
fn bloco_simples_so_leva_o_que_vale_para_ele() {
    let c = Cena::de("a", formas::caixa(20.0, 20.0, 7.88));
    let l = de(&c, LugarDoBrim::Nenhum, false);
    assert_eq!(l.len(), 2, "{l:?}");
    assert!(l[0].starts_with("Bico 0,4, camada 0,16, primeira camada 0,2 e linha 0,42 mm"));
    assert!(l[1].starts_with("Compensação de contorno 0 e de furo 0 mm"));
}

#[test]
fn rebaixo_balanco_mesa_e_altura_entram_quando_ha() {
    let marca = em(formas::caixa(10.0, 2.0, 1.0), [0.0, 0.0, -0.5]);
    let base = sem(&formas::caixa(30.0, 30.0, 8.0), &marca);
    let aba = em(formas::caixa(10.0, 30.0, 2.0), [19.9, 0.0, 6.0]);
    let c = Cena::de("a", formas::juntar(&[base, aba]));
    let l = de(&c, LugarDoBrim::Fora, true);
    assert_eq!(l.len(), LINHAS, "{l:?}");
    let t = l.join("\n");
    assert!(
        t.contains("não gire") && t.contains("Brim só por fora"),
        "{t}"
    );
    assert!(
        t.contains("a 8 mm da mesa já não fecha (fecharia em 7,88 ou 8,04)"),
        "{t}"
    );
    // Quem pediu brim por dentro já sabe que ele tapa: a prévia é que avisa.
    let t = de(&c, LugarDoBrim::Dentro, false).join("\n");
    assert!(
        !t.contains("Brim só por fora") && t.contains("Suporte onde"),
        "{t}"
    );
}
