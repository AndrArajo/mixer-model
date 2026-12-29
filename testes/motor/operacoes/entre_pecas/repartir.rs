//! Passos 7.1 a 7.3: base trocada, peças separadas, pinos soltos e fixos, e a mesa.

use crate::{
    blender::npz,
    comum::{Pasta, blocos, recusou},
    oficina::{abertos, caixa, fazer, na_peca, perto, recusas, ruins},
};
use glam::DVec3;
use motor::{
    Cena, Malha, Material, Objeto,
    camadas::Config,
    contrato::{Registro, Uso},
    formas, prontas,
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::PathBuf};

fn em(m: Malha, [x, y, z]: [f64; 3]) -> Malha {
    let mut m = m;
    for p in &mut m.posicoes {
        *p = [p[0] + x as f32, p[1] + y as f32, p[2] + z as f32];
    }
    m
}

fn tabelas(l: &[(&str, &Malha)]) -> BTreeMap<String, Value> {
    let mut t = BTreeMap::new();
    for (nome, m) in l {
        let (v, f) = match *nome {
            "" => ("V".to_owned(), "F".to_owned()),
            "P" => ("PV".to_owned(), "PF".to_owned()),
            n => (format!("{n}_v"), format!("{n}_f")),
        };
        t.insert(v, json!(m.posicoes));
        t.insert(f, json!(m.triangulos));
    }
    t
}

fn arquivo(p: &Pasta, nome: &str, l: &[(&str, &Malha)]) -> PathBuf {
    let a = p.0.join(nome);
    npz(&a, &tabelas(l));
    a
}

fn volume(c: &Cena, nome: &str) -> f64 {
    c.malha_no_lugar(c.peca(nome).unwrap()).medir().volume
}

#[track_caller]
fn saos(c: &Cena) {
    for o in &c.objetos {
        assert_eq!((abertos(&o.malha), ruins(&o.malha)), (0, 0), "{}", o.nome);
    }
}

fn nomes(c: &Cena) -> Vec<&str> {
    c.objetos.iter().map(|o| o.nome.as_str()).collect()
}

/// Uma torre de 20 em cima de um disco de 40, numa casca só, com a de cima vermelha.
fn torre() -> Cena {
    let m = blocos([-20, -20, 0], [20, 20, 30], &|[x, y, z]| {
        z < 8 || (x.abs() < 10 && y.abs() < 10)
    });
    let mut c = Cena::de("Figura.base", m);
    c.materiais = vec![Material::novo("cinza"), Material::novo("vermelho")];
    let m = &mut c.objetos[0].malha;
    let alta = |t: usize| m.cantos(t).iter().any(|p| p[2] > 8.0);
    m.material = (0..m.triangulos.len())
        .map(|t| u16::from(alta(t)))
        .collect();
    c
}

#[test]
fn achatar_a_base_corta_e_desce_tudo_junto() {
    let mut c = Cena::de("a", em(formas::esfera([0.0; 3], 10.0, 3), [0.0, 0.0, 12.0]));
    c.objetos
        .push(Objeto::novo("b", em(formas::cubo(4.0), [0.0, 0.0, 30.0])));
    let d = fazer(&c, "achatar_base", &json!({"altura_mm": 2.0})).unwrap();
    saos(&d);
    assert!(caixa(&d, 0)[0][2].abs() < 1e-5);
    // A que não chega no corte só desce o mesmo tanto.
    assert!((caixa(&d, 1)[0][2] - 26.0).abs() < 1e-3);
    let chao = &d.objetos[0].malha;
    let plano = chao.posicoes.iter().filter(|p| p[2] == 0.0).count();
    assert!(plano > 8, "{plano}");
    let baixa = Cena::de("chapa", formas::caixa(10.0, 10.0, 0.3));
    recusou(fazer(&baixa, "achatar_base", &json!({})), "inteira sumiria");
}

