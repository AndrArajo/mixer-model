//! Etapa 2: medidas conferidas em formas com resposta conhecida.

use crate::comum::Pasta;
use glam::DVec3;
use motor::{
    Arvore, Cena, Imagem, Malha, Material, Vizinhanca,
    analise::{analisar, lugar},
    defeitos::{Cascas, Defeitos, Papel, cruzamentos},
    formas::{
        caixa, casca_solta, chapa_fina, cubo, duas_esferas, esfera, juntar, malha_furada,
        malha_irregular, tubo,
    },
    impressao::{Espessura, Parede, Perfil, balanco_e_apoio},
    mapas::{curvatura, diferenca},
    ponto_no_triangulo,
    regiao::{Forma, Regiao, Regioes, borda, cor_em, gravar_regioes, ler_regioes},
    superficie::{degrau, frestas, percentil, rugosidade, secao},
};

fn mover(mut m: Malha, d: [f32; 3]) -> Malha {
    for p in &mut m.posicoes {
        (0..3).for_each(|i| p[i] += d[i]);
    }
    m
}

fn virar(mut m: Malha) -> Malha {
    m.triangulos.iter_mut().for_each(|t| t.swap(1, 2));
    m
}

/// Pontos e direções espalhados, sempre os mesmos.
fn sorteados(n: usize) -> Vec<DVec3> {
    let mut s = 12345_u64;
    let mut um = || {
        s = s
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (s >> 33) as f64 / f64::from(1_u32 << 31) * 2.0 - 1.0
    };
    (0..n).map(|_| DVec3::new(um(), um(), um())).collect()
}

fn espessuras(m: &Malha) -> Vec<f32> {
    let a = Arvore::nova(m);
    let c = Cascas::nova(&a);
    Espessura::nova(&a, &c).em_todos()
}

fn perto(a: f64, b: f64, folga: f64) {
    assert!((a - b).abs() <= folga, "{a} devia ser {b} (folga {folga})");
}

#[test]
fn a_busca_acha_o_mesmo_que_olhar_todos_os_triangulos() {
    let m = juntar(&[malha_irregular(), mover(cubo(7.0), [12.0, 0.0, 0.0])]);
    let a = Arvore::nova(&m);
    let pontos = sorteados(300);
    for par in pontos.chunks(2) {
        let (p, d) = (par[0] * 18.0, par[1].normalize());
        let certo = (0..m.triangulos.len() as u32)
            .map(|f| ponto_no_triangulo(p, a.cantos(f)).distance(p))
            .fold(f64::INFINITY, f64::min);
        perto(a.mais_perto(p, 1e3).unwrap().distancia, certo, 1e-6);
        // Todas as batidas, uma a uma: a primeira tem de ser a do raio.
        let primeira = (0..m.triangulos.len() as u32)
            .filter_map(|f| {
                let [x, y, z] = a.cantos(f);
                let n = (y - x).cross(z - x);
                let k = (x - p).dot(n) / d.dot(n);
                let q = p + d * k;
                let dentro = (y - x).cross(q - x).dot(n) >= 0.0
                    && (z - y).cross(q - y).dot(n) >= 0.0
                    && (x - z).cross(q - z).dot(n) >= 0.0;
                (k > 0.0 && dentro).then_some(k)
            })
            .fold(f64::INFINITY, f64::min);
        match a.raio(p, d, 1e3) {
            Some(b) => perto(b.distancia, primeira, 1e-5),
            None => assert!(primeira.is_infinite()),
        }
    }
}

#[test]
fn dentro_e_fora() {
    let m = esfera([0.0, 0.0, 10.0], 10.0, 4);
    let a = Arvore::nova(&m);
    for p in sorteados(400) {
        let p = p * 14.0 + DVec3::Z * 10.0;
        let r = p.distance(DVec3::Z * 10.0);
        if (r - 10.0).abs() > 0.1 {
            assert_eq!(a.dentro(p), r < 10.0, "{p}");
        }
    }
    let m = duas_esferas();
    let a = Arvore::nova(&m);
    let meio = m.medir();
    let meio = (DVec3::from(meio.minimo) + DVec3::from(meio.maximo)) / 2.0;
    assert_eq!(a.voltas(meio), 2, "no meio das duas esferas");
}

