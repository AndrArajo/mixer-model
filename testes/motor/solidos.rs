//! Unir, subtrair, intersectar e dividir: forma certa, pintura no lugar, faces no mesmo
//! plano e o que é recusado.

use crate::{
    blender::npz,
    comum::{Pasta, consta, recusou},
    oficina::{abertos, caixa, fazer, na_peca, perto, recusas, ruins},
};
use glam::{DAffine3, DMat3, DVec3};
use motor::{
    Arvore, Cena, Malha, Material, Objeto,
    defeitos::{Cascas, cruzamentos},
    formas,
    obra::{Obra, em_f32, lados},
    solidos::{Conta, combinar, cortar},
};
use serde_json::{Value, json};

fn posta(m: &Malha, a: DAffine3) -> Obra {
    let mut m = m.clone();
    for p in &mut m.posicoes {
        *p = em_f32(a.transform_point3(DVec3::from(p.map(f64::from))));
    }
    Obra::de(&m)
}

/// Fechada, sem aresta ruim, sem face cruzada e com o volume pedido.
#[track_caller]
fn sa(m: &Malha, volume: f64, erro: f64) {
    assert_eq!((abertos(m), ruins(m)), (0, 0));
    let c = cruzamentos(&Arvore::nova(m));
    assert!(c.is_empty(), "{} faces se cruzam", c.len());
    let v = m.medir().volume;
    assert!((v - volume).abs() < erro, "volume {v}, e não {volume}");
}

fn dois(a: Malha, b: Malha, onde: [f32; 3]) -> Cena {
    let mut b = b;
    for p in &mut b.posicoes {
        (0..3).for_each(|k| p[k] += onde[k]);
    }
    let mut c = Cena::de("a", a);
    c.objetos.push(Objeto::novo("b", b));
    c
}

#[test]
fn faces_no_mesmo_plano_nao_deixam_fenda_nem_lasca() {
    let giros = [
        [0.0; 3],
        [0.3, 0.7, 0.2],
        [1.0, -0.4, 2.0],
        [0.1, 0.0, 0.0],
        [2.0, 1.0, -0.5],
    ];
    for [x, y, z] in giros {
        let r = DMat3::from_rotation_z(z) * DMat3::from_rotation_y(y) * DMat3::from_rotation_x(x);
        let em = |x: f64, y: f64, z: f64| {
            DAffine3::from_mat3(r) * DAffine3::from_translation(DVec3::new(40.0 + x, y, z))
        };
        let cubo = |l: f64, a: DAffine3| posta(&formas::cubo(l), a);
        let a = cubo(10.0, em(0.0, 0.0, 0.0));
        let l = [
            (
                "em cima",
                cubo(10.0, em(0.0, 0.0, 10.0)),
                Conta::Unir,
                2000.0,
            ),
            ("menor", cubo(4.0, em(1.0, 0.0, 10.0)), Conta::Unir, 1064.0),
            ("maior", cubo(14.0, em(1.0, 0.0, 10.0)), Conta::Unir, 3744.0),
            (
                "degrau",
                cubo(10.0, em(3.0, 0.0, 10.0)),
                Conta::Unir,
                2000.0,
            ),
            (
                "furo rente",
                posta(&formas::caixa(4.0, 4.0, 10.0), em(0.0, 0.0, 0.0)),
                Conta::Subtrair,
                840.0,
            ),
            (
                "canto rente",
                posta(&formas::caixa(5.0, 5.0, 10.0), em(2.5, 2.5, 0.0)),
                Conta::Subtrair,
                750.0,
            ),
            (
                "por fora",
                cubo(10.0, em(0.0, 0.0, 10.0)),
                Conta::Subtrair,
                1000.0,
            ),
            ("o mesmo", a.clone(), Conta::Unir, 1000.0),
            ("o mesmo", a.clone(), Conta::Intersectar, 1000.0),
        ];
        for (nome, b, conta, volume) in l {
            let mut o = combinar(&a, &b, conta).unwrap().obra;
            o.compactar();
            println!("{nome} {x} {y} {z}");
            let m = o.malha();
            sa(&m, volume, 0.05);
            assert_eq!(Cascas::nova(&Arvore::nova(&m)).lista.len(), 1);
            let mm = |[a, b]: [u32; 2]| o.p[a as usize].distance(o.p[b as usize]);
            let menor = o.t.iter().flat_map(lados).map(mm).fold(f64::MAX, f64::min);
            assert!(menor > 0.9, "sobrou uma lasca de {menor} mm");
        }
    }
}