#[test]
fn gravar_faz_rebaixo_ou_relevo() {
    let p = Pasta::nova("rep-gravar");
    let c = Cena::de("base", formas::caixa(20.0, 20.0, 5.0));
    let logo = em(formas::caixa(6.0, 2.0, 1.1), [0.0, 0.0, -0.5]);
    let a = arquivo(&p, "logo.npz", &[("", &logo)]);
    let d = fazer(&c, "gravar_npz", &json!({"arquivo": a})).unwrap();
    saos(&d);
    assert!((volume(&d, "base") - (2000.0 - 12.0 * 0.6)).abs() < 0.01);
    let d = fazer(
        &c,
        "gravar_npz",
        &json!({"arquivo": a, "operacao": "UNION"}),
    )
    .unwrap();
    assert!((volume(&d, "base") - (2000.0 + 12.0 * 0.5)).abs() < 0.01);
    let longe = arquivo(&p, "longe.npz", &[("", &em(logo, [50.0, 0.0, 0.0]))]);
    let furada = arquivo(&p, "furada.npz", &[("", &formas::malha_furada())]);
    recusas(
        &c,
        &[
            (
                "gravar_npz",
                json!({"arquivo": longe}),
                "não encosta em base",
            ),
            (
                "gravar_npz",
                json!({"arquivo": furada}),
                "precisa ser fechado",
            ),
        ],
    );
}

#[test]
fn separar_acima_de_z_deixa_as_duas_encostadas() {
    let c = torre();
    let p = json!({"para": "Figura.coluna", "z_corte": 8.0});
    let d = fazer(&c, "separar_acima_de_z", &p).unwrap();
    saos(&d);
    assert_eq!(nomes(&d), ["Figura.base", "Figura.coluna"]);
    assert!((volume(&d, "base") - 40.0 * 40.0 * 8.0).abs() < 0.1);
    let alta = volume(&d, "coluna");
    assert!((alta - volume(&c, "base") + 12800.0).abs() < 0.1);
    assert!((caixa(&d, 1)[0][2] - 8.0).abs() < 1e-5);
    // Duas torres: só a que passa na âncora vira peça.
    let duas = blocos([-20, -20, 0], [20, 20, 30], &|[x, y, z]| {
        z < 8 || (y.abs() < 5 && x.abs() > 5 && x.abs() < 15)
    });
    let c = Cena::de("Figura.base", duas);
    let p = json!({"para": "col", "z_corte": 8.0, "ancoras": [[10, 0]], "raio_ancora": 6,
        "apagar_poeira_vertices": 4});
    let d = fazer(&c, "separar_acima_de_z", &p).unwrap();
    saos(&d);
    let [a, b] = caixa(&d, 1);
    assert!(a[0] > 0.0 && b[2] > 29.0);
    assert!(caixa(&d, 0)[1][2] > 29.0, "a outra torre continua na base");
    assert!((volume(&d, "base") + volume(&d, "col") - volume(&c, "base")).abs() < 0.2);
    let com = |z: f64, a: Value, para: &str| json!({"para": para, "z_corte": z, "ancoras": a});
    recusas(
        &c,
        &[
            (
                "separar_acima_de_z",
                com(8.0, json!([[0, 18]]), "col"),
                "passa nas âncoras",
            ),
            ("separar_acima_de_z", com(8.0, json!([[0]]), "col"), "x e y"),
            (
                "separar_acima_de_z",
                com(80.0, json!([]), "col"),
                "um lado ficaria vazio",
            ),
            (
                "separar_acima_de_z",
                com(8.0, json!([]), "Figura.base"),
                "já há uma peça",
            ),
        ],
    );
}

