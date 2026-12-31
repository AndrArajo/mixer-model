//! A malha viva: só o pedaço tocado muda, e desfazer devolve os mesmos bits.

use super::{aberto, altura, bits, cena, folha, pincel, pontos, traco};
use crate::comum::{recusou, torneada};
use glam::{DQuat, DVec3};
use motor::{
    Cena, Malha,
    escultura::{barro::Barro, pincel::TETO_MM},
    formas::{esfera, juntar},
};
use serde_json::{Value, json};

fn linha(x: f64) -> Value {
    json!([[-x, 0, 0], [x, 0, 0]])
}

#[test]
fn sem_acumular_a_altura_nunca_passa_do_pedido() {
    let c = cena(folha(120, 0.25, 0.0));
    let mut b = aberto(&c);
    let p = pincel(2.0, 0.4, json!({}));
    let feito = b.tracar(&p, &traco(linha(8.0), json!({}))).unwrap();
    let l = pontos(&b, &c);
    assert!((feito.maior_mm - 0.4).abs() < 1e-5, "{feito:?}");
    // Entre duas batidas falta no máximo `1 - queda(1 - e/2)`: 2,8% com e = 0,2.
    for x in -7..=7 {
        let z = altura(&l, f64::from(x), 0.0);
        assert!((0.4 * 0.972 - 1e-5..=0.4 + 1e-5).contains(&z), "{z} em {x}");
    }
    let andou = l.iter().filter(|p| p.z != 0.0);
    assert!(andou.clone().all(|p| p.y.abs() < 2.0 && p.x.abs() < 10.0));
    assert_eq!(andou.count(), feito.pontos);
}

/// Uma folha que segue o perfil `[x, z]`, esticada em Y, com o meio em y = 0.
fn dobrada(perfil: &[[f64; 2]], passo: f64) -> Malha {
    let mut l = vec![perfil[0]];
    for p in perfil.windows(2) {
        let ([a, b], [c, d]) = (p[0], p[1]);
        let n = ((c - a).hypot(d - b) / passo).ceil() as u32;
        l.extend((1..=n).map(|k| {
            let f = f64::from(k) / f64::from(n);
            [a + (c - a) * f, b + (d - b) * f]
        }));
    }
    let (n, linhas) = (l.len() as u32, (24.0 / passo) as u32);
    let mut m = Malha::default();
    for y in 0..=linhas {
        let y = f64::from(y) * passo - 12.0;
        let em = |p: &[f64; 2]| [p[0] as f32, y as f32, p[1] as f32];
        m.posicoes.extend(l.iter().map(em));
    }
    for y in 0..linhas {
        for x in 0..n - 1 {
            let a = y * n + x;
            let (b, c, d) = (a + 1, a + n, a + n + 1);
            m.triangulos.extend([[a, b, d], [a, d, c]]);
        }
    }
    m
}

/// Uma dobra em V, com `boca` mm entre as bordas e `fundo` mm até embaixo.
fn em_v(boca: f64, fundo: f64) -> Vec<[f64; 2]> {
    let x = boca / 2.0;
    vec![
        [-10.0, 0.0],
        [-x, 0.0],
        [0.0, -fundo],
        [x, 0.0],
        [10.0, 0.0],
    ]
}

/// Uma onda com um vale em x = 0.
fn em_onda(alto: f64, volta: f64) -> Vec<[f64; 2]> {
    let onda = |k: i32| {
        let x = f64::from(k) * 0.05;
        [x, -alto * (x / volta * std::f64::consts::TAU).cos()]
    };
    (-200..=200).map(onda).collect()
}

/// O arredondamento de cada ponto ao virar `f32`, em mm, com sobra.
const F32: f64 = 1e-4;

/// O maior caminho de um ponto, em partes de `mm`, com o traço dado, acumulando.
fn em_partes(c: &Cena, raio: f64, mm: f64, pontos: Value, muda: Value) -> f64 {
    let p = pincel(raio, mm, json!({"acumular": true}));
    let feito = aberto(c).tracar(&p, &traco(pontos, muda)).unwrap();
    feito.maior_mm / mm
}

/// O nome, a peça e os dois traços: por cima da dobra e ao longo do vale.
type Dobra = (String, Cena, [Vec<[f64; 3]>; 2]);