#[test]
fn furos_cascas_e_cruzamentos() {
    let ver = |m: &Malha| {
        let a = Arvore::nova(m);
        let d = Defeitos::achar(m, &Vizinhanca::nova(m));
        (
            d.furos.len(),
            Cascas::nova(&a).lista.len(),
            cruzamentos(&a).len(),
        )
    };
    assert_eq!(ver(&cubo(20.0)), (0, 1, 0));
    assert_eq!(ver(&tubo(10.0, 6.0, 30.0, 48)), (0, 1, 0));
    assert_eq!(ver(&malha_furada()), (3, 1, 0));
    assert_eq!(ver(&casca_solta()), (0, 2, 0));
    assert_eq!(ver(&malha_irregular()), (0, 1, 0));
    let (furos, cascas, cruzam) = ver(&duas_esferas());
    assert_eq!((furos, cascas), (0, 2));
    assert!(
        cruzam > 50,
        "as esferas se atravessam numa volta inteira: {cruzam}"
    );
}

#[test]
fn faces_encostadas_no_mesmo_plano_contam_como_cruzamento() {
    let ver = |m: &Malha| cruzamentos(&Arvore::nova(m)).len();
    // Um cubo menor em cima do outro: a tampa de um cobre parte da do outro.
    let em_cima = |z: f32| juntar(&[cubo(20.0), mover(cubo(8.0), [1.0, 0.5, z])]);
    assert!(ver(&em_cima(20.0)) > 0);
    assert_eq!(ver(&em_cima(20.001)), 0, "com vão não encosta");
    let mut repetida = cubo(20.0);
    repetida.triangulos.push(repetida.triangulos[0]);
    assert!(ver(&repetida) >= 1, "face repetida");
}

#[test]
fn arestas_viradas_e_faces_sem_area() {
    let mut m = cubo(20.0);
    m.triangulos[0].swap(1, 2);
    m.posicoes.push([3.0; 3]);
    let v = Vizinhanca::nova(&m);
    let d = Defeitos::achar(&m, &v);
    assert_eq!(
        (d.arestas_viradas, d.vertices_soltos, d.faces_sem_area),
        (3, 1, 0)
    );
    let mut m = cubo(20.0);
    let n = m.posicoes.len() as u32;
    m.posicoes
        .extend([[0.0, 0.0, 30.0], [1.0, 0.0, 30.0], [2.0, 0.0, 30.0]]);
    m.triangulos.push([n, n + 1, n + 2]);
    assert_eq!(Defeitos::achar(&m, &Vizinhanca::nova(&m)).faces_sem_area, 1);
}

#[test]
fn casca_do_avesso_nao_se_confunde_com_vazio() {
    let papeis = |m: &Malha| -> Vec<Papel> {
        Cascas::nova(&Arvore::nova(m))
            .lista
            .iter()
            .map(|c| c.papel)
            .collect()
    };
    let bola = esfera([0.0, 0.0, 10.0], 6.0, 3);
    let oco = juntar(&[cubo(20.0), virar(bola.clone())]);
    assert_eq!(papeis(&oco), [Papel::Cheia, Papel::Vazio]);
    assert_eq!(
        papeis(&juntar(&[cubo(20.0), bola.clone()])),
        [Papel::Cheia; 2]
    );
    assert_eq!(papeis(&virar(bola)), [Papel::Avesso]);
    // A parede do cubo oco vai da face até a bola: 10 - 6 = 4 mm.
    let menor = espessuras(&oco).into_iter().fold(f32::INFINITY, f32::min);
    perto(f64::from(menor), 4.0, 0.1);
}

#[test]
fn a_espessura_medida_e_a_da_placa_e_a_da_bola() {
    for t in [0.5, 1.2, 3.0] {
        let m = chapa_fina(t);
        // As quinas da caixa têm normal torta; o meio da placa é que vale.
        let meio = juntar(&[m]);
        let a = Arvore::nova(&meio);
        let c = Cascas::nova(&a);
        let e = Espessura::nova(&a, &c);
        perto(e.em(DVec3::new(3.0, 2.0, t), DVec3::Z, 0).unwrap(), t, 1e-6);
    }
    for (dono, valor) in [
        (esfera([0.0; 3], 5.0, 4), 10.0),
        (virar(esfera([0.0; 3], 5.0, 4)), 10.0),
    ] {
        for t in espessuras(&dono) {
            perto(f64::from(t), valor, 0.05);
        }
    }
    let grossa = espessuras(&esfera([0.0; 3], 20.0, 3));
    assert!(
        grossa.iter().all(|t| t.is_infinite()),
        "acima de 25 mm não mede"
    );
}

#[test]
fn casca_por_cima_de_outra_nao_vira_parede_fina() {
    // Uma bola atravessando a outra: a parede é a da própria casca.
    let m = duas_esferas();
    let menor = espessuras(&m).into_iter().fold(f32::INFINITY, f32::min);
    perto(f64::from(menor), 20.0, 0.2);
}

