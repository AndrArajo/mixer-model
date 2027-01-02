//! Item 9B.7: do `novo` sem arquivo até o STL, e a contraparte (9B.10) na tela.

use crate::{
    areas::area::partes,
    entrega::exportar,
    linha::linha,
    pecas::{conferir_pecas, montagem},
    resumo,
    testes::{comum::Pasta, curta, diz, recusa},
    trabalho::{corrigir, desfazer, estado, novo},
    ver::render,
};
use motor::arquivos::{self, SEM_PECA};
use std::{fs, path::Path};

#[test]
fn do_nada_ate_o_stl_na_medida() {
    let p = Pasta::nova("t-zero");
    let t = p.em("z");
    let r = novo(&["--nome", &t, "--perfil", "fdm"], None).unwrap();
    diz(
        &r,
        &["criado, v00 sem nenhuma peça", "próximo: mixer linha"],
    );
    recusa(
        novo(&["--nome", &p.em("y"), "--altura", "50"], None),
        "--altura",
    );
    recusa(exportar(&[&t]), SEM_PECA);
    recusa(linha(&[&t, "em tudo: mover x=5"]), SEM_PECA);
    recusa(
        corrigir(&[&t, r#"{"operacoes": [{"op": "suavizar"}]}"#]),
        SEM_PECA,
    );
    diz(&estado(&[&t]).unwrap(), &["atual: v00"]);
    let faz = |l: &str| linha(&[&t, l]).unwrap_or_else(|e| panic!("{l}: {e}"));
    let base = "construir peca=base forma=cilindro diametro=60 altura=4";
    let r = faz(&format!("simular {base}"));
    diz(&r, &["só simulei", "tamanho 60.0 × 60.0 × 4.0 mm"]);
    let r = faz(base);
    assert!(
        !r.contains("% da altura") && !r.contains("NaN") && !r.contains("inf "),
        "{r}"
    );
    faz("construir peca=base parte=furo forma=furo diametro=20.4");
    diz(&partes(&[&t]).unwrap(), &["base"]);
    exportar(&[&t]).unwrap();
    let saida = fs::read_dir(Path::new(&t).join("saida")).unwrap();
    let stl = saida.map(|a| a.unwrap().path());
    let stl = stl
        .into_iter()
        .find(|a| a.extension().is_some_and(|e| e == "stl"));
    let d = arquivos::ler(&stl.unwrap(), None).unwrap().cena.objetos[0]
        .malha
        .medir();
    let lado = [0, 1, 2].map(|i| d.maximo[i] - d.minimo[i]);
    assert!((lado[0] - 60.0).abs() < 0.02 && lado[2] == 4.0, "{lado:?}");
    desfazer(&[&t]).unwrap();
    desfazer(&[&t]).unwrap();
    recusa(exportar(&[&t]), SEM_PECA);
}

#[test]
fn a_contraparte_aparece_marcada_e_so_e_conferida_quando_chamada() {
    let p = Pasta::nova("t-contraparte");
    let t = p.em("z");
    novo(&["--nome", &t, "--perfil", "fdm"], None).unwrap();
    for l in [
        "construir peca=anel forma=cilindro diametro=\"aro + 2 * folga(deslizante) + 6\" altura=8 medidas={\"aro\":30}",
        "construir peca=anel parte=boca forma=furo diametro=\"aro + 2 * folga(deslizante)\"",
        "construir peca=lente contraparte_de=anel forma=cilindro diametro=aro altura=8",
    ] {
        linha(&[&t, l]).unwrap();
    }
    let a = Path::new(&t).join("v03.mixer");
    let r = resumo(&arquivos::ler(&a, None).unwrap());
    diz(
        &r,
        &[
            "1 peça(s)",
            "objeto real de anel, não vai para a impressora",
        ],
    );
    curta(&r);
    let r = conferir_pecas(&[&t, "anel", "lente", "--tipo", "deslizante"]).unwrap();
    diz(&r, &["anel × lente", "serve (deslizante)"]);
    recusa(montagem(&[&t]), "duas peças para montar");
    // Desenha com ela, ou só ela, e as medidas em cor continuam só da peça.
    let a = a.to_string_lossy().into_owned();
    for (n, mais) in [
        ("t", &[][..]),
        ("l", &["--peca", "lente"]),
        ("m", &["--modo", "espessura"]),
    ] {
        let sai = p.em(&format!("{n}.png"));
        let mut l = vec![a.as_str(), &sai, "--lado", "64", "--vistas", "frente"];
        l.extend(mais);
        render(&l).unwrap();
    }
    recusa(
        crate::imprimir::primeira(&[&t, &p.em("p.png"), "--peca", "lente"]),
        "lente é um objeto real",
    );
}