fn dobras() -> Vec<Dobra> {
    let v = [(3.0, 1.5), (1.6, 1.0), (0.8, 1.0), (0.8, 3.0), (0.4, 1.0)];
    let v = v.map(|(b, f)| (format!("V de {b} por {f}"), em_v(b, f), f));
    let onda = [(0.3, 2.0), (0.5, 2.0), (1.0, 4.0)];
    let onda = onda.map(|(a, v)| (format!("onda de {a} por {v}"), em_onda(a, v), a));
    let um = |(nome, perfil, fundo): (String, Vec<[f64; 2]>, f64)| {
        let meio = perfil.iter().filter(|p| p[0].abs() <= 6.0);
        // O V só tem os cantos: faltam as pontas do traço.
        let mut por_cima: Vec<[f64; 3]> = meio.map(|p| [p[0], 0.0, p[1]]).collect();
        if por_cima.len() < 5 {
            por_cima.insert(0, [-6.0, 0.0, 0.0]);
            por_cima.push([6.0, 0.0, 0.0]);
        }
        let no_vale = vec![[0.0, -6.0, -fundo], [0.0, 6.0, -fundo]];
        (nome, cena(dobrada(&perfil, 0.12)), [por_cima, no_vale])
    };
    v.into_iter().chain(onda).map(um).collect()
}

/// O mesmo caminho, ida e volta tantas vezes.
fn vai_e_volta(l: &[[f64; 3]], vezes: usize) -> Value {
    let mut todos = l.to_vec();
    for k in 1..vezes {
        let mut l = l.to_vec();
        if k % 2 == 1 {
            l.reverse();
        }
        todos.extend_from_slice(&l[1..]);
    }
    json!(todos)
}

#[test]
fn na_dobra_um_traco_sobe_so_o_pedido_mesmo_indo_e_voltando() {
    let mm = 0.05;
    let mut fora = Vec::new();
    for (nome, c, tracos) in dobras() {
        for (l, onde) in tracos.iter().zip(["por cima", "no vale"]) {
            for raio in [1.0, 2.0, 3.0] {
                let deu = [1, 2, 3].map(|n| em_partes(&c, raio, mm, vai_e_volta(l, n), json!({})));
                println!("{nome}, {onde}, raio {raio}: {deu:.3?}");
                if !deu.iter().all(|d| (0.97..=1.0 + F32 / mm).contains(d)) {
                    fora.push(format!("{nome}, {onde}, raio {raio}: {deu:.3?}"));
                }
            }
        }
    }
    assert!(fora.is_empty(), "{fora:#?}");
}

#[test]
fn acumulando_um_traco_ligado_nunca_passa_do_pedido() {
    let c = cena(folha(120, 0.25, 0.0));
    let ate = |pontos: Value, muda: Value, menos: f64| {
        let d = em_partes(&c, 2.0, 0.4, pontos, muda);
        assert!((menos..=1.0 + F32 / 0.4).contains(&d), "{d}");
    };
    let reta = [[-8.0, 0.0, 0.0], [8.0, 0.0, 0.0]];
    for vezes in [1, 2, 3] {
        ate(vai_e_volta(&reta, vezes), json!({}), 0.97);
    }
    for semente in 0..5 {
        let t = json!({"tremor": {"parte": 0.3, "semente": semente}});
        ate(json!(reta), t, 0.9);
    }
    let canto = json!([[-8, -4, 0], [2, -4, 0], [2, 8, 0]]);
    ate(canto.clone(), json!({}), 0.97);
    ate(canto, json!({"tipo": "curva"}), 0.97);
    // Um laço que cruza por cima dele mesmo.
    let laco = json!([[-8, 0, 0], [6, 0, 0], [6, 6, 0], [0, 6, 0], [0, -8, 0]]);
    ate(laco, json!({}), 0.97);
    ate(
        json!([[0, 0, 0], [2, 0, 0]]),
        json!({"tipo": "ancorado"}),
        1.0 - F32,
    );
}

#[test]
fn dois_tracos_iguais_somam_o_dobro() {
    let c = cena(folha(120, 0.25, 0.0));
    for acumular in [false, true] {
        let mut b = aberto(&c);
        let p = pincel(2.0, 0.4, json!({"acumular": acumular}));
        for vez in [1.0, 2.0] {
            b.tracar(&p, &traco(linha(8.0), json!({}))).unwrap();
            let z = altura(&pontos(&b, &c), 0.0, 0.0);
            assert!((0.97 * 0.4 * vez..=0.4 * vez + F32).contains(&z), "{z}");
        }
    }
}

