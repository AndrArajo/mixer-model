//! Passo 5.9: arrumar a malha. O que casa com o Blender está em `blender.rs`.

use crate::{
    comum::recusou,
    oficina::{abertos, arestas, caixa, faces, fazer, fazer_em, perto, recusas, ruins, vertices},
};
use motor::{Cena, Malha, formas, prontas};
use serde_json::json;

fn cubo() -> Malha {
    formas::cubo(10.0)
}

fn de(m: Malha) -> Cena {
    Cena::de("Peça", m)
}

/// O cubo com cada face solta das outras, como num STL.
fn desmanchado() -> Malha {
    let m = cubo();
    Malha {
        posicoes: m
            .triangulos
            .iter()
            .flatten()
            .map(|&v| m.posicoes[v as usize])
            .collect(),
        triangulos: (0..12).map(|f| [3 * f, 3 * f + 1, 3 * f + 2]).collect(),
        ..Malha::default()
    }
}

#[test]
fn unir_e_limpar_fecham_a_malha_solta() {
    let c = de(desmanchado());
    assert_eq!(abertos(&c.objetos[0].malha), 36);
    for (op, p) in [
        ("unir_por_distancia", json!({"mm": 0.01})),
        ("limpar", json!({"mesclar_mm": 0.01})),
    ] {
        let d = fazer(&c, op, &p).unwrap();
        let m = &d.objetos[0].malha;
        assert_eq!((m.posicoes.len(), abertos(m), ruins(m)), (8, 0, 0), "{op}");
        assert!((m.medir().volume - 1000.0).abs() < 1e-3);
    }
    // Só no topo: o resto continua solto.
    let topo = vertices(&c, |p| p.z > 9.9);
    let d = fazer_em(&c, "unir_por_distancia", &json!({"mm": 0.01}), &topo).unwrap();
    assert!((8..36).contains(&d.objetos[0].malha.posicoes.len()));
    recusas(
        &de(cubo()),
        &[
            (
                "unir_por_distancia",
                json!({"mm": 0.01}),
                "não há vértices a menos de 0.01 mm",
            ),
            ("unir_por_distancia", json!({"mm": 50}), "fora do limite"),
            ("limpar", json!({"mesclar_mm": 50}), "fora do limite"),
        ],
    );
}

/// A busca de vizinhos pula direto para os cubinhos com pontos. Aqui ela é comparada com a conta
/// que olha todos contra todos, com pontos dos dois lados do zero e em cima da divisa.
#[test]
fn unir_acha_os_mesmos_vizinhos_que_olhando_um_a_um() {
    const MM: f32 = 1.5;
    let mut n = 9_u32;
    let mut sorteio = || {
        n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        // De meio em meio milímetro muitos pontos caem bem na divisa, e a distância, no limite.
        ((n >> 16) % 49) as f32 * 0.5 - 12.0
    };
    let posicoes: Vec<[f32; 3]> = (0..900)
        .map(|_| [sorteio(), sorteio(), sorteio()])
        .collect();
    let triangulos: Vec<[u32; 3]> = (0..300).map(|f| [3 * f, 3 * f + 1, 3 * f + 2]).collect();
    // Cada ponto vai para o primeiro que ficou a até MM dele.
    let longe = |a: usize, b: usize| {
        let d = |k: usize| (posicoes[a][k] - posicoes[b][k]).powi(2);
        d(0) + d(1) + d(2) > MM * MM
    };
    let mut ficam: Vec<usize> = vec![];
    let para: Vec<usize> = (0..posicoes.len())
        .map(|i| match ficam.iter().find(|&&k| !longe(i, k)) {
            Some(&k) => k,
            None => {
                ficam.push(i);
                i
            }
        })
        .collect();
    assert!((100..800).contains(&ficam.len()), "{}", ficam.len());
    let cantos = |m: &[[f32; 3]], t: &[u32; 3]| {
        let mut l = t.map(|v| m[v as usize].map(|x| (x * 2.0) as i32));
        l.sort_unstable();
        l
    };
    let mut certo: Vec<_> = triangulos
        .iter()
        .map(|t| t.map(|v| para[v as usize] as u32))
        .filter(|[a, b, c]| a != b && b != c && a != c)
        .map(|t| cantos(&posicoes, &t))
        .collect();
    let c = de(Malha {
        posicoes: posicoes.clone(),
        triangulos,
        ..Malha::default()
    });
    let m = &fazer(&c, "unir_por_distancia", &json!({"mm": MM}))
        .unwrap()
        .objetos[0]
        .malha;
    let mut feito: Vec<_> = m
        .triangulos
        .iter()
        .map(|t| cantos(&m.posicoes, t))
        .collect();
    certo.sort_unstable();
    feito.sort_unstable();
    assert_eq!(feito, certo);
}

