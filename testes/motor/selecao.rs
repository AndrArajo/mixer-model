//! Passos 5.1 e 5.2: escolher à mão e por critério, e guardar o grupo com peso.

use crate::{
    comum::{AZUL, VERMELHO, blocos, pintar, recusou},
    oficina::{area, fazer_em, grupo},
};
use glam::DVec3;
use motor::{
    Camera, Cena, Objeto, formas, prontas,
    regiao::{Forma, Regiao, Regioes},
    selecao::{Escolha, Fora, Gesto, Grupo, Mesa, Modo, cruzar, inverter, tirar},
};
use serde_json::json;

fn cubo() -> Cena {
    Cena::de("Cubo", blocos([-3, -3, 0], [3, 3, 6], &|_| true))
}

fn passos(mesa: &Mesa, l: &[&str]) -> Result<Escolha, String> {
    let regioes = Regioes::new();
    com(mesa, l, &regioes)
}

fn com(mesa: &Mesa, l: &[&str], regioes: &Regioes) -> Result<Escolha, String> {
    let fora = Fora {
        tela: None,
        atravessar: false,
        regioes,
        area: &|_| Err("sem mapa".into()),
    };
    l.iter()
        .try_fold(mesa.nada(), |e, p| mesa.passo(&e, p, &fora))
}

#[test]
fn clique_caixa_circulo_e_laco_na_vista() {
    let c = cubo();
    let mut cam = Camera::da_vista("frente", DVec3::new(0.0, 0.0, 3.0)).unwrap();
    cam.enquadrar(&c, 200, 200, None);
    let em = |x: f64, z: f64| {
        let q = cam.projetar(DVec3::new(x, -3.0, z)).unwrap();
        [q.x, q.y]
    };
    for (modo, um, caixa, atras) in [
        (Modo::Face, 1, 8, 16),
        (Modo::Vertice, 1, 9, 18),
        (Modo::Aresta, 1, 16, 32),
    ] {
        let mesa = Mesa::nova(&c, modo);
        let n =
            |g: &Gesto, atravessar| mesa.quantas(&mesa.na_tela(&cam, &[], g, atravessar).unwrap());
        assert_eq!(n(&Gesto::Clique(em(0.9, 3.05)), false), um, "{modo:?}");
        let g = Gesto::Caixa([em(-1.1, 1.9), em(1.1, 4.1)]);
        assert_eq!(n(&g, false), caixa, "{modo:?}");
        assert_eq!(n(&g, true), atras, "{modo:?} atravessando");
        let laco = Gesto::Laco(vec![
            em(-1.1, 1.9),
            em(1.1, 1.9),
            em(1.1, 4.1),
            em(-1.1, 4.1),
        ]);
        assert_eq!(n(&laco, false), caixa, "{modo:?} no laço");
        let r = (em(1.1, 3.0)[0] - em(0.0, 3.0)[0]).abs();
        assert!(n(&Gesto::Circulo(em(0.0, 3.0), r), false) > 0);
    }
    let mesa = Mesa::nova(&c, Modo::Vertice);
    let canto = mesa
        .na_tela(&cam, &[], &Gesto::Clique(em(0.95, 3.1)), false)
        .unwrap();
    assert_eq!(mesa.meios(&canto), [DVec3::new(1.0, -3.0, 3.0)]);
    recusou(
        mesa.na_tela(&cam, &[], &Gesto::Clique([1.0, 1.0]), false),
        "caiu fora da figura",
    );
    recusou(
        mesa.na_tela(&cam, &[], &Gesto::Laco(vec![[0.0; 2]; 2]), false),
        "três pontos ou mais",
    );
    // A peça escondida e a que não foi desenhada não são escolhidas.
    let mut dois = cubo();
    dois.objetos.push(Objeto::novo("Atrás", formas::cubo(2.0)));
    dois.objetos[1].visivel = false;
    let mesa = Mesa::nova(&dois, Modo::Face);
    let tudo = Gesto::Caixa([em(-9.0, -9.0), em(9.0, 9.0)]);
    let e = mesa.na_tela(&cam, &[], &tudo, true).unwrap();
    assert!(e[1].iter().all(|x| !x));
    let e = mesa.na_tela(&cam, &["Atrás".into()], &tudo, true).unwrap();
    assert_eq!(mesa.quantas(&e), 0);
}