#[test]
fn parado_cada_batida_solta_soma_a_forca_dela() {
    let c = cena(folha(120, 0.25, 0.0));
    let deu = |pontos: Value, tipo: Value, certo: f64| {
        let d = em_partes(&c, 2.0, 0.4, pontos, json!({"tipo": tipo}));
        assert!((d - certo).abs() <= F32 / 0.4, "{d}, e não {certo}");
    };
    for n in [1, 3, 7] {
        deu(json!(vec![[0, 0, 0]; n]), json!("pontos"), n as f64);
    }
    // Um segundo parado: a primeira batida e mais uma a cada tempo.
    for (ritmo, forca) in [(4.0, 0.2), (9.0, 1.0)] {
        let mao = [0, 1].map(|t| json!({"em": [0, 0, 0], "t": t, "pressao": forca}));
        let tipo = json!({"aerografo": {"por_segundo": ritmo}});
        deu(json!(mao), tipo, (ritmo + 1.0) * forca);
    }
}

#[test]
fn o_traco_que_passaria_do_teto_e_recusado_inteiro() {
    let c = cena(folha(80, 0.25, 0.0));
    // 0,5 mm em cada batida: vinte dão o teto exato, e mais uma passa.
    for mm in [0.5, -0.5] {
        let mut b = aberto(&c);
        let era = bits(&b, &c);
        let p = pincel(5.0, mm, json!({"acumular": true}));
        let t = |n: usize| traco(json!(vec![[0, 0, 0]; n]), json!({"tipo": "pontos"}));
        let e = b.tracar(&p, &t(21)).unwrap_err();
        for diz in ["10.50 mm", "(0.00, 0.00, 0.00)", "até 10 mm", "batidas"] {
            assert!(e.contains(diz), "{e}");
        }
        assert_eq!(bits(&b, &c), era);
        assert!(!b.mudou());
        let feito = b.tracar(&p, &t(20)).unwrap();
        assert!((feito.maior_mm - TETO_MM).abs() <= F32, "{feito:?}");
    }
    // Conta o que o ponto anda: com a metade presa pela área, cabe o dobro de batidas.
    let livre = vec![0.5; c.objetos[0].malha.posicoes.len()];
    let mut b = Barro::abrir(&c, 0, livre).unwrap();
    let p = pincel(5.0, 1.0, json!({"acumular": true}));
    let t = |n: usize| traco(json!(vec![[0, 0, 0]; n]), json!({"tipo": "pontos"}));
    recusou(b.tracar(&p, &t(21)), "10.50 mm");
    b.tracar(&p, &t(20)).unwrap();
}

#[test]
fn a_volta_e_a_mesma_com_qualquer_numero_de_nucleos() {
    let c = cena(dobrada(&em_v(0.8, 1.0), 0.12));
    let com = |n: usize| {
        let nucleos = rayon::ThreadPoolBuilder::new().num_threads(n).build();
        nucleos.unwrap().install(|| {
            let mut b = aberto(&c);
            let l = [
                [-6.0, 1.0, 0.0],
                [-0.4, 1.0, 0.0],
                [0.0, 1.0, -1.0],
                [0.4, 1.0, 0.0],
                [6.0, 1.0, 0.0],
            ];
            let muda = json!({
                "tremor": {"parte": 0.3, "semente": 5},
                "simetria": {"centro": [0, 0, 0], "eixos": ["y"]},
            });
            let p = pincel(2.0, 0.05, json!({"acumular": true}));
            let feito = b.tracar(&p, &traco(vai_e_volta(&l, 2), muda)).unwrap();
            (feito, bits(&b, &c))
        })
    };
    let um = com(1);
    assert_eq!(um, com(3));
}

#[test]
fn a_esfera_cresce_para_fora_e_negativo_afunda() {
    let c = cena(esfera([0.0; 3], 10.0, 5));
    let era = pontos(&aberto(&c), &c);
    for mm in [0.5, -0.5] {
        let mut b = aberto(&c);
        b.tracar(
            &pincel(3.0, mm, json!({})),
            &traco(json!([[0, 0, 10]]), json!({})),
        )
        .unwrap();
        for (p, q) in pontos(&b, &c).iter().zip(&era) {
            if q.distance(DVec3::Z * 10.0) >= 3.0 {
                assert_eq!(p, q);
            } else {
                assert!((p.length() - q.length()) * mm >= 0.0);
            }
        }
        let topo = altura(&pontos(&b, &c), 0.0, 0.0);
        assert!((topo - 10.0 - mm).abs() < 0.01, "{topo}");
    }
}