#[test]
fn quem_nao_e_tocado_volta_igual() {
    let antes = formas::malha_irregular();
    let a = Obra::de(&antes);
    let topo = antes.medir().maximo[2];
    let b = posta(
        &formas::cubo(3.0),
        DAffine3::from_translation(DVec3::new(0.0, 0.0, topo - 1.0)),
    );
    let f = combinar(&a, &b, Conta::Unir).unwrap();
    assert!(f.cortou && !f.vertices.is_empty());
    let mut o = f.obra;
    o.compactar();
    let m = o.malha();
    assert_eq!((abertos(&m), ruins(&m)), (0, 0));
    // Todos os pontos longe da emenda continuam lá, até a última casa.
    let fora = antes
        .posicoes
        .iter()
        .filter(|p| f64::from(p[2]) < topo - 3.0);
    fora.for_each(|p| assert!(m.posicoes.contains(p), "{p:?} andou"));
}

#[test]
fn cortar_poe_tampa_e_o_lado_vazio_fica_vazio() {
    let a = Obra::de(&formas::cubo(10.0));
    let mut o = cortar(&a, DVec3::Z * 4.0, DVec3::Z).unwrap().obra;
    o.compactar();
    sa(&o.malha(), 600.0, 1e-3);
    let nada = cortar(&a, DVec3::Z * 40.0, DVec3::Z).unwrap().obra;
    assert!(nada.mortas.iter().all(|m| *m));
}

/// Um cubo com um material por lado e a textura na medida: 1 mm vale 0,1.
fn pintado() -> Cena {
    let mut m = formas::cubo(10.0);
    m.material = (0..12).map(|f| f / 2 % 2).collect();
    m.uv = (m.triangulos.iter())
        .map(|t| t.map(|v| [0, 2].map(|k| m.posicoes[v as usize][k] / 10.0 + 0.5)))
        .collect();
    let mut c = Cena::de("cubo", m);
    c.materiais = vec![Material::novo("claro"), Material::novo("escuro")];
    c
}

#[test]
fn a_pintura_de_quem_foi_cortado_continua_no_lugar() {
    let c = pintado();
    let p = json!({"forma": "cilindro", "centro": [0, 0, 5], "dimensoes": [4, 4, 20],
        "suavizar_juncao_mm": 0});
    let n = fazer(&c, "remover_forma", &p).unwrap();
    let m = &n.objetos[0].malha;
    let area = 48.0 / 2.0 * 4.0 * (std::f64::consts::TAU / 48.0).sin();
    sa(m, 1000.0 - area * 10.0, 0.01);
    assert_eq!(m.uv.len(), m.triangulos.len());
    let antes = &c.objetos[0].malha;
    for (f, t) in m.triangulos.iter().enumerate() {
        let c = t.map(|v| m.posicoes[v as usize]);
        // Nas faces de fora do cubo, a textura sai da mesma conta de antes.
        let k = (0..2).find(|&k| c[0][k].abs() == 5.0 && c.iter().all(|p| p[k] == c[0][k]));
        let Some(k) = k else { continue };
        for (p, uv) in c.iter().zip(m.uv[f]) {
            assert!(
                (uv[0] - p[0] / 10.0 - 0.5).abs() < 1e-4
                    && (uv[1] - p[2] / 10.0 - 0.5).abs() < 1e-4
            );
        }
        let igual = |g: &usize| {
            let t = antes.triangulos[*g];
            t.iter().all(|&v| antes.posicoes[v as usize][k] == c[0][k])
        };
        let g = (0..12).find(igual).unwrap();
        assert_eq!(m.material[f], antes.material[g]);
    }
}

