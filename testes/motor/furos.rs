//! Conserto da malha: aresta ruim, furo, tampa lisa, costura, remendo e dobra.

use crate::{
    blender::npz,
    comum::{Pasta, blocos, recusou},
    oficina::{abertos, faces, fazer, fazer_em, recusas, ruins},
};
use glam::DVec3;
use motor::{Arvore, Cena, Malha, Material, defeitos::cruzamentos, formas, obra::Obra};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const MEIO: DVec3 = DVec3::new(0.0, 0.0, 10.0);

#[track_caller]
fn sa(m: &Malha) {
    assert_eq!((abertos(m), ruins(m)), (0, 0));
    let c = cruzamentos(&Arvore::nova(m));
    assert!(c.is_empty(), "{} faces se cruzam", c.len());
}

fn ponto(p: [f32; 3]) -> DVec3 {
    DVec3::from(p.map(f64::from))
}

/// Quanto o vértice mais fora do lugar está longe da esfera de raio 10.
fn da_esfera(m: &Malha) -> f64 {
    let l = m
        .posicoes
        .iter()
        .map(|p| (ponto(*p).distance(MEIO) - 10.0).abs());
    l.fold(0.0, f64::max)
}

fn bola() -> Malha {
    formas::esfera([0.0, 0.0, 10.0], 10.0, 4)
}

/// A esfera sem o topo.
fn sem_topo(z: f64) -> Malha {
    let mut m = bola();
    let p = m.posicoes.clone();
    m.triangulos
        .retain(|t| t.iter().any(|&v| f64::from(p[v as usize][2]) < z));
    let mut o = Obra::de(&m);
    o.sem_soltos();
    let mut c = Cena::de("bola", m);
    o.fechar(&mut c, 0);
    c.objetos.remove(0).malha
}

/// E com uma tampa chata no lugar.
fn tampada(z: f64) -> Malha {
    let m = sem_topo(z);
    let mut o = Obra::de(&m);
    let l = o.furos();
    assert_eq!(l.len(), 1);
    o.poligono(&l[0], &[], None).unwrap();
    let mut c = Cena::de("bola", m);
    o.fechar(&mut c, 0);
    c.objetos.remove(0).malha
}

fn tabelas(p: &Pasta, nome: &str, v: Value) -> String {
    let l: BTreeMap<String, Value> = serde_json::from_value(v).unwrap();
    npz(&p.0.join(nome), &l);
    p.em(nome)
}

#[test]
fn reparar_fecha_furos_e_mantem_a_forma_e_a_cor() {
    let mut m = formas::malha_furada();
    m.material = vec![1; m.triangulos.len()];
    let mut c = Cena::de("bola", m);
    c.materiais = vec![Material::novo("a"), Material::novo("b")];
    for aneis in [1, 2, 3] {
        let n = fazer(&c, "reparar_furos", &json!({"aneis": aneis})).unwrap();
        let m = &n.objetos[0].malha;
        sa(m);
        assert!(m.material.iter().all(|m| *m == 1));
        assert!(da_esfera(m) < 1.7, "{aneis}: {}", da_esfera(m));
    }
    // Malha sã sai como entrou.
    let c = Cena::de("bola", bola());
    let n = fazer(&c, "reparar_furos", &json!({})).unwrap();
    assert_eq!(n.objetos[0].malha, c.objetos[0].malha);
}

#[test]
fn reparar_desfaz_aresta_de_quatro_faces_e_face_virada() {
    // Dois blocos presos só por uma aresta.
    let l = |p: [i32; 3]| p[0] / 3 == p[1] / 3;
    let c = Cena::de("blocos", blocos([0, 0, 0], [6, 6, 3], &l));
    assert!(ruins(&c.objetos[0].malha) > 0);
    let n = fazer(&c, "reparar_furos", &json!({})).unwrap();
    let m = &n.objetos[0].malha;
    assert_eq!((abertos(m), ruins(m)), (0, 0));
    assert!(m.medir().volume > c.objetos[0].malha.medir().volume * 0.6);

    let mut m = bola();
    m.triangulos[100].swap(0, 1);
    let c = Cena::de("bola", m);
    let n = fazer(&c, "reparar_furos", &json!({})).unwrap();
    sa(&n.objetos[0].malha);
    assert!(da_esfera(&n.objetos[0].malha) < 0.3);
}

