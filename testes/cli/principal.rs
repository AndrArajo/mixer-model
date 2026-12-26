//! `importar`, `info` e `casos`, que moram no `main.rs`.

use super::{
    comum::{Pasta, gravar_versao},
    diz, gravar, mover, recusa, tres_pecas,
};
use crate::{casos, importar, resumo};
use motor::{
    Cena, Material, Objeto,
    arquivos::{self, Cima},
    formas,
};
use std::path::Path;

fn info(a: &str) -> String {
    resumo(&arquivos::ler(Path::new(a), None).unwrap())
}

#[test]
fn info_diz_o_que_a_figura_tem() {
    let p = Pasta::nova("info");
    let t = info(&gravar(&p, "f.mixer", &tres_pecas()));
    assert_eq!(t.lines().count(), 4);
    diz(
        &t,
        &[
            "3 peça(s), 1304 triângulos, 0 material(is), 0 imagem(ns)",
            "Figura.corpo: 12 triângulos, 8 vértices, 20.0 × 20.0 × 20.0 mm, 8.00 cm³, fechada",
            "Figura.guia: 12 triângulos, 8 vértices, 5.0 × 5.0 × 5.0 mm, 0.12 cm³, fechada, escondida",
        ],
    );
}

#[test]
fn info_mostra_defeito_e_cabe_na_tela() {
    let p = Pasta::nova("info-defeito");
    let mut cubo = formas::cubo(20.0);
    // Uma asa presa numa aresta: 3 faces nela, e duas bordas soltas.
    let [a, b, _] = cubo.triangulos[0];
    cubo.posicoes.push([40.0, 40.0, 40.0]);
    cubo.triangulos.push([a, b, 8]);
    diz(
        &info(&gravar(&p, "a.mixer", &Cena::de("x", cubo))),
        &["aberta (2 arestas de borda), 1 arestas com 3 ou mais faces"],
    );

    let mut c = Cena::default();
    for i in 0..9 {
        c.objetos
            .push(Objeto::novo(format!("p{i}"), formas::cubo(1.0)));
    }
    let t = info(&gravar(&p, "nove.mixer", &c));
    assert!(t.lines().count() <= 10);
    diz(&t, &["9 peça(s)", "p5:", "e mais 3 peças"]);
    assert!(!t.contains("p6:"));
}

#[test]
fn importar_troca_o_formato_e_diz_o_que_perdeu() {
    let p = Pasta::nova("importar");
    let mut c = tres_pecas();
    c.materiais = vec![Material::novo("tinta")];
    let a = gravar(&p, "f.mixer", &c);
    let b = p.0.join("f.stl");
    let t = importar(Path::new(&a), &b, None).unwrap();
    diz(
        &t,
        &[
            "3 peça(s)",
            "gravado em",
            "este formato não guarda: material, separação das peças",
        ],
    );
    assert_eq!(arquivos::ler(&b, None).unwrap().cena.triangulos(), 1304);
    // Sem perda, sem aviso.
    let t = importar(&b, &p.0.join("g.mixer"), Some(Cima::Y)).unwrap();
    assert!(!t.contains("não guarda"), "{t}");

    recusa(importar(Path::new(&a), &b, None), "já existe");
    recusa(
        importar(Path::new(&a), &p.0.join("f.fbx"), None),
        "só gravo",
    );
    recusa(importar(Path::new("nada.stl"), &b, None), "nada.stl");
    let aviso = p.com(
        "q.obj",
        "mtllib sumiu.mtl\nv 0 0 0\nv 1 0 0\nv 1 2 0\nf 1 2 3\n",
    );
    diz(&info(aviso.to_str().unwrap()), &["\naviso: "]);
}

#[test]
fn casos_confere_tudo_que_ha() {
    let p = Pasta::nova("casos");
    diz(&casos(&p.0).unwrap(), &["0 casos nesta máquina"]);
    let caso = r#"{"antes": "a_v01", "depois": "a_v02", "motivo": "m", "operacoes": []}"#;
    p.com("casos/a_v02/caso.json", caso);
    p.com("casos/a_v02/plano.json", "{}");
    let c = Cena::de("x", formas::cubo(20.0));
    gravar_versao(&p.0, "a_v01", &c);
    recusa(casos(&p.0), "a_v02");
    gravar_versao(
        &p.0,
        "a_v02",
        &Cena::de("x", mover(formas::cubo(9.0), [1.0; 3])),
    );
    assert_eq!(
        casos(&p.0).unwrap(),
        "1 casos abertos: 2 versões, 2 peças, 24 triângulos"
    );
    p.com("casos/b_v01/plano.json", "{}");
    recusa(casos(&p.0), "1 problema(s)");
    // Um arquivo no lugar da pasta.
    let q = Pasta::nova("casos-arquivo");
    q.com("casos", "");
    recusa(casos(&q.0), "casos");
}
