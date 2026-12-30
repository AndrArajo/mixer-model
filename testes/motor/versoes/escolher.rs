//! Item 8.19: que partes da figura passam na condição.

use crate::{boneco::boneco, comum::consta};
use motor::{
    escolher::{Escolha, escolher},
    guia::Guia,
    linha::{Linha, Nomes},
    verbos::Recusa,
};

fn guia() -> Guia {
    let b = boneco();
    Guia {
        regioes: b.regioes,
        mapa: Some(b.mapa),
        ..Guia::default()
    }
}

fn pega(t: &str, g: &Guia) -> Result<Escolha, Recusa> {
    let l = Linha::ler(&format!("em {t}: x"), &Default::default()).unwrap();
    let l = l.passos[0].lugar.clone().unwrap();
    let c = l.onde.clone().unwrap();
    escolher(&l, &c, crate::boneco::cena(), g, &Nomes::default())
}

#[test]
fn escolhe_pelo_que_se_mede() {
    let g = guia();
    let nota = |t: &str| pega(t, &g).unwrap_or_else(|e| panic!("{t}: {e:?}")).nota;
    for (t, tem) in [
        (
            "partes onde nome = \"calça\"",
            vec!["5 de 61 partes", "calça (parte ", "80 mm²"],
        ),
        ("partes onde area > 100 mm²", vec!["camisa"]),
        (
            "partes onde lado = \"direita\" e nome = \"mão direita\"",
            vec!["mão direita"],
        ),
        (
            "partes onde em \"mão direita\" ou em \"mão esquerda\"",
            vec!["mão direita", "mão esquerda"],
        ),
        (
            "\"cabeça\" onde nome é um de \"cabelo\"",
            vec!["cabeça > cabelo", "36 mm²"],
        ),
        (
            "tudo onde peca = \"Figura\" e furos = 0 e pedacos = 1",
            vec!["e mais "],
        ),
        (
            "partes onde largura > 9 e fundo < 1 e altura entre 7.9 e 8.1",
            vec!["calça"],
        ),
        (
            "partes onde parede >= 5 e menor_parede > 0.5",
            vec!["calça"],
        ),
    ] {
        let n = nota(t);
        tem.iter()
            .for_each(|x| assert!(n.contains(x), "{t}: falta {x} em {n}"));
    }
}

#[test]
fn devolve_uma_area_que_se_acha() {
    let g = guia();
    let t = motor::terreno::Terreno::novo(crate::boneco::cena());
    let mm2 = |x: &str| {
        let f = g
            .faces(&pega(x, &g).unwrap().zona, crate::boneco::cena())
            .unwrap();
        t.medir(&f).unwrap().area_mm2
    };
    assert!((mm2("partes onde nome = \"calça\"") - 316.0).abs() < 1.0);
    // Só o pedaço da parte que está na área pedida.
    let meia = mm2("\"calça, acima de 4 mm\" onde area > 1");
    assert!(meia > 50.0 && meia < 250.0, "{meia}");
}

#[test]
fn a_recusa_diz_de_quanto_a_quanto_vai() {
    let mut g = guia();
    let r = pega("partes onde parede < 0.1 e nome != \"x\"", &g).unwrap_err();
    assert!(r.motivo.contains("nenhuma das "), "{r:?}");
    consta(&r.saidas, "parede vai de ");
    let r = pega("bola 0,0,4 raio 5 onde area > 1", &g).unwrap_err();
    assert!(r.motivo.contains("corta uma no meio"), "{r:?}");
    let r = pega("partes onde em \"asa\"", &g).unwrap_err();
    assert!(r.motivo.contains("asa"), "{r:?}");
    g.mapa = None;
    let r = pega("partes onde parede < 1", &g).unwrap_err();
    assert!(r.motivo.contains("falta o mapa das partes"), "{r:?}");
}