#[test]
fn desfazer_e_refazer_devolvem_os_mesmos_bits() {
    let c = cena(esfera([3.0, 1.0, 2.0], 10.0, 5));
    let mut b = aberto(&c);
    let p = pincel(3.0, 0.37, json!({}));
    let mut fotos = vec![bits(&b, &c)];
    for x in [[3, 1, 12], [5, 1, 11], [3, 9, 6]] {
        b.tracar(&p, &traco(json!([x]), json!({}))).unwrap();
        fotos.push(bits(&b, &c));
    }
    for f in fotos.iter().rev().skip(1) {
        assert!(b.desfazer());
        assert_eq!(&bits(&b, &c), f);
    }
    assert!(!b.desfazer());
    for f in &fotos[1..] {
        assert!(b.refazer());
        assert_eq!(&bits(&b, &c), f);
    }
    assert!(!b.refazer());
    // Traço novo depois de desfazer: o que tinha sido desfeito não volta mais.
    b.desfazer();
    b.tracar(&p, &traco(json!([[-7, 1, 2]]), json!({})))
        .unwrap();
    assert!(!b.refazer());
}

#[test]
fn gravar_e_abrir_no_meio_da_o_mesmo() {
    let mut c = cena(esfera([0.1, 0.2, 0.3], 10.0, 5));
    c.objetos[0].posicao = [1.0 / 3.0, 7.7, 0.1];
    c.objetos[0].rotacao = DQuat::from_rotation_x(0.4).to_array();
    let p = pincel(3.0, 0.37, json!({}));
    let l = [[1.0, 8.0, 10.0], [3.0, 8.0, 9.0]].map(|x| traco(json!([x]), json!({})));
    let mut seguidos = aberto(&c);
    l.iter().for_each(|t| {
        seguidos.tracar(&p, t).unwrap();
    });
    let mut meio = c.clone();
    let mut b = aberto(&c);
    b.tracar(&p, &l[0]).unwrap();
    b.fechar(&mut meio);
    let mut b = aberto(&meio);
    b.tracar(&p, &l[1]).unwrap();
    assert_eq!(bits(&seguidos, &c), bits(&b, &meio));
}

#[test]
fn a_resposta_nao_muda_com_os_nucleos() {
    let c = cena(esfera([0.0; 3], 10.0, 6));
    let com = |n: usize| {
        let nucleos = rayon::ThreadPoolBuilder::new().num_threads(n).build();
        nucleos.unwrap().install(|| {
            let mut b = aberto(&c);
            let s = json!({
                "tipo": "curva", "tremor": {"parte": 0.3, "semente": 5},
                "simetria": {"centro": [0, 0, 0], "eixos": ["x"]},
            });
            let pontos = json!([[1, 0, 10], [5, 3, 8], [8, -2, 5], [2, -8, 5]]);
            let l = [false, true].map(|acumular| {
                let p = pincel(2.5, 0.2, json!({"acumular": acumular}));
                b.tracar(&p, &traco(pontos.clone(), s.clone())).unwrap()
            });
            (l, bits(&b, &c))
        })
    };
    let um = com(1);
    assert_eq!(um, com(3));
    assert_eq!(um, com(4));
}

#[test]
fn a_peca_girada_com_escala_e_espelhada_sobe_os_mesmos_mm() {
    for escala in [
        [1.0, 1.0, 1.0],
        [2.0, 2.0, 2.0],
        [-1.0, 1.0, 1.0],
        [0.5, 1.0, 2.0],
    ] {
        let mut c = cena(folha(80, 0.25, 0.0));
        c.objetos[0].escala = escala;
        c.objetos[0].posicao = [10.0, -20.0, 30.0];
        let giro = DQuat::from_rotation_y(0.7);
        c.objetos[0].rotacao = giro.to_array();
        // Espelhar vira os triângulos ao abrir: a frente é a mesma de quem olha de cima.
        let normal = giro * DVec3::Z;
        let (m, era) = (DVec3::new(10.0, -20.0, 30.0), pontos(&aberto(&c), &c));
        let mut b = aberto(&c);
        let feito = b
            .tracar(
                &pincel(2.0, 0.5, json!({})),
                &traco(json!([m.to_array()]), json!({})),
            )
            .unwrap();
        assert!((feito.maior_mm - 0.5).abs() < 1e-4, "{escala:?}: {feito:?}");
        let soma: f64 = pontos(&b, &c)
            .iter()
            .zip(&era)
            .map(|(p, q)| (*p - *q).dot(normal))
            .sum();
        assert!(soma > 1.0, "{escala:?}: {soma}");
    }
}