#[test]
fn somar_tirar_inverter_crescer_e_encolher() {
    let c = Cena::de("Chapa", prontas::grade(6.0, 6.0, [6, 6]));
    let mesa = Mesa::nova(&c, Modo::Face);
    let n = |l: &[&str]| mesa.quantas(&passos(&mesa, l).unwrap());
    assert_eq!(n(&["tudo"]), 72);
    assert_eq!(n(&["ponto:0.3,0.3,0", "inverter"]), 71);
    assert_eq!(n(&["tudo", "-ponto:0.3,0.3,0"]), 71);
    assert_eq!(n(&["tudo", "&ponto:0.3,0.3,0"]), 1);
    assert_eq!(n(&["ponto:0.3,0.3,0", "+ponto:2.3,2.3,0"]), 2);
    let um = n(&["ponto:0.3,0.3,0", "crescer"]);
    assert_eq!((um, n(&["ponto:0.3,0.3,0", "crescer:2"]) > um), (13, true));
    let volta = passos(&mesa, &["ponto:0.3,0.3,0", "crescer:2", "encolher:2"]).unwrap();
    let um = passos(&mesa, &["ponto:0.3,0.3,0"]).unwrap();
    assert_eq!(cruzar(&volta, &um), um, "encolher não perde o miolo");
    assert!(mesa.quantas(&volta) < n(&["ponto:0.3,0.3,0", "crescer"]));
    let (tudo, nada) = (mesa.tudo(), mesa.nada());
    assert_eq!((inverter(&tudo), tirar(&tudo, &tudo)), (nada.clone(), nada));
}

#[test]
fn cada_criterio_pega_o_que_diz() {
    let mut c = cubo();
    pintar(&mut c, &[AZUL, VERMELHO], &|p| u16::from(p.z > 3.0));
    c.materiais[1].nome = "cabelo".into();
    c.objetos[0].arestas_vivas = vec![[0, 1]];
    let faces = Mesa::nova(&c, Modo::Face);
    let n = |l: &[&str]| faces.quantas(&passos(&faces, l).unwrap());
    // Metade de cima: três fileiras de lado e o topo.
    assert_eq!(n(&["material:cabelo"]), 4 * 36 + 72);
    assert_eq!(n(&["cor:#CC2828,0.3"]), 4 * 36 + 72);
    assert_eq!(n(&["ponto:0,0,6", "parecidos:normal"]), 72);
    assert_eq!(n(&["ponto:0,0,6", "parecidos:tamanho"]), 432);
    assert_eq!(n(&["ponto:0,0,6", "parecidos:vizinhos"]), 432);
    assert_eq!(n(&["ponto:0,0,6", "parecidos:material"]), 4 * 36 + 72);
    assert_eq!(n(&["ponto:0,0,6", "ligados"]), 432);
    assert_eq!(n(&["borda"]), 0);
    let vertices = Mesa::nova(&c, Modo::Vertice);
    assert_eq!(
        vertices.quantas(&passos(&vertices, &["material:cabelo"]).unwrap()),
        24 * 4 + 25
    );
    let lado = passos(&vertices, &["ponto:-3,-3,0", "espelho"]).unwrap();
    assert_eq!(vertices.quantas(&lado), 2);
    let arestas = Mesa::nova(&c, Modo::Aresta);
    // Doze quinas de seis pedaços; a marcada à mão entra mesmo sem dobra.
    let vivas = arestas.quantas(&passos(&arestas, &["viva:60"]).unwrap());
    assert!((72..=73).contains(&vivas), "{vivas}");
    let n = arestas.quantas(&passos(&arestas, &["ponto:0.5,0,6", "parecidos:vizinhos"]).unwrap());
    assert_eq!(n, arestas.quantas(&arestas.tudo()));

    // Os defeitos: uma face virada, uma repetida e uma sem área.
    let mut ruim = c.clone();
    let m = &mut ruim.objetos[0].malha;
    m.triangulos[0].swap(1, 2);
    let t = m.triangulos[40];
    m.triangulos.push(t);
    m.triangulos.push([t[0], t[0], t[1]]);
    m.material.extend([0, 0]);
    let mesa = Mesa::nova(&ruim, Modo::Aresta);
    let n = |l: &str| mesa.quantas(&passos(&mesa, &[l]).unwrap());
    assert!(n("defeito:ramificada") >= 3 && n("defeito:virada") == 3);
    let mesa = Mesa::nova(&ruim, Modo::Face);
    assert_eq!(
        mesa.quantas(&passos(&mesa, &["defeito:sem_area"]).unwrap()),
        1
    );
}

