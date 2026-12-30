//! Itens 8.59 e 8.84: a cor do outro lado e a forma de outro arquivo, só dentro da área.

use crate::{
    comum::{AZUL, Pasta, VERMELHO, pintar, recusou},
    oficina::{fazer, fazer_em, vertices},
};
use glam::DVec3;
use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};
use motor::{Cena, Imagem, Material, arquivos, formas};
use serde_json::json;

/// O outro lado tem um degrau que este não tem: nenhuma face fica do avesso.
#[test]
fn a_forma_diferente_nao_vira_face_do_avesso() {
    let plano = |lado: f64| {
        let mut m = formas::esfera([lado * 20.0, 0.0, 15.0], 10.0, 5);
        if lado > 0.0 {
            for p in &mut m.posicoes {
                // Um gomo fundo, de paredes quase em pé.
                if p[0] > 24.0 && p[1].abs() < 3.0 {
                    p[0] -= 3.0;
                }
            }
        }
        m
    };
    let c = Cena::de("Par", formas::juntar(&[plano(-1.0), plano(1.0)]));
    let onde = vertices(&c, |p| p.x < -22.0);
    let s = fazer_em(&c, "espelhar_regiao", &json!({"plano_x": 0.0}), &onde).unwrap();
    let (a, b) = (&c.objetos[0].malha, &s.objetos[0].malha);
    let vetor = |m: &motor::Malha, f: usize| {
        let [p, q, r] = m.cantos(f).map(DVec3::from);
        (q - p).cross(r - p)
    };
    let mudou = (0..a.triangulos.len()).filter(|&f| a.cantos(f) != b.cantos(f));
    assert!(mudou.count() > 100);
    let viradas = (0..a.triangulos.len()).filter(|&f| vetor(a, f).dot(vetor(b, f)) < 0.0);
    assert_eq!(viradas.count(), 0);
}

/// O lado da imagem de cor, em pontos.
const LADO: usize = 256;
const DE_LA: [u8; 3] = [20, 60, 200];
const DE_CA: [u8; 3] = [200, 40, 30];

fn png(cor: impl Fn(usize, usize) -> [u8; 3]) -> Vec<u8> {
    let pontos: Vec<u8> = (0..LADO * LADO)
        .flat_map(|i| cor(i % LADO, i / LADO))
        .collect();
    let mut dados = Vec::new();
    let lado = LADO as u32;
    PngEncoder::new(&mut dados)
        .write_image(&pontos, lado, lado, ExtendedColorType::Rgb8)
        .unwrap();
    dados
}

/// Uma bola com a frente na metade esquerda da imagem e as costas na direita. O X positivo é
/// azul em cima e cinza embaixo; o negativo é vermelho.
fn com_textura(dividida: bool) -> Cena {
    let mut m = formas::esfera([0.0, 0.0, 15.0], 15.0, 4);
    m.uv = (0..m.triangulos.len())
        .map(|f| {
            let c = m.cantos(f);
            let costas = c.iter().map(|p| p[1]).sum::<f64>() > 0.0;
            let mais = if costas && !dividida { 0.5 } else { 0.0 };
            c.map(|p| [((p[0] + 15.0) / 60.0 + mais) as f32, (p[2] / 30.0) as f32])
        })
        .collect();
    let mut c = Cena::de("Bola", m);
    let dados = png(|x, y| match (x % (LADO / 2) >= LADO / 4, y < LADO / 2) {
        (true, true) => DE_LA,
        (true, false) => [90; 3],
        _ => DE_CA,
    });
    c.imagens.push(Imagem {
        nome: "cor".into(),
        dados,
    });
    c.materiais.push(Material {
        nome: "tinta".into(),
        cor: [1.0; 4],
        imagem: Some(0),
    });
    c
}

/// A cor da imagem no ponto da frente que fica em `x` e `z`.
fn em(c: &Cena, x: f64, z: f64) -> [u8; 3] {
    let i = image::load_from_memory(&c.imagens[0].dados)
        .unwrap()
        .into_rgb8();
    let lado = LADO as f64;
    let (u, v) = ((x + 15.0) / 60.0 * lado, (1.0 - z / 30.0) * lado);
    i.get_pixel(u as u32, v as u32).0
}

#[track_caller]
fn quase(a: [u8; 3], b: [u8; 3]) {
    let longe = a.iter().zip(b).map(|(a, b)| a.abs_diff(b)).max();
    assert!(longe < Some(6), "{a:?} e {b:?}");
}

#[test]
fn a_cor_vem_do_outro_lado_so_na_area() {
    let c = com_textura(false);
    let area = vertices(&c, |p| p.distance(DVec3::new(-7.5, -11.0, 21.0)) < 6.0);
    let d = fazer_em(&c, "copiar_cor", &json!({"plano_x": 0}), &area).unwrap();
    quase(em(&c, -7.5, 21.0), DE_CA);
    quase(em(&d, -7.5, 21.0), DE_LA);
    // Fora da área, e do lado de onde veio, tudo como estava.
    for (x, z) in [(-7.5, 6.0), (7.5, 21.0), (7.5, 6.0), (-1.0, 27.0)] {
        assert_eq!(em(&c, x, z), em(&d, x, z), "{x} {z}");
    }
    assert_eq!(c.objetos, d.objetos);

    recusou(
        fazer(&c, "copiar_cor", &json!({"plano_x": 0})),
        "diga a área que vai receber a cor",
    );
    recusou(
        fazer_em(
            &c,
            "copiar_cor",
            &json!({"plano_x": 0, "arquivo": "x"}),
            &area,
        ),
        "um só",
    );
    recusou(
        fazer_em(
            &c,
            "copiar_cor",
            &json!({"plano_x": 40, "max_mm": 1}),
            &area,
        ),
        "não achei de onde trazer a cor",
    );
}

