//! Passo 5.8: cortar e dividir. O lugar de cada ponto está em `blender.rs`; aqui, a
//! pintura, a área e as recusas.

use crate::{
    comum::recusou,
    oficina::{abertos, arestas, caixa, faces, fazer, fazer_em, perto, recusas, ruins},
};
use motor::{Cena, Objeto, formas, prontas};
use serde_json::{Value, json};

fn cubo() -> Cena {
    Cena::de("Cubo", formas::cubo(10.0))
}

fn chapa(n: u32) -> Cena {
    Cena::de("Chapa", prontas::grade(10.0, 10.0, [n, n]))
}

fn plano(z: f64) -> Value {
    json!({"ponto": [0, 0, z], "normal": [0, 0, 1]})
}

#[test]
fn cortar_o_cano_deixa_tampa_com_furo() {
    let cano = Cena::de("Cano", formas::tubo(10.0, 6.0, 20.0, 32));
    let v = cano.objetos[0].malha.medir().volume;
    for (tirar, fica, alto) in [("cima", 0.25, 5.0), ("baixo", 0.75, 20.0)] {
        let p = json!({"plano": plano(5.0), "tirar": tirar});
        let d = fazer(&cano, "cortar_plano", &p).unwrap();
        let m = &d.objetos[0].malha;
        assert_eq!((abertos(m), ruins(m)), (0, 0), "{tirar}");
        assert!((m.medir().volume - v * fica).abs() < 0.01, "{tirar}");
        assert!((caixa(&d, 0)[1][2] - alto).abs() < 1e-5);
    }
    let p = json!({"plano": plano(5.0), "tirar": "cima", "tampar": false});
    let d = fazer(&cano, "cortar_plano", &p).unwrap();
    assert_eq!(
        abertos(&d.objetos[0].malha),
        128,
        "dois anéis de 32 lados, com diagonal"
    );
}

#[test]
fn o_corte_leva_a_pintura_e_so_a_area() {
    let c = crate::comum::boneco_pintado();
    let area = |c: &Cena| -> f64 { c.objetos[0].malha.medir().area };
    let lado = faces(&c, |p| p.x > 0.0);
    let p = json!({"plano": plano(10.5)});
    let d = fazer_em(&c, "cortar_plano", &p, &lado).unwrap();
    let m = &d.objetos[0].malha;
    assert!(
        (area(&d) - area(&c)).abs() < 0.01
            && m.triangulos.len() > c.objetos[0].malha.triangulos.len()
    );
    // Quem está no corte e na área é vermelho, como a camisa.
    let novos: Vec<usize> = (0..m.triangulos.len())
        .filter(|&f| m.cantos(f).iter().any(|p| p[2] == 10.5))
        .collect();
    assert!(!novos.is_empty() && novos.iter().all(|&f| m.material[f] == 1));
    recusou(
        fazer_em(
            &c,
            "cortar_plano",
            &json!({"plano": plano(10.5), "tirar": "cima"}),
            &lado,
        ),
        "tirar um lado vale para a peça inteira",
    );
    recusas(
        &c,
        &[
            (
                "cortar_plano",
                json!({"plano": plano(90.0)}),
                "o plano não passa pela área",
            ),
            (
                "cortar_plano",
                json!({"plano": {"ponto": [0, 0, 0], "normal": [0, 0, 0]}}),
                "a normal do plano",
            ),
        ],
    );
}

#[test]
fn a_faca_segue_a_linha_sem_mudar_a_forma() {
    let c = cubo();
    let igual = |d: &Cena| {
        let (a, b) = (c.objetos[0].malha.medir(), d.objetos[0].malha.medir());
        assert!((a.volume - b.volume).abs() < 1e-3 && (a.area - b.area).abs() < 1e-3);
        assert_eq!(
            (abertos(&d.objetos[0].malha), ruins(&d.objetos[0].malha)),
            (0, 0)
        );
    };
    // Um quadrado fechado no topo, com os cantos no meio de faces e em cima de aresta.
    let linha = json!([[-3, -3, 10], [3, -3, 10], [3, 2, 10], [-3, 2, 10]]);
    let d = fazer(&c, "cortar_linha", &json!({"linha": linha, "volta": true})).unwrap();
    igual(&d);
    let dentro = faces(&d, |p| {
        p.z > 9.9 && p.x.abs() < 3.0 && p.y > -3.0 && p.y < 2.0
    });
    let e = fazer_em(&d, "extrudar", &json!({"mm": 1}), &dentro).unwrap();
    let v = e.objetos[0].malha.medir().volume;
    assert!((v - 1030.0).abs() < 0.01, "o recorte tem 6 × 5 mm: {v}");
    // De cima de um lado para o outro, passando pela quina.
    let quina = json!({"linha": [[0, -5, 5], [0, 0, 10]]});
    igual(&fazer(&c, "cortar_linha", &quina).unwrap());
    let de_cima = json!({"linha": [[-4, 1, 10], [4, 1, 10]], "direcao": [0, 0, -1]});
    igual(&fazer(&c, "cortar_linha", &de_cima).unwrap());

    recusas(
        &c,
        &[
            (
                "cortar_linha",
                json!({"linha": [[0, 0, 10]]}),
                "precisa ter de 2 a 10000 itens",
            ),
            (
                "cortar_linha",
                json!({"linha": [[0, 0, 10], [0, 0, 10]]}),
                "caem todos no mesmo lugar",
            ),
            (
                "cortar_linha",
                json!({"linha": [[0, 0, 10], [0, 0, 30]]}),
                "não está em cima da área",
            ),
            (
                "cortar_linha",
                json!({"linha": [[0, 0, 10], [0, 0, 0]], "direcao": [0, 0, -1]}),
                "a linha sai da superfície",
            ),
        ],
    );
    let mut dois = cubo();
    dois.objetos.push(Objeto::novo("Outro", formas::cubo(3.0)));
    recusou(fazer(&dois, "cortar_linha", &quina), "uma peça de cada vez");
}