/// Duas folhas uma em cima da outra, a de baixo olhando para baixo.
fn aba(vao: f64) -> (Cena, usize) {
    let (cima, mut baixo) = (folha(40, 0.25, 0.0), folha(40, 0.25, -vao));
    baixo.triangulos.iter_mut().for_each(|t| t.swap(1, 2));
    let n = cima.posicoes.len();
    (cena(juntar(&[cima, baixo])), n)
}

#[test]
fn so_o_ligado_e_so_a_frente_separam_o_outro_lado() {
    let (c, n) = aba(0.5);
    let era = bits(&aberto(&c), &c);
    let mexeu_embaixo = |muda: Value| {
        let mut b = aberto(&c);
        b.tracar(
            &pincel(2.0, 0.2, muda),
            &traco(json!([[0, 0, 0.1]]), json!({})),
        )
        .unwrap();
        let l = bits(&b, &c);
        assert_ne!(l[..n], era[..n]);
        l[n..] != era[n..]
    };
    assert!(!mexeu_embaixo(json!({})));
    assert!(mexeu_embaixo(json!({"so_ligado": false})));
    assert!(!mexeu_embaixo(
        json!({"so_ligado": false, "so_frente": true})
    ));
}

#[test]
fn a_protecao_segura_de_todo_ou_em_parte() {
    let c = cena(folha(40, 0.25, 0.0));
    let era = pontos(&aberto(&c), &c);
    let livre: Vec<f32> = era
        .iter()
        .map(|p| {
            if p.x < 0.0 {
                0.0
            } else if p.x < 1.0 {
                0.5
            } else {
                1.0
            }
        })
        .collect();
    let mut b = Barro::abrir(&c, 0, livre).unwrap();
    let p = pincel(3.0, 0.5, json!({"queda": {"curva": "constante"}}));
    let feito = b.tracar(&p, &traco(json!([[0, 0, 0]]), json!({}))).unwrap();
    assert!(feito.seguros > 50);
    for q in pontos(&b, &c) {
        let certo = match (q.x, q.x.hypot(q.y) < 3.0) {
            (x, true) if x >= 1.0 => 0.5,
            (x, true) if x >= 0.0 => 0.25,
            _ => 0.0,
        };
        assert!((q.z - certo).abs() < 1e-6, "{q}");
    }
    let mut b = Barro::abrir(&c, 0, vec![0.0; era.len()]).unwrap();
    recusou(
        b.tracar(&p, &traco(json!([[0, 0, 0]]), json!({}))),
        "todos presos",
    );
    assert!(!b.desfazer());
    recusou(
        Barro::abrir(&c, 0, vec![1.0]).map(|_| ()),
        "a proteção tem 1 pontos",
    );
    let vazia = cena(Malha::default());
    recusou(
        Barro::abrir(&vazia, 0, vec![]).map(|_| ()),
        "não tem triângulos",
    );
}

#[test]
fn a_borda_aberta_nao_anda() {
    let c = cena(folha(20, 0.25, 0.0));
    let mut b = aberto(&c);
    b.tracar(
        &pincel(4.0, 0.5, json!({})),
        &traco(json!([[2, 0, 0]]), json!({})),
    )
    .unwrap();
    let l = pontos(&b, &c);
    let na_borda = |p: &&DVec3| p.x.abs() == 2.5 || p.y.abs() == 2.5;
    assert!(l.iter().filter(na_borda).all(|p| p.z == 0.0));
    assert!(l.iter().any(|p| p.z > 0.4));
}

#[test]
fn o_ponto_com_muitas_faces_em_volta_tambem_anda() {
    let c = cena(torneada(&[[5.0, 0.0], [5.0, 4.0]], 48));
    let mut b = aberto(&c);
    let p = pincel(4.5, 0.5, json!({}));
    b.tracar(&p, &traco(json!([[0, 0, 4]]), json!({}))).unwrap();
    let topo = pontos(&b, &c).pop().unwrap();
    assert!((topo - DVec3::Z * 4.5).length() < 1e-5, "{topo}");
}

