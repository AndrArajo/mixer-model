//! O volume em grade e a volta para malha, refazer a malha inteira e reduzir triângulos.

use crate::{
    comum::boneco_pintado,
    oficina::{abertos, faces, fazer, fazer_em, recusas, ruins},
};
use glam::DVec3;
use motor::{
    Arvore, Cena, Malha,
    campo::{BLOCOS_MAX, Campo, Faixa},
    defeitos::{Cascas, cruzamentos},
    formas, prontas,
};
use serde_json::json;
use std::collections::HashSet;

fn volume(m: &Malha, passo: f64, alcance: f64) -> Campo {
    let faixa = Faixa {
        passo,
        alcance,
        caixa: None,
        blocos: BLOCOS_MAX,
    };
    Campo::novo(&Arvore::nova(m), faixa).unwrap()
}

#[track_caller]
fn fechada(m: &Malha) {
    assert_eq!((abertos(m), ruins(m)), (0, 0));
    let c = cruzamentos(&Arvore::nova(m));
    assert!(c.is_empty(), "{} faces se cruzam", c.len());
}

/// Quanto o ponto de `a` mais longe de `b` está longe.
fn longe(a: &Malha, b: &Malha) -> f64 {
    let b = Arvore::nova(b);
    let l = a.posicoes.iter().map(|p| {
        let p = DVec3::from(p.map(f64::from));
        b.mais_perto(p, 1000.0).unwrap().distancia
    });
    l.fold(0.0, f64::max)
}

#[test]
fn o_volume_volta_na_mesma_forma() {
    let bola = formas::esfera([3.0, -2.0, 5.0], 5.0, 4);
    let c = volume(&bola, 0.25, 0.6);
    let m = c.superficie(0.0);
    fechada(&m);
    assert!(longe(&m, &bola) < 0.02 && longe(&bola, &m) < 0.03);
    assert!((m.medir().volume - bola.medir().volume).abs() < 2.0);
    // Para fora e para dentro, na distância pedida.
    for nivel in [-0.1, 0.1] {
        let n = c.superficie(nivel);
        fechada(&n);
        let raio =
            |p: &[f32; 3]| DVec3::from(p.map(f64::from)).distance(DVec3::new(3.0, -2.0, 5.0));
        let l: Vec<f64> = n.posicoes.iter().map(raio).collect();
        let meio = l.iter().sum::<f64>() / l.len() as f64;
        assert!((meio - 5.0 - nivel).abs() < 0.02, "{nivel}: {meio}");
    }
}

#[test]
fn o_volume_so_guarda_o_que_esta_perto_da_superficie() {
    let cheio = |lado: f64| volume(&formas::cubo(lado), 0.5, 1.0).blocos() as f64;
    let (a, b) = (cheio(20.0), cheio(40.0));
    // O dobro do lado é quatro vezes a superfície, e não oito vezes o volume.
    assert!((3.0..5.0).contains(&(b / a)), "{a} e {b}");
    let faixa = Faixa {
        passo: 0.01,
        alcance: 0.02,
        caixa: None,
        blocos: BLOCOS_MAX,
    };
    let c = formas::cubo(200.0);
    let e = Campo::novo(&Arvore::nova(&c), faixa).err().unwrap();
    assert!(e.contains("não cabe na memória"), "{e}");
}

#[test]
fn paredes_no_mesmo_quadradinho_nao_se_colam() {
    // Duas caixas a 0,1 mm uma da outra, com quadradinho de 0,5, giradas no lugar pior.
    for passo in [0.5, 0.37, 0.61] {
        let mut b = formas::cubo(6.0);
        b.posicoes.iter_mut().for_each(|p| p[0] += 6.1);
        let m = formas::juntar(&[formas::cubo(6.0), b]);
        fechada_por_lado(&volume(&m, passo, passo * 2.5).superficie(0.0));
    }
    // Malha torta, com cantos trocados em muitas faces da grade.
    let m = formas::malha_irregular();
    fechada_por_lado(&volume(&m, 1.3, 3.0).superficie(0.0));
    let xadrez = crate::comum::blocos([0, 0, 0], [3, 3, 3], &|p| (p[0] + p[1] + p[2]) % 2 == 0);
    for passo in [0.45, 0.8, 0.9] {
        fechada_por_lado(&volume(&xadrez, passo, passo * 2.5).superficie(0.0));
    }
}