#[test]
fn transferir_passa_o_pedaco_com_ou_sem_vao() {
    let mut c = Cena::de("de", formas::cubo(20.0));
    c.objetos.push(Objeto::novo(
        "para",
        em(formas::cubo(20.0), [20.0, 0.0, 0.0]),
    ));
    let forma = json!([{"forma": "caixa", "centro": [10, 0, 10], "dimensoes": [8, 6, 6]}]);
    let d = na_peca(
        &c,
        "de",
        "transferir_volume",
        &json!({"para": "para", "formas": forma}),
    )
    .unwrap();
    saos(&d);
    assert!((volume(&d, "de") - (8000.0 - 144.0)).abs() < 0.05);
    assert!((volume(&d, "para") - (8000.0 + 144.0)).abs() < 0.05);
    let p = json!({"para": "para", "formas": forma, "folga_mm": 0.3});
    let d = na_peca(&c, "de", "transferir_volume", &p).unwrap();
    assert!((volume(&d, "para") - (8000.0 + 3.7 * 5.4 * 5.4)).abs() < 0.05);
    // A casca inteira, para uma peça que já há e para uma nova.
    let bola = formas::esfera([0.0, 0.0, 40.0], 3.0, 2);
    let v = bola.medir().volume;
    let c2 = {
        let mut c2 = c.clone();
        c2.objetos[0].malha = formas::juntar(&[formas::cubo(20.0), bola]);
        c2
    };
    for para in ["para", "nova"] {
        let p = json!({"para": para, "cascas_pontos": [[0, 0, 43]]});
        let d = na_peca(&c2, "de", "transferir_volume", &p).unwrap();
        assert!((volume(&d, "de") - 8000.0).abs() < 0.01);
        let era = if para == "nova" { 0.0 } else { 8000.0 };
        assert!((volume(&d, para) - era - v).abs() < 0.01);
    }
    let recusa = |v: Value, diz: &str| recusou(na_peca(&c, "de", "transferir_volume", &v), diz);
    let f = |c: [f64; 3], d: f64| json!([{"forma": "caixa", "centro": c, "dimensoes": [d, d, d]}]);
    recusa(json!({"para": "para"}), "diga formas ou cascas_pontos");
    recusa(json!({"para": "de", "formas": forma}), "precisa ser outra");
    recusa(
        json!({"para": "para", "formas": f([0.0, 0.0, 90.0], 5.0)}),
        "não pegam nada",
    );
    recusa(
        json!({"para": "para", "formas": f([0.0, 0.0, 10.0], 90.0)}),
        "ficaria vazia",
    );
    recusa(
        json!({"para": "para", "formas": f([-9.0, 0.0, 10.0], 5.0)}),
        "não encosta em para",
    );
    recusa(
        json!({"para": "para", "cascas_pontos": [[0, 0, 0]]}),
        "ficaria vazia",
    );
}

#[test]
fn separar_pecas_usa_os_cortadores() {
    let p = Pasta::nova("rep-cortadores");
    let c = torre();
    let n = c.objetos[0].malha.posicoes.len();
    let grava = |nome: &str, folga: f64, n: usize, com: &[(&str, &Malha)]| {
        let mut t = tabelas(com);
        t.insert("folga".into(), json!([folga]));
        t.insert("nverts".into(), json!([n]));
        npz(&p.0.join(nome), &t);
        p.0.join(nome)
    };
    let base = em(formas::caixa(60.0, 60.0, 9.9), [0.0, 0.0, -2.0]);
    let fora = em(formas::caixa(60.0, 60.0, 10.1), [0.0, 0.0, -2.0]);
    let perto_ = em(formas::caixa(60.0, 60.0, 20.0), [0.0, 0.0, 20.0]);
    let todos: &[(&str, &Malha)] = &[("A_base", &base), ("A_resto", &fora)];
    let a = grava("a.npz", 0.2, n, todos);
    let d = fazer(
        &c,
        "separar_pecas",
        &json!({"cortadores_npz": a, "folga_mm": 0.2}),
    )
    .unwrap();
    saos(&d);
    assert_eq!(nomes(&d), ["Figura.personagem", "Figura.base"]);
    assert!((caixa(&d, 0)[0][2] - 8.1).abs() < 1e-3);
    assert!((caixa(&d, 1)[1][2] - 7.9).abs() < 1e-3);
    // Com a terceira peça, e os nomes de quem pediu. A cor vem do lugar.
    let mut com = todos.to_vec();
    com.push(("P", &perto_));
    let mut t = tabelas(&com[..2]);
    t.extend(
        tabelas(&[("P_", &perto_)])
            .into_iter()
            .map(|(k, v)| (k.replace("P__", "P_"), v)),
    );
    t.insert("folga".into(), json!([0.2]));
    npz(&p.0.join("b.npz"), &t);
    let q = json!({"cortadores_npz": p.0.join("b.npz"), "folga_mm": 0.2,
        "nomes": {"proximos": "Figura.topo"}});
    let d = fazer(&c, "separar_pecas", &q).unwrap();
    saos(&d);
    assert_eq!(
        nomes(&d),
        ["Figura.personagem", "Figura.base", "Figura.topo"]
    );
    assert!((caixa(&d, 2)[0][2] - 20.0).abs() < 1e-3);
    assert!(d.objetos[2].malha.material.iter().all(|&m| m == 1));
    let longe = em(formas::cubo(3.0), [90.0, 0.0, 0.0]);
    let tudo = em(formas::cubo(90.0), [0.0, 0.0, -5.0]);
    let r = |a: PathBuf, f: f64| json!({"cortadores_npz": a, "folga_mm": f});
    recusas(
        &c,
        &[
            ("separar_pecas", r(a, 0.0), "foram feitos com 0.2"),
            (
                "separar_pecas",
                r(grava("c.npz", 0.0, 5, todos), 0.0),
                "malha de 5 vértices",
            ),
            (
                "separar_pecas",
                r(grava("d.npz", 0.0, n, &[]), 0.0),
                "não tem cortadores",
            ),
            (
                "separar_pecas",
                r(
                    grava("e.npz", 0.0, n, &[("A_base", &longe), ("A_resto", &longe)]),
                    0.0,
                ),
                "Figura.base ficaria vazia",
            ),
            (
                "separar_pecas",
                r(
                    grava("f.npz", 0.0, n, &[("A_base", &base), ("A_resto", &tudo)]),
                    0.0,
                ),
                "Figura.personagem ficaria vazia",
            ),
        ],
    );
}

