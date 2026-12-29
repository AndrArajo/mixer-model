//! Fechar vão estreito, tirar o que é fino e resolver a fresta entre duas partes.

use crate::{
    comum::recusou,
    oficina::{abertos, faces, fazer, fazer_em, recusas, ruins},
};
use glam::DVec3;
use motor::{Arvore, Cena, Malha, Material, defeitos::cruzamentos, formas};
use serde_json::{Value, json};

#[track_caller]
fn sa(m: &Malha) {
    assert_eq!((abertos(m), ruins(m)), (0, 0));
    let c = cruzamentos(&Arvore::nova(m));
    assert!(c.is_empty(), "{} faces se cruzam", c.len());
}

fn tirar(c: &Cena, centro: [f64; 3], lados: [f64; 3]) -> Cena {
    let p =
        json!({"forma": "caixa", "centro": centro, "dimensoes": lados, "suavizar_juncao_mm": 0});
    fazer(c, "remover_forma", &p).unwrap()
}

/// Um bloco de 10 x 5 x 5 com um rasgo de 0,4 mm e 2 de fundo no tampo.
fn rasgado() -> Cena {
    let mut m = formas::caixa(10.0, 5.0, 5.0);
    m.material = vec![1; 12];
    let mut c = Cena::de("bloco", m);
    c.materiais = vec![Material::novo("a"), Material::novo("b")];
    tirar(&c, [0.0, 0.0, 5.0], [0.4, 10.0, 4.0])
}

fn volume(c: &Cena) -> f64 {
    c.objetos[0].malha.medir().volume
}

#[test]
fn o_vao_estreito_enche_e_o_resto_fica() {
    let c = rasgado();
    let zona = json!([{"centro": [0, 0, 4], "raio": 4}]);
    let n = fazer(&c, "fechar_sdf", &json!({"zonas": zona, "g_mm": 0.4})).unwrap();
    let m = &n.objetos[0].malha;
    sa(m);
    assert!(volume(&c) < 246.1);
    assert!((volume(&n) - 250.0).abs() < 0.37, "{}", volume(&n));
    assert!(m.material.iter().all(|m| *m == 1));
    // Nada passa das medidas do bloco por mais de um quadradinho.
    let d = m.medir();
    assert!(d.maximo[2] < 5.05 && d.maximo[1] < 2.55);
    // Alisado também fecha.
    let n = fazer(
        &c,
        "fechar_sdf",
        &json!({"zonas": zona, "g_mm": 0.4, "alisar_mm": 0.3}),
    )
    .unwrap();
    assert_eq!(
        (abertos(&n.objetos[0].malha), ruins(&n.objetos[0].malha)),
        (0, 0)
    );

    let faz = |v: Value| fazer(&c, "fechar_sdf", &v);
    recusou(
        faz(json!({"zonas": [{"centro": [0, 0, 4], "raio": 1}], "g_mm": 0.1})),
        "nenhum vão de até 0.2 mm",
    );
    recusou(faz(json!({"g_mm": 0.4})), "diga onde está o vão");
    recusou(
        faz(json!({"zonas": zona, "g_mm": 0.4, "voxel_mm": 0.3})),
        "grosso demais",
    );
    recusou(
        faz(json!({"zonas": zona, "g_mm": 0.4, "modo": "abrir"})),
        "nada com menos de 0.8",
    );
}

#[test]
fn a_area_com_nome_tambem_diz_onde() {
    let c = rasgado();
    let onde = faces(&c, |p| p.x.abs() < 0.21);
    let n = fazer_em(&c, "fechar_sdf", &json!({"g_mm": 0.4}), &onde).unwrap();
    sa(&n.objetos[0].malha);
    assert!(volume(&n) > 249.25, "{}", volume(&n));
}

#[test]
fn furo_que_atravessa_so_fecha_se_for_dito() {
    let c = Cena::de("bloco", formas::caixa(8.0, 5.0, 2.0));
    let c = tirar(&c, [0.0, 0.0, 1.0], [0.5, 0.5, 9.0]);
    let p = |tunel: bool| json!({"zonas": [{"centro": [0, 0, 1], "raio": 2}], "g_mm": 0.5, "tunel": tunel});
    recusas(
        &c,
        &[(
            "fechar_sdf",
            p(false),
            "bloco: isso taparia 1 furo que atravessa",
        )],
    );
    let n = fazer(&c, "fechar_sdf", &p(true)).unwrap();
    sa(&n.objetos[0].malha);
    assert!((volume(&n) - 80.0).abs() < 0.25, "{}", volume(&n));
}

#[test]
fn o_vazio_por_baixo_e_recusado() {
    // Uma boca estreita que dá num salão: fechar só a boca prenderia o vazio.
    let c = Cena::de("bloco", formas::cubo(20.0));
    let c = tirar(&c, [0.0, 0.0, 17.0], [0.5, 0.5, 8.0]);
    let c = tirar(&c, [0.0, 0.0, 10.0], [6.0, 6.0, 6.5]);
    let p = json!({"zonas": [{"centro": [0, 0, 18], "raio": 3}], "g_mm": 0.5});
    recusas(&c, &[("fechar_sdf", p, "vazio fechado por dentro")]);
}