/// Numa área, a face repetida e a do avesso que estão longe ficam como eram.
#[test]
fn limpar_uma_area_nao_mexe_no_resto() {
    let mut c = Cena::de("Dois", formas::cubo(10.0));
    let mut longe = formas::cubo(4.0);
    longe.posicoes.iter_mut().for_each(|p| p[0] += 50.0);
    longe.triangulos.push(longe.triangulos[0]);
    longe.triangulos[5].swap(1, 2);
    c.objetos[0].malha = formas::juntar(&[c.objetos[0].malha.clone(), longe]);
    let perto = vertices(&c, |p| p.x < 20.0);
    let d = fazer_em(&c, "limpar", &json!({}), &perto).unwrap();
    assert_eq!(d.objetos[0].malha.triangulos, c.objetos[0].malha.triangulos);
    let quina = arestas(&c, |p| p.x < 4.0 && p.y > 4.9 && p.z > 9.9);
    let d = fazer_em(&c, "colapsar", &json!({}), &quina).unwrap();
    let longe = |c: &Cena| {
        let m = &c.objetos[0].malha;
        (0..m.triangulos.len())
            .filter(|&t| m.cantos(t)[0][0] > 20.0)
            .count()
    };
    assert_eq!(longe(&d), longe(&c));
    let tudo = json!({"recalcular_normais": true});
    recusou(
        fazer_em(&c, "limpar", &tudo, &perto),
        "vale para a peça inteira",
    );
    let d = fazer(&c, "limpar", &tudo).unwrap();
    assert_eq!((d.triangulos(), ruins(&d.objetos[0].malha)), (24, 0));
}

#[test]
fn limpar_tira_solto_agulha_e_face_repetida() {
    let mut m = cubo();
    let n = m.posicoes.len() as u32;
    m.posicoes.extend([[50.0, 0.0, 0.0], [0.0, 0.0, 0.0]]);
    // Uma face sem área e a mesma face três vezes.
    let t = m.triangulos[0];
    m.triangulos.extend([[t[0], t[1], t[1]], t, t]);
    let c = de(m);
    let d = fazer(&c, "limpar", &json!({})).unwrap();
    let m = &d.objetos[0].malha;
    assert_eq!((m.posicoes.len(), m.triangulos.len()), (n as usize, 12));
    assert_eq!((abertos(m), ruins(m)), (0, 0));

    // Um vértice em cima do meio de uma aresta: a agulha sai e a aresta continua fechada.
    let mut m = cubo();
    let [a, b, k] = m.triangulos[0];
    let meio = |i: usize| f32::midpoint(m.posicoes[a as usize][i], m.posicoes[b as usize][i]);
    let x = m.posicoes.len() as u32;
    m.posicoes.push([0, 1, 2].map(meio));
    m.triangulos[0] = [a, x, k];
    m.triangulos.extend([[x, b, k], [a, b, x]]);
    let c = de(m);
    assert_eq!(abertos(&c.objetos[0].malha), 0);
    let d = fazer(&c, "limpar", &json!({})).unwrap();
    let m = &d.objetos[0].malha;
    assert_eq!((abertos(m), ruins(m)), (0, 0));
    assert!((0..m.triangulos.len()).all(|f| {
        let [a, b, c] = m.cantos(f).map(glam::DVec3::from);
        (b - a).cross(c - a).length() > 1e-6
    }));
    assert!((m.medir().volume - 1000.0).abs() < 1e-3);
}