/// Cada aresta com duas faces, viradas para o mesmo lado.
#[track_caller]
fn fechada_por_lado(m: &Malha) {
    assert!(!m.triangulos.is_empty());
    assert_eq!((abertos(m), ruins(m)), (0, 0));
}

#[test]
fn a_caixa_corta_o_volume_e_deixa_aberto() {
    let faixa = Faixa {
        passo: 0.5,
        alcance: 1.0,
        caixa: Some((DVec3::new(-20.0, -20.0, 5.0), DVec3::splat(20.0))),
        blocos: BLOCOS_MAX,
    };
    let c = formas::cubo(10.0);
    let m = Campo::novo(&Arvore::nova(&c), faixa)
        .unwrap()
        .superficie(0.0);
    assert!(abertos(&m) > 0 && ruins(&m) == 0);
    assert!(m.medir().minimo[2] > 0.5);
}

#[test]
fn remesh_funde_as_cascas_e_leva_a_pintura() {
    let c = Cena::de("bolas", formas::duas_esferas());
    let n = fazer(&c, "remesh_voxel", &json!({"voxel_mm": 0.4})).unwrap();
    let m = &n.objetos[0].malha;
    fechada(m);
    assert_eq!(Cascas::nova(&Arvore::nova(m)).lista.len(), 1);
    assert!(longe(m, &c.objetos[0].malha) < 0.1);

    let c = boneco_pintado();
    let n = fazer(&c, "remesh_voxel", &json!({"voxel_mm": 0.5})).unwrap();
    let (a, b) = (&c.objetos[0].malha, &n.objetos[0].malha);
    assert_eq!((abertos(b), ruins(b)), (0, 0));
    assert_eq!(b.material.len(), b.triangulos.len());
    let usa = |m: &Malha| {
        m.material
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
    };
    assert_eq!(usa(a), usa(b));
}

#[test]
fn remesh_recusa_furo_grande_e_parede_que_sumiria() {
    let furada = Cena::de("peça", formas::malha_furada());
    recusas(
        &furada,
        &[(
            "remesh_voxel",
            json!({"voxel_mm": 0.1}),
            "peça: há um furo de",
        )],
    );
    let mut chapa = formas::cubo(10.0);
    let mut fina = formas::chapa_fina(0.2);
    fina.posicoes.iter_mut().for_each(|p| p[0] += 40.0);
    chapa = formas::juntar(&[chapa, fina]);
    let c = Cena::de("chapa", chapa);
    recusas(
        &c,
        &[
            (
                "remesh_voxel",
                json!({"voxel_mm": 1.0}),
                "mais fina que o voxel",
            ),
            ("remesh_voxel", json!({"voxel_mm": 0.01}), "0.05"),
        ],
    );
    // Quem aceita a perda por escrito fica com o resto, fechado.
    let p = json!({"voxel_mm": 1.0, "pode_sumir_mm2": 10000});
    let n = fazer(&c, "remesh_voxel", &p).unwrap();
    fechada(&n.objetos[0].malha);
    // Fino demais para a memória: recusa antes de tentar.
    recusas(
        &Cena::de("cubo", formas::cubo(100.0)),
        &[(
            "remesh_voxel",
            json!({"voxel_mm": 0.05}),
            "não cabe na memória",
        )],
    );
}

#[test]
fn decimar_reduz_sem_abrir_nem_sair_do_lugar() {
    let c = Cena::de("bola", formas::esfera([0.0, 0.0, 10.0], 10.0, 5));
    let antes = c.objetos[0].malha.triangulos.len();
    let n = fazer(&c, "decimar", &json!({"razao": 0.25, "erro_max_mm": 0.1})).unwrap();
    let m = &n.objetos[0].malha;
    fechada(m);
    assert!(m.triangulos.len() <= antes * 28 / 100);
    assert!(longe(&c.objetos[0].malha, m) < 0.1);
    // Num cubo cortado em quadradinhos, só os cantos fazem falta.
    let c = Cena::de("cubo", formas::cubo(10.0));
    let c = fazer(&c, "subdividir", &json!({"vezes": 3})).unwrap();
    let n = fazer(
        &c,
        "decimar",
        &json!({"alvo_tris": 12, "erro_max_mm": 0.001}),
    )
    .unwrap();
    assert_eq!(n.objetos[0].malha.triangulos.len(), 12);
    assert!((n.objetos[0].malha.medir().volume - 1000.0).abs() < 1e-3);
}

