//! Itens 8.19, 8.21, 8.55, 8.71 e 8.83: a linha inteira na figura. Ou passa tudo ou nada muda.

use crate::{
    comum::{consta, recusou},
    pedir::Balcao,
    problemas::estragada,
};
use motor::{Cena, formas};

fn bola(nome: &str) -> Balcao {
    Balcao::novo(
        nome,
        &Cena::de("Figura", formas::esfera([0.0, 0.0, 15.0], 15.0, 4)),
    )
}

/// Segue, e precisa ser recusada com este motivo, sem mudar nada.
#[track_caller]
fn negada(b: &mut Balcao, linha: &str, motivo: &str) -> Vec<String> {
    let antes = b.s.cena().clone();
    let r = b.seguir(linha).unwrap().recusa.expect("devia recusar");
    assert!(r.motivo.contains(motivo), "esperava {motivo}: {r:?}");
    assert!(*b.s.cena() == antes && b.s.passos().is_empty());
    r.saidas
}

#[test]
fn varios_passos_numa_vez() {
    let mut b = bola("seguir-varios");
    let r = b
        .seguir(
            "em bola 0,0,30 raio 6: mover z=0.2 + 0.3; em tudo: escalar fator=1.1 porque \"teste\"",
        )
        .unwrap();
    assert_eq!(r.recusa, None);
    assert_eq!(r.passos.len(), 2);
    consta(&r.notas, "z=0.5 (0.2 + 0.3)");
    assert_eq!(b.s.passos().len(), 2);
    assert_eq!(b.s.passos()[0].descricao, "teste");
    let alto =
        b.s.cena()
            .malhas()
            .next()
            .unwrap()
            .posicoes
            .iter()
            .map(|p| p[2]);
    let alto = alto.fold(0.0, f32::max);
    assert!((alto - 33.55).abs() < 0.1, "{alto}");
}

#[test]
fn se_um_passo_falha_nada_muda() {
    let mut b = bola("seguir-tudo-ou-nada");
    negada(
        &mut b,
        "em bola 0,0,30 raio 6: mover z=0.5; em bola 90,0,0 raio 1: mover z=1",
        "passo 2 (mover)",
    );
    negada(
        &mut b,
        "em tudo: escalar fator=1.1; em bola 90,0,0 raio 1: escalar fator=2",
        "não pegou nenhum vértice",
    );
    negada(
        &mut b,
        "em bola 0,0,30 raio 6: mover z=0.5; sem área: separar",
        "sem a área, ele só mostra",
    );
    let l = negada(
        &mut b,
        "em tudo (até 3 mm): alisar",
        "a área não é a que se esperava",
    );
    consta(&l, "ver a área");
    recusou(b.seguir("alisar"), "em");
    recusou(b.seguir("em tudo: alisar usando perfil=nada"), "nada");
    assert!(b.s.passos().is_empty());
}

#[test]
fn simular_nao_deixa_nada() {
    let mut b = bola("seguir-simular");
    let antes = b.s.cena().clone();
    // Um pedido só mostra também o mesmo mais fraco.
    let r = b
        .seguir("simular em bola 0,0,30 raio 6: mover z=0.5")
        .unwrap();
    assert_eq!(r.recusa, None);
    assert!(!r.passos[0].riscos.is_empty());
    let r = b
        .seguir("simular em bola 0,0,30 raio 6: mover z=0.5; alisar com imagem")
        .unwrap();
    assert_eq!(r.recusa, None);
    assert!(!r.riscos.is_empty());
    let [a, d] = r.cenas.unwrap();
    assert!(a == antes && d != antes);
    assert!(*b.s.cena() == antes && b.s.passos().is_empty());
}

#[test]
fn a_condicao_escolhe_as_partes() {
    let mut b = Balcao::novo("seguir-onde", &crate::comum::boneco_pintado());
    let r = b.seguir("em partes onde area > 130: mover z=0.1").unwrap();
    assert_eq!(r.recusa, None);
    consta(&r.notas, "1 de ");
    let l = negada(
        &mut {
            b.s.desfazer().unwrap();
            b
        },
        "em partes onde area > 9999: mover z=0.1; alisar",
        "passo 1 (mover): nenhuma das",
    );
    consta(&l, "area vai de ");
}

#[test]
fn conserta_so_o_que_esta_na_area() {
    let mut b = Balcao::novo("seguir-consertar", &Cena::de("Figura", estragada()));
    negada(
        &mut b,
        "em bola 15,0,14 raio 4: consertar seguros",
        "nenhum dos problemas pedidos fica nessa área",
    );
    let r = b.seguir("em bola 0,0,29 raio 4: consertar").unwrap();
    assert_eq!(r.recusa, None, "{r:?}");
    let c = r.passos[0].conserto.as_ref().unwrap();
    assert!(!c.feitos.is_empty() && !c.lista.itens.is_empty(), "{c:?}");
    let r = b.seguir("em tudo: consertar seguros").unwrap();
    assert_eq!(r.recusa, None);
}