#[test]
fn colapsar_dissolver_e_apagar() {
    let c = de(prontas::grade(10.0, 10.0, [4, 4]));
    let miolo = faces(&c, |p| p.x.abs() < 2.5 && p.y.abs() < 2.5);
    let d = fazer_em(&c, "colapsar", &json!({}), &miolo).unwrap();
    assert_eq!(d.objetos[0].malha.posicoes.len(), 25 - 8);
    recusou(fazer(&c, "colapsar", &json!({})), "diga o que colapsar");

    let d = fazer(&c, "dissolver", &json!({})).unwrap();
    let m = &d.objetos[0].malha;
    assert!((m.medir().area - 100.0).abs() < 1e-3 && m.triangulos.len() < 32);
    recusou(
        fazer(&de(cubo()), "dissolver", &json!({"angulo_graus": 5})),
        "não há vértice sobrando",
    );
    recusas(
        &c,
        &[("dissolver", json!({"angulo_graus": 200}), "fora do limite")],
    );

    let lado = faces(&c, |p| p.x > 2.5);
    let d = fazer_em(&c, "apagar", &json!({}), &lado).unwrap();
    perto(caixa(&d, 0)[1], [2.5, 5.0, 0.0]);
    let quina = vertices(&c, |p| p.x > 4.9 && p.y > 4.9);
    let d = fazer_em(&c, "apagar", &json!({"o_que": "vertices"}), &quina).unwrap();
    assert!(d.objetos[0].malha.triangulos.len() < 32);
    recusou(
        fazer_em(&c, "apagar", &json!({}), &quina),
        "a área não tem nenhuma face inteira",
    );
    recusou(fazer(&c, "apagar", &json!({})), "diga a área a apagar");
    recusou(
        fazer_em(&c, "apagar", &json!({}), &faces(&c, |_| true)),
        "isso apagaria a peça inteira",
    );
}

#[test]
fn colapsar_nao_dobra_a_malha() {
    // Colapsar uma aresta do gargalo de uma ampulheta de seis lados quebraria a malha.
    let c = de(cubo());
    let topo = faces(&c, |p| p.z > 9.9);
    let r = fazer_em(&c, "colapsar", &json!({}), &topo).unwrap();
    let m = &r.objetos[0].malha;
    // O topo inteiro vira um ponto: uma pirâmide.
    assert_eq!((m.posicoes.len(), abertos(m), ruins(m)), (5, 0, 0));
    assert!((m.medir().volume - 1000.0 / 3.0).abs() < 0.01);
}

#[test]
fn normais_olham_para_fora_ate_no_vao() {
    let mut m = formas::juntar(&[cubo(), formas::esfera([0.0, 0.0, 5.0], 3.0, 2)]);
    // O vão de dentro olha para o ar dele.
    m.triangulos[12..].iter_mut().for_each(|t| t.swap(0, 1));
    let certa = de(m.clone());
    let volume = m.medir().volume;
    for f in [1, 5, 30, 31, 90] {
        m.triangulos[f].swap(1, 2);
    }
    let c = de(m);
    let d = fazer(&c, "normais", &json!({})).unwrap();
    assert!((d.objetos[0].malha.medir().volume - volume).abs() < 1e-3);
    assert_eq!(ruins(&d.objetos[0].malha), 0);
    recusou(
        fazer(&certa, "normais", &json!({})),
        "todas as faces já olham para fora",
    );
    let topo = faces(&c, |p| p.z > 9.9);
    recusou(
        fazer_em(&c, "normais", &json!({}), &topo),
        "consertar vale para a peça inteira",
    );
    let d = fazer_em(
        &certa,
        "normais",
        &json!({"acao": "inverter"}),
        &faces(&certa, |p| p.z > 9.9),
    )
    .unwrap();
    assert_eq!(ruins(&d.objetos[0].malha), 4);
}

#[test]
fn cascas_e_fragmentos_pequenos_saem_e_o_resto_fica() {
    let bola = |x: f64, r: f64| formas::esfera([x, 0.0, 5.0], r, 1);
    let c = de(formas::juntar(&[
        cubo(),
        bola(8.0, 0.4),
        bola(12.0, 2.0),
        bola(5.0, 0.6),
    ]));
    let quantas = |c: &Cena| c.objetos[0].malha.triangulos.len();
    let p = json!({"max_faces": 100, "max_tamanho_mm": 1.0});
    assert_eq!(
        quantas(&fazer(&c, "apagar_cascas_pequenas", &p).unwrap()),
        12 + 160
    );
    let p = json!({"max_faces": 100, "max_tamanho_mm": 1.5});
    assert_eq!(
        quantas(&fazer(&c, "apagar_cascas_pequenas", &p).unwrap()),
        12 + 80
    );
    let perto_da_bola = faces(&c, |p| p.x > 7.0 && p.x < 9.0);
    let d = fazer_em(&c, "apagar_cascas_pequenas", &p, &perto_da_bola).unwrap();
    assert_eq!(quantas(&d), 12 + 160, "só a que está na área");
    recusou(
        fazer(&de(cubo()), "apagar_cascas_pequenas", &p),
        "não há casca solta desse tamanho",
    );
    recusas(
        &c,
        &[(
            "apagar_cascas_pequenas",
            json!({"max_faces": 0}),
            "fora do limite",
        )],
    );

    // A que atravessa o cubo fica presa ao imprimir.
    let d = fazer(
        &c,
        "remover_fragmentos",
        &json!({"volume_min_mm3": 1, "pct_min": 0}),
    )
    .unwrap();
    assert_eq!(quantas(&d), 12 + 160);
    let p = json!({"volume_min_mm3": 1, "pct_min": 0, "so_flutuantes": false});
    assert_eq!(
        quantas(&fazer(&c, "remover_fragmentos", &p).unwrap()),
        12 + 80
    );
    recusou(
        fazer(&de(cubo()), "remover_fragmentos", &json!({})),
        "não há pedaço solto abaixo desse volume",
    );
}