#[test]
fn o_que_viraria_do_avesso_recua_ou_e_recusado() {
    // Afundar 6 mm numa bola de raio 2 passa do outro lado.
    let c = cena(esfera([0.0; 3], 2.0, 4));
    let mut b = aberto(&c);
    let antes = bits(&b, &c);
    let t = traco(json!([[0, 0, 2]]), json!({}));
    let fundo = json!({"queda": {"curva": "aguda"}});
    recusou(b.tracar(&pincel(3.0, -10.0, fundo), &t), "do avesso");
    assert_eq!(bits(&b, &c), antes);
    assert!(!b.desfazer());
    // Um degrau de lado, numa parede: poucas faces viram, recuam, e nenhuma fica virada.
    let mut m = folha(40, 0.25, 0.0);
    for p in &mut m.posicoes {
        let k = (p[0] * 4.0).round() as i32 + (p[1] * 4.0).round() as i32 * 41;
        if k.rem_euclid(29) == 0 {
            p[0] += 0.24;
            p[2] += 0.3;
        }
    }
    let c = cena(m);
    let mut b = aberto(&c);
    let lados = |b: &Barro| (0..3200).map(|f| b.vetor(f)).collect::<Vec<_>>();
    let era = lados(&b);
    let p = pincel(4.0, 1.5, json!({"queda": {"curva": "aguda"}}));
    if b.tracar(&p, &traco(json!([[0, 0, 0]]), json!({}))).is_ok() {
        assert!(lados(&b).iter().zip(&era).all(|(a, b)| a.dot(*b) >= 0.0));
    }
}

/// Uma folha de 0,25 mm em que um vértice a cada `cada` quase encosta na diagonal da face
/// dele, `alto` mm acima ou abaixo dela: a face vira uma lasca miúda e quase em pé.
fn com_lascas(cada: usize, alto: f32) -> Malha {
    let mut m = folha(40, 0.25, 0.0);
    for y in (2..38).step_by(cada) {
        for x in (2..38).step_by(cada) {
            // Fora da diagonal fica só 1/125 do lado.
            let p = &mut m.posicoes[y * 41 + x];
            p[0] -= 0.124;
            p[1] += 0.124;
            p[2] = if ((x + y) / cada).is_multiple_of(2) {
                alto
            } else {
                -alto
            };
        }
    }
    m
}

#[test]
fn a_lasca_anda_com_os_vizinhos_em_vez_de_recuar() {
    let (raio, mm, curta) = (2.0, 0.5, 0.3);
    // A queda suave sobe no máximo 1,5·mm/raio por mm. Mais metade de folga: quem
    // viraria anda como a média do anel, cujo meio fica até meia aresta para o lado.
    let limite = 1.5 * 1.5 * mm / raio * curta;
    for (cada, alto) in [(7, 0.003), (6, 0.001), (5, 0.003)] {
        let c = cena(com_lascas(cada, alto));
        let mut b = aberto(&c);
        let faces = c.objetos[0].malha.triangulos.len() as u32;
        let lados = |b: &Barro| (0..faces).map(|f| b.vetor(f)).collect::<Vec<_>>();
        let (era, antes) = (lados(&b), pontos(&b, &c));
        let t = traco(linha(2.0), json!({}));
        let feito = b.tracar(&pincel(raio, mm, json!({})), &t).unwrap();
        let depois = pontos(&b, &c);
        let anda = |v: u32| depois[v as usize] - antes[v as usize];
        let maior = (c.objetos[0].malha.triangulos.iter())
            .flat_map(|&[x, y, z]| [(x, y), (y, z), (z, x)])
            .filter(|&(x, y)| antes[x as usize].distance(antes[y as usize]) < curta)
            .map(|(x, y)| anda(x).distance(anda(y)))
            .fold(0.0, f64::max);
        println!("{cada} {alto}: entre vizinhos {maior:.4} mm de {limite:.4}, {feito:?}");
        assert!(maior <= limite, "{cada} {alto}: {maior} mm entre vizinhos");
        assert_eq!(feito.recuaram, 0, "{cada} {alto}");
        let mut lados = lados(&b).into_iter().zip(&era);
        assert!(lados.all(|(a, b)| a.dot(*b) >= 0.0), "{cada} {alto}");
    }
}