#[test]
fn trocar_a_base_deixa_a_nova_lisa_e_o_resto_em_outra_peca() {
    let p = Pasta::nova("rep-base");
    let c = torre();
    let disco = prontas::cone(25.0, 25.0, 8.0, 64);
    let a = arquivo(&p, "disco.npz", &[("", &disco)]);
    let q = json!({"arquivo": a, "plano": [0, 0, 8], "cor_topo_ponto": [18, 18, 8]});
    let d = fazer(&c, "trocar_base_npz", &q).unwrap();
    saos(&d);
    assert_eq!(nomes(&d), ["Figura.base", "Figura.coluna"]);
    assert!((volume(&d, "base") - disco.medir().volume).abs() < 0.01);
    assert!(d.objetos[0].malha.material.iter().all(|&m| m == 0));
    let sem = fazer(
        &c,
        "trocar_base_npz",
        &json!({"arquivo": a, "plano": [0, 0, 8]}),
    )
    .unwrap();
    assert!(
        sem.objetos[0].malha.material.contains(&1),
        "a cor vem do ponto mais perto"
    );
    // O topo quase deitado sai em degraus: só passa por escrito.
    let torto = json!({"arquivo": a, "plano": [0.0076, 0, 8]});
    recusou(fazer(&c, "trocar_base_npz", &torto), "0.44° da mesa");
    let mut aceito = torto.clone();
    aceito["aceitar_degrau"] = json!(true);
    assert_eq!(
        fazer(&c, "trocar_base_npz", &aceito).unwrap().objetos.len(),
        2
    );
    recusou(
        fazer(
            &c,
            "trocar_base_npz",
            &json!({"arquivo": a, "plano": [0, 0, 90]}),
        ),
        "acima do plano",
    );
}

/// O fundo de um bloco com rebaixo, olhando para baixo, e o aro dele.
fn tampa(lado: f64) -> Malha {
    let m = blocos([-10, -10, 0], [10, 10, 5], &|[x, y, z]| {
        !(z < 1 && x.abs() < 4 && y.abs() < 4)
    });
    let mut m = m;
    let baixo = |t: &[u32; 3]| t.iter().all(|&v| m.posicoes[v as usize][2] < 1.5);
    let lateral = |t: &[u32; 3]| {
        let c = t.map(|v| m.posicoes[v as usize]);
        (0..2).any(|k| c.iter().all(|p| p[k].abs() == 10.0))
    };
    let t: Vec<[u32; 3]> = m
        .triangulos
        .iter()
        .copied()
        .filter(|t| baixo(t) && !lateral(t))
        .collect();
    m.triangulos = t;
    m.posicoes
        .iter_mut()
        .for_each(|p| *p = [p[0] * lado as f32, p[1] * lado as f32, p[2]]);
    let mut o = motor::obra::Obra::de(&m);
    o.compactar();
    o.malha()
}

