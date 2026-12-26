//! Vizinhança, normais e cena.

use motor::{Cena, Malha, Objeto, SEM_ARESTA, SEM_REGIAO, Vizinhanca, formas};
use std::f64::consts::FRAC_1_SQRT_2;

fn contas(m: &Malha) -> (usize, usize, usize) {
    let v = Vizinhanca::nova(m);
    let conta = |f: fn(&motor::Aresta) -> bool| v.arestas().iter().filter(|a| f(a)).count();
    (
        v.arestas().len(),
        conta(|a| a.e_borda()),
        conta(|a| a.e_ramificada()),
    )
}

#[test]
fn vizinhanca_do_cubo() {
    let m = formas::cubo(10.0);
    assert_eq!(contas(&m), (18, 0, 0));
    let v = Vizinhanca::nova(&m);
    for f in 0..12 {
        let vizinhas = v.faces_vizinhas(f);
        assert_eq!(vizinhas.len(), 3);
        assert!(vizinhas.iter().all(|&g| v.faces_vizinhas(g).contains(&f)));
        for (k, a) in v.arestas_da_face(f).into_iter().enumerate() {
            let t = m.triangulos[f as usize];
            let mut lado = [t[k], t[(k + 1) % 3]];
            lado.sort_unstable();
            assert_eq!(v.arestas()[a as usize].vertices, lado);
            assert!(v.faces_da_aresta(a).contains(&f));
        }
    }
    let ligacoes: usize = (0..8).map(|i| v.vertices_vizinhos(&m, i).len()).sum();
    assert_eq!(ligacoes, 18 * 2);
    let usos: usize = (0..8).map(|i| v.faces_do_vertice(i).len()).sum();
    assert_eq!(usos, 12 * 3);
}

#[test]
fn borda_e_aresta_ramificada() {
    let (_, borda, ramos) = contas(&formas::malha_furada());
    assert!(borda > 9 && ramos == 0);
    // Três abas na mesma aresta, como folhas de um livro.
    let m = Malha {
        posicoes: vec![
            [0.0; 3],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 0.0],
            [-1.0, 1.0, 0.0],
            [-1.0, -1.0, 0.0],
        ],
        triangulos: vec![[0, 1, 2], [0, 1, 3], [0, 1, 4]],
        ..Malha::default()
    };
    assert_eq!(contas(&m), (7, 6, 1));
}

#[test]
fn triangulo_que_repete_vertice_fica_fora() {
    let mut m = formas::cubo(1.0);
    m.triangulos.push([0, 0, 1]);
    assert_eq!(contas(&m), (18, 0, 0));
    assert_eq!(Vizinhanca::nova(&m).arestas_da_face(12), [SEM_ARESTA; 3]);
}

#[test]
fn normais_apontam_para_fora() {
    let raio = |p: [f32; 3]| [p[0], p[1], p[2] - 10.0].map(|c| c / 10.0);
    let escalar = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let m = formas::esfera([0.0, 0.0, 10.0], 10.0, 4);
    for (p, n) in m.posicoes.iter().zip(m.normais_dos_vertices()) {
        assert!(escalar(raio(*p), n) > 0.9999);
    }
    for (t, n) in m.triangulos.iter().zip(m.normais_das_faces()) {
        assert!(escalar(raio(m.posicoes[t[0] as usize]), n) > 0.99);
    }
    // Na quina do cubo as três faces pesam igual, seja qual for o corte em triângulos.
    let cubo = formas::cubo(2.0);
    for (p, n) in cubo.posicoes.iter().zip(cubo.normais_dos_vertices()) {
        let certo = [p[0], p[1], p[2] - 1.0].map(|c| c / 3.0_f32.sqrt());
        assert!(escalar(certo, n) > 0.999_999, "{p:?}: {n:?}");
    }
}

#[test]
fn mesmo_resultado_com_1_ou_4_nucleos() {
    let m = formas::esfera([1.0, 2.0, 3.0], 17.3, 7);
    let conta = |n| {
        let nucleos = rayon::ThreadPoolBuilder::new()
            .num_threads(n)
            .build()
            .unwrap();
        nucleos.install(|| {
            let v = Vizinhanca::nova(&m);
            let arestas: Vec<_> = v.arestas().iter().map(|a| a.vertices).collect();
            let faces: Vec<_> = (0..1000).map(|a| v.faces_da_aresta(a).to_vec()).collect();
            (m.medir(), m.normais_dos_vertices(), arestas, faces)
        })
    };
    assert!(conta(1) == conta(4));
}

#[test]
fn listas_de_tamanho_errado_sao_recusadas() {
    let recusa = |mexer: fn(&mut Malha)| {
        let mut m = formas::cubo(1.0);
        mexer(&mut m);
        assert!(m.verificar().is_err());
    };
    recusa(|m| m.uv = vec![[[0.0; 2]; 3]; 5]);
    recusa(|m| m.uv = vec![[[f32::NAN; 2]; 3]; 12]);
    recusa(|m| m.cor = vec![[0; 4]; 12]);
    recusa(|m| m.mascara = vec![1.5; 8]);
    recusa(|m| m.regiao = vec![0; 12]);
    let mut m = formas::cubo(1.0);
    m.regiao = vec![SEM_REGIAO; 12];
    assert!(m.verificar().is_ok());
}

#[test]
fn filho_segue_o_pai() {
    let mut cena = Cena::de("corpo", formas::cubo(2.0));
    // Pai girado 90° em volta de Z, dobrado de tamanho e levado para x = 10.
    cena.objetos[0].posicao = [10.0, 0.0, 0.0];
    cena.objetos[0].rotacao = [0.0, 0.0, FRAC_1_SQRT_2, FRAC_1_SQRT_2];
    cena.objetos[0].escala = [2.0; 3];
    let mut braco = Objeto::novo("braço", formas::cubo(2.0));
    braco.posicao = [5.0, 0.0, 0.0];
    braco.pai = Some(0);
    cena.objetos.push(braco);
    cena.verificar().unwrap();
    let d = cena.malha_no_lugar(1).medir();
    for (a, b) in d
        .minimo
        .iter()
        .chain(&d.maximo)
        .zip([8.0, 8.0, 0.0, 12.0, 12.0, 4.0])
    {
        assert!((a - b).abs() < 1e-5, "{d:?}");
    }
    // Espelhar não pode virar a peça do avesso.
    cena.objetos[1].escala = [-1.0, 1.0, 1.0];
    assert!((cena.malha_no_lugar(1).medir().volume - 64.0).abs() < 1e-4);
}

#[test]
fn cena_errada_e_recusada() {
    let recusa = |mexer: fn(&mut Cena)| {
        let mut c = Cena::de("a", formas::cubo(1.0));
        c.objetos.push(Objeto::novo("b", formas::cubo(1.0)));
        c.verificar().unwrap();
        mexer(&mut c);
        assert!(c.verificar().is_err());
    };
    recusa(|c| c.objetos[1].nome = "a".into());
    recusa(|c| c.objetos[0].pai = Some(7));
    recusa(|c| c.objetos[0].pai = Some(0));
    recusa(|c| (c.objetos[0].pai, c.objetos[1].pai) = (Some(1), Some(0)));
    recusa(|c| c.objetos[0].escala[1] = 0.0);
    recusa(|c| c.objetos[0].rotacao = [0.0; 4]);
    recusa(|c| c.objetos[0].malha.material = vec![0; 12]);
}
