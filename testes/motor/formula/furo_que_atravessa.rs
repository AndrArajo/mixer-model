//! O furo sem `altura`: atravessa a peça toda, e continua aberto quando ela cresce.

use super::{com, entre, usar::Mesa, volume};
use crate::pedir::Balcao;
use motor::{Arvore, Cena, Malha, formas};
use serde_json::{Value, json};
use std::f64::consts::PI;

fn figura() -> Cena {
    let mut c = Cena::de("Figura", formas::caixa(20.0, 20.0, 30.0));
    c.objetos[0].posicao = [0.0; 3];
    c
}

/// Se a linha que passa por `p` na direção `d` não toca a peça.
fn aberto(m: &Malha, p: [f64; 3], d: [f64; 3]) -> bool {
    let a = Arvore::nova(m);
    let (p, d) = (glam::DVec3::from(p), glam::DVec3::from(d).normalize());
    (-2000..=2000).all(|k| {
        let q = p + d * f64::from(k) * 0.05;
        !a.dentro(q) && a.mais_perto(q, 0.5).is_none()
    })
}

fn malha(b: &Balcao, nome: &str) -> Malha {
    let c = b.s.cena();
    c.objetos[c.peca(nome).unwrap()].malha.clone()
}

const Z: [f64; 3] = [0.0, 0.0, 1.0];

/// A base de 4 mm passa a 5 mm: o furo sem altura continua aberto, e o com altura fecha.
#[test]
fn a_base_cresce_e_o_furo_continua_aberto() {
    let mut b = Balcao::novo("atravessa-linha", &figura());
    for l in [
        "construir peca=s forma=cilindro diametro=40 altura=4 x=100",
        "construir peca=s parte=vaza forma=furo diametro=6 x=92",
        "construir peca=s parte=cego forma=furo diametro=6 altura=4 x=108",
    ] {
        assert_eq!(b.seguir(l).unwrap().recusa, None, "{l}");
    }
    let m = malha(&b, "s");
    assert!(aberto(&m, [92.0, 0.0, 0.0], Z) && aberto(&m, [108.0, 0.0, 0.0], Z));
    entre(
        volume(&m),
        PI * (400.0 - 18.0) * 4.0 - 12.0,
        PI * (400.0 - 18.0) * 4.0,
    );
    assert_eq!(
        b.seguir("trocar peca=s medida=altura valor=5")
            .unwrap()
            .recusa,
        None
    );
    let m = malha(&b, "s");
    assert!(aberto(&m, [92.0, 0.0, 0.0], Z));
    assert!(!aberto(&m, [108.0, 0.0, 0.0], Z));
}

/// Na peça toda por fórmula: o mesmo que um furo com altura de sobra, com giro e em roda.
#[test]
fn e_igual_ao_furo_comprido_com_giro_e_em_roda() {
    for (giro, em) in [
        ([0, 0, 0], [12, 0, 1]),
        ([90, 0, 0], [0, 0, 5]),
        ([0, 30, 0], [8, 3, 5]),
    ] {
        let peca = |forma: Value, mut p: Value| {
            p["faz"] = json!("tirar");
            p["forma"] = forma;
            let corpo = json!({"forma": {"tipo": "cilindro", "diametro": 50, "altura": 10}});
            com(json!({}), json!([corpo, p])).gerar().unwrap().malha
        };
        let roda = json!({"vezes": 3, "gira": 120});
        let sem = peca(
            json!({"tipo": "furo", "diametro": 4}),
            json!({"giro": giro, "posicao": em, "repetir": roda}),
        );
        // Dois furos com altura, um para cada lado da posição.
        let lado = |z: i32| json!({"faz": "unir", "forma": {"tipo": "furo", "diametro": 4, "altura": 200}, "posicao": [0, 0, z]});
        let dois = json!({"tipo": "conjunto", "passos": [lado(-200), lado(0)]});
        let com_altura = peca(dois, json!({"giro": giro, "posicao": em, "repetir": roda}));
        entre(volume(&sem) - volume(&com_altura), -1e-2, 1e-2);
        let g = f64::from(giro[0]).to_radians();
        let h = f64::from(giro[1]).to_radians();
        let eixo = [h.sin(), -g.sin() * h.cos(), g.cos() * h.cos()];
        assert!(aberto(&sem, em.map(f64::from), eixo), "{giro:?}");
    }
}

