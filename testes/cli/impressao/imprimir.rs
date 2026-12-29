//! `imprimir`, `logo` e `primeira` pela linha de comando.

use super::pecas::{cilindro, encaixe};
use crate::{
    config::separar,
    imprimir::{imprimir, logo, primeira},
    testes::{boneco_de, comum::Pasta, curta, diz, gravar, recusa},
    trabalho::corrigir,
};
use motor::{
    Cena, formas,
    obra::Obra,
    solidos::{Conta, combinar},
};
use serde_json::Value;
use std::fs;

#[test]
fn imprimir_diz_o_problema_e_grava_o_plano() {
    separar(&[]).unwrap();
    let p = Pasta::nova("pecas-imprimir");
    let mut c = crate::testes::bola(12.0);
    c.objetos[0].malha.triangulos.remove(300);
    let t = boneco_de(&p, &c);
    let plano = p.em("plano.json");
    let r = imprimir(&[&t, "--plano", &plano]).unwrap();
    curta(&r);
    diz(
        &r,
        &[
            "impedem a impressão",
            "furo de",
            "→ reparar_furos",
            "plano em",
        ],
    );
    assert!(corrigir(&[&t, &plano]).is_ok());
    let chapa = gravar(
        &p,
        "c.mixer",
        &Cena::de("a", formas::caixa(30.0, 30.0, 8.0)),
    );
    let r = imprimir(&[&chapa, "--plano", &plano]).unwrap();
    diz(
        &r,
        &[
            "pronta para imprimir com o perfil fdm",
            "sugestão: face de 900 mm²",
            "nenhum plano",
        ],
    );
    diz(
        &imprimir(&[&t, "--tudo"]).unwrap(),
        &["--plano ARQ.json grava"],
    );
    recusa(imprimir(&[]), "uso: mixer imprimir");
}

#[test]
fn logo_mostra_se_serve_e_a_largura_que_serve() {
    separar(&[]).unwrap();
    let p = Pasta::nova("pecas-logo");
    let a = p.em("a.png");
    image::GrayImage::from_fn(200, 160, |x, y| {
        let t = x % 20 < 6 && (10..150).contains(&y);
        image::Luma([if t { 10 } else { 250 }])
    })
    .save(&a)
    .unwrap();
    let (png, npz) = (p.em("b.png"), p.em("b.npz"));
    let r = logo(&[&a, "--largura", "60", "--saida", &png]).unwrap();
    diz(&r, &["10 pedaço(s), traço de 1.26 mm", "b.png", "serve"]);
    assert!(image::open(&png).unwrap().width() > 100);
    logo(&[&a, "--largura", "60", "--saida", &npz]).unwrap();
    assert!(fs::metadata(&npz).unwrap().len() > 1000);
    let e = logo(&[&a, "--largura", "14"]).unwrap_err();
    assert!(matches!(e, crate::saida::Falha::Nao(_)));
    diz(&e, &["mm de largura ele sai"]);
    recusa(logo(&[&a]), "diga --largura");
    recusa(logo(&[&a, "--largura", "1"]), "vai de 2 a 1000");
    recusa(logo(&[]), "uso: mixer logo");
}

#[test]
fn primeira_camada_em_imagem() {
    separar(&["x", "--ajustar", "perfis.fdm.brim.lugar=fora_e_dentro"]).unwrap();
    let p = Pasta::nova("pecas-primeira");
    let bloco = Obra::de(&formas::caixa(30.0, 30.0, 5.0));
    let mut o = combinar(
        &bloco,
        &Obra::de(&cilindro(6.0, -1.0, 1.0)),
        Conta::Subtrair,
    )
    .unwrap()
    .obra;
    o.compactar();
    let a = gravar(&p, "a.mixer", &Cena::de("a", o.malha()));
    let png = p.em("p.png");
    let r = primeira(&[&a, &png]).unwrap();
    curta(&r);
    diz(
        &r,
        &[
            "mm² na mesa",
            "113 mm² de rebaixo",
            "vermelho o que o brim tapa",
        ],
    );
    let i = image::open(&png).unwrap().to_rgb8();
    for cor in [
        [70, 90, 120],
        [150, 215, 160],
        [215, 60, 50],
        [240, 190, 90],
    ] {
        assert!(i.pixels().any(|p| p.0 == cor), "falta {cor:?}");
    }
    let j = p.em("p.json");
    primeira(&[&a, &png, "--json", &j]).unwrap();
    let v: Value = serde_json::from_slice(&fs::read(&j).unwrap()).unwrap();
    let filas = v["pontos"].as_array().unwrap();
    let meio = filas[filas.len() / 2].as_str().unwrap();
    assert!(meio.starts_with("..") && ["b", "#", "x", "o"].iter().all(|c| meio.contains(c)));
    let duas = gravar(&p, "d.mixer", &encaixe(0.3));
    recusa(primeira(&[&duas, &png, "--json", &j]), "diga qual peça");
    recusa(primeira(&[&a]), "uso: mixer primeira");
}