#[test]
fn trocar_a_tampa_solda_o_aro_e_nao_toca_no_resto() {
    let p = Pasta::nova("rep-tampa");
    let bloco = blocos([-10, -10, 0], [10, 10, 5], &|_| true);
    let mut c = Cena::de("base", bloco);
    c.materiais = vec![Material::novo("a"), Material::novo("b")];
    let m = &mut c.objetos[0].malha;
    m.material = (0..m.triangulos.len())
        .map(|t| u16::from(m.cantos(t).iter().all(|p| p[2] == 0.0)))
        .collect();
    let a = arquivo(&p, "t.npz", &[("", &tampa(1.0))]);
    let d = fazer(&c, "trocar_tampa_npz", &json!({"arquivo": a})).unwrap();
    saos(&d);
    let v = volume(&c, "base") - volume(&d, "base");
    assert!(v > 30.0 && v < 70.0, "o rebaixo tira {v}");
    let m = &d.objetos[0].malha;
    let rebaixo = (0..m.triangulos.len())
        .filter(|&t| m.cantos(t).iter().all(|p| p[2] == 1.0 && p[0].abs() < 5.0));
    assert!(
        rebaixo.into_iter().all(|t| m.material[t] == 1),
        "com a cor do fundo"
    );
    let b = arquivo(&p, "u.npz", &[("", &tampa(1.01))]);
    let mut virada = tampa(1.0);
    virada.triangulos.iter_mut().for_each(|t| t.swap(0, 1));
    let v = arquivo(&p, "v.npz", &[("", &virada)]);
    recusas(
        &c,
        &[
            ("trocar_tampa_npz", json!({"arquivo": b}), "o aro não casa"),
            (
                "trocar_tampa_npz",
                json!({"arquivo": v}),
                "a costura ficaria ruim",
            ),
        ],
    );
    let bola = Cena::de("bola", prontas::cone(0.0, 5.0, 9.0, 24));
    recusou(
        fazer(&bola, "trocar_tampa_npz", &json!({"arquivo": a})),
        "não tem fundo plano",
    );
}

#[test]
fn trocar_a_peca_traz_as_avulsas() {
    let p = Pasta::nova("rep-peca");
    let mut c = torre();
    let m = &mut c.objetos[0].malha;
    for t in 0..m.triangulos.len() {
        m.material[t] = u16::from(m.cantos(t).iter().all(|p| p[2] == 0.0));
    }
    let nova = prontas::cone(20.0, 20.0, 7.88, 48);
    let pino = |x: f64| em(formas::cubo(5.0), [x, 0.0, 0.0]);
    let pinos = formas::juntar(&[pino(40.0), pino(50.0)]);
    let a = arquivo(&p, "n.npz", &[("", &nova), ("P", &pinos)]);
    let q = json!({"arquivo": a, "soltas": "Figura.pinos"});
    let d = fazer(&c, "trocar_peca_npz", &q).unwrap();
    saos(&d);
    assert!((volume(&d, "pinos") - 250.0).abs() < 1e-3);
    assert!(d.objetos[1].soltas && !d.objetos[0].soltas);
    let m = &d.objetos[0].malha;
    let certa = |t: usize| {
        let baixo = m.cantos(t).iter().all(|p| p[2] == 0.0);
        m.material[t] == u16::from(baixo)
    };
    assert!(
        (0..m.triangulos.len()).all(certa),
        "o fundo tem a cor do fundo"
    );
    // Com textura e cor por vértice, cada face fica de uma cor só.
    let mut t = c.clone();
    let m = &mut t.objetos[0].malha;
    m.uv = vec![[[0.25, 0.5]; 3]; m.triangulos.len()];
    m.cor = vec![[10, 20, 30, 255]; m.posicoes.len()];
    let d2 = fazer(&t, "trocar_peca_npz", &json!({"arquivo": a})).unwrap();
    assert!(
        d2.objetos[0]
            .malha
            .uv
            .iter()
            .flatten()
            .all(|u| *u == [0.25, 0.5])
    );
    assert!(
        d2.objetos[0]
            .malha
            .cor
            .iter()
            .all(|c| *c == [10, 20, 30, 255])
    );
    recusou(fazer(&d, "trocar_peca_npz", &q).map(|_| ()), "uma peça só");
    recusou(
        na_peca(&d, "base", "trocar_peca_npz", &q),
        "já há uma peça Figura.pinos",
    );
}