#[test]
fn buracos_fecham_e_seguem_a_curva() {
    let c = de(formas::malha_furada());
    let d = fazer(&c, "preencher_buracos", &json!({"max_perimetro_mm": 60})).unwrap();
    let m = &d.objetos[0].malha;
    assert_eq!((abertos(m), ruins(m)), (0, 0));
    let inteira = formas::esfera([0.0; 3], 10.0, 3).medir().volume;
    assert!((m.medir().volume - inteira).abs() < inteira * 0.01);
    // O maior fica quando passa do limite.
    let p = json!({"max_perimetro_mm": 8});
    let d = fazer(&c, "preencher_buracos", &p).unwrap();
    assert!(abertos(&d.objetos[0].malha) > 3);
    recusou(
        fazer(&c, "preencher_buracos", &json!({"max_perimetro_mm": 0.5})),
        "não há furo com até 0.5 mm de contorno na área; maiores, há 3",
    );
}

/// Uma chapa de 20 × 20 em quadrados de 2 mm, olhando para cima.
fn chapa() -> Cena {
    let forma = json!({"tipo": "grade", "lados": [20, 20], "divisoes": [10, 10]});
    fazer(&Cena::default(), "criar", &json!({"forma": forma})).unwrap()
}

fn para_cima(c: &Cena) -> usize {
    let m = &c.objetos[0].malha;
    (0..m.triangulos.len())
        .filter(|&f| {
            let [a, b, c] = m.cantos(f).map(glam::DVec3::from);
            (b - a).cross(c - a).z > 0.0
        })
        .count()
}

#[test]
fn na_chapa_aberta_vale_o_lado_da_maioria() {
    let c = chapa();
    assert_eq!(para_cima(&c), 200);
    let virar = |l: std::ops::Range<usize>| {
        let mut c = c.clone();
        c.objetos[0].malha.uv = vec![[[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]; 200];
        let t = &mut c.objetos[0].malha.triangulos;
        t[l].iter_mut().for_each(|t| t.swap(1, 2));
        fazer(&c, "normais", &json!({})).unwrap()
    };
    let d = virar(0..30);
    assert_eq!(para_cima(&d), 200);
    // A textura do canto vai com ele.
    assert_eq!(d.objetos[0].malha.uv[0][1], [0.0, 1.0]);
    assert_eq!(d.objetos[0].malha.uv[199][1], [1.0, 0.0]);
    assert_eq!(para_cima(&virar(0..170)), 0);
}

/// Duas peças que se encostam na mesma face viram uma só, sem parede no meio.
#[test]
fn unir_tira_a_parede_entre_duas_iguais() {
    let a = cubo();
    let mut b = a.clone();
    b.posicoes.iter_mut().for_each(|p| p[0] = 10.0 - p[0]);
    b.triangulos.iter_mut().for_each(|t| t.swap(1, 2));
    let c = de(formas::juntar(&[a, b]));
    let d = fazer(&c, "unir_por_distancia", &json!({"mm": 0.001})).unwrap();
    let m = &d.objetos[0].malha;
    assert_eq!((m.triangulos.len(), m.posicoes.len()), (20, 12));
    assert_eq!((abertos(m), ruins(m)), (0, 0));
    assert!((m.medir().volume - 2000.0).abs() < 1e-3);
}

#[test]
fn colapsar_some_com_o_que_fica_sem_volume() {
    let quatro = Malha {
        posicoes: vec![
            [30.0, 0.0, 0.0],
            [34.0, 0.0, 0.0],
            [30.0, 4.0, 0.0],
            [30.0, 0.0, 4.0],
        ],
        triangulos: vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]],
        ..Malha::default()
    };
    let c = de(formas::juntar(&[cubo(), quatro]));
    let uma = arestas(&c, |p| p.distance(glam::DVec3::new(32.0, 0.0, 0.0)) < 0.1);
    let d = fazer_em(&c, "colapsar", &json!({}), &uma).unwrap();
    let m = &d.objetos[0].malha;
    assert_eq!((m.triangulos.len(), abertos(m), ruins(m)), (12, 0, 0));
}

