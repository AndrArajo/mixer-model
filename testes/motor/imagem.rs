//! Etapa 2: imagem, corte, mapas da vista e o caminho do ponto da imagem até a figura.

use glam::DVec3;
use motor::{
    Arvore, Camera, Cena, Corte, Imagem, Malha, Material, VISTAS,
    desenho::{Desenhista, Pedido, Pintura, Referencia},
    formas::{cubo, esfera, juntar},
    mapas::gravar_mapas,
    olhar::{Visto, angulo, olhar},
    tela::{Tela, montar},
};
use std::path::PathBuf;

fn pasta(nome: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("mixer-{}-{nome}", std::process::id()));
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn bola() -> Cena {
    Cena::de("Bola", esfera([0.0, 0.0, 10.0], 10.0, 5))
}

fn camera(vista: &str, cena: &Cena) -> Camera {
    let mut c = Camera::da_vista(vista, DVec3::ZERO).unwrap();
    c.enquadrar(cena, 200, 160, None);
    c
}

fn desenhar(cena: &Cena, c: &Camera, p: &Pedido) -> Tela {
    Desenhista::novo(cena, p)
        .unwrap()
        .desenhar(c, p, "bola.mixer")
        .unwrap()
}

fn sem_grade() -> Pedido {
    Pedido {
        grade: false,
        ..Pedido::default()
    }
}

fn olhar_em(cena: &Cena, c: &Camera, corte: Option<&Corte>, p: [f64; 2]) -> Option<Visto> {
    let a: Vec<Arvore> = cena
        .objetos
        .iter()
        .map(|o| Arvore::nova(&o.malha))
        .collect();
    olhar(cena, &a, c, corte, p)
}

#[test]
fn camera_vai_e_volta() {
    let cena = bola();
    for (vista, ..) in VISTAS {
        for graus in [None, Some(35.0)] {
            let mut c = Camera::da_vista(vista, DVec3::ZERO).unwrap();
            c.enquadrar(&cena, 300, 200, graus);
            for p in [[1.0, 2.0, 3.0], [-4.0, 0.5, 15.0], [0.0, 0.0, 10.0]] {
                let p = DVec3::from(p);
                let q = c.projetar(p).unwrap();
                assert!(c.ponto(q.x, q.y, q.z).distance(p) < 1e-9, "{vista}");
                let (o, d) = c.raio(q.x, q.y);
                assert!(
                    (p - o).cross(d).length() < 1e-6,
                    "{vista}: o raio passa no ponto"
                );
            }
            // A bola inteira cabe e ocupa quase toda a altura.
            let alturas: Vec<f64> = cena.objetos[0]
                .malha
                .posicoes
                .iter()
                .map(|p| c.projetar(DVec3::from(p.map(f64::from))).unwrap().y)
                .collect();
            let (a, b) = alturas
                .iter()
                .fold((1e9_f64, -1e9_f64), |(a, b), y| (a.min(*y), b.max(*y)));
            assert!(
                a > 0.0 && b < 200.0 && b - a > 170.0,
                "{vista} {graus:?}: {a} a {b}"
            );
        }
    }
    assert!(
        Camera::da_vista("lado", DVec3::ZERO)
            .unwrap_err()
            .contains("tq_esq")
    );
}

#[test]
fn o_lado_da_figura_aparece_do_lado_certo() {
    // De frente para a figura, a direita dela fica à esquerda na imagem.
    let c = Camera::da_vista("frente", DVec3::ZERO).unwrap();
    assert!(c.projetar(-DVec3::X).unwrap().x < c.projetar(DVec3::X).unwrap().x);
    let c = Camera::da_vista("costas", DVec3::ZERO).unwrap();
    assert!(c.projetar(-DVec3::X).unwrap().x > c.projetar(DVec3::X).unwrap().x);
    // Quem está na frente (-Y) tem profundidade menor na vista de frente.
    let c = Camera::da_vista("frente", DVec3::ZERO).unwrap();
    assert!(c.projetar(-DVec3::Y).unwrap().z < c.projetar(DVec3::Y).unwrap().z);
}

#[test]
fn a_silhueta_tem_a_area_certa() {
    let cena = bola();
    for vista in ["frente", "topo", "tq_dir"] {
        let c = camera(vista, &cena);
        let t = desenhar(&cena, &c, &sem_grade());
        let fundo = t.pontos[0];
        let n = t.pontos.iter().filter(|p| **p != fundo).count();
        let area = n as f64 * c.mm_por_ponto.powi(2);
        let certa = std::f64::consts::PI * 100.0;
        assert!(
            (area / certa - 1.0).abs() < 0.03,
            "{vista}: {area} e não {certa}"
        );
    }
}