#[test]
fn parede_fina_e_diferente_de_fio() {
    let medir = |m: &Malha| {
        let a = Arvore::nova(m);
        let c = Cascas::nova(&a);
        let e = Espessura::nova(&a, &c);
        let t = e.em_todos();
        Parede::medir(&e, &t, &Vizinhanca::nova(m), &Perfil::de("fdm").unwrap())
    };
    // Casca de bola com 0,8 mm de parede: fina, mas não é fio.
    let bola = medir(&juntar(&[
        esfera([0.0; 3], 10.0, 4),
        virar(esfera([0.0; 3], 9.2, 4)),
    ]));
    perto(bola.minima_mm.unwrap(), 0.8, 0.02);
    perto(bola.abaixo_do_minimo_pct, 100.0, 0.0);
    assert!(!bola.regioes_finas.is_empty());
    assert!(
        bola.saliencias_finas.is_empty(),
        "{:?}",
        bola.saliencias_finas
    );
    // Elipse comprida com 1,5 mm de grossura: fio.
    let mut fio = esfera([0.0; 3], 0.75, 4);
    fio.posicoes.iter_mut().for_each(|p| p[2] *= 20.0);
    let fio = medir(&fio);
    assert_eq!(fio.saliencias_finas.len(), 1);
    assert!(fio.saliencias_finas[0].menor < 1.6);
    let grossa = medir(&esfera([0.0; 3], 10.0, 4));
    assert!(grossa.regioes_finas.is_empty() && grossa.saliencias_finas.is_empty());
}

#[test]
fn balanco_apoio_e_equilibrio() {
    let fdm = Perfil::de("fdm").unwrap();
    let ver = |m: &Malha| balanco_e_apoio(m, &Cascas::nova(&Arvore::nova(m)), &fdm);
    let (b, a) = ver(&caixa(20.0, 30.0, 40.0));
    assert_eq!(b.area_mm2, 0.0);
    perto(a.area_mm2, 600.0, 1e-3);
    perto(a.margem_mm, 10.0, 1e-3);
    assert!(a.estavel);
    perto(a.volume_mm3, 24000.0, 1e-3);
    assert_eq!(
        ver(&virar(caixa(20.0, 30.0, 40.0))).1.volume_mm3,
        a.volume_mm3,
        "do avesso"
    );

    // Mesa: pé de 10 e tampo de 40 na altura 20. O tampo todo está no ar.
    let mesa = |x: f32| {
        juntar(&[
            caixa(10.0, 10.0, 20.0),
            mover(caixa(40.0, 40.0, 5.0), [x, 0.0, 20.0]),
        ])
    };
    let (b, a) = ver(&mesa(0.0));
    perto(b.area_mm2, 1600.0, 1e-2);
    assert!(a.estavel);
    let (_, a) = ver(&mesa(15.0));
    assert!(
        !a.estavel && a.margem_mm < 0.0,
        "o tampo de lado derruba: {a:?}"
    );

    // Respingo minúsculo embaixo: o apoio continua sendo a base.
    let (_, a) = ver(&juntar(&[cubo(20.0), mover(cubo(0.5), [0.0, 0.0, -3.0])]));
    perto(a.z_mm, 0.0, 1e-6);
    assert!(a.ponta_abaixo_mm2 > 1.0 && a.estavel);
}

#[test]
fn fresta_entre_duas_paredes() {
    let ver = |vao: f32| {
        let m = juntar(&[
            esfera([0.0, 0.0, 0.0], 8.0, 4),
            virar(esfera([0.0, 0.0, 0.0], 8.0 + f64::from(vao), 4)),
            esfera([0.0, 0.0, 0.0], 14.0, 4),
        ]);
        let a = Arvore::nova(&m);
        frestas(&a, &Cascas::nova(&a), 0.02, 1.0)
    };
    let f = ver(0.4);
    perto(f.mediana_mm.unwrap(), 0.4, 0.01);
    assert_eq!(f.vertices, 2 * esfera([0.0; 3], 8.0, 4).posicoes.len());
    assert_eq!(ver(2.0).vertices, 0);
}