/// Dois blocos de 30, um em cima do outro.
fn par() -> Cena {
    let mut c = Cena::de("Figura.base", formas::caixa(30.0, 30.0, 10.0));
    let alto = em(formas::caixa(30.0, 30.0, 20.0), [0.0, 0.0, 10.0]);
    c.objetos.push(Objeto::novo("Figura.corpo", alto));
    c
}

fn pinos(muda: Value) -> Value {
    let mut p = json!({"objeto_pino": "base", "objeto_furo": "corpo",
        "lista": [{"centro": [-8, 0, 10]}, {"centro": [8, 0, 10]}]});
    for (k, v) in muda.as_object().unwrap() {
        p[k] = v.clone();
    }
    p
}

#[test]
fn pino_fino_nasce_solto_com_furo_nas_duas() {
    let c = par();
    let d = fazer(&c, "pinos", &pinos(json!({}))).unwrap();
    saos(&d);
    assert_eq!(nomes(&d), ["Figura.base", "Figura.corpo", "Figura.pinos"]);
    // Furo de Ø5,6 por 4 mm: o pino de 5 com 0,3 para cada lado, e 0,5 de sobra no fundo.
    let r = |r: f64| 24.0 * r * r * (std::f64::consts::TAU / 48.0).sin();
    assert!((volume(&d, "base") - (9000.0 - 2.0 * r(2.8) * 4.0)).abs() < 0.05);
    assert!((volume(&d, "corpo") - (18000.0 - 2.0 * r(2.8) * 4.0)).abs() < 0.05);
    // Dois e um de reserva, deitados no chão, com o lado chato para baixo.
    let o = &d.objetos[2];
    assert!(o.soltas && o.mesa.is_some());
    assert_eq!(
        motor::defeitos::Cascas::nova(&motor::Arvore::nova(&o.malha))
            .lista
            .len(),
        3
    );
    let [a, b] = caixa(&d, 2);
    assert!(a[2].abs() < 1e-5 && (b[2] - 4.5).abs() < 0.01 && a[0] > 15.0);
    assert!((b[1] - a[1] - 7.0).abs() < 1e-3);
    let uso = Uso::padrao().unwrap();
    assert_eq!(
        motor::camada::apoio_errado(&o.malha, &uso.perfil, true),
        None
    );
}

#[test]
fn pino_grosso_ou_pedido_nasce_fixo() {
    let c = par();
    for muda in [
        json!({"modo": "fixo"}),
        json!({"lista": [{"centro": [0, 0, 10], "diametro": 9, "comprimento": 6}]}),
    ] {
        let d = fazer(&c, "pinos", &pinos(muda)).unwrap();
        saos(&d);
        assert_eq!(d.objetos.len(), 2);
        assert!(caixa(&d, 0)[1][2] > 13.0);
        assert!(volume(&d, "base") > 9000.0 && volume(&d, "corpo") < 18000.0);
    }
}

#[test]
fn a_medida_do_pino_vem_da_configuracao() {
    let c = par();
    let com = |v: Value| {
        let conf = Config::padrao().com("projeto", &v).unwrap();
        let uso = Uso::novo(&conf, "fdm").unwrap();
        let mut d = c.clone();
        let l = Registro::default();
        l.chamar_com("pinos", &pinos(json!({})), &uso)
            .unwrap()
            .aplicar(&mut d, &[0, 1])
            .unwrap();
        d
    };
    let padrao = com(json!({}));
    let pino = |v: Value| com(json!({"encaixes": {"pino": v}}));
    let tirou = |d: &Cena| 9000.0 - volume(d, "base");
    assert!(tirou(&pino(json!({"diametro_mm": 4}))) < tirou(&padrao) - 10.0);
    assert!(tirou(&pino(json!({"entra_mm": 5}))) > tirou(&padrao) + 10.0);
    assert!(tirou(&pino(json!({"fundo_mm": 1.5}))) > tirou(&padrao) + 10.0);
    assert!(volume(&pino(json!({"reservas": 3})), "pinos") > volume(&padrao, "pinos") * 1.5);
    assert!(volume(&pino(json!({"chanfro_mm": 0})), "pinos") > volume(&padrao, "pinos"));
    assert!(volume(&pino(json!({"chato_mm": 0})), "pinos") > volume(&padrao, "pinos"));
    assert_eq!(pino(json!({"modo": "fixo"})).objetos.len(), 2);
    assert_eq!(pino(json!({"em_pe_diametro_min_mm": 3})).objetos.len(), 2);
    let folga = json!({"perfis": {"fdm": {"folgas": {"pino": 0.1}}}});
    assert!(tirou(&com(folga)) < tirou(&padrao) - 10.0);
    let longe = json!({"perfis": {"fdm": {"entre_pecas_mm": 20}}});
    assert!(caixa(&com(longe), 2)[0][0] > caixa(&padrao, 2)[0][0] + 10.0);
}