/// Um vértice repetido no meio de cada aresta dada: as duas faces dali ficam com dois cantos
/// no mesmo lugar, como nas figuras de verdade.
#[test]
fn decimar_poupa_as_faces_sem_area() {
    let mut m = formas::esfera([0.0, 0.0, 10.0], 10.0, 4);
    let eram = m.triangulos.len();
    for f in (0..eram).step_by(97) {
        let [u, v, _] = m.triangulos[f];
        let Some(g) = (0..eram).find(|&g| {
            let t = m.triangulos[g];
            (0..3).any(|k| t[k] == v && t[(k + 1) % 3] == u)
        }) else {
            continue;
        };
        let w = m.posicoes.len() as u32;
        m.posicoes.push(m.posicoes[v as usize]);
        for h in [f, g] {
            let t = m.triangulos[h];
            let k = (0..3)
                .find(|&k| [u, v].contains(&t[k]) && [u, v].contains(&t[(k + 1) % 3]))
                .unwrap();
            let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
            m.triangulos[h] = [a, w, c];
            m.triangulos.push([w, b, c]);
        }
    }
    assert!(m.triangulos.len() > eram + 50);
    assert_eq!((abertos(&m), ruins(&m)), (0, 0));
    let c = Cena::de("bola", m);
    let n = fazer(&c, "decimar", &json!({"razao": 0.5, "erro_max_mm": 0.2})).unwrap();
    let m = &n.objetos[0].malha;
    assert_eq!((abertos(m), ruins(m)), (0, 0));
    assert!(m.triangulos.len() < eram * 6 / 10, "{}", m.triangulos.len());
    assert!(longe(&c.objetos[0].malha, m) < 0.2);
}

/// Duas cascas a 0,1 mm uma da outra, e um erro permitido maior do que isso: sem conferir,
/// uma passaria para dentro da outra. E uma chapa fina, que o corte juntaria numa folha só.
#[test]
fn decimar_nao_junta_nem_atravessa_paredes_vizinhas() {
    let fora = formas::esfera([0.0, 0.0, 10.0], 10.0, 4);
    let mut dentro = formas::esfera([0.0, 0.0, 10.0], 9.9, 5);
    dentro.triangulos.iter_mut().for_each(|t| t.swap(1, 2));
    let c = Cena::de("oca", formas::juntar(&[fora, dentro]));
    let eram = c.objetos[0].malha.triangulos.len();
    fechada(&c.objetos[0].malha);
    let n = fazer(&c, "decimar", &json!({"razao": 0.6, "erro_max_mm": 0.3})).unwrap();
    let m = &n.objetos[0].malha;
    fechada(m);
    assert!(
        m.triangulos.len() < eram * 7 / 10,
        "{} de {eram}",
        m.triangulos.len()
    );

    // Tão perto que o corte faria uma passar pela outra: ali os triângulos ficam como estão,
    // e quem pede menos do que cabe é avisado de até onde dá.
    let bola = |raio: f64| formas::esfera([0.0, 0.0, 10.0], raio, 4);
    let mut dentro = bola(9.95);
    dentro.triangulos.iter_mut().for_each(|t| t.swap(1, 2));
    let c = Cena::de("oca", formas::juntar(&[bola(10.0), dentro]));
    fechada(&c.objetos[0].malha);
    let pedido = |razao: f64| json!({"razao": razao, "erro_max_mm": 0.3});
    recusas(
        &c,
        &[("decimar", pedido(0.05), "com até 0.3 mm de erro ficam")],
    );
    let n = fazer(&c, "decimar", &pedido(0.85)).unwrap();
    fechada(&n.objetos[0].malha);

    let mut chapa = formas::cubo(10.0);
    chapa.posicoes.iter_mut().for_each(|p| p[2] *= 0.005);
    let c = fazer(
        &Cena::de("chapa", chapa),
        "subdividir",
        &json!({"vezes": 4}),
    )
    .unwrap();
    let n = fazer(&c, "decimar", &json!({"razao": 0.2, "erro_max_mm": 0.2})).unwrap();
    fechada(&n.objetos[0].malha);
}