#[test]
fn secao_de_tubo_e_de_braco() {
    let m = juntar(&[
        tubo(10.0, 6.0, 30.0, 360),
        mover(cubo(8.0), [40.0, 0.0, 0.0]),
    ]);
    let s = secao(&m, DVec3::new(8.0, 0.0, 15.0), DVec3::Z).unwrap();
    perto(s.area_mm2, std::f64::consts::PI * 64.0, 0.1);
    perto(s.diametro_min_mm, 20.0, 0.01);
    perto(s.diametro_max_mm, 20.0, 0.01);
    // O eixo pode apontar para qualquer lado.
    let t = secao(&m, DVec3::new(8.0, 0.0, 15.0), -DVec3::Z).unwrap();
    perto(t.area_mm2, s.area_mm2, 1e-6);
    // O cubo vizinho fica de fora, e o plano passa bem em cima dos vértices.
    let s = secao(&m, DVec3::new(40.0, 0.0, 0.0), DVec3::Z);
    let c = secao(&m, DVec3::new(40.0, 0.0, 4.0), DVec3::Z).unwrap();
    perto(c.area_mm2, 64.0, 1e-6);
    perto(c.diametro_max_mm, 8.0 * 2_f64.sqrt(), 1e-3);
    assert!(s.is_err() || s.unwrap().area_mm2 <= 64.0 + 1e-6);
    let fora = secao(&m, DVec3::new(20.0, 0.0, 15.0), DVec3::Z);
    assert!(fora.unwrap_err().contains("não está dentro"));
    assert!(secao(&m, DVec3::ZERO, DVec3::ZERO).is_err());
}

/// Placa de 30 mm em quadradinhos de 0,5 mm, com a altura dada em cada ponto.
fn terreno(altura: impl Fn(f64, f64) -> f64) -> Malha {
    const N: u32 = 61;
    let p = |i: u32| f64::from(i) * 0.5 - 15.0;
    let mut m = Malha::default();
    for j in 0..N {
        for i in 0..N {
            let (x, y) = (p(i), p(j));
            m.posicoes.push([x as f32, y as f32, altura(x, y) as f32]);
            if i + 1 < N && j + 1 < N {
                let a = j * N + i;
                m.triangulos.push([a, a + 1, a + N + 1]);
                m.triangulos.push([a, a + N + 1, a + N]);
            }
        }
    }
    m
}

#[test]
fn degrau_na_emenda() {
    let ver = |m: Malha| {
        let c = Cena::de("placa", m);
        let r = Regiao::nova(Forma::Caixa {
            min: [-20.0, -9.0, -9.0],
            max: [0.01, 9.0, 9.0],
        });
        let s = r.achar(&c).unwrap();
        let m = &c.objetos[0].malha;
        let b: Vec<_> = borda(m, &s.vertices[0])
            .into_iter()
            .filter(|b| b.0.x.abs() < 1.0 && b.0.y.abs() < 6.0)
            .collect();
        assert!(b.len() > 20);
        degrau(&Arvore::nova(m), &b).unwrap()
    };
    perto(ver(terreno(|_, _| 0.0)).maior_mm, 0.0, 1e-6);
    // Ladeira reta não é degrau.
    perto(ver(terreno(|x, _| 0.3 * x)).maior_mm, 0.0, 1e-3);
    // Curva larga também não: arco de raio 12.
    let arco = |x: f64, _| (144.0_f64 - x * x / 2.0).sqrt() - 12.0;
    perto(ver(terreno(arco)).maior_mm, 0.0, 0.03);
    // Paredão: a grade fecha de 0,5 para 0,02 mm bem na emenda.
    for alto in [0.2, 0.8, 1.5] {
        let mut m = terreno(|x, _| if x > 0.1 { alto } else { 0.0 });
        for p in m.posicoes.iter_mut().filter(|p| p[0] == 0.5) {
            p[0] = 0.02;
        }
        let d = ver(m);
        assert!((0.85..=1.15).contains(&(d.p50_mm / alto)), "{alto}: {d:?}");
    }
}

#[test]
fn rugosidade_separa_liso_de_aspero() {
    let lisa = esfera([0.0; 3], 10.0, 6);
    let mut aspera = lisa.clone();
    for (p, r) in aspera
        .posicoes
        .iter_mut()
        .zip(sorteados(lisa.posicoes.len()))
    {
        *p = p.map(|c| c * (1.0 + r.x as f32 * 0.002));
    }
    let ver = |m| rugosidade(m, DVec3::new(0.0, 0.0, 10.0), 6.0);
    let (l, a) = (ver(&lisa), ver(&aspera));
    assert!(
        l.altura_p95_mm.unwrap() < 0.001 && l.listras_p50.unwrap() < 2.0,
        "{l:?}"
    );
    assert!(
        a.altura_p95_mm.unwrap() > 0.008 && a.listras_p50.unwrap() > 4.0,
        "{a:?}"
    );
    assert_eq!(rugosidade(&lisa, DVec3::ZERO, 1.0).triangulos, 0);
}

#[test]
fn percentil_faz_meio_termo() {
    assert_eq!(percentil(&mut [3.0, 1.0, 2.0, 4.0], 50.0), Some(2.5));
    assert_eq!(percentil(&mut [5.0], 95.0), Some(5.0));
    assert_eq!(percentil(&mut [], 50.0), None);
}