/// As faces, a maior diferença de caminho entre vizinhos de aresta curta, e quantas viraram.
fn conferir(c: &Cena, b: &Barro) -> (f64, usize) {
    let velho = aberto(c);
    let (antes, depois) = (pontos(&velho, c), pontos(b, c));
    let faces = &c.objetos[0].malha.triangulos;
    let anda = |v: usize| depois[v] - antes[v];
    let maior = faces
        .iter()
        .flat_map(|&[x, y, z]| [(x, y), (y, z), (z, x)])
        .map(|(x, y)| (x as usize, y as usize))
        .filter(|&(x, y)| antes[x].distance(antes[y]) < 0.3)
        .map(|(x, y)| anda(x).distance(anda(y)))
        .fold(0.0, f64::max);
    let viradas = (0..faces.len() as u32).filter(|&f| velho.vetor(f).dot(b.vetor(f)) < 0.0);
    (maior, viradas.count())
}

/// O que dois vizinhos podem diferir com 0,5 mm e raio 2, numa aresta de 0,3 mm.
const MARCA: f64 = 1.5 * 1.5 * 0.5 / 2.0 * 0.3;

/// Uma folha com uma faixa em ziguezague no meio: agulhas de 0,25 mm por poucos milésimos,
/// quase em pé, encostadas umas nas outras.
fn com_agulhas(colunas: u32, largo: f64, alto: f64) -> Malha {
    let mut perfil = vec![[-6.0, 0.0]];
    perfil.extend((0..=colunas).map(|k| {
        let z = if k % 2 == 0 { 0.0 } else { alto };
        [f64::from(k) * largo, z]
    }));
    perfil.push([6.0, 0.0]);
    dobrada(&perfil, 0.25)
}

#[test]
fn a_faixa_de_agulhas_sobe_inteira_sem_parar_nenhum_ponto() {
    let mut ruins = Vec::new();
    for (colunas, largo, alto) in [(4, 0.002, 0.004), (6, 0.001, 0.002), (10, 0.002, 0.01)] {
        let c = cena(com_agulhas(colunas, largo, alto));
        let mut b = aberto(&c);
        let t = traco(json!([[-1, -2, 0], [1, 2, 0]]), json!({}));
        let feito = b.tracar(&pincel(2.0, 0.5, json!({})), &t);
        let (maior, viradas) = conferir(&c, &b);
        let diz = format!("{colunas} por {largo}: {maior:.4} mm, {viradas} viradas, {feito:?}");
        println!("{diz}");
        if !feito.is_ok_and(|f| f.recuaram == 0) || maior > MARCA || viradas > 0 {
            ruins.push(diz);
        }
    }
    assert!(ruins.is_empty(), "{ruins:#?}");
}

#[test]
fn dos_dois_lados_de_uma_aba_fina_o_sentido_nao_salta() {
    // Uma aba de 0,1 mm, com uma batida de cada lado: no meio delas os sentidos se anulam.
    let perfil = [[-0.05, -6.0], [-0.05, 0.0], [0.05, 0.0], [0.05, -6.0]];
    let c = cena(dobrada(&perfil, 0.1));
    let mut b = aberto(&c);
    let l = json!([[-0.05, -0.8, -1.0], [0.05, 0.8, -1.0]]);
    let t = traco(l, json!({"tipo": "pontos"}));
    let feito = b.tracar(&pincel(2.0, 0.3, json!({})), &t).unwrap();
    let (maior, viradas) = conferir(&c, &b);
    println!("{maior:.4} mm entre vizinhos, {viradas} viradas, {feito:?}");
    assert!(maior <= MARCA && viradas == 0, "{maior} mm, {viradas}");
    assert!(feito.maior_mm > 0.2);
}