#[test]
fn reparar_so_mexe_nas_zonas_e_poupa_a_abertura_grande() {
    let c = Cena::de("bola", formas::malha_furada());
    let m = &c.objetos[0].malha;
    let furo = Obra::de(m).furos().remove(0);
    let p = m.posicoes[furo[0] as usize];
    let n = fazer(
        &c,
        "reparar_furos",
        &json!({"zonas": [{"centro": p, "raio": 4.0}]}),
    )
    .unwrap();
    let ficou = Obra::de(&n.objetos[0].malha).furos().len();
    assert_eq!(ficou, 2);
    let copo = Cena::de("copo", sem_topo(14.0));
    recusas(
        &copo,
        &[(
            "reparar_furos",
            json!({"max_perimetro_mm": 20}),
            "copo: há uma abertura de",
        )],
    );
    recusas(
        &c,
        &[(
            "reparar_furos",
            json!({"zonas": [{"centro": [90, 0, 0], "raio": 1}]}),
            "nestas zonas",
        )],
    );
    let solta = Cena::de(
        "folha",
        Malha {
            posicoes: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            triangulos: vec![[0, 1, 2]],
            ..Malha::default()
        },
    );
    recusas(&solta, &[("reparar_furos", json!({}), "está quebrada")]);
}

#[test]
fn a_tampa_refinada_segue_a_curva() {
    let c = Cena::de("bola", tampada(17.0));
    let alto = |c: &Cena| c.objetos[0].malha.medir().maximo[2];
    assert!(alto(&c) < 17.5);
    let onde = faces(&c, |p| p.z > 16.8);
    for lap in ["uniforme", "cot"] {
        for ordem in [2, 3] {
            let p = json!({"aresta_mm": 0.8, "laplaciano": lap, "ordem": ordem});
            let n = fazer_em(&c, "refinar_tampa", &p, &onde).unwrap();
            sa(&n.objetos[0].malha);
            // O topo da esfera está em 20: a tampa chata vira cúpula.
            assert!((alto(&n) - 20.0).abs() < 1.0, "{lap} {ordem}: {}", alto(&n));
        }
    }
    // Pelas faces do arquivo dá no mesmo.
    let m = &c.objetos[0].malha;
    let da_tampa = |t: &&[u32; 3]| t.iter().all(|&v| m.posicoes[v as usize][2] > 16.8);
    let l: Vec<Vec<f32>> = (m.triangulos.iter().filter(da_tampa))
        .map(|t| t.iter().flat_map(|&v| m.posicoes[v as usize]).collect())
        .collect();
    let pasta = Pasta::nova("tampa");
    let a = tabelas(&pasta, "t.npz", json!({"tri_v": l}));
    let p = json!({"arquivo": a, "aresta_mm": 0.8, "ordem": 3});
    let n = fazer(&c, "refinar_tampa", &p).unwrap();
    sa(&n.objetos[0].malha);
    assert!(alto(&n) > 19.0);

    let longe = tabelas(
        &pasta,
        "l.npz",
        json!({"tri_v": [[0, 0, 0, 1, 0, 0, 0, 1, 0]]}),
    );
    let torto = tabelas(&pasta, "u.npz", json!({"tri_v": [[0, 0, 0]]}));
    recusas(
        &c,
        &[
            ("refinar_tampa", json!({}), "diga as faces da tampa"),
            (
                "refinar_tampa",
                json!({"arquivo": longe}),
                "1 de 1 faces do arquivo não estão",
            ),
            (
                "refinar_tampa",
                json!({"arquivo": torto}),
                "três cantos por face",
            ),
        ],
    );
    let tudo = faces(&c, |_| true);
    recusou(
        fazer_em(&c, "refinar_tampa", &json!({}), &tudo),
        "casca inteira",
    );
    let p = c.objetos[0]
        .malha
        .cantos(40)
        .map(DVec3::from)
        .iter()
        .sum::<DVec3>()
        / 3.0;
    let uma = faces(&c, |q| q.distance(p) < 1e-3);
    recusou(
        fazer_em(&c, "refinar_tampa", &json!({"aresta_mm": 9.0}), &uma),
        "diminua aresta_mm",
    );
}