#[test]
fn o_remendo_comprido_e_o_torto_fecham() {
    let c = chapa();
    // Uma vala de 2 × 16 no meio: a tampa ganha pontos e fica no plano, sem face virada.
    let vala = faces(&c, |p| p.y > 0.0 && p.y < 2.0 && p.x.abs() < 8.0);
    let furada = fazer_em(&c, "apagar", &json!({}), &vala).unwrap();
    assert_eq!(abertos(&furada.objetos[0].malha), 40 + 18);
    for suavizar in [0, 3] {
        let p = json!({"max_perimetro_mm": 40, "suavizar_iter": suavizar});
        let d = fazer(&furada, "preencher_buracos", &p).unwrap();
        let m = &d.objetos[0].malha;
        assert_eq!((abertos(m), ruins(m)), (40, 0));
        assert_eq!(para_cima(&d), m.triangulos.len());
        assert!((m.medir().area - 400.0).abs() < 1e-2);
    }

    // Uma faixa que desce pelos dois lados do cubo: vista de cima, a borda se cruza.
    let c = fazer(&de(cubo()), "subdividir", &json!({"vezes": 3})).unwrap();
    let faixa = faces(&c, |p| p.y.abs() < 1.2 && p.z > 3.0);
    let furada = fazer_em(&c, "apagar", &json!({}), &faixa).unwrap();
    assert!(abertos(&furada.objetos[0].malha) > 20);
    let p = json!({"max_perimetro_mm": 100});
    let d = fazer(&furada, "preencher_buracos", &p).unwrap();
    assert_eq!(abertos(&d.objetos[0].malha), 0);
}

/// O consertador de furo comum, do começo ao fim.
fn tampar(c: &Cena, p: serde_json::Value) -> Malha {
    let mut d = fazer(c, "preencher_buracos", &p).unwrap();
    d.objetos.remove(0).malha
}

/// O cubo de lado 10 em quadradinhos de 1,25 mm, sem as faces que `sai` escolhe.
fn cubo_sem(sai: impl Fn(glam::DVec3) -> bool) -> Cena {
    let c = fazer(&de(cubo()), "subdividir", &json!({"vezes": 3})).unwrap();
    let l = faces(&c, sai);
    fazer_em(&c, "apagar", &json!({}), &l).unwrap()
}

#[test]
fn o_furo_plano_fecha_reto_e_do_tamanho_da_malha() {
    let c = cubo_sem(|p| p.z > 9.99 && p.x.abs() < 2.5 && p.y.abs() < 2.5);
    assert_eq!(abertos(&c.objetos[0].malha), 16);
    for suavizar in [0, 1, 10] {
        let m = tampar(
            &c,
            json!({"max_perimetro_mm": 20.1, "suavizar_iter": suavizar}),
        );
        assert_eq!((abertos(&m), ruins(&m)), (0, 0));
        assert!((m.medir().volume - 1000.0).abs() < 1e-3);
        assert!((m.medir().area - 600.0).abs() < 1e-3);
        // Reta, a tampa só liga a borda; alisada, ganha pontos do tamanho dos de em volta.
        let pontos = m.posicoes.len() - c.objetos[0].malha.posicoes.len();
        assert_eq!(pontos > 0, suavizar > 0, "{suavizar}: {pontos}");
    }
    // O contorno tem 20 mm: com menos do que isso ele fica.
    recusas(
        &c,
        &[(
            "preencher_buracos",
            json!({"max_perimetro_mm": 19.9}),
            "não há furo com até 19.9 mm de contorno na área; maiores, há 1",
        )],
    );
}