#[test]
fn pino_que_nao_cabe_e_recusado() {
    let l = |v: Value| pinos(json!({"lista": v}));
    recusas(
        &par(),
        &[
            ("pinos", l(json!([])), "vazia"),
            ("pinos", l(json!([{"centro": [14, 0, 10]}])), "não cabe em"),
            (
                "pinos",
                l(json!([{"centro": [0, 0, 10], "comprimento": 12}])),
                "não cabe em Figura.base",
            ),
            (
                "pinos",
                l(json!([{"centro": [0, 0, 10], "eixo": [0, 0, 0]}])),
                "eixo do pino é nulo",
            ),
            // Dentro da peça, e não na face do contato: o furo seria uma bolha fechada.
            (
                "pinos",
                pinos(json!({"modo": "fixo",
                    "lista": [{"centro": [-8, 0, 10]}, {"centro": [8, 0, 11.5]}]})),
                "a boca do furo",
            ),
            (
                "pinos",
                pinos(json!({"modo": "fixo", "lista": [{"centro": [0, 0, 11.5]}]})),
                "a boca do furo",
            ),
            (
                "pinos",
                l(json!([{"centro": [0, 0, 10], "eixo": [0.2, 0, 1]}])),
                "a boca do furo",
            ),
            (
                "pinos",
                pinos(json!({"objeto_furo": "base"})),
                "duas peças diferentes",
            ),
            (
                "pinos",
                json!({"lista": [{"centro": [0, 0, 10]}]}),
                "diga objeto_pino",
            ),
        ],
    );
}

#[test]
fn refazer_a_face_mantem_a_folga() {
    let p = Pasta::nova("rep-face");
    let c = par();
    let pino = em(prontas::cone(2.5, 2.5, 5.0, 32), [0.0, 0.0, 8.0]);
    let furo = em(prontas::cone(2.8, 2.8, 3.6, 32), [0.0, 0.0, 9.9]);
    let corta = em(formas::cubo(4.0), [10.0, 0.0, 8.0]);
    let longe = em(formas::cubo(4.0), [90.0, 0.0, 0.0]);
    let a = arquivo(
        &p,
        "f.npz",
        &[
            ("A_fill", &pino),
            ("A_folga", &furo),
            ("A_corta", &corta),
            ("B_fill", &longe),
        ],
    );
    let q = |n: &str| json!({"arquivo": a, "contra": "corpo", "nomes": [n]});
    let d = fazer(&c, "refazer_face_npz", &q("A")).unwrap();
    saos(&d);
    assert!((caixa(&d, 0)[1][2] - 13.0).abs() < 1e-4);
    assert!(volume(&d, "corpo") < 18000.0 - 80.0);
    // Com o lugar do encaixe dito, a conferência não deixa mudar nada fora dele.
    let mut com = q("A");
    com["zonas"] = json!([{"centro": [0, 0, 10], "raio": 6}, {"centro": [10, 0, 10], "raio": 4}]);
    let r = motor::contrato::Registro::default();
    let l = r.chamar("refazer_face_npz", &com).unwrap();
    let motor::zona::Zona::Forma(motor::regiao::Forma::Caixa { min, max }) = l.zona().unwrap()
    else {
        panic!("as zonas viram uma caixa")
    };
    assert_eq!((min, max), ([-6.0, -6.0, 4.0], [14.0, 6.0, 16.0]));
    recusas(
        &c,
        &[
            ("refazer_face_npz", q("C"), "não tem sólidos com o nome C"),
            ("refazer_face_npz", q("B"), "B_fill não encosta"),
        ],
    );
}