#[test]
fn curvatura_e_diferenca() {
    let m = esfera([0.0; 3], 10.0, 5);
    for c in curvatura(&m) {
        perto(f64::from(c), 0.1, 0.002);
    }
    assert!(
        curvatura(&virar(m.clone())).iter().all(|c| *c < 0.0),
        "por dentro é fundo"
    );
    let maior = esfera([0.0; 3], 10.5, 5);
    for (a, b, valor) in [(&maior, &m, 0.5), (&m, &maior, -0.5), (&m, &m, 0.0)] {
        for d in diferenca(a, &Arvore::nova(b)) {
            perto(f64::from(d), valor, 0.02);
        }
    }
    let longe = mover(m.clone(), [100.0, 0.0, 0.0]);
    assert!(
        diferenca(&longe, &Arvore::nova(&m))
            .iter()
            .all(|d| d.is_infinite())
    );
}

#[test]
fn regiao_sobrevive_a_troca_de_malha() {
    // Mesma bola e a mesma ervilha solta, com outros triângulos.
    let figura = |n: u32| {
        Cena::de(
            "Figura",
            juntar(&[esfera([0.0; 3], 10.0, n), esfera([0.0, 0.0, 14.0], 2.0, n)]),
        )
    };
    let (antes, depois) = (figura(5), figura(4));
    let topo: Vec<[f64; 3]> = antes.objetos[0].malha.posicoes[..]
        .iter()
        .map(|p| p.map(f64::from))
        .filter(|p| p[2] > 8.0 && p[2] < 10.5)
        .collect();
    let formas = [
        Forma::Esfera {
            centro: [0.0, -10.0, 0.0],
            raio: 5.0,
        },
        Forma::Caixa {
            min: [-20.0, -20.0, -20.0],
            max: [0.0, 20.0, 20.0],
        },
        Forma::Casca {
            centro: [0.0, 0.5, 15.9],
        },
        Forma::Pontos {
            pontos: topo,
            tolerancia: 0.5,
        },
    ];
    for f in formas {
        let mut r = Regiao::nova(f);
        let a = r.achar(&antes).unwrap();
        r.criada_com = Some(a.tamanho);
        // Passa pelo arquivo no meio do caminho.
        let mut todas = Regioes::new();
        todas.insert("area".into(), r);
        let texto = serde_json::to_string(&todas).unwrap();
        let r = serde_json::from_str::<Regioes>(&texto).unwrap()["area"].clone();
        assert_eq!(r, todas["area"]);
        let b = r.achar(&depois).unwrap();
        assert_ne!(a.tamanho.vertices, b.tamanho.vertices);
        assert_eq!(b.aviso, None, "{:?}", r.forma);
        let razao = b.tamanho.area_mm2 / a.tamanho.area_mm2;
        assert!((0.8..=1.2).contains(&razao), "{razao} {:?}", r.forma);
    }
}

#[test]
fn regiao_avisa_e_recusa() {
    let c = Cena::de("Figura", esfera([0.0; 3], 10.0, 4));
    let mut r = Regiao::nova(Forma::Esfera {
        centro: [0.0, 0.0, 10.0],
        raio: 4.0,
    });
    r.criada_com = Some(r.achar(&c).unwrap().tamanho);
    let outra = Cena::de("Figura", esfera([0.0, 0.0, 3.0], 10.0, 4));
    assert!(
        r.achar(&outra).unwrap().aviso.is_some(),
        "a bola subiu 3 mm"
    );
    r.peca = Some("Braco".into());
    assert!(r.achar(&c).unwrap_err().contains("Braco"));
    for f in [
        Forma::Esfera {
            centro: [90.0; 3],
            raio: 1.0,
        },
        Forma::Esfera {
            centro: [0.0; 3],
            raio: 0.0,
        },
        Forma::Caixa {
            min: [1.0; 3],
            max: [0.0; 3],
        },
        Forma::Pontos {
            pontos: vec![],
            tolerancia: 1.0,
        },
    ] {
        assert!(Regiao::nova(f).achar(&c).is_err());
    }
}