#[test]
fn a_rebarba_fina_sai() {
    let c = Cena::de("bloco", formas::cubo(5.0));
    let p = json!({"forma": "caixa", "centro": [0, 0, 6], "dimensoes": [0.3, 3, 3],
        "suavizar_juncao_mm": 0});
    let c = fazer(&c, "adicionar_forma", &p).unwrap();
    let zona = json!([{"centro": [0, 0, 6.5], "raio": 2.5}]);
    for modo in ["abrir", "fechar_abrir"] {
        let n = fazer(
            &c,
            "fechar_sdf",
            &json!({"zonas": zona, "g_mm": 0.4, "modo": modo}),
        )
        .unwrap();
        sa(&n.objetos[0].malha);
        assert!((volume(&n) - 125.0).abs() < 0.25, "{modo}: {}", volume(&n));
        assert!(n.objetos[0].malha.medir().maximo[2] < 5.2);
    }
}

/// Duas chapas grossas com um vão entre elas, na mesma peça.
pub fn duas(vao: f32) -> Cena {
    let mut b = formas::caixa(10.0, 10.0, 4.0);
    b.posicoes.iter_mut().for_each(|p| p[2] += 4.0 + vao);
    let c = Cena::de(
        "chapas",
        formas::juntar(&[formas::caixa(10.0, 10.0, 4.0), b]),
    );
    fazer(&c, "subdividir", &json!({"vezes": 4})).unwrap()
}

fn vao_no_meio(c: &Cena) -> f64 {
    let m = &c.objetos[0].malha;
    let a = Arvore::nova(m);
    let b = a.raio(DVec3::new(0.3, 0.4, 2.0), DVec3::Z, 20.0).unwrap();
    let d = a
        .raio(
            DVec3::new(0.3, 0.4, 2.0 + b.distancia + 1e-4),
            DVec3::Z,
            20.0,
        )
        .unwrap();
    d.distancia
}

#[test]
fn a_fresta_fecha_ou_abre() {
    let no_vao = |c: &Cena, serve: &dyn Fn(DVec3) -> bool| {
        faces(c, |p| p.x.abs() < 3.0 && p.y.abs() < 3.0 && serve(p))
    };
    let c = duas(0.2);
    assert!((vao_no_meio(&c) - 0.2).abs() < 0.01);
    let onde = no_vao(&c, &|p| (3.9..4.3).contains(&p.z));
    // Em auto, 0,2 mm está quase fechado: enche.
    let n = fazer_em(&c, "fresta", &json!({}), &onde).unwrap();
    sa(&n.objetos[0].malha);
    assert!(
        volume(&n) - volume(&c) > 0.2 * 25.0,
        "{}",
        volume(&n) - volume(&c)
    );

    // Um vão de 0,5 abre até 1 mm, só com a chapa de cima recuando.
    let c = duas(0.5);
    let onde = no_vao(&c, &|p| (4.4..4.6).contains(&p.z));
    let n = fazer_em(&c, "fresta", &json!({}), &onde).unwrap();
    sa(&n.objetos[0].malha);
    assert!((vao_no_meio(&n) - 1.0).abs() < 0.03, "{}", vao_no_meio(&n));
    let fecha = json!({"acao": "fechar"});
    recusou(
        fazer_em(&c, "fresta", &fecha, &onde),
        "só um lado da fresta",
    );
    let os_dois = no_vao(&c, &|p| (3.9..4.6).contains(&p.z));
    let n = fazer_em(&c, "fresta", &fecha, &os_dois).unwrap();
    sa(&n.objetos[0].malha);
    assert!(
        volume(&n) - volume(&c) > 0.5 * 20.0,
        "{}",
        volume(&n) - volume(&c)
    );
    // Quem está fora da área não some nem anda.
    let tem = |c: &Cena, p: &[f32; 3]| c.objetos[0].malha.posicoes.contains(p);
    let fora = |p: &&[f32; 3]| p[0].abs() > 3.5 || p[1].abs() > 3.5;
    assert!(
        c.objetos[0]
            .malha
            .posicoes
            .iter()
            .filter(fora)
            .all(|p| tem(&n, p))
    );

    let faz = |v: Value| fazer_em(&c, "fresta", &v, &onde);
    recusou(faz(json!({"max_mm": 0.3})), "nenhuma fresta de até 0.3 mm");
    recusou(
        faz(json!({"acao": "abrir", "alvo_mm": 0.4})),
        "já tem 0.4 mm",
    );
    recusou(
        faz(json!({"acao": "abrir", "alvo_mm": 4.0})),
        "precisa ficar com 1.6",
    );
}