#[test]
fn sombra_e_contorno_aparecem() {
    // Uma bola em cima de uma placa: embaixo dela fica mais escuro.
    let mut placa = cubo(40.0);
    placa.posicoes.iter_mut().for_each(|p| p[2] *= 0.05);
    let cena = Cena::de("a", juntar(&[placa, esfera([0.0, 0.0, 9.0], 6.0, 4)]));
    let c = camera("topo", &cena);
    let t = desenhar(&cena, &c, &sem_grade());
    let claro = |x: f64, y: f64| {
        let q = c.projetar(DVec3::new(x, y, 2.0)).unwrap();
        i32::from(t.pontos[q.y as usize * t.largura + q.x as usize][0])
    };
    // A luz vem de cima à esquerda na imagem: a sombra cai do outro lado.
    assert!(
        claro(8.0, -9.0) + 40 < claro(-15.0, 15.0),
        "{} {}",
        claro(8.0, -9.0),
        claro(-15.0, 15.0)
    );
    // O traço tem meio ponto de largura: escurece só o primeiro ponto da borda.
    let linha = &t.pontos[t.altura / 2 * t.largura..][..t.largura];
    let i = linha.iter().position(|p| p[0] < 180).unwrap();
    let [fora, borda, dentro] = [i - 1, i, i + 2].map(|x| linha[x][0]);
    assert!(
        borda + 50 < fora && borda + 50 < dentro,
        "{fora} {borda} {dentro}"
    );
}

#[test]
fn o_ponto_da_imagem_cai_no_lugar_certo() {
    let cena = bola();
    for vista in ["frente", "esquerda", "tq_costas_dir", "baixo"] {
        let c = camera(vista, &cena);
        let Some(Visto::Superficie { peca: 0, batida }) = olhar_em(&cena, &c, None, [120.0, 70.0])
        else {
            panic!("{vista}: devia acertar a bola");
        };
        // Está na bola, do lado de cá, e volta para o mesmo ponto da imagem.
        let r = batida.ponto.distance(DVec3::Z * 10.0);
        assert!((r - 10.0).abs() < 0.03, "{vista}: {r}");
        assert!(batida.normal.dot(c.frente.into()) < 0.0);
        let q = c.projetar(batida.ponto).unwrap();
        assert!((q.x - 120.0).abs() < 1e-6 && (q.y - 70.0).abs() < 1e-6);
        assert_eq!(olhar_em(&cena, &c, None, [2.0, 2.0]), None);
    }
}

#[test]
fn corte_abre_a_figura_e_mostra_o_miolo() {
    let oca = {
        let mut dentro = esfera([0.0, 0.0, 10.0], 6.0, 5);
        dentro.triangulos.iter_mut().for_each(|t| t.swap(1, 2));
        Cena::de("Oca", juntar(&[esfera([0.0, 0.0, 10.0], 10.0, 5), dentro]))
    };
    let c = camera("frente", &oca);
    // Some a metade da frente (-Y).
    let corte = Corte {
        ponto: [0.0; 3],
        normal: [0.0, -1.0, 0.0],
    };
    let t = desenhar(
        &oca,
        &c,
        &Pedido {
            corte: Some(corte),
            ..sem_grade()
        },
    );
    let miolo = t
        .pontos
        .iter()
        .filter(|p| p[0] > p[2].saturating_add(60))
        .count();
    let area = miolo as f64 * c.mm_por_ponto.powi(2);
    let certa = std::f64::consts::PI * (100.0 - 36.0);
    assert!(
        (area / certa - 1.0).abs() < 0.08,
        "anel do corte: {area} e não {certa}"
    );
    // O meio é vazio e mostra o fundo da bola de dentro; o anel é miolo.
    let em = |x: f64| {
        let q = c.projetar(DVec3::new(x, 0.0, 10.0)).unwrap();
        olhar_em(&oca, &c, Some(&corte), [q.x, q.y]).unwrap()
    };
    let Visto::Superficie { batida, .. } = em(0.0) else {
        panic!("vazio")
    };
    assert!((batida.ponto.y - 6.0).abs() < 0.03, "{batida:?}");
    let Visto::Miolo { ponto, .. } = em(8.0) else {
        panic!("miolo")
    };
    assert!(ponto.distance(DVec3::new(8.0, 0.0, 10.0)) < 1e-6);
}

#[test]
fn bola_solta_dentro_do_miolo_nao_fura_o_corte() {
    let cena = Cena::de(
        "a",
        juntar(&[esfera([0.0; 3], 10.0, 4), esfera([0.0, 4.0, 0.0], 3.0, 3)]),
    );
    let c = camera("frente", &cena);
    let corte = Corte {
        ponto: [0.0; 3],
        normal: [0.0, -1.0, 0.0],
    };
    let t = desenhar(
        &cena,
        &c,
        &Pedido {
            corte: Some(corte),
            ..sem_grade()
        },
    );
    let q = c.projetar(DVec3::ZERO).unwrap();
    let p = t.pontos[q.y as usize * t.largura + q.x as usize];
    assert!(
        p[0] > p[2].saturating_add(60),
        "o meio também é miolo: {p:?}"
    );
}

