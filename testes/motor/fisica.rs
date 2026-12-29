//! Etapas 7.10 e 7.11: massa, centro, inércia, apoio e contato, contra a conta de caderno.

use crate::{comum::recusou, entre::em, oficina::perto};
use motor::{
    Cena, Malha, Mesa, Objeto,
    contrato::Uso,
    fisica::{Fisica, fisica},
    formas,
};

fn medir(c: &Cena) -> Fisica {
    let u = Uso::padrao().unwrap();
    fisica(c, &u.perfil, &u.encaixes.conferir).unwrap()
}

fn parecido(a: f64, b: f64) {
    assert!(
        (a - b).abs() <= b.abs().max(1.0) * 1e-5,
        "{a}, e era para ser {b}"
    );
}

/// Massa que o motor dá a um bloco: a parede cheia e o miolo com o preenchimento.
fn massa(volume: f64, area: f64) -> f64 {
    let parede = (area * 1.2).min(volume);
    (parede + (volume - parede) * 0.15) * 1.24 / 1000.0
}

#[test]
fn caixa_bate_com_a_formula() {
    // Longe da origem: a inércia é em volta do centro de massa.
    let c = Cena::de(
        "a",
        em(formas::caixa(10.0, 20.0, 30.0), [100.0, -50.0, 0.0]),
    );
    let f = medir(&c);
    let p = &f.pecas[0];
    let m = massa(6000.0, 2200.0);
    parecido(p.corpo.volume_mm3, 6000.0);
    parecido(p.corpo.massa_g, m);
    perto(p.corpo.centro_de_massa_mm, [100.0, -50.0, 15.0]);
    let i = p.corpo.inercia_g_mm2;
    parecido(i[0][0], m * (400.0 + 900.0) / 12.0);
    parecido(i[1][1], m * (100.0 + 900.0) / 12.0);
    parecido(i[2][2], m * (100.0 + 400.0) / 12.0);
    assert!(i[0][1].abs() < 1e-2 && i[1][2].abs() < 1e-2);
    assert!(p.fechada && f.contatos.is_empty());
    assert_eq!((p.apoio.z_mm, p.apoio.contorno_mm.len()), (0.0, 4));
    parecido(p.apoio.area_mm2, 200.0);
    assert_eq!(p.sentido_das_camadas, [0.0, 0.0, 1.0]);
    // Uma peça só: a figura é ela.
    assert_eq!(f.figura, p.corpo);
}

/// Duas metades dão o mesmo corpo da caixa inteira, e se encostam numa face.
#[test]
fn duas_pecas_somam_e_se_encostam() {
    let mut c = Cena::de("baixo", formas::caixa(10.0, 20.0, 15.0));
    let cima = em(formas::caixa(10.0, 20.0, 15.0), [0.0, 0.0, 15.0]);
    c.objetos.push(Objeto::novo("cima", cima));
    let f = medir(&c);
    let m = 2.0 * massa(3000.0, 1300.0);
    parecido(f.figura.massa_g, m);
    perto(f.figura.centro_de_massa_mm, [0.0, 0.0, 15.0]);
    parecido(f.figura.inercia_g_mm2[0][0], m * (400.0 + 900.0) / 12.0);
    // Só a de baixo toca o chão.
    parecido(f.apoio.area_mm2, 200.0);
    let k = &f.contatos[0];
    assert_eq!((f.contatos.len(), k.pecas[0].as_str()), (1, "baixo"));
    parecido(k.area_mm2, 200.0);
    perto(k.centro_mm, [0.0, 0.0, 15.0]);
    perto(k.direcao, [0.0, 0.0, 1.0]);
    // Afastadas, não há contato.
    c.objetos[1]
        .malha
        .posicoes
        .iter_mut()
        .for_each(|p| p[2] += 0.3);
    assert!(medir(&c).contatos.is_empty());
}

#[test]
fn aberta_deitada_e_vazia() {
    let mut m = formas::cubo(10.0);
    m.triangulos.pop();
    let mut c = Cena::de("a", m);
    c.objetos[0].mesa = Some(Mesa {
        normal: [1.0, 0.0, 0.0],
    });
    let f = medir(&c);
    assert!(!f.pecas[0].fechada);
    assert_eq!(f.pecas[0].sentido_das_camadas, [-1.0, 0.0, 0.0]);
    // Uma chapa sem volume não tem massa, e não quebra a conta.
    let chapa = Malha {
        posicoes: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        triangulos: vec![[0, 1, 2]],
        ..Malha::default()
    };
    let f = medir(&Cena::de("a", chapa));
    assert_eq!((f.figura.massa_g, f.pecas[0].corpo.volume_mm3), (0.0, 0.0));
    let u = Uso::padrao().unwrap();
    recusou(
        fisica(&Cena::default(), &u.perfil, &u.encaixes.conferir),
        "nenhuma peça visível",
    );
}
