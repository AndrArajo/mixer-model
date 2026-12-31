//! A borda da trava no barro: quem segura, até onde se anda e o degrau que sobra.

use super::{aberto, bits, cena, folha, pincel, pontos, traco};
use motor::{
    Cena,
    escultura::{
        barro::Barro,
        borda::{Borda, Trava},
    },
    formas::esfera,
};
use serde_json::json;

/// Quanto dois vizinhos podem diferir, em mm por mm: a `LADEIRA` do barro.
const LADEIRA: f64 = 0.5625;

/// O barro com uma trava em cada parede `x = l`, para o lado de lá.
fn com_paredes(c: &Cena, l: &[f64]) -> Barro {
    let mut b = aberto(c);
    let mm = |x: f64| {
        let p = pontos(&b, c).into_iter().zip(0..);
        p.map(|(p, v)| (v, (x - p.x).max(0.0))).collect()
    };
    let travas = l.iter().zip(["rosto", "olho"]).map(|(&x, nome)| Trava {
        nome: nome.into(),
        por: "aprovada: ok".into(),
        mm: mm(x),
    });
    let borda = Borda::nova(travas.collect(), &c.objetos[0].malha.posicoes);
    b.proteger(borda);
    b
}

/// A maior diferença entre dois vizinhos, em mm por mm de aresta.
fn ladeira(b: &Barro, c: &Cena) -> f64 {
    let antes = pontos(&aberto(c), c);
    let depois = pontos(b, c);
    let mut maior = 0.0_f64;
    for &[x, y, z] in &c.objetos[0].malha.triangulos {
        for (v, w) in [(x, y), (y, z), (z, x)].map(|(v, w)| (v as usize, w as usize)) {
            let d = (depois[v] - antes[v]).distance(depois[w] - antes[w]);
            maior = maior.max(d / antes[v].distance(antes[w]).max(0.05));
        }
    }
    maior
}

#[test]
fn chega_na_borda_sem_degrau_na_folha_e_na_esfera() {
    let p = pincel(2.0, 0.5, json!({}));
    let folha = cena(folha(80, 0.2, 0.0));
    let bola = cena(esfera([0.0; 3], 10.0, 6));
    for (c, z) in [(&folha, 0.0), (&bola, 10.0)] {
        for x in [-1.5, -0.5, 0.0, 0.5, 1.0, 1.5] {
            let mut b = com_paredes(c, &[x]);
            let t = traco(json!([[-3, 0, z], [0, 0, z], [3, 0, z]]), json!({}));
            let contas = b.tracar(&p, &t).unwrap();
            let (antes, depois) = (pontos(&aberto(c), c), pontos(&b, c));
            let travados = antes.iter().zip(&depois).filter(|l| l.0.x >= x);
            assert!(travados.clone().count() > 0 && travados.into_iter().all(|l| l.0 == l.1));
            assert!(contas.pontos > 100 && !b.presos()[0].is_empty());
            let pior = ladeira(&b, c);
            assert!((0.1..LADEIRA).contains(&pior), "x {x}, z {z}: {pior}");
        }
    }
}

#[test]
fn nem_a_soma_de_varios_tracos_entra_na_trava() {
    let c = cena(esfera([0.0; 3], 10.0, 5));
    // Uma parede de lado: a bola sobe também em x, e sem o limite passaria dela.
    let p = pincel(1.5, 3.0, json!({}));
    let mut b = com_paredes(&c, &[8.0]);
    let em = 0.5_f64.sqrt() * 10.0;
    let t = traco(json!([[em, 0, em]]), json!({}));
    for _ in 0..4 {
        // O que não couber é recusado, e a malha fica como estava.
        let _ = b.tracar(&p, &t);
    }
    let antes = pontos(&aberto(&c), &c);
    let depois = pontos(&b, &c);
    let mut andou = 0;
    for (a, d) in antes.iter().zip(&depois) {
        assert!(a.x >= 8.0 || d.x < 8.0, "{a} entrou: {d}");
        assert!(a.x < 8.0 || a == d);
        assert!(a.distance(*d) <= 0.5 * (8.0 - a.x).max(0.0) + 1e-5);
        andou += usize::from(a != d);
    }
    assert!(andou > 10);
}

#[test]
fn preso_e_quem_iria_a_outro_lugar_sem_a_trava() {
    let c = cena(folha(80, 0.2, 0.0));
    let p = pincel(2.0, 0.4, json!({}));
    let t = traco(json!([[-1, 0, 0], [2, 0, 0]]), json!({}));
    let mut solto = aberto(&c);
    solto.tracar(&p, &t).unwrap();
    let livre = bits(&solto, &c);
    let mut b = com_paredes(&c, &[0.0, 1.0]);
    b.tracar(&p, &t).unwrap();
    let mudou = livre.iter().zip(bits(&b, &c)).filter(|x| *x.0 != x.1);
    // A primeira parede vem antes da outra, e segura todos os que a outra segura.
    assert_eq!(b.presos()[0].len(), mudou.count());
    assert!(b.presos()[1].len() < b.presos()[0].len() && !b.presos()[1].is_empty());
    // Longe da trava, os mesmos bits de quando ela não existe, e ninguém preso.
    let mut longe = com_paredes(&c, &[7.0]);
    longe.tracar(&p, &t).unwrap();
    assert_eq!(bits(&longe, &c), livre);
    assert!(longe.presos().iter().all(Vec::is_empty));
}

#[test]
fn todo_na_trava_e_recusado_com_o_nome_e_a_malha_nao_muda() {
    let c = cena(folha(80, 0.2, 0.0));
    let mut b = com_paredes(&c, &[-3.0]);
    let p = pincel(2.0, 0.4, json!({}));
    let e = b.tracar(&p, &traco(json!([[0, 0, 0]]), json!({})));
    let e = e.unwrap_err();
    assert!(
        e.contains("nenhum ponto do traço anda") && e.contains("área travada rosto (aprovada: ok)"),
        "{e}"
    );
    // Só a beirada do pincel sobra de fora, e ela quase não anda: é o mesmo.
    let e = b.tracar(&p, &traco(json!([[-1.1, 0, 0]]), json!({})));
    assert!(e.unwrap_err().contains("nenhum ponto do traço anda"));
    assert!(!b.mudou() && !b.refazer());
    assert_eq!(bits(&b, &c), bits(&aberto(&c), &c));
}