#[test]
fn textura_dividida_com_outra_parte_e_recusada() {
    // A frente e as costas usam o mesmo pedaço da imagem.
    let c = com_textura(true);
    let area = vertices(&c, |p| p.distance(DVec3::new(-7.5, -11.0, 21.0)) < 6.0);
    recusou(
        fazer_em(&c, "copiar_cor", &json!({"plano_x": 0}), &area),
        "é a mesma de outra parte da figura",
    );
}

#[test]
fn sem_textura_vai_o_material_ou_a_cor_do_vertice() {
    let mut c = Cena::de("Bola", formas::esfera([0.0, 0.0, 15.0], 15.0, 3));
    pintar(&mut c, &[AZUL, VERMELHO], &|p| u16::from(p.x < 0.0));
    let area = vertices(&c, |p| p.x < -5.0);
    let d = fazer_em(&c, "copiar_cor", &json!({"plano_x": 0}), &area).unwrap();
    let m = &d.objetos[0].malha;
    for f in 0..m.triangulos.len() {
        let x = m.cantos(f).map(|p| p[0]);
        if x.iter().all(|x| *x < -5.0) {
            assert_eq!(m.material[f], 0, "{x:?}");
        } else if x.iter().all(|x| *x > -5.0) {
            assert_eq!(m.material[f], c.objetos[0].malha.material[f], "{x:?}");
        }
    }

    let mut c = Cena::de("Bola", formas::esfera([0.0, 0.0, 15.0], 15.0, 3));
    let m = &mut c.objetos[0].malha;
    let cor = |p: &[f32; 3]| {
        let [r, g, b] = if p[0] < 0.0 { DE_CA } else { DE_LA };
        [r, g, b, 255]
    };
    m.cor = m.posicoes.iter().map(cor).collect();
    let d = fazer_em(&c, "copiar_cor", &json!({"plano_x": 0}), &area).unwrap();
    let m = &d.objetos[0].malha;
    for (p, cor) in m.posicoes.iter().zip(&m.cor) {
        // A borda da área é dos dois lados, e fica como estava.
        if (-8.0..=-5.0).contains(&p[0]) {
            continue;
        }
        let certa = if (-5.0..0.0).contains(&p[0]) {
            DE_CA
        } else {
            DE_LA
        };
        quase([cor[0], cor[1], cor[2]], certa);
        assert_eq!(cor[3], 255);
    }
}

#[test]
fn a_forma_e_a_cor_vem_de_outro_arquivo() {
    let pasta = Pasta::nova("copiar-arquivo");
    let mut antiga = Cena::de("Bola", formas::esfera([0.0, 0.0, 15.0], 15.0, 4));
    pintar(&mut antiga, &[VERMELHO], &|_| 0);
    let arquivo = pasta.0.join("v01.mixer");
    arquivos::gravar(&antiga, &arquivo).unwrap();

    let mut agora = antiga.clone();
    pintar(&mut agora, &[AZUL], &|_| 0);
    let alto = |c: &Cena, x: f32| {
        let l = c.objetos[0].malha.posicoes.iter();
        l.filter(|p| p[0] * x > 0.0)
            .map(|p| p[2])
            .fold(0.0, f32::max)
    };
    // Os dois lados mudaram: um calombo em cada.
    for p in &mut agora.objetos[0].malha.posicoes {
        let d = (p[0].abs() - 8.0).hypot(p[1]);
        if p[2] > 15.0 {
            p[2] += 6.0 * (1.0 - d / 5.0).max(0.0);
        }
    }
    let direita = vertices(&agora, |p| p.x < -0.5 && p.z > 14.0);
    let pedido = json!({"arquivo": arquivo.to_str().unwrap(), "max_mm": 8.0});
    let d = fazer_em(&agora, "copiar_superficie", &pedido, &direita).unwrap();
    assert!((alto(&d, -1.0) - alto(&antiga, -1.0)).abs() < 0.05);
    assert_eq!(alto(&d, 1.0), alto(&agora, 1.0));

    // A cor de lá entra como material novo, e só na área.
    let d = fazer_em(&d, "copiar_cor", &pedido, &direita).unwrap();
    assert_eq!(d.materiais.len(), 2);
    assert_eq!(d.materiais[1].cor, VERMELHO);
    let m = &d.objetos[0].malha;
    assert!((0..m.triangulos.len()).all(|f| {
        let c = m.cantos(f);
        let dentro = c.iter().all(|p| p[0] < -0.5 && p[2] > 14.0);
        !dentro || m.material[f] == 1
    }));

    recusou(
        fazer(&agora, "copiar_superficie", &pedido),
        "diga a área que vai ficar como no outro arquivo",
    );
    let pouco = json!({"arquivo": arquivo.to_str().unwrap(), "max_mm": 0.5});
    recusou(
        fazer_em(&agora, "copiar_superficie", &pouco, &direita),
        "a mesma área no outro arquivo é diferente demais",
    );
}