#[test]
fn na_figura_so_muda_a_coluna_do_furo() {
    let mut m = Mesa::nova("atravessa-figura", &figura());
    let antes = m.peca("Figura").malha.clone();
    let furo = json!({"nome": "f", "faz": "tirar", "forma": {"tipo": "furo", "diametro": 4}});
    let mut torto = furo.clone();
    torto["giro"] = json!([0, 40, 0]);
    torto["posicao"] = json!([0, 5, 15]);
    torto["nome"] = json!("torto");
    m.certo(json!({"op": "juntar_formula", "peca": "Figura", "passos": [furo]}));
    m.certo(json!({"op": "juntar_formula", "peca": "Figura", "passos": [torto]}));
    let depois = m.peca("Figura").malha.clone();
    volume(&depois);
    assert!(aberto(&depois, [0.0, 0.0, 0.0], Z));
    let (s, c) = 40_f64.to_radians().sin_cos();
    assert!(aberto(&depois, [0.0, 5.0, 15.0], [s, 0.0, c]));
    // Todo ponto novo está na parede de um dos dois furos.
    let velha = Arvore::nova(&antes);
    for p in &depois.posicoes {
        let p = glam::DVec3::from(p.map(f64::from));
        let reto = p.x.hypot(p.y);
        let q = p - glam::DVec3::new(0.0, 5.0, 15.0);
        let eixo = glam::DVec3::new(s, 0.0, c);
        let torto = (q - eixo * q.dot(eixo)).length();
        let na_parede = [reto, torto].iter().any(|r| (r - 2.0).abs() < 0.02);
        assert!(na_parede || velha.mais_perto(p, 1e-3).is_some(), "{p}");
    }
    // A figura guardada por baixo é a de antes.
    assert!(m.peca("Figura").casca.as_ref().unwrap().malha == antes);
}

/// Esculpida a casca, o furo volta por cima e continua atravessando.
#[test]
fn na_peca_mista_tambem() {
    let mut m = Mesa::nova("atravessa-mista", &figura());
    m.certo(json!({"op": "peca_formula", "nome": "base", "medidas": {"furo": 6}, "passos": [
        {"nome": "corpo", "x": 100, "forma": {"tipo": "cilindro", "diametro": 40, "altura": 8}},
        {"nome": "furo", "x": 100, "faz": "tirar", "forma": {"tipo": "furo", "diametro": "furo"}}]}));
    m.certo(json!({"op": "esculpir_casca", "peca": "base", "exato": ["furo"], "aresta_mm": 3}));
    m.certo(json!({"op": "trocar_medida", "peca": "base", "medidas": {"furo": 8}}));
    assert!(aberto(&m.peca("base").malha, [100.0, 0.0, 0.0], Z));
    m.certo(json!({"op": "juntar_formula", "peca": "base", "passos": [
        {"nome": "deitado", "faz": "tirar", "forma": {"tipo": "furo", "diametro": 2}, "giro": [90, 0, 0], "posicao": [100, 0, 4]}]}));
    volume(&m.peca("base").malha);
}

#[test]
fn o_que_nao_faz_sentido_e_recusado() {
    let mut b = Balcao::novo("atravessa-nao", &figura());
    b.certo(json!({"pedido": "construir", "peca": "s", "forma": "cilindro", "diametro": 40, "altura": 4, "x": 100}));
    let furo = |v: Value| {
        let mut p = json!({"pedido": "construir", "peca": "s", "parte": "f", "forma": "furo", "diametro": 5, "x": 100});
        p.as_object_mut()
            .unwrap()
            .extend(v.as_object().unwrap().clone());
        p
    };
    let nega = |b: &mut Balcao, p, diz: &str| {
        let antes = b.s.cena().clone();
        let r = b.pedir(p).unwrap().recusa.expect(diz);
        assert!(r.motivo.contains(diz), "{r:?}");
        assert!(*b.s.cena() == antes);
    };
    const BOCA: &str =
        "com canto ou chanfro, o furo precisa de altura: é ela que diz onde fica a boca";
    nega(&mut b, furo(json!({"canto": 1})), BOCA);
    nega(&mut b, furo(json!({"chanfro": 1})), BOCA);
    const SO_TIRA: &str = "furo sem altura não tem fim, e só serve para tirar";
    nega(&mut b, furo(json!({"faz": "unir"})), SO_TIRA);
    nega(&mut b, furo(json!({"faz": "cruzar"})), SO_TIRA);
    nega(&mut b, furo(json!({"x": 300})), "não tirou nada");
    // Dentro de um conjunto que se tira, ele é ferramenta e vale.
    let par = json!({"nome": "par", "faz": "tirar", "x": 100, "forma": {"tipo": "conjunto", "passos": [
        {"forma": {"tipo": "furo", "diametro": 4}},
        {"forma": {"tipo": "furo", "diametro": 9, "altura": 2}, "z": 2}]}});
    let mut m = Mesa::nova("atravessa-conjunto", &figura());
    m.certo(json!({"op": "peca_formula", "nome": "s", "passos": [
        {"forma": {"tipo": "cilindro", "diametro": 40, "altura": 4}, "x": 100}]}));
    m.certo(json!({"op": "juntar_formula", "peca": "s", "passos": [par]}));
    assert!(aberto(&m.peca("s").malha, [100.0, 0.0, 0.0], Z));
}