/// Uma bola áspera de 20 mil triângulos, com a textura enrolada e dois materiais: cada vértice
/// está até 0,1 mm fora do lugar. Há ponto ruim em todo canto, e prender um deles muda a conta
/// de todos os outros.
fn aspera() -> Cena {
    let mut m = formas::esfera([0.0, 0.0, 10.0], 10.0, 5);
    let mut sorte = 1_u32;
    for p in &mut m.posicoes {
        sorte = sorte.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let fora = 1.0 + ((sorte >> 8) as f32 / (1 << 24) as f32 - 0.5) * 0.02;
        *p = [p[0] * fora, p[1] * fora, 10.0 + (p[2] - 10.0) * fora];
    }
    m.uv = (m.triangulos.iter())
        .map(|t| {
            let p = t.map(|v| m.posicoes[v as usize]);
            let a = p.map(|p| p[0].atan2(p[1]) / std::f32::consts::TAU + 0.5);
            // Na volta completa, o fim da textura é 1 e não 0.
            let vira = a.iter().any(|a| *a > 0.75);
            [0, 1, 2].map(|k| [a[k] + f32::from(vira && a[k] < 0.25), p[k][2] / 20.0])
        })
        .collect();
    m.material = (m.triangulos.iter())
        .map(|t| u16::from(t.iter().all(|&v| m.posicoes[v as usize][2] > 10.0)))
        .collect();
    let mut c = Cena::de("bola", m);
    c.materiais = vec![motor::Material::novo("a"), motor::Material::novo("b")];
    c
}

/// Cada canto da malha: o lugar, a textura e o material.
fn cantos(m: &Malha) -> HashSet<([u32; 3], [u32; 2], u16)> {
    let l = m.triangulos.iter().zip(&m.uv).zip(&m.material);
    l.flat_map(|((t, uv), mat)| {
        [0, 1, 2].map(|k| {
            let p = m.posicoes[t[k] as usize];
            (p.map(f32::to_bits), uv[k].map(f32::to_bits), *mat)
        })
    })
    .collect()
}

/// Um ponto ruim devolve só a mancha dele, e o resto da redução fica. Quando tudo era refeito
/// a cada ponto ruim, com 0,4 esta bola voltava inteira, com os mesmos 20480 triângulos.
#[test]
fn decimar_nao_perde_tudo_por_um_ponto_ruim() {
    let c = aspera();
    let antes = &c.objetos[0].malha;
    let eram = antes.triangulos.len();
    let velhos = cantos(antes);
    for razao in [0.5, 0.4] {
        let n = fazer(&c, "decimar", &json!({"razao": razao, "erro_max_mm": 0.1})).unwrap();
        let m = &n.objetos[0].malha;
        fechada(m);
        let ficou = m.triangulos.len() as f64 / eram as f64;
        assert!(ficou <= razao + 1e-3 && ficou > razao * 0.95, "{ficou}");
        assert!(longe(antes, m) <= 0.1);
        // A costura não rasga: nenhum canto ganha textura ou material que não era dele.
        assert!(cantos(m).is_subset(&velhos));
        // Nem atravessa a costura de ponta a ponta. Nos polos a textura gira toda em volta de um
        // ponto, e lá isso não diz nada.
        let largo = |uv: &&[[f32; 2]; 3]| {
            let k = [0, 1, 2].map(|k| (uv[k][0] - uv[(k + 1) % 3][0]).abs());
            uv.iter().all(|p| (0.1..0.9).contains(&p[1])) && k.iter().any(|x| *x > 0.5)
        };
        assert_eq!(m.uv.iter().find(largo), None);
    }
}

/// Pedindo mais do que o erro deixa, a recusa diz até onde deu, e o erro maior resolve.
#[test]
fn decimar_diz_ate_onde_o_erro_deixa() {
    let c = aspera();
    let pedido = |erro: f64| json!({"razao": 0.1, "erro_max_mm": erro});
    let e = fazer(&c, "decimar", &pedido(0.05)).unwrap_err();
    let ficam = e.split("ficam ").nth(1).and_then(|e| e.split(' ').next());
    let ficam: usize = ficam.unwrap().parse().unwrap();
    assert!((2048 * 2..20480 * 8 / 10).contains(&ficam), "{e}");
    let n = fazer(&c, "decimar", &pedido(0.3)).unwrap();
    fechada(&n.objetos[0].malha);
    assert!(longe(&c.objetos[0].malha, &n.objetos[0].malha) <= 0.3);
}