#[test]
fn ligar_vertices_e_virar_aresta() {
    let c = cubo();
    let liga =
        |de: [i32; 3], ate: [i32; 3]| fazer(&c, "ligar_vertices", &json!({"de": de, "ate": ate}));
    let topo = [([-5, -5, 10], [5, 5, 10]), ([-5, 5, 10], [5, -5, 10])];
    let l = topo.map(|(a, b)| liga(a, b));
    // Uma das diagonais já existe; a outra corta as duas faces.
    let bons: Vec<_> = l.iter().filter_map(|r| r.as_ref().ok()).collect();
    assert_eq!(
        (bons.len(), bons[0].objetos[0].malha.triangulos.len()),
        (1, 14)
    );
    let erro = l.iter().find_map(|r| r.as_ref().err()).unwrap();
    assert!(erro.contains("já existe uma aresta"), "{erro}");
    recusou(liga([-5, -5, 10], [-5, -5, 10]), "são o mesmo vértice");
    recusou(liga([0, 0, 10], [-5, -5, 10]), "não há vértice da área");

    let c = chapa(1);
    let meio = arestas(&c, |p| p.length() < 0.1);
    let d = fazer_em(&c, "virar_aresta", &json!({}), &meio).unwrap();
    assert_ne!(c.objetos[0].malha.triangulos, d.objetos[0].malha.triangulos);
    assert!((d.objetos[0].malha.medir().area - 100.0).abs() < 1e-3);
    recusou(
        fazer_em(&c, "virar_aresta", &json!({}), &arestas(&c, |p| p.x < -4.9)),
        "não está entre dois triângulos",
    );
    recusou(fazer(&c, "virar_aresta", &json!({})), "diga quais arestas");
    // Um bico: o quarto canto dentro do ângulo dos outros três.
    let mut bico = chapa(1);
    let m = &mut bico.objetos[0].malha;
    let [a, b, k] = m.triangulos[0];
    let outro = (0..4).find(|v| ![a, b, k].contains(v)).unwrap();
    let em = |v: u32| m.posicoes[v as usize];
    let ponta = [a, b, k]
        .into_iter()
        .find(|v| !m.triangulos[1].contains(v))
        .unwrap();
    let lado = [a, b, k].into_iter().find(|v| *v != ponta).unwrap();
    let (p, q) = (em(ponta), em(lado));
    let fundo = [p[0] + (q[0] - p[0]) * 1.9, p[1] + (q[1] - p[1]) * 1.9, 0.0];
    m.posicoes[outro as usize] = fundo;
    let l = arestas(&bico, |_| true);
    recusou(fazer_em(&bico, "virar_aresta", &json!({}), &l), "aresta");
}