#[test]
fn regiao_por_cor() {
    let mut m = esfera([0.0; 3], 10.0, 4);
    m.cor = m
        .posicoes
        .iter()
        .map(|p| {
            if p[2] > 0.0 {
                [220, 170, 140, 255]
            } else {
                [30, 30, 40, 255]
            }
        })
        .collect();
    let metade = m.posicoes.iter().filter(|p| p[2] > 0.0).count();
    let mut c = Cena::de("Figura", m);
    let cor = |cor, limite| {
        Regiao::nova(Forma::Cor {
            cor,
            tolerancia: 0.05,
            limite,
        })
    };
    let s = cor([215, 172, 143], None).achar(&c).unwrap();
    assert_eq!(s.tamanho.vertices, metade);
    let s = cor([215, 172, 143], Some(([0.0, 0.0, 10.0], 3.0)))
        .achar(&c)
        .unwrap();
    assert!(s.tamanho.vertices < metade / 4);
    assert!(cor([0, 200, 0], None).achar(&c).is_err());
    // Sem pintura vale a cor do material, que é linear: 0,5 vira 188 em sRGB.
    c.objetos[0].malha.cor.clear();
    c.materiais = vec![Material {
        cor: [0.5, 0.5, 0.5, 1.0],
        ..Material::novo("cinza")
    }];
    c.imagens = Vec::<Imagem>::new();
    let s = cor([188, 188, 188], None).achar(&c).unwrap();
    assert_eq!(s.tamanho.vertices, c.objetos[0].malha.posicoes.len());
}

#[test]
fn analise_julga_e_nao_muda_com_os_nucleos() {
    let bom = analisar(&Cena::de("Bloco", cubo(20.0)), "fdm").unwrap().0;
    assert!(bom.impede.is_empty() && bom.avisos.is_empty(), "{bom:?}");
    let ruim = Cena::de(
        "Figura",
        juntar(&[malha_furada(), mover(casca_solta(), [50.0, 0.0, 0.0])]),
    );
    let com = |n: usize| {
        let nucleos = rayon::ThreadPoolBuilder::new()
            .num_threads(n)
            .build()
            .unwrap();
        nucleos.install(|| analisar(&ruim, "fdm").unwrap().0)
    };
    let r = com(1);
    assert_eq!(r, com(4));
    assert_eq!(r.pecas[0].defeitos.furos.len(), 3);
    assert_eq!(r.pecas[0].cascas_no_ar, 2);
    assert!(
        r.impede.iter().any(|t| t.contains("furo")),
        "{:?}",
        r.impede
    );
    // Guardado e lido de volta, é o mesmo relatório.
    let texto = serde_json::to_string(&r).unwrap();
    assert_eq!(
        serde_json::from_str::<motor::analise::Relatorio>(&texto).unwrap(),
        r
    );
    assert!(analisar(&ruim, "nao_existe").is_err());
}

#[test]
fn casca_presa_por_dentro_ou_por_cruzamento_nao_esta_no_ar() {
    let no_ar = |m: Malha| analisar(&Cena::de("a", m), "fdm").unwrap().0.pecas[0].cascas_no_ar;
    assert_eq!(no_ar(duas_esferas()), 0);
    assert_eq!(
        no_ar(juntar(&[cubo(20.0), esfera([0.0, 0.0, 10.0], 3.0, 2)])),
        0
    );
    assert_eq!(no_ar(casca_solta()), 1);
    // Um cisco solto é aviso, e não impede de imprimir.
    let cisco = juntar(&[cubo(20.0), mover(cubo(0.1), [15.0, 0.0, 5.0])]);
    let r = analisar(&Cena::de("a", cisco), "fdm").unwrap().0;
    assert_eq!((r.pecas[0].cascas_no_ar, r.pecas[0].farelos), (0, 1));
    assert!(!r.impede.iter().any(|t| t.contains("no ar")), "{r:?}");
}

#[test]
fn o_lado_e_sempre_o_da_figura() {
    let ver = |p| lugar(p, [-10.0; 3], [10.0; 3]);
    assert_eq!(
        ver([-9.0, -9.0, 10.0]),
        "100% da altura, direita da figura, frente"
    );
    assert_eq!(
        ver([9.0, 9.0, -10.0]),
        "0% da altura, esquerda da figura, costas"
    );
    assert_eq!(ver([0.0, 0.0, 0.0]), "50% da altura");
}