#[test]
fn decimar_sai_igual_com_qualquer_numero_de_nucleos() {
    let c = aspera();
    let rodar = |n: usize| {
        let p = rayon::ThreadPoolBuilder::new().num_threads(n).build();
        let pedido = json!({"razao": 0.3, "erro_max_mm": 0.1});
        p.unwrap()
            .install(|| fazer(&c, "decimar", &pedido).unwrap())
    };
    assert_eq!(rodar(1), rodar(4));
}

#[test]
fn decimar_respeita_a_costura_e_a_area() {
    // Um tubo com textura enrolada: há uma costura, e dois materiais em xadrez.
    let mut m = prontas::cone(5.0, 5.0, 20.0, 96);
    let (cima, lado) = (|p: [f32; 3]| p[2] > 19.9, |p: [f32; 3]| p[2]);
    m.uv = (m.triangulos.iter())
        .map(|t| {
            let p = t.map(|v| m.posicoes[v as usize]);
            let a = p.map(|p| (p[0].atan2(p[1]) / std::f32::consts::TAU + 0.5).fract());
            // Na volta completa, o fim da textura é 1 e não 0.
            let vira = a.iter().any(|a| *a > 0.9);
            let u = a.map(|a| if vira && a < 0.1 { 1.0 } else { a });
            [0, 1, 2].map(|k| [u[k], lado(p[k]) / 20.0])
        })
        .collect();
    m.material = (m.triangulos.iter())
        .map(|t| u16::from(t.iter().all(|&v| cima(m.posicoes[v as usize]))))
        .collect();
    let mut c = Cena::de("tubo", m);
    c.materiais = vec![motor::Material::novo("a"), motor::Material::novo("b")];
    let n = fazer(&c, "decimar", &json!({"razao": 0.5, "erro_max_mm": 0.3})).unwrap();
    let m = &n.objetos[0].malha;
    assert_eq!((abertos(m), ruins(m)), (0, 0));
    for ((t, uv), mat) in m.triangulos.iter().zip(&m.uv).zip(&m.material) {
        let p = t.map(|v| m.posicoes[v as usize]);
        // Nenhum triângulo do lado atravessa a costura de ponta a ponta.
        let u = uv.map(|u| u[0]);
        let largo = u
            .iter()
            .fold(0.0_f32, |s, a| u.iter().fold(s, |s, b| s.max(a - b)));
        let chato = p.iter().all(|q| q[2] == p[0][2]);
        assert!(chato || largo < 0.2, "{uv:?}");
        assert_eq!(*mat, u16::from(p.iter().all(|p| cima(*p))));
    }

    let c = Cena::de("bola", formas::esfera([0.0, 0.0, 10.0], 10.0, 5));
    let onde = faces(&c, |p| p.z > 12.0);
    let n = fazer_em(
        &c,
        "decimar",
        &json!({"razao": 0.3, "erro_max_mm": 0.2}),
        &onde,
    )
    .unwrap();
    let (a, b) = (&c.objetos[0].malha, &n.objetos[0].malha);
    fechada(b);
    let baixo = |m: &Malha| {
        m.posicoes
            .iter()
            .filter(|p| p[2] < 11.5)
            .copied()
            .collect::<Vec<_>>()
    };
    assert_eq!(baixo(a), baixo(b));
    assert!(b.triangulos.len() < a.triangulos.len());
}

#[test]
fn decimar_recusa_o_que_estragaria() {
    let c = Cena::de("bola", formas::esfera([0.0, 0.0, 10.0], 10.0, 4));
    recusas(
        &c,
        &[
            (
                "decimar",
                json!({"razao": 0.01, "erro_max_mm": 0.001}),
                "Aumente erro_max_mm",
            ),
            ("decimar", json!({}), "alvo_tris ou razao"),
            (
                "decimar",
                json!({"razao": 0.5, "alvo_tris": 50}),
                "alvo_tris ou razao",
            ),
            (
                "decimar",
                json!({"alvo_tris": 90_000_000}),
                "não há o que reduzir",
            ),
        ],
    );
}