#[test]
fn formas_somadas_e_tiradas_tem_o_volume_certo() {
    let c = Cena::de("cubo", formas::cubo(20.0));
    let quer = |forma: &str, volume: f64| {
        let p = json!({"forma": forma, "centro": [0, 0, 20], "dimensoes": [4, 6, 8],
            "suavizar_juncao_mm": 0});
        for (op, sinal) in [("adicionar_forma", 1.0), ("remover_forma", -1.0)] {
            let n = fazer(&c, op, &p).unwrap();
            // Metade da forma fica para fora.
            sa(
                &n.objetos[0].malha,
                8000.0 + sinal * volume / 2.0,
                volume * 0.01,
            );
        }
    };
    let pi = std::f64::consts::PI;
    quer("caixa", 192.0);
    quer("cilindro", pi * 2.0 * 3.0 * 8.0);
    quer("elipsoide", pi * 4.0 * 6.0 * 8.0 / 6.0);
    quer("esfera", pi * 4.0 * 6.0 * 8.0 / 6.0);
    // Cápsula: cilindro de 4 mm de altura com duas meias esferas de raio 2, larga em Y.
    quer("capsula", (pi * 4.0 * 4.0 + 4.0 / 3.0 * pi * 8.0) * 1.5);
}

#[test]
fn a_forma_gira_em_x_depois_y_depois_z() {
    let c = Cena::de("cubo", formas::cubo(10.0));
    let p = json!({"forma": "caixa", "centro": [5, 0, 5], "dimensoes": [1, 2, 8],
        "rotacao_graus": [0, 90, 0], "suavizar_juncao_mm": 0});
    let n = fazer(&c, "adicionar_forma", &p).unwrap();
    // A altura de 8 deitou em X: metade sai do cubo.
    perto(caixa(&n, 0)[1], [9.0, 5.0, 10.0]);
}

#[test]
fn a_emenda_alisada_enche_o_canto() {
    let c = Cena::de("cubo", formas::cubo(20.0));
    let p = |mm: f64| {
        json!({"forma": "cilindro", "centro": [0, 0, 22], "dimensoes": [6, 6, 8],
            "suavizar_juncao_mm": mm})
    };
    let seco = fazer(&c, "adicionar_forma", &p(0.0)).unwrap();
    let liso = fazer(&c, "adicionar_forma", &p(1.0)).unwrap();
    let (a, b) = (&seco.objetos[0].malha, &liso.objetos[0].malha);
    assert_eq!((abertos(b), ruins(b)), (0, 0));
    assert!(cruzamentos(&Arvore::nova(b)).is_empty());
    let mais = b.medir().volume - a.medir().volume;
    assert!((0.05..6.0).contains(&mais), "encheu {mais} mm³");
    // Longe da emenda nada anda.
    perto(caixa(&seco, 0)[1], caixa(&liso, 0)[1]);
}

#[test]
fn a_forma_que_nao_corta_e_recusada() {
    let c = Cena::de("cubo", formas::cubo(20.0));
    let p =
        |z: f64, d: f64| json!({"forma": "esfera", "centro": [0, 0, z], "dimensoes": [d, d, d]});
    recusas(
        &c,
        &[
            ("adicionar_forma", p(10.0, 5.0), "já está toda dentro"),
            ("adicionar_forma", p(60.0, 5.0), "não encosta em cubo"),
            ("remover_forma", p(10.0, 5.0), "vazio escondido"),
            ("remover_forma", p(60.0, 5.0), "não encosta em cubo"),
            ("remover_forma", p(10.0, 90.0), "apagaria cubo inteira"),
            ("adicionar_forma", p(10.0, 900.0), "500"),
        ],
    );
    let furada = Cena::de("peça", formas::malha_furada());
    recusas(
        &furada,
        &[(
            "adicionar_forma",
            p(10.0, 5.0),
            "peça: a malha não é um sólido fechado",
        )],
    );
}