#[test]
fn a_costura_prende_a_tampa_ou_e_recusada() {
    let m = sem_topo(17.0);
    let l = Obra::de(&m).furos().remove(0);
    let n = l.len();
    let leque: Vec<[f64; 3]> = (0..n)
        .map(|k| [f64::from(l[k]), f64::from(l[(k + 1) % n]), -1.0])
        .collect();
    let mut m = m;
    m.material = vec![1; m.triangulos.len()];
    let mut c = Cena::de("bola", m);
    c.materiais = vec![Material::novo("a"), Material::novo("b")];
    let pasta = Pasta::nova("costura");
    let faz = |v: Value| {
        fazer(
            &c,
            "costurar_npz",
            &json!({"arquivo": tabelas(&pasta, "c.npz", v)}),
        )
    };
    let topo = json!([[0.0, 0.0, 19.0]]);
    let r = faz(json!({"v_novos": topo, "f": leque})).unwrap();
    sa(&r.objetos[0].malha);
    assert!(r.objetos[0].malha.material.iter().all(|m| *m == 1));

    recusou(
        faz(json!({"v_novos": topo, "f": leque[1..]})),
        "a tampa não casa com a borda",
    );
    recusou(
        faz(json!({"v_novos": topo, "f": [[0, 1, -2]]})),
        "vértice -2",
    );
    recusou(
        faz(json!({"v_novos": topo, "f": [[0, 1, 90000]]})),
        "vértice 90000",
    );
    recusou(faz(json!({"f": [0, 1]})), "três por linha");
    recusou(
        faz(json!({"apagar_faces_v": [[0, 1, 2], [0, 0, 1]], "f": leque})),
        "não existem",
    );

    // Trocar uma face por três, com um vértice novo no meio dela.
    let c = Cena::de("bola", bola());
    let m = &c.objetos[0].malha;
    let t = m.triangulos[7];
    let meio: Vec<f64> = (0..3)
        .map(|k| m.cantos(7).iter().map(|p| p[k]).sum::<f64>() / 3.0)
        .collect();
    let [a, b, d] = t.map(f64::from);
    let v = json!({"apagar_faces_v": [t], "v_novos": [meio], "f": [[a, b, -1.0], [b, d, -1.0], [d, a, -1.0]]});
    let n = fazer(
        &c,
        "costurar_npz",
        &json!({"arquivo": tabelas(&pasta, "d.npz", v)}),
    )
    .unwrap();
    sa(&n.objetos[0].malha);
    assert_eq!(n.objetos[0].malha.triangulos.len(), m.triangulos.len() + 2);
}

#[test]
fn o_remendo_tira_o_calombo() {
    let mut m = bola();
    for p in &mut m.posicoes {
        let d = ponto(*p).distance(DVec3::new(0.0, 0.0, 20.0));
        if d < 1.6 {
            p[2] += 2.0;
        }
    }
    let c = Cena::de("bola", m);
    assert!(da_esfera(&c.objetos[0].malha) > 1.5);
    let p = json!({"centro": [0, 0, 20.5], "raio_mm": 3.5});
    let n = fazer(&c, "remendar_local", &p).unwrap();
    let m = &n.objetos[0].malha;
    sa(m);
    assert!(da_esfera(m) < 0.4, "{}", da_esfera(m));
    // Quem está longe não sai do lugar.
    let longe = |m: &Malha| {
        m.posicoes
            .iter()
            .filter(|p| p[2] < 15.0)
            .copied()
            .collect::<Vec<_>>()
    };
    assert_eq!(longe(m), longe(&c.objetos[0].malha));

    let mut dois = c.clone();
    dois.objetos.push(motor::Objeto::novo("outra", bola()));
    recusas(
        &c,
        &[
            (
                "remendar_local",
                json!({"centro": [90, 0, 0]}),
                "nenhum triângulo cabe",
            ),
            (
                "remendar_local",
                json!({"centro": [0, 0, 10], "raio_mm": 40}),
                "peça inteira",
            ),
        ],
    );
    recusas(&dois, &[("remendar_local", p, "mais de uma peça")]);
}