#[test]
fn o_traco_que_deixaria_uma_marca_e_recusado_com_o_lugar() {
    // Um cavaco solto na folha: a base vai de y = -10 a 10, e as pontas dela ficam fora do traço.
    // Ao afundar, o bico de (0, 0, 0,05) passaria para baixo da base. Se ele fica, sobra um
    // degrau até o canto de (0,25, 0, 0), que afunda inteiro.
    let cavaco = |bico: f32| Malha {
        posicoes: vec![
            [0.0, -10.0, 0.0],
            [0.0, 10.0, 0.0],
            [0.0, 0.0, bico],
            [0.25, 0.0, 0.0],
        ],
        triangulos: vec![[0, 1, 3], [0, 2, 1], [0, 3, 2], [1, 2, 3]],
        ..Malha::default()
    };
    let t = traco(json!([[0, 0, 0]]), json!({}));
    let p = pincel(2.0, -0.5, json!({"so_ligado": false}));
    let c = cena(juntar(&[folha(40, 0.25, 0.0), cavaco(0.05)]));
    let mut b = aberto(&c);
    let era = bits(&b, &c);
    let e = b.tracar(&p, &t).unwrap_err();
    println!("{e}");
    for diz in [
        "uma marca em (0.",
        "a 0.25 mm um do outro",
        "Diminua a altura",
    ] {
        assert!(e.contains(diz), "{e}");
    }
    assert_eq!(bits(&b, &c), era);
    assert!(!b.mudou() && !b.desfazer());
    // Com o bico alto, o mesmo traço cabe.
    let c = cena(juntar(&[folha(40, 0.25, 0.0), cavaco(0.8)]));
    aberto(&c).tracar(&p, &t).unwrap();
}

#[test]
fn o_degrau_que_o_pedido_ja_tem_nao_e_marca() {
    for curva in ["constante", "aguda"] {
        for (cada, alto) in [(7, 0.003), (5, 0.001)] {
            let c = cena(com_lascas(cada, alto));
            let mut b = aberto(&c);
            let p = pincel(1.0, 1.0, json!({"queda": {"curva": curva}}));
            let feito = b.tracar(&p, &traco(linha(2.0), json!({}))).unwrap();
            let (maior, viradas) = conferir(&c, &b);
            println!("{curva} {cada}: {maior:.3} mm entre vizinhos, {viradas}, {feito:?}");
            assert!(maior > MARCA && viradas == 0, "{curva}: {maior}");
        }
    }
}

#[test]
fn ao_acompanhar_os_vizinhos_a_protecao_continua_valendo() {
    // As lascas têm um canto que só anda metade, ou nada, e a peça tem escala em cada eixo.
    for (solto, escala) in [(0.5, [1.0; 3]), (0.0, [1.0; 3]), (0.5, [0.5, 1.0, 2.0])] {
        let mut c = cena(com_lascas(7, 0.003));
        let livre: Vec<f32> = (c.objetos[0].malha.posicoes.iter())
            .map(|p| if p[2] == 0.0 { 1.0 } else { solto })
            .collect();
        c.objetos[0].escala = escala;
        let mut b = Barro::abrir(&c, 0, livre.clone()).unwrap();
        let (antes, era) = (pontos(&b, &c), bits(&b, &c));
        let t = traco(linha(2.0), json!({}));
        let feito = b.tracar(&pincel(2.0, 0.5, json!({})), &t).unwrap();
        let (depois, bits) = (pontos(&b, &c), bits(&b, &c));
        assert!(feito.seguros > 0);
        for (v, &l) in livre.iter().enumerate().filter(|x| *x.1 < 1.0) {
            // O próprio caminho: a queda suave na distância até a linha, vezes a proteção.
            let p = antes[v];
            let longe = p.distance(DVec3::X * p.x.clamp(-2.0, 2.0));
            let d = (1.0 - longe / 2.0).max(0.0);
            let seu = 0.5 * d * d * (3.0 - 2.0 * d) * f64::from(l);
            let andou = depois[v].distance(p);
            assert!(andou <= seu + 1e-6, "{solto} {escala:?}: {andou} de {seu}");
            assert!(l > 0.0 || bits[v] == era[v]);
        }
        for (v, _) in antes.iter().enumerate().filter(|x| x.1.y.abs() >= 2.0) {
            assert_eq!(bits[v], era[v], "fora do traço");
        }
    }
}

#[test]
fn a_malha_com_face_repetindo_canto_abre() {
    let mut m = folha(20, 0.25, 0.0);
    m.triangulos.push([5, 5, 6]);
    let c = cena(m);
    let mut b = aberto(&c);
    b.tracar(
        &pincel(1.0, 0.2, json!({})),
        &traco(json!([[0, 0, 0]]), json!({})),
    )
    .unwrap();
    assert!(altura(&pontos(&b, &c), 0.0, 0.0) > 0.19);
}
