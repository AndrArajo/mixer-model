//! Etapa 2: imagem, corte, mapas da vista e o caminho do ponto da imagem até a figura.

use glam::DVec3;
use motor::{
    Arvore, Camera, Cena, Corte, Imagem, Malha, Material, VISTAS,
    analise::Detalhe,
    defeitos::cruzamentos,
    desenho::{Desenhista, Pedido, Pintura, Referencia},
    formas::{chapa_fina, cubo, duas_esferas, esfera, juntar, malha_furada},
    impressao::Perfil,
    mapas::{
        cores_de_diferenca, cores_de_espessura, cores_de_problemas, escala_da_diferenca,
        gravar_mapas, legenda_de_diferenca, legenda_de_espessura, legenda_de_problemas,
    },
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

#[test]
fn camera_diz_o_nome_e_o_tamanho_da_vista() {
    let mut caixa = cubo(10.0);
    caixa.posicoes.iter_mut().for_each(|p| p[2] *= 3.0);
    let cena = Cena::de("Caixa", caixa);
    let frente = Camera::da_vista("frente", DVec3::ZERO).unwrap();
    assert_eq!(frente.titulo(), "FRENTE");
    let [largura, altura] = frente.tamanho_visto(&cena);
    assert!((largura - 10.0).abs() < 1e-6 && (altura - 30.0).abs() < 1e-6);
    let livre = Camera::nova("direcao", DVec3::new(1.0, 1.0, 0.0), DVec3::ZERO).unwrap();
    assert_eq!(livre.titulo(), "DIREÇÃO LIVRE");
    // De canto se vê a diagonal.
    assert!((livre.tamanho_visto(&cena)[0] - 200.0_f64.sqrt()).abs() < 1e-6);
    assert!(Camera::nova("direcao", DVec3::ZERO, DVec3::ZERO).is_err());
    // Cena sem nada não tem o que enquadrar, e não vira conta inválida.
    let mut c = frente.clone();
    c.enquadrar(&Cena::default(), 90, 60, None);
    assert_eq!((c.largura, c.altura, c.centro), (90, 60, frente.centro));
}

#[test]
fn atras_do_olho_nao_aparece() {
    let mut c = camera("frente", &bola());
    c.enquadrar(&bola(), 100, 100, Some(40.0));
    let olho = c.raio(50.0, 50.0).0;
    assert!(c.projetar(olho - DVec3::from(c.frente)).is_none());
    assert!(c.projetar(olho + DVec3::from(c.frente)).is_some());
}

#[test]
fn cada_faixa_de_espessura_tem_a_sua_cor() {
    let p = Perfil::de("fdm").unwrap(); // mínimo 1,2 e recomendado 1,6
    let c = cores_de_espessura(&[0.3, 1.4, 1.6, 9.0, f32::INFINITY], &p);
    let legenda = legenda_de_espessura(&p);
    assert_eq!(
        (c[0], c[1], c[2], c[3]),
        (legenda[0].0, legenda[1].0, legenda[2].0, legenda[3].0)
    );
    assert_eq!(c[3], c[4], "sem medida é o mesmo que grosso");
    let textos: Vec<_> = legenda.iter().map(|l| l.1.as_str()).collect();
    assert_eq!(
        textos,
        [
            "menos de 1.2 mm",
            "1.2 a 1.6 mm",
            "mais de 1.6 mm",
            "mais de 4.8 mm"
        ]
    );
}

#[test]
fn diferenca_cresce_em_vermelho_e_encolhe_em_azul() {
    let c = cores_de_diferenca(&[0.0, 0.5, -0.5, 9.0, 0.05], 0.5);
    let [fora, igual, dentro] = [0, 1, 2].map(|i| legenda_de_diferenca(0.5)[i].0);
    assert_eq!((c[0], c[1], c[2], c[3]), (igual, fora, dentro, fora));
    assert!(c[4] != igual && c[4] != fora, "o pouco também aparece");
    // Escala redonda, que ignora o que ficou longe demais e o que não mudou.
    let escala = |d: &[f32]| escala_da_diferenca(&[d.to_vec()]);
    assert_eq!(escala(&[0.0, 0.03, -0.04, f32::INFINITY]), 0.05);
    assert_eq!((escala(&[0.0]), escala(&[3.5])), (0.1, 5.0));
}

#[test]
fn problema_mais_grave_pinta_por_cima() {
    let p = Perfil::de("fdm").unwrap();
    let legenda = legenda_de_problemas(&p);
    assert_eq!(legenda.len(), 4);
    let [furo, cruza, fina, balanco] = [0, 1, 2, 3].map(|i| legenda[i].0);
    let cores = |m: &Malha| {
        let d = Detalhe::medir(m);
        assert_eq!(d.espessura.len(), m.posicoes.len());
        cores_de_problemas(m, &d, &p)
    };
    let conta = |c: &[[u8; 3]], cor| c.iter().filter(|x| **x == cor).count();

    // Bola na mesa: o lado de baixo está em balanço, menos onde ela encosta.
    let m = esfera([0.0, 0.0, 30.0], 10.0, 4);
    let c = cores(&m);
    let baixo = |v: usize| (20.5..22.0).contains(&m.posicoes[v][2]);
    assert!((0..c.len()).filter(|&v| baixo(v)).all(|v| c[v] == balanco));
    assert!(
        (0..c.len())
            .filter(|&v| m.posicoes[v][2] > 25.0)
            .all(|v| c[v] != balanco)
    );

    assert!(conta(&cores(&malha_furada()), furo) > 3);
    let m = duas_esferas();
    assert!(!cruzamentos(&Arvore::nova(&m)).is_empty());
    let c = cores(&m);
    assert!(conta(&c, cruza) > 10 && conta(&c, furo) == 0);
    let mut dentro = esfera([0.0, 0.0, 10.0], 9.5, 4);
    dentro.triangulos.iter_mut().for_each(|t| t.swap(1, 2));
    let c = cores(&juntar(&[esfera([0.0, 0.0, 10.0], 10.0, 4), dentro]));
    assert_eq!(conta(&c, fina), c.len(), "casca de 0,5 mm é toda fina");
}

#[test]
fn pintura_por_vertice_e_cor_do_material_aparecem() {
    let mut cena = bola();
    cena.materiais = vec![Material {
        cor: [0.0, 0.0, 1.0, 1.0],
        ..Material::novo("azul")
    }];
    let c = camera("frente", &cena);
    let meio = |cena: &Cena| {
        let t = desenhar(
            cena,
            &c,
            &Pedido {
                pintura: Pintura::Textura,
                ..sem_grade()
            },
        );
        t.pontos[t.altura / 2 * t.largura + t.largura / 2].map(i32::from)
    };
    let [r, _, b] = meio(&cena);
    assert!(b > r + 100, "cor do material: {r} {b}");
    let m = &mut cena.objetos[0].malha;
    m.cor = vec![[255, 0, 0, 255]; m.posicoes.len()];
    let [r, _, b] = meio(&cena);
    assert!(r > b + 100, "pintura vale mais que o material: {r} {b}");
}

#[test]
fn imagem_estragada_e_recusada() {
    let d = pasta("ruim");
    let a = d.join("a.png");
    assert!(Tela::ler(&a).unwrap_err().contains("a.png"));
    std::fs::write(&a, "não sou imagem").unwrap();
    assert!(Tela::ler(&a).unwrap_err().contains("não abri a imagem"));
    // A textura estragada também, com o nome dela no erro.
    let cena = quadro("não sou imagem".into());
    let p = Pedido {
        pintura: Pintura::Textura,
        ..sem_grade()
    };
    let e = Desenhista::novo(&cena, &p).err().unwrap();
    assert!(e.starts_with("cor: não abri"), "{e}");
    assert!(
        Desenhista::novo(&cena, &sem_grade()).is_ok(),
        "em cinza ela não faz falta"
    );
    // Não dá para gravar onde já existe um arquivo com o nome da pasta.
    assert!(Tela::nova(2, 2, [0; 3]).gravar(&a.join("b.png")).is_err());
    let c = camera("frente", &bola());
    assert!(gravar_mapas(&bola(), &c, &[], &a).is_err());
}

#[test]
fn letra_fora_da_imagem_nao_derruba() {
    let mut t = Tela::nova(20, 10, [255; 3]);
    t.texto(-6, 1, 1, "ção→A", [0; 3]);
    assert!(t.pontos.contains(&[0; 3]));
    assert_eq!(Tela::largura_do_texto("ção", 2), 48);
    let mut u = Tela::nova(4, 4, [255; 3]);
    u.retangulo(-5, -5, 7, 7, [0; 3]);
    assert_eq!(u.pontos.iter().filter(|p| **p == [0; 3]).count(), 4);
}

#[test]
fn mapa_de_area_sem_regiao_usa_as_pecas() {
    let mut cena = bola();
    cena.objetos
        .push(motor::Objeto::novo("Chapa", chapa_fina(1.0)));
    let c = camera("topo", &cena);
    let d = pasta("mapa-pecas");
    gravar_mapas(&cena, &c, &[], &d).unwrap();
    let area = image::open(d.join("topo_area.png")).unwrap().into_luma16();
    let mut vistas: Vec<u16> = area.pixels().map(|p| p.0[0]).collect();
    vistas.sort_unstable();
    vistas.dedup();
    assert_eq!(vistas, [0, 1, 2]);
}

/// Item 8.54: um miolo dentro do outro, cada um com a cor da peça dele e um traço no meio.
#[test]
fn miolo_com_a_cor_de_cada_peca() {
    let mut c = Cena::default();
    // Ocupam o mesmo lugar no meio: onde as duas se cruzam, vale a primeira.
    for (i, (nome, largo)) in [("dentro", 10.0), ("fora", 30.0)].into_iter().enumerate() {
        let mut m = motor::formas::caixa(largo, 20.0, 20.0);
        m.material = vec![i as u16; m.triangulos.len()];
        c.objetos.push(motor::Objeto::novo(nome, m));
        let cor = if i == 0 {
            [1.0, 0.0, 0.0, 1.0]
        } else {
            [0.0, 0.0, 1.0, 1.0]
        };
        c.materiais.push(motor::Material {
            nome: nome.into(),
            cor,
            imagem: None,
        });
    }
    let mut camera = Camera::da_vista("frente", DVec3::ZERO).unwrap();
    camera.enquadrar(&c, 300, 200, None);
    let desenho = |miolo| {
        let corte = Some(motor::Corte {
            ponto: [0.0; 3],
            normal: [0.0, -1.0, 0.0],
        });
        let p = Pedido {
            corte,
            miolo,
            pintura: Pintura::Textura,
            grade: false,
            ..Pedido::default()
        };
        Desenhista::novo(&c, &p)
            .unwrap()
            .desenhar(&camera, &p, "")
            .unwrap()
    };
    let t = desenho(motor::desenho::Miolo::DaPeca);
    let em = |t: &motor::tela::Tela, mm: f64| {
        let x = (150.0 + mm / camera.mm_por_ponto) as usize;
        t.pontos[100 * t.largura + x]
    };
    let ([r, _, b], [r2, _, b2]) = (em(&t, 0.0), em(&t, 10.0));
    assert!(r > 200 && b < 20, "o de dentro é vermelho: {r} {b}");
    assert!(b2 > 200 && r2 < 20, "o de fora é azul: {r2} {b2}");
    // O traço entre os dois escurece a emenda.
    let claro = |c: [u8; 3]| c.iter().map(|x| u32::from(*x)).max().unwrap();
    let emenda = (-3..=3).map(|k| claro(em(&t, 5.0 + f64::from(k) * camera.mm_por_ponto)));
    assert!(emenda.min().unwrap() < 170);
    // Como era antes: uma cor só.
    let t = desenho(motor::desenho::Miolo::Igual);
    let [a, b] = [em(&t, 0.0), em(&t, 10.0)];
    assert!(
        (0..3).all(|k| a[k].abs_diff(b[k]) < 40) && a[0] > a[2],
        "{a:?} {b:?}"
    );
}