#[test]
fn o_remendo_leva_a_sobra_solta_junto() {
    let mut solta = formas::esfera([0.0, 0.0, 21.0], 0.3, 1);
    solta = formas::juntar(&[bola(), solta]);
    let c = Cena::de("bola", solta);
    let n = fazer(
        &c,
        "remendar_local",
        &json!({"centro": [0, 0, 20.5], "raio_mm": 3.0}),
    )
    .unwrap();
    let m = &n.objetos[0].malha;
    sa(m);
    assert!(m.medir().maximo[2] < 20.3);
}

#[test]
fn a_dobra_se_desfaz_e_as_superficies_que_se_atravessam_sao_recusadas() {
    let mut m = bola();
    // Um vértice passa por cima dos vizinhos e a malha dobra.
    let v = (0..m.posicoes.len())
        .max_by(|a, b| m.posicoes[*a][2].total_cmp(&m.posicoes[*b][2]))
        .unwrap();
    m.posicoes[v][0] += 2.5;
    m.posicoes[v][2] -= 0.28;
    let c = Cena::de("bola", m);
    assert!(!cruzamentos(&Arvore::nova(&c.objetos[0].malha)).is_empty());
    let p = json!({"centro": [0, 0, 20], "raio_mm": 6});
    let n = fazer(&c, "limpar_intersecoes", &p).unwrap();
    sa(&n.objetos[0].malha);
    assert!(da_esfera(&n.objetos[0].malha) < 0.6);

    let boa = Cena::de("bola", bola());
    recusas(
        &boa,
        &[
            ("limpar_intersecoes", p.clone(), "nenhuma face se cruza"),
            (
                "limpar_intersecoes",
                json!({"centro": [99, 0, 0], "raio_mm": 1}),
                "nenhuma face se cruza",
            ),
        ],
    );
    let cruzadas = Cena::de("bolas", formas::duas_esferas());
    let p = json!({"centro": [0, 0, 10], "raio_mm": 30, "rodadas": 2});
    recusas(
        &cruzadas,
        &[(
            "limpar_intersecoes",
            p,
            "duas superfícies que se atravessam",
        )],
    );
}

/// Uma vara de `de` a `ate`, com meio lado de 0,3 mm.
fn vara(de: DVec3, ate: DVec3) -> Malha {
    let mut m = formas::cubo(1.0);
    let c = m.medir();
    let (min, max) = (DVec3::from(c.minimo), DVec3::from(c.maximo));
    let (de, ate) = (de - 0.3, ate + 0.3);
    for p in &mut m.posicoes {
        let t = (ponto(*p) - min) / (max - min);
        *p = (de + t * (ate - de)).to_array().map(|x| x as f32);
    }
    m
}

#[test]
fn tampa_e_remendo_nao_atravessam_quem_passa_por_ali() {
    // A vara entra na bola pelo furo: toda tampa a atravessaria.
    let em = vara(DVec3::new(0.0, 0.0, 12.0), DVec3::new(0.0, 0.0, 40.0));
    let c = Cena::de("bola", formas::juntar(&[sem_topo(19.0), em]));
    assert!(cruzamentos(&Arvore::nova(&c.objetos[0].malha)).is_empty());
    recusas(
        &c,
        &[(
            "reparar_furos",
            json!({}),
            "a tampa atravessaria a superfície",
        )],
    );

    // Aqui ela passa deitada num sulco, sem encostar, e o remendo taparia o sulco.
    let mut m = bola();
    let sulco = m.posicoes.iter_mut().filter(|p| p[1].abs() < 2.0);
    sulco.for_each(|p| p[2] = p[2].min(16.5));
    let em = vara(DVec3::new(-30.0, 0.0, 17.6), DVec3::new(30.0, 0.0, 17.6));
    let c = Cena::de("bola", formas::juntar(&[m, em]));
    assert!(cruzamentos(&Arvore::nova(&c.objetos[0].malha)).is_empty());
    let p = json!({"centro": [0, 0, 18], "raio_mm": 6});
    recusas(
        &c,
        &[("remendar_local", p, "o remendo atravessaria a superfície")],
    );
}