#[test]
fn so_fecha_o_furo_da_area() {
    let c = cubo_sem(|p| p.z.abs() > 0.01 && p.z < 9.99 && p.x > 4.99 && p.y.abs() < 1.25);
    let c = {
        let l = faces(&c, |p| {
            p.x < -4.99 && p.y.abs() < 1.25 && p.z > 2.5 && p.z < 5.0
        });
        fazer_em(&c, "apagar", &json!({}), &l).unwrap()
    };
    let todos = abertos(&c.objetos[0].malha);
    let lado = vertices(&c, |p| p.x < 0.0);
    let p = json!({"max_perimetro_mm": 100});
    let d = fazer_em(&c, "preencher_buracos", &p, &lado).unwrap();
    assert_eq!(abertos(&d.objetos[0].malha), todos - 8);
    let meio = vertices(&c, |p| p.z > 9.0 && p.x.abs() < 2.0);
    recusou(
        fazer_em(&c, "preencher_buracos", &p, &meio),
        "maiores, há 0",
    );
}

#[test]
fn a_tampa_segue_o_canto() {
    // O canto do cubo sumiu: a borda não cabe num plano, e a tampa passa por dentro dele.
    let perto = |p: glam::DVec3| p.distance(glam::DVec3::new(5.0, 5.0, 10.0)) < 3.0;
    let c = cubo_sem(perto);
    for suavizar in [0, 3] {
        let p = json!({"max_perimetro_mm": 60, "suavizar_iter": suavizar});
        let m = tampar(&c, p);
        assert_eq!((abertos(&m), ruins(&m)), (0, 0));
        let v = m.medir().volume;
        assert!((960.0..1000.0).contains(&v), "{v}");
    }
}

#[test]
fn a_tampa_nao_repete_aresta_que_ja_existe() {
    // Um tetraedro alto preso por fora na diagonal do furo: a tampa quadrada passaria
    // pela mesma aresta, que ficaria com quatro faces.
    let m = Malha {
        posicoes: vec![
            [0.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [4.0, 4.0, 0.0],
            [0.0, 4.0, 0.0],
            [2.0, 2.0, -4.0],
            [2.0, 2.0, 5.0],
            [2.0, 3.0, 6.0],
        ],
        triangulos: vec![
            [1, 0, 4],
            [2, 1, 4],
            [3, 2, 4],
            [0, 3, 4],
            [0, 2, 5],
            [2, 0, 6],
            [0, 5, 6],
            [5, 2, 6],
        ],
        ..Malha::default()
    };
    let outra = Malha {
        triangulos: m
            .triangulos
            .iter()
            .map(|t| t.map(|v| [1, 2, 3, 0, 4, 5, 6][v as usize]))
            .collect(),
        ..m.clone()
    };
    // Uma das duas diagonais é a que a tampa escolhe: nas duas ela sai limpa.
    for m in [m, outra] {
        let m = tampar(&de(m), json!({"max_perimetro_mm": 20, "suavizar_iter": 0}));
        assert_eq!((abertos(&m), ruins(&m)), (0, 0));
    }
}

#[test]
fn a_borda_que_se_cruza_fecha_em_leque() {
    // Uma faixa em pé que segue um oito, com um laço maior do que o outro: vista de cima,
    // cada borda passa por cima dela mesma, e nenhuma tampa reta serve.
    const N: u32 = 24;
    let borda = |desce: f32| {
        (0..N).map(move |k| {
            let t = (k as f32 + 0.5) * std::f32::consts::TAU / N as f32;
            let x = t.sin() * if t.sin() > 0.0 { 10.0 } else { 6.0 };
            [x, 5.0 * (2.0 * t).sin(), 2.0 * t.cos() - desce]
        })
    };
    let faixa = Malha {
        posicoes: borda(0.0).chain(borda(1.0)).collect(),
        triangulos: (0..N)
            .flat_map(|a| {
                let b = (a + 1) % N;
                [[a, b, a + N], [b, b + N, a + N]]
            })
            .collect(),
        ..Malha::default()
    };
    let c = de(faixa);
    assert_eq!(abertos(&c.objetos[0].malha), 2 * N as usize);
    let m = tampar(&c, json!({"max_perimetro_mm": 200, "suavizar_iter": 0}));
    assert_eq!((abertos(&m), ruins(&m)), (0, 0));
    // Um ponto novo no meio de cada borda, e um triângulo para cada lado dela.
    assert_eq!(m.posicoes.len(), 2 * N as usize + 2);
    assert_eq!(m.triangulos.len(), 4 * N as usize);
}