#[test]
fn cor_num_ponto_da_figura() {
    let mut c = Cena::de("Figura", esfera([0.0; 3], 10.0, 3));
    let m = &mut c.objetos[0].malha;
    m.cor = m
        .posicoes
        .iter()
        .map(|p| {
            if p[2] > 0.0 {
                [220, 170, 140, 255]
            } else {
                [30, 30, 40, 255]
            }
        })
        .collect();
    assert_eq!(cor_em(&c, DVec3::Z * 15.0), Ok([220, 170, 140]));
    assert_eq!(cor_em(&c, DVec3::Z * -9.0), Ok([30, 30, 40]));
    // Com imagem, vale a da imagem: metade de cima azul, de baixo verde.
    let p = Pasta::nova("cor-em");
    let mut img = motor::tela::Tela::nova(16, 16, [0, 0, 200]);
    img.pontos[128..].fill([0, 200, 0]);
    img.gravar(&p.0.join("i.png")).unwrap();
    let m = &mut c.objetos[0].malha;
    m.uv = m
        .triangulos
        .iter()
        .map(|t| {
            t.map(|v| {
                [
                    0.5,
                    if m.posicoes[v as usize][2] > 0.0 {
                        0.9
                    } else {
                        0.1
                    },
                ]
            })
        })
        .collect();
    c.imagens = vec![Imagem {
        nome: "i".into(),
        dados: std::fs::read(p.0.join("i.png")).unwrap(),
    }];
    c.materiais = vec![Material {
        imagem: Some(0),
        ..Material::novo("i")
    }];
    assert_eq!(cor_em(&c, DVec3::Z * 15.0), Ok([0, 0, 200]));
    assert_eq!(cor_em(&c, DVec3::Z * -9.0), Ok([0, 200, 0]));
    assert!(
        cor_em(&Cena::default(), DVec3::ZERO)
            .unwrap_err()
            .contains("não tem vértices")
    );
}

#[test]
fn regioes_no_disco() {
    let p = Pasta::nova("regioes");
    let a = p.0.join("regioes.json");
    assert_eq!(
        ler_regioes(&a),
        Ok(Regioes::new()),
        "sem arquivo é lista vazia"
    );
    let mut r = Regioes::new();
    let mut area = Regiao::nova(Forma::Casca {
        centro: [1.0, 2.0, 3.0],
    });
    area.peca = Some("braço".into());
    r.insert("mão".into(), area);
    gravar_regioes(&a, &r).unwrap();
    assert_eq!(ler_regioes(&a).unwrap(), r);
    assert_eq!(
        std::fs::read_dir(&p.0).unwrap().count(),
        1,
        "não sobra o parcial"
    );
    std::fs::write(&a, "{").unwrap();
    assert!(ler_regioes(&a).unwrap_err().contains("regioes.json"));
    assert!(ler_regioes(&p.0).is_err(), "pasta não é arquivo");
    assert!(gravar_regioes(&p.0.join("falta/r.json"), &r).is_err());
}

#[test]
fn regiao_so_na_peca_pedida() {
    let mut c = Cena::de("a", esfera([0.0; 3], 10.0, 3));
    c.objetos
        .push(motor::Objeto::novo("b", esfera([12.0, 0.0, 0.0], 10.0, 3)));
    let n = c.objetos[0].malha.posicoes.len();
    for f in [
        Forma::Esfera {
            centro: [6.0, 0.0, 0.0],
            raio: 90.0,
        },
        Forma::Cor {
            cor: [230, 230, 230],
            tolerancia: 5.0,
            limite: None,
        },
        Forma::Casca {
            centro: [-10.0, 0.0, 0.0],
        },
    ] {
        let mut r = Regiao::nova(f);
        r.peca = Some("b".into());
        let s = r.achar(&c).unwrap();
        assert_eq!(s.vertices[0], vec![false; n]);
        assert_eq!(s.vertices[1], vec![true; n]);
    }
}

#[test]
fn analise_diz_cada_defeito_pelo_nome() {
    let ver = |m: Malha| {
        let r = analisar(&Cena::de("a", m), "fdm").unwrap().0;
        (r.impede.join("; "), r.avisos.join("; "))
    };
    let tem = |t: &str, partes: &[&str]| {
        for p in partes {
            assert!(t.contains(p), "falta \"{p}\" em: {t}");
        }
    };
    // Asa presa numa aresta que já tinha duas faces, e um vértice sem uso.
    let mut m = cubo(20.0);
    let [a, b, _] = m.triangulos[0];
    m.posicoes.extend([[40.0; 3], [50.0; 3]]);
    m.triangulos.push([a, b, 8]);
    let (impede, avisos) = ver(m);
    tem(&impede, &["aresta(s) com 3 ou mais faces"]);
    tem(&avisos, &["1 vértices soltos"]);

    // Dois cubos que só dividem uma quina: separados aqui, colados no STL.
    let (impede, _) = ver(juntar(&[cubo(20.0), mover(cubo(20.0), [20.0, 20.0, 0.0])]));
    tem(&impede, &["superfícies encostadas: 1 aresta(s)"]);

    let mut m = cubo(20.0);
    m.triangulos[0].swap(1, 2);
    tem(&ver(m).0, &["3 aresta(s) com faces viradas ao contrário"]);
    tem(&ver(virar(cubo(20.0))).0, &["casca virada do avesso"]);
    tem(
        &ver(duas_esferas()).1,
        &["faces se cruzam", "encostam na mesa"],
    );

    // Mesa torta, com o tampo quase todo para um lado.
    let mesa = juntar(&[
        caixa(10.0, 10.0, 20.0),
        mover(caixa(40.0, 40.0, 5.0), [15.0, 0.0, 20.0]),
    ]);
    let (impede, avisos) = ver(mesa);
    tem(&impede, &["tomba: centro de massa", "mm fora do apoio"]);
    tem(&avisos, &["% da área em balanço"]);
    let pingo = juntar(&[cubo(20.0), mover(cubo(0.8), [0.0, 0.0, -3.0])]);
    tem(&ver(pingo).0, &["abaixo do apoio"]);

    let mut fio = esfera([0.0, 0.0, 15.0], 0.75, 4);
    fio.posicoes
        .iter_mut()
        .for_each(|p| p[2] = (p[2] - 15.0) * 20.0 + 15.0);
    tem(&ver(fio).1, &["1 fio(s) ou ponta(s) com menos de 2 mm"]);
    let mut m = cubo(20.0);
    m.posicoes
        .extend([[0.0, 0.0, 30.0], [1.0, 0.0, 30.0], [2.0, 0.0, 30.0]]);
    m.triangulos.push([8, 9, 10]);
    tem(&ver(m).1, &["1 faces sem área"]);
    assert!(analisar(&Cena::default(), "fdm").is_err());
}