#[test]
fn entre_varias_pecas_a_forma_escolhe_a_que_toca_ou_pergunta() {
    let c = dois(formas::cubo(10.0), formas::cubo(10.0), [30.0, 0.0, 0.0]);
    let p = |x: f64, d: f64| {
        json!({"forma": "caixa", "centro": [x, 0, 10], "dimensoes": [d, 2, 2],
            "suavizar_juncao_mm": 0})
    };
    let n = fazer(&c, "adicionar_forma", &p(30.0, 2.0)).unwrap();
    assert_eq!(n.objetos[0].malha, c.objetos[0].malha);
    perto(caixa(&n, 1)[1], [35.0, 5.0, 11.0]);
    recusas(
        &c,
        &[
            (
                "adicionar_forma",
                p(15.0, 40.0),
                "encosta em a, b: diga qual em objeto",
            ),
            (
                "adicionar_forma",
                p(90.0, 2.0),
                "não encosta em nenhuma peça",
            ),
        ],
    );
}

#[test]
fn booleana_entre_pecas() {
    let c = dois(formas::cubo(10.0), formas::cubo(10.0), [4.0, 0.0, 5.0]);
    let faz = |conta: &str, manter: bool| {
        na_peca(
            &c,
            "a",
            "booleana",
            &json!({"conta": conta, "com": "b", "manter": manter}),
        )
    };
    for (conta, volume) in [
        ("unir", 1700.0),
        ("subtrair", 700.0),
        ("intersectar", 300.0),
    ] {
        let n = faz(conta, false).unwrap();
        assert_eq!(n.objetos.len(), 1);
        sa(&n.objetos[0].malha, volume, 0.05);
        assert_eq!(faz(conta, true).unwrap().objetos.len(), 2);
    }
    let longe = dois(formas::cubo(10.0), formas::cubo(10.0), [40.0, 0.0, 0.0]);
    let na = |c: &Cena, conta: &str, com: &str| {
        na_peca(c, "a", "booleana", &json!({"conta": conta, "com": com}))
    };
    recusou(na(&longe, "unir", "b"), "não se encostam");
    recusou(na(&longe, "intersectar", "b"), "não sobraria nada");
    recusou(na(&c, "unir", "a"), "precisa ser outra");
    recusou(na(&c, "unir", "z"), "z");
    recusou(
        fazer(&c, "booleana", &json!({"conta": "unir", "com": "b"})),
        "uma peça só",
    );
    let ruim = dois(formas::cubo(10.0), formas::malha_furada(), [4.0, 0.0, 0.0]);
    recusou(
        na(&ruim, "unir", "b"),
        "a e b: a malha não é um sólido fechado",
    );
}

#[test]
fn dividir_corta_em_duas_com_pino_e_folga() {
    let c = Cena::de("torre", formas::caixa(20.0, 20.0, 40.0));
    let p = json!({"ponto": [0, 0, 20], "pino": {"folga": 0.25}});
    let n = fazer(&c, "dividir", &p).unwrap();
    let nomes: Vec<&str> = n.objetos.iter().map(|o| o.nome.as_str()).collect();
    assert_eq!(nomes, ["torre.superior", "torre.inferior"]);
    // O pino sobe 8 mm a partir do corte, e o furo é maior do que ele.
    perto(caixa(&n, 1)[1], [10.0, 10.0, 28.0]);
    perto(caixa(&n, 0)[0], [-10.0, -10.0, 20.0]);
    let disco = |r: f64| 24.0 * r * r * (std::f64::consts::TAU / 48.0).sin();
    sa(&n.objetos[1].malha, 8000.0 + disco(3.0) * 8.0, 0.05);
    sa(&n.objetos[0].malha, 8000.0 - disco(3.25) * 8.25, 0.05);
    // Sem pino, com os nomes e o lado pedidos.
    let p = json!({"ponto": [4, 0, 0], "normal": [1, 0, 0], "nomes": ["direita", "esquerda"]});
    let n = fazer(&c, "dividir", &p).unwrap();
    assert_eq!(n.objetos[0].nome, "torre.direita");
    sa(&n.objetos[0].malha, 6.0 * 20.0 * 40.0, 0.01);
    sa(&n.objetos[1].malha, 14.0 * 20.0 * 40.0, 0.01);
}