#[test]
fn o_grupo_guarda_o_lugar_e_o_peso() {
    let c = cubo();
    for modo in [Modo::Vertice, Modo::Aresta, Modo::Face] {
        let r = grupo(&c, modo, |p| p.z > 5.9);
        let volta: Regiao = serde_json::from_value(serde_json::to_value(&r).unwrap()).unwrap();
        assert_eq!(volta, r);
        let l = Regioes::from([("topo".to_owned(), r)]);
        let mesa = Mesa::nova(&c, modo);
        let e = com(&mesa, &["grupo:topo"], &l).unwrap();
        assert!(
            mesa.quantas(&e) > 0 && mesa.meios(&e).iter().all(|p| p.z > 5.9),
            "{modo:?}"
        );
        // Noutro modo, valem os vértices dele.
        let outro = Mesa::nova(
            &c,
            if modo == Modo::Face {
                Modo::Aresta
            } else {
                Modo::Face
            },
        );
        assert!(outro.quantas(&com(&outro, &["grupo:topo"], &l).unwrap()) >= 72);
    }
    // Meio peso anda metade; o que é somado depois traz o peso dele.
    let mesa = Mesa::nova(&c, Modo::Vertice);
    let topo = mesa
        .guardar(&passos(&mesa, &["ponto:0,0,6", "crescer"]).unwrap(), 0.5)
        .unwrap();
    let meio = mesa
        .guardar(&passos(&mesa, &["ponto:0,0,6"]).unwrap(), 1.0)
        .unwrap();
    let (mut r, Forma::Grupo { grupo: novo, .. }) = (topo, meio.forma) else {
        panic!()
    };
    let Forma::Grupo { modo, grupo } = &mut r.forma else {
        panic!()
    };
    grupo.juntar(*modo, &novo);
    let d = fazer_em(&c, "puxar", &json!({"vetor": [0, 0, 2]}), &area(&c, &r)).unwrap();
    let alto = |x: f32| {
        let l = c.objetos[0]
            .malha
            .posicoes
            .iter()
            .zip(&d.objetos[0].malha.posicoes);
        l.filter(|(p, _)| **p == [x, 0.0, 6.0])
            .map(|(_, q)| q[2])
            .next()
            .unwrap()
    };
    assert_eq!([0.0, 1.0, 2.0].map(alto), [8.0, 7.0, 6.0]);

    let mut mexida = c.clone();
    mexida.objetos[0]
        .malha
        .posicoes
        .iter_mut()
        .for_each(|p| p[2] += 1.0);
    recusou(
        r.achar(&mexida).map(drop),
        "a malha mudou onde o grupo estava",
    );
    recusou(
        mesa.guardar(&mesa.nada(), 1.0).map(drop),
        "não há nada escolhido",
    );
    let mut dois = cubo();
    dois.objetos.push(Objeto::novo("Outro", formas::cubo(2.0)));
    let mesa = Mesa::nova(&dois, Modo::Face);
    recusou(mesa.guardar(&mesa.tudo(), 1.0).map(drop), "numa peça só");
    for ruim in [json!("@@"), json!("AAAA"), json!(3)] {
        assert!(serde_json::from_value::<Grupo>(ruim).is_err());
    }
}

/// Numa malha com os lados soltos, o grupo vale para todos os vértices do lugar.
#[test]
fn o_grupo_pega_os_vertices_repetidos() {
    let mut c = Cena::de("Solta", formas::cubo(10.0));
    let m = &mut c.objetos[0].malha;
    m.posicoes = m
        .triangulos
        .iter()
        .flatten()
        .map(|&v| m.posicoes[v as usize])
        .collect();
    m.triangulos = (0..12).map(|f| [3 * f, 3 * f + 1, 3 * f + 2]).collect();
    for modo in [Modo::Vertice, Modo::Face] {
        let topo = area(&c, &grupo(&c, modo, |p| p.z > 9.9));
        let d = fazer_em(&c, "puxar", &json!({"vetor": [0, 0, 5]}), &topo).unwrap();
        let l = &d.objetos[0].malha.posicoes;
        assert!(l.iter().all(|p| p[2] == 0.0 || p[2] == 15.0), "{modo:?}");
    }
    let quina = area(&c, &grupo(&c, Modo::Aresta, |p| p.z > 9.9 && p.x > 4.9));
    assert_eq!(
        quina.na(&c, 0).unwrap().arestas.len(),
        2,
        "uma de cada lado"
    );
}

#[test]
fn passo_errado_diz_como_e() {
    let c = cubo();
    let faces = Mesa::nova(&c, Modo::Face);
    for (l, diz) in [
        ("voar", "não conheço o passo voar"),
        ("ponto:1,2", "ponto:X,Y,Z"),
        ("ponto:a,b,c", "esperava números"),
        ("clique:1", "clique:X,Y"),
        ("caixa:1,2,3", "caixa:X,Y,X,Y"),
        ("circulo:1,2,0", "circulo:X,Y,RAIO"),
        ("laco:1,2;3", "laco:X,Y"),
        ("clique:1,2", "clique precisa de --na"),
        ("crescer:0", "de 1 a 1000 voltas"),
        ("crescer:1,2", "um número só"),
        ("material:pele", "não há o material pele"),
        ("cor:azul", "a cor é #RRGGBB"),
        ("defeito:feio", "ramificada, virada ou sem_area"),
        ("parecidos:cheiro", "normal, tamanho, vizinhos ou material"),
        ("parecidos:normal", "escolha antes o modelo"),
        ("grupo:topo", "não há o grupo topo"),
        ("area:mão", "sem mapa"),
    ] {
        recusou(passos(&faces, &[l]), diz);
    }
    let vertices = Mesa::nova(&c, Modo::Vertice);
    recusou(
        passos(&vertices, &["tudo", "parecidos:tamanho"]),
        "vértice não tem tamanho",
    );
    recusou(Modo::ler("ponto").map(drop), "face");
    let vazia = Cena::default();
    recusou(
        passos(&Mesa::nova(&vazia, Modo::Face), &["ponto:0,0,0"]),
        "a figura está vazia",
    );
}