#[test]
fn analise_de_varias_pecas_diz_de_quem_e() {
    let mut c = Cena::de("base", cubo(20.0));
    c.objetos.push(motor::Objeto::novo("braço", malha_furada()));
    let r = analisar(&c, "fdm").unwrap().0;
    assert!(
        r.impede.iter().any(|t| t == "braço: 3 furo(s) na malha"),
        "{:?}",
        r.impede
    );
    assert!(!r.impede.iter().any(|t| t.starts_with("base")));
}

#[test]
fn secao_e_degrau_sem_o_que_medir() {
    let m = cubo(20.0);
    assert!(
        secao(&m, DVec3::Z * 90.0, DVec3::Z)
            .unwrap_err()
            .contains("não corta")
    );
    // Sem um triângulo do lado o contorno não fecha: recusa em vez de chutar a área.
    let erros: Vec<String> = (0..m.triangulos.len())
        .filter_map(|t| {
            let mut aberta = m.clone();
            aberta.triangulos.remove(t);
            secao(&aberta, DVec3::Z * 10.0, DVec3::Z).err()
        })
        .collect();
    assert_eq!(erros.len(), 8, "os oito triângulos que o corte atravessa");
    assert!(
        erros.iter().any(|e| e.contains("a malha está aberta")),
        "{erros:?}"
    );
    assert!(
        degrau(&Arvore::nova(&m), &[])
            .unwrap_err()
            .contains("nenhum ponto")
    );
    // Longe da superfície não há perfil para medir.
    assert!(degrau(&Arvore::nova(&m), &[(DVec3::splat(90.0), DVec3::X)]).is_err());
}

/// A árvore de uma malha grande fica guardada para a próxima pergunta. Mudou um vértice que
/// seja, é outra árvore; e a malha de antes continua respondendo como antes.
#[test]
fn a_arvore_guardada_nao_serve_para_outra_malha() {
    let m = motor::formas::esfera([0.0; 3], 10.0, 5);
    assert!(m.triangulos.len() >= 20_000, "{}", m.triangulos.len());
    let alto = |m: &motor::Malha| {
        let a = Arvore::nova(m);
        a.raio(DVec3::new(0.01, 0.02, 50.0), DVec3::NEG_Z, 100.0)
            .map(|b| b.distancia)
    };
    let era = alto(&m).unwrap();
    assert!((era - 40.0).abs() < 0.05, "{era}");
    assert_eq!(alto(&m.clone()), Some(era));
    // A mesma esfera 30 mm para o lado: quem usasse a árvore de antes procuraria no lugar vazio.
    let mut n = m.clone();
    n.posicoes.iter_mut().for_each(|p| p[0] += 30.0);
    assert_eq!(alto(&n), None);
    let perto = Arvore::nova(&n).mais_perto(DVec3::new(30.0, 0.0, 12.0), 5.0);
    assert!((perto.unwrap().distancia - 2.0).abs() < 0.05);
    // Os mesmos vértices, sem as faces de cima: o raio só acha o fundo, 20 mm mais longe.
    let mut sem = m.clone();
    let topo = |t: &[u32; 3]| t.iter().all(|&v| m.posicoes[v as usize][2] > 9.5);
    sem.triangulos.retain(|t| !topo(t));
    sem.triangulos.extend([[0, 1, 2]; 1000]);
    assert!((alto(&sem).unwrap() - 60.0).abs() < 0.05);
    assert_eq!(alto(&m), Some(era));
}