/// Placa em pé, virada para a frente, com UV no quadrado inteiro.
fn quadro(dados: Vec<u8>) -> Cena {
    let mut c = Cena::de(
        "Quadro",
        Malha {
            posicoes: vec![
                [-5.0, 0.0, 0.0],
                [5.0, 0.0, 0.0],
                [5.0, 0.0, 10.0],
                [-5.0, 0.0, 10.0],
            ],
            triangulos: vec![[0, 1, 2], [0, 2, 3]],
            uv: vec![
                [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
                [[0.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            ],
            ..Malha::default()
        },
    );
    c.imagens = vec![Imagem {
        nome: "cor".into(),
        dados,
    }];
    c.materiais = vec![Material {
        imagem: Some(0),
        ..Material::novo("cor")
    }];
    c
}

#[test]
fn a_textura_fica_no_lugar_e_sem_chiado() {
    let arquivo = pasta("textura").join("cor.png");
    // Metade de cima vermelha, de baixo xadrez fino preto e branco.
    let mut img = Tela::nova(1024, 1024, [200, 20, 20]);
    for y in 512..1024 {
        for x in 0..1024 {
            img.pontos[y * 1024 + x] = if (x + y) % 2 == 0 { [255; 3] } else { [0; 3] };
        }
    }
    img.gravar(&arquivo).unwrap();
    let cena = quadro(std::fs::read(&arquivo).unwrap());
    let c = camera("frente", &cena);
    let t = desenhar(
        &cena,
        &c,
        &Pedido {
            pintura: Pintura::Textura,
            ..sem_grade()
        },
    );
    let em = |z: f64| {
        let q = c.projetar(DVec3::new(1.0, 0.0, z)).unwrap();
        t.pontos[q.y as usize * t.largura + q.x as usize].map(i32::from)
    };
    let cima = em(7.5);
    assert!(cima[0] > 120 && cima[1] < 40, "vermelho em cima: {cima:?}");
    // De longe o xadrez vira cinza, igual em pontos vizinhos.
    let (a, b) = (em(2.5), em(2.0));
    assert!(
        (a[0] - a[2]).abs() < 4 && (60..200).contains(&a[0]),
        "{a:?}"
    );
    assert!((a[0] - b[0]).abs() < 6, "{a:?} {b:?}");
}

#[test]
fn arame_mapa_e_referencia() {
    let cena = Cena::de("Bola", esfera([0.0; 3], 10.0, 2));
    let c = camera("frente", &cena);
    let escuros = |t: &Tela| t.pontos.iter().filter(|p| p[0] < 110).count();
    let liso = desenhar(&cena, &c, &sem_grade());
    let arame = desenhar(
        &cena,
        &c,
        &Pedido {
            arame: true,
            ..sem_grade()
        },
    );
    assert!(escuros(&arame) > escuros(&liso) + 500);

    let azul = vec![vec![[20, 40, 220]; cena.objetos[0].malha.posicoes.len()]];
    let mapa = desenhar(
        &cena,
        &c,
        &Pedido {
            pintura: Pintura::Mapa(azul),
            ..sem_grade()
        },
    );
    let meio = mapa.altura / 2 * mapa.largura + mapa.largura / 2;
    assert!(mapa.pontos[meio][2] > 130 && mapa.pontos[meio][0] < 60);

    let r = Referencia {
        imagem: Tela::nova(100, 50, [0, 200, 0]),
        altura_mm: Some(20.0),
        desvio: [0.0; 2],
    };
    let com = desenhar(
        &cena,
        &c,
        &Pedido {
            referencia: Some(r),
            ..sem_grade()
        },
    );
    // 20 mm de altura e o dobro de largura: passa dos lados da bola.
    let q = c.projetar(DVec3::new(11.5, 0.0, 0.0)).unwrap();
    assert_eq!(
        com.pontos[q.y as usize * com.largura + q.x as usize],
        [0, 200, 0]
    );
    let m = com.pontos[meio];
    assert!(m[1] > m[0] + 40, "a figura fica meio transparente: {m:?}");
}

#[test]
fn a_camera_vai_dentro_da_imagem_e_segue_os_recortes() {
    let cena = bola();
    let d = pasta("janela");
    let telas: Vec<Tela> = ["frente", "costas"]
        .iter()
        .map(|v| desenhar(&cena, &camera(v, &cena), &Pedido::default()))
        .collect();
    let junta = montar(&telas, 2).unwrap();
    let a = d.join("a.png");
    junta.gravar(&a).unwrap();
    let lida = Tela::ler(&a).unwrap();
    assert_eq!(lida, junta, "a imagem lida é a mesma, com as duas câmeras");
    let (j, x, y) = lida.janela_em(206.0 + 50.5, 30.5).unwrap();
    assert_eq!((j.camera.vista.as_str(), x, y), ("costas", 50.5, 30.5));
    assert!(
        lida.janela_em(203.0, 30.0).is_none(),
        "no vão entre as imagens"
    );

    // Recorta, diminui e cola: o mesmo lugar da figura continua achável.
    let r = lida.recortar(226, 20, 100, 80).redimensionar(50, 40);
    let m = montar(&[r.clone(), r], 1).unwrap();
    let (j, x, y) = m.janela_em(20.0, 46.0 + 10.0).unwrap();
    assert_eq!(j.camera.vista, "costas");
    assert!(
        (x - 60.0).abs() < 1e-9 && (y - 40.0).abs() < 1e-9,
        "{x} {y}"
    );
    assert!(montar(&[], 1).is_err());

    // Coluna e linha ficam do tamanho da maior imagem delas, sem sobra.
    let t = |l, a| Tela::nova(l, a, [0; 3]);
    let m = montar(&[t(100, 40), t(20, 30), t(50, 10)], 2).unwrap();
    assert_eq!((m.largura, m.altura), (126, 56));
}

#[test]
fn os_mapas_da_vista_devolvem_a_figura() {
    let cena = bola();
    let c = camera("tq_esq", &cena);
    let d = pasta("mapas");
    let topo: Vec<bool> = cena.objetos[0]
        .malha
        .posicoes
        .iter()
        .map(|p| p[2] > 15.0)
        .collect();
    let l = gravar_mapas(&cena, &c, &[("topo".into(), vec![topo])], &d).unwrap();
    assert_eq!(l.len(), 6);
    let abrir = |n: &str| image::open(d.join(format!("tq_esq_{n}.png"))).unwrap();
    let dados: serde_json::Value =
        serde_json::from_slice(&std::fs::read(d.join("tq_esq_camera.json")).unwrap()).unwrap();
    let lida: Camera = serde_json::from_value(dados["camera"].clone()).unwrap();
    assert_eq!(lida, c);
    let (min, passo) = (
        dados["profundidade"]["minimo"].as_f64().unwrap(),
        dados["profundidade"]["passo"].as_f64().unwrap(),
    );
    let (fundo, normal) = (
        abrir("profundidade").into_luma16(),
        abrir("normal").into_rgb16(),
    );
    let (mascara, area) = (abrir("mascara").into_luma8(), abrir("area").into_luma16());
    let curva = abrir("curvatura").into_luma16();
    let mut vistos = 0;
    for (x, y, p) in fundo.enumerate_pixels() {
        assert_eq!(p.0[0] == 0, mascara.get_pixel(x, y).0[0] == 0);
        if p.0[0] == 0 {
            continue;
        }
        vistos += 1;
        let z = min + f64::from(p.0[0] - 1) * passo;
        let q = lida.ponto(f64::from(x) + 0.5, f64::from(y) + 0.5, z);
        let da_bola = q - DVec3::Z * 10.0;
        assert!((da_bola.length() - 10.0).abs() < 0.03, "{q}");
        let n = normal
            .get_pixel(x, y)
            .0
            .map(|v| f64::from(v) / 65535.0 * 2.0 - 1.0);
        let n = DVec3::from(c.direita) * n[0] + DVec3::from(c.cima) * n[1]
            - DVec3::from(c.frente) * n[2];
        assert!(n.dot(da_bola.normalize()) > 0.999, "{n}");
        if (q.z - 15.0).abs() > 0.8 {
            assert_eq!(area.get_pixel(x, y).0[0], u16::from(q.z > 15.0), "{q}");
        }
        let k = (f64::from(curva.get_pixel(x, y).0[0]) / 65535.0 * 2.0 - 1.0) * 2.0;
        assert!((k - 0.1).abs() < 0.02, "{k}");
    }
    assert!(vistos > 10_000);
}

#[test]
fn a_imagem_nao_muda_com_os_nucleos() {
    let cena = bola();
    let c = camera("tq_esq", &cena);
    let com = |n: usize| {
        let nucleos = rayon::ThreadPoolBuilder::new()
            .num_threads(n)
            .build()
            .unwrap();
        nucleos.install(|| {
            desenhar(
                &cena,
                &c,
                &Pedido {
                    arame: true,
                    ..Pedido::default()
                },
            )
        })
    };
    assert_eq!(com(1), com(4));
}

#[test]
fn angulo_entre_tres_pontos() {
    let a = angulo(DVec3::X, DVec3::ZERO, DVec3::new(1.0, 1.0, 0.0)).unwrap();
    assert!((a - 45.0).abs() < 1e-12);
    assert_eq!(angulo(DVec3::X, DVec3::X, DVec3::Y), None);
}