#[test]
fn dividir_recusa_corte_vazio_e_pino_que_nao_cabe() {
    let c = Cena::de("torre", formas::caixa(20.0, 20.0, 40.0));
    let com = |pino: Value| json!({"ponto": [0, 0, 20], "pino": pino});
    recusas(
        &c,
        &[
            (
                "dividir",
                json!({"ponto": [0, 0, 50]}),
                "um lado ficaria vazio",
            ),
            (
                "dividir",
                json!({"ponto": [0, 0, 5], "normal": [0, 0, 0]}),
                "normal do corte é nula",
            ),
            (
                "dividir",
                json!({"ponto": [0, 0, 5], "nomes": ["a", "a"]}),
                "nomes diferentes",
            ),
            ("dividir", com(json!({"diametro": 19.0})), "não cabe"),
            ("dividir", com(json!({"comprimento": 19.5})), "não cabe"),
            ("dividir", com(json!({"centro": [8, 0, 0]})), "não cabe"),
            (
                "dividir",
                json!({"ponto": [0, 0, 20], "normal": [0, 0.02, 1]}),
                "sai em degraus",
            ),
        ],
    );
    // Quem quer o corte inclinado assim mesmo diz isso.
    let p = json!({"ponto": [0, 0, 20], "normal": [0, 0.02, 1], "aceitar_degrau": true});
    assert_eq!(fazer(&c, "dividir", &p).unwrap().objetos.len(), 2);
    // O comando de mesmo nome é outra coisa, e o manual diz isso.
    let r = motor::contrato::Registro::default();
    consta(
        &[r.contrato("dividir").unwrap().descricao.clone()],
        "mixer dividir",
    );
}

#[test]
fn o_solido_do_arquivo_se_funde_ou_e_recusado() {
    let c = Cena::de("a", formas::cubo(10.0));
    let pasta = Pasta::nova("fundir");
    // Um cubo de 4 mm com metade para fora do tampo da peça, que vai de 0 a 10 em z.
    let topo = c.objetos[0].malha.medir().maximo[2];
    let k = formas::cubo(4.0);
    let baixo = f64::from(k.posicoes.iter().map(|p| p[2]).fold(f32::MAX, f32::min));
    let v: Vec<[f64; 3]> = (k.posicoes.iter())
        .map(|p| p.map(f64::from))
        .map(|[x, y, z]| [x, y, z - baixo + topo - 2.0])
        .collect();
    let faz = |v: &Value, f: &Value| {
        let l = std::collections::BTreeMap::from([
            ("v".to_owned(), v.clone()),
            ("f".into(), f.clone()),
        ]);
        npz(&pasta.0.join("s.npz"), &l);
        fazer(&c, "fechar_npz", &json!({"arquivo": pasta.em("s.npz")}))
    };
    let (v, f) = (json!(v), k.triangulos.clone());
    let n = faz(&v, &json!(f)).unwrap();
    sa(&n.objetos[0].malha, 1000.0 + 32.0, 0.01);
    // Com as faces do avesso, o sólido é o mesmo.
    let avesso: Vec<[u32; 3]> = f.iter().map(|t| [t[0], t[2], t[1]]).collect();
    let n = faz(&v, &json!(avesso)).unwrap();
    sa(&n.objetos[0].malha, 1000.0 + 32.0, 0.01);

    recusou(faz(&v, &json!(f[1..])), "ele precisa ser fechado");
    recusou(faz(&v, &json!([[0, 1, 99]])), "99");
}