#[test]
fn subdividir_rasgar_e_simetrizar() {
    let c = cubo();
    let d = fazer(&c, "subdividir", &json!({"vezes": 2})).unwrap();
    assert_eq!(d.objetos[0].malha.triangulos.len(), 12 * 16);
    let topo = faces(&c, |p| p.z > 9.9);
    let d = fazer_em(&c, "subdividir", &json!({"vezes": 2}), &topo).unwrap();
    let m = &d.objetos[0].malha;
    assert_eq!((abertos(m), ruins(m)), (0, 0), "a borda da área não abre");
    recusas(&c, &[("subdividir", json!({"vezes": 9}), "fora do limite")]);
    let grande = Cena::de("Bola", formas::esfera([0.0; 3], 10.0, 5));
    recusou(
        fazer(&grande, "subdividir", &json!({"vezes": 5})),
        "o limite é 8000000",
    );

    let c = chapa(4);
    let meio = arestas(&c, |p| p.x.abs() < 0.1);
    let d = fazer_em(&c, "rasgar", &json!({}), &meio).unwrap();
    assert!(abertos(&d.objetos[0].malha) > abertos(&c.objetos[0].malha));
    let uma = arestas(&c, |p| p.x.abs() < 0.1 && (p.y - 1.25).abs() < 0.1);
    recusou(
        fazer_em(&c, "rasgar", &json!({}), &uma),
        "essas arestas não abrem nada",
    );
    recusou(fazer(&c, "rasgar", &json!({})), "diga quais arestas");

    let mut c = cubo();
    c.objetos[0]
        .malha
        .posicoes
        .iter_mut()
        .filter(|p| p[0] < 0.0)
        .for_each(|p| p[0] = -8.0);
    for (fica, x) in [("direita", 8.0), ("esquerda", 5.0)] {
        let d = fazer(&c, "simetrizar", &json!({"plano_x": 0, "fica": fica})).unwrap();
        perto(caixa(&d, 0)[0], [-x, -5.0, 0.0]);
        perto(caixa(&d, 0)[1], [x, 5.0, 10.0]);
        let m = &d.objetos[0].malha;
        assert_eq!((abertos(m), ruins(m)), (0, 0));
        assert!((m.medir().volume - x * 200.0).abs() < 0.01);
    }
    let em_y = json!({"plano": {"ponto": [0, 1, 0], "normal": [0, 1, 0]}, "fica": "direita"});
    perto(
        caixa(&fazer(&c, "simetrizar", &em_y).unwrap(), 0)[1],
        [5.0, 7.0, 10.0],
    );
    let lado = faces(&c, |p| p.z > 9.9);
    recusou(
        fazer_em(
            &c,
            "simetrizar",
            &json!({"plano_x": 0, "fica": "direita"}),
            &lado,
        ),
        "use espelhar_regiao",
    );
    recusas(
        &c,
        &[
            (
                "simetrizar",
                json!({"fica": "direita"}),
                "plano_x ou plano, um só",
            ),
            (
                "simetrizar",
                json!({"plano_x": 50, "fica": "direita"}),
                "não passa pela área",
            ),
        ],
    );
}

/// Numa figura de várias peças, só as que o plano toca são cortadas.
#[test]
fn o_plano_pula_a_peca_que_nao_toca() {
    let mut c = Cena::de("Alta", formas::cubo(10.0));
    let mut baixa = Objeto::novo("Baixa", formas::cubo(2.0));
    baixa.posicao = [20.0, 0.0, 0.0];
    c.objetos.push(baixa);
    let plano =
        |tirar: &str| json!({"plano": {"ponto": [0, 0, 5], "normal": [0, 0, 1]}, "tirar": tirar});
    let d = fazer(&c, "cortar_plano", &plano("cima")).unwrap();
    assert_eq!(d.objetos[1], c.objetos[1]);
    perto(caixa(&d, 0)[1], [5.0, 5.0, 5.0]);
    recusou(
        fazer(&c, "cortar_plano", &plano("baixo")),
        "a peça Baixa está toda do lado que sai",
    );
}

/// Virar a aresta troca os triângulos, e cada canto continua com a textura dele.
#[test]
fn virar_aresta_leva_a_textura() {
    let mut c = chapa(1);
    let m = &mut c.objetos[0].malha;
    let em = |p: [f32; 3]| [p[0] / 10.0 + 0.5, p[1] / 10.0 + 0.5];
    m.uv = (m.triangulos.iter())
        .map(|t| t.map(|v| em(m.posicoes[v as usize])))
        .collect();
    let meio = arestas(&c, |p| p.length() < 0.1);
    let d = fazer_em(&c, "virar_aresta", &json!({}), &meio).unwrap();
    let m = &d.objetos[0].malha;
    assert_eq!(m.uv.len(), 2);
    for (t, uv) in m.triangulos.iter().zip(&m.uv) {
        assert_eq!(t.map(|v| em(m.posicoes[v as usize])), *uv);
    }
}

#[test]
fn superficie_que_se_atravessa_tambem_ganha_tampa() {
    // Uma casca só, em que uma volta do tubo passa por dentro da outra: visto no corte, o
    // contorno se cruza.
    let linha: Vec<glam::DVec3> = (0..=40)
        .map(|i| {
            let t = f64::from(i) / 40.0 * std::f64::consts::TAU;
            [8.0 * t.sin(), 8.0 * (2.0 * t).sin() * 0.6, 0.4 * t].into()
        })
        .collect();
    let tubo = prontas::tubo_na_linha(&linha, 2.0, 24, false).unwrap();
    let c = Cena::de("Laço", tubo);
    let meio = caixa(&c, 0);
    let z = f64::midpoint(meio[0][2], meio[1][2]);
    for tirar in ["cima", "baixo"] {
        let d = fazer(
            &c,
            "cortar_plano",
            &json!({"plano": plano(z), "tirar": tirar}),
        )
        .unwrap();
        let m = &d.objetos[0].malha;
        assert_eq!((abertos(m), ruins(m)), (0, 0), "{tirar}");
        let [a, b] = caixa(&d, 0);
        let k = usize::from(tirar == "cima");
        assert!(
            ([a[2], b[2]][k] - z).abs() < 1e-4,
            "{tirar}: o corte ficou em {z}"
        );
    }
}