#[test]
fn assentar_tira_o_degrau_e_leva_a_vizinha_junto() {
    let p = Pasta::nova("rep-assentar");
    // Duas chapas finas em grade: a face de contato tem um calombo de 0,2 mm no meio.
    let chapa = |z: i32| blocos([-10, -10, z], [10, 10, z + 3], &|_| true);
    let (mut a, mut b) = (chapa(0), chapa(3));
    for m in [&mut a, &mut b] {
        for q in m
            .posicoes
            .iter_mut()
            .filter(|q| q[2] == 3.0 && q[0].abs() < 3.0 && q[1].abs() < 3.0)
        {
            q[2] += 0.2;
        }
    }
    let mut c = Cena::de("a", a);
    c.objetos.push(Objeto::novo("b", b));
    let grade = |v: f64| json!(vec![vec![v; 23]; 23]);
    let t = |muda: &[(&str, Value)]| {
        let mut t = BTreeMap::from([
            ("H".to_owned(), grade(0.0)),
            ("d".to_owned(), grade(9.0)),
            ("o".to_owned(), json!([0.0, 0.0, 3.0])),
            (
                "R".to_owned(),
                json!([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
            ),
            ("g0".to_owned(), json!([-11.0])),
            ("passo".to_owned(), json!([1.0])),
        ]);
        t.extend(muda.iter().map(|(k, v)| ((*k).to_owned(), v.clone())));
        let a =
            p.0.join(format!("{}.npz", muda.first().map_or("bom", |m| m.0)));
        npz(&a, &t);
        json!({"arquivo": a, "contra": "b"})
    };
    let d = fazer(&c, "assentar_superficie_npz", &t(&[])).unwrap();
    for o in &d.objetos[..2] {
        let meio = o
            .malha
            .posicoes
            .iter()
            .filter(|q| (q[2] - 3.1).abs() < 0.15);
        assert!(meio.clone().count() > 100 && meio.into_iter().all(|q| (q[2] - 3.0).abs() < 1e-5));
    }
    recusas(
        &c,
        &[
            (
                "assentar_superficie_npz",
                t(&[("H", json!([1.0, 2.0]))]),
                "grade de duas medidas",
            ),
            (
                "assentar_superficie_npz",
                t(&[("passo", json!([0.0]))]),
                "o mesmo tamanho",
            ),
            (
                "assentar_superficie_npz",
                t(&[("o", json!([0.0, 0.0, 90.0]))]),
                "nenhum vértice de a",
            ),
        ],
    );
}

#[test]
fn a_mesa_guarda_o_lado_e_recusa_o_que_nao_apoia() {
    let mut c = Cena::de("placa", formas::caixa(3.0, 40.0, 60.0));
    c.objetos[0].rotacao = glam::DQuat::from_rotation_z(0.5).to_array();
    let lado = [-(0.5_f64.cos()), -(0.5_f64.sin()), 0.0];
    let d = fazer(&c, "mesa", &json!({"lado": lado})).unwrap();
    perto(d.objetos[0].mesa.unwrap().normal, [-1.0, 0.0, 0.0]);
    let ponto = DVec3::from(lado) * 1.5 + DVec3::Z * 30.0;
    let q = fazer(&c, "mesa", &json!({"ponto": ponto.to_array()})).unwrap();
    perto(q.objetos[0].mesa.unwrap().normal, [-1.0, 0.0, 0.0]);
    let s = fazer(&c, "mesa", &json!({"soltas": true})).unwrap();
    assert!(s.objetos[0].soltas && s.objetos[0].mesa.is_none());
    // Assar o giro na malha leva o lado junto.
    let e = fazer(&d, "aplicar_transformacao", &json!({})).unwrap();
    perto(e.objetos[0].mesa.unwrap().normal, lado);
    recusas(
        &c,
        &[
            (
                "mesa",
                json!({"lado": [1, 1, 1]}),
                "encostam na mesa guardada",
            ),
            ("mesa", json!({"lado": [0, 0, 0]}), "o lado é nulo"),
            (
                "mesa",
                json!({"lado": [0, 0, -1], "ponto": [0, 0, 0]}),
                "um só",
            ),
            ("mesa", json!({}), "diga lado, ponto ou soltas"),
            ("mesa", json!({"ponto": [0, 0, 99]}), "não está em cima"),
        ],
    );
}
