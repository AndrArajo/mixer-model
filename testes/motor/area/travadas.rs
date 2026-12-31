//! A distância até a área travada, contra a equação e contra o `dentro` da conferência.

use crate::oficina::grupo;
use glam::DVec3;
use motor::{
    Cena,
    formas::esfera,
    regiao::{Forma, Regiao},
    selecao::Modo,
    travadas::Travada,
    zona::Alcance,
};

fn bola() -> Cena {
    Cena::de("Bola", esfera([0.0; 3], 10.0, 4))
}

fn travada(c: &Cena, r: &Regiao) -> Travada {
    Travada {
        nome: "rosto".into(),
        por: "aprovada: ok".into(),
        area: Alcance::novo(r, c, 0.0).unwrap(),
    }
}

/// Cada vértice da bola, onde ele está e a distância que saiu.
fn medir(t: &Travada, peca: &str, ate: f64) -> Vec<(DVec3, f64)> {
    let c = bola();
    let m = &c.objetos[0].malha;
    let l = t.distancias(peca, m, &vec![true; m.posicoes.len()], ate);
    assert!(l.is_sorted_by(|a, b| a.0 < b.0));
    let em = |v: u32| DVec3::from(m.posicoes[v as usize].map(f64::from));
    l.into_iter().map(|(v, mm)| (em(v), mm)).collect()
}

#[test]
fn a_distancia_sai_da_equacao_e_conta_o_meio_das_faces() {
    let c = bola();
    let centro = DVec3::new(0.0, 0.0, 10.0);
    let r = Regiao::nova(Forma::Esfera {
        centro: centro.to_array(),
        raio: 3.0,
    });
    let l = medir(&travada(&c, &r), "Bola", 4.0);
    let mut so_pelo_meio = 0;
    for &(p, mm) in &l {
        let dele = (p.distance(centro) - 3.0).max(0.0);
        // O meio de uma face fica a menos de uma aresta do canto dela.
        assert!(mm <= dele && mm > dele - 0.9 && mm <= 4.0, "{p}: {mm}");
        so_pelo_meio += usize::from(mm == 0.0 && dele > 0.0);
    }
    assert!(so_pelo_meio > 0, "face com o meio dentro prende os cantos");
    let perto = |p: &[f32; 3]| DVec3::from(p.map(f64::from)).distance(centro) < 7.0;
    let faltam = c.objetos[0].malha.posicoes.iter().filter(|p| perto(p));
    assert!(l.len() >= faltam.count());
    // A trava de outra peça não vale nesta.
    let mut so_dela = r;
    so_dela.peca = Some("Bola".into());
    let t = travada(&c, &so_dela);
    assert!(medir(&t, "Outra", 4.0).is_empty() && !medir(&t, "Bola", 4.0).is_empty());
}

#[test]
fn zero_e_quem_a_conferencia_diz_que_e_da_area() {
    let c = bola();
    let caixa = Regiao::nova(Forma::Caixa {
        min: [1.0, -4.0, 0.0],
        max: [12.0, 4.0, 12.0],
    });
    let formas = [
        caixa,
        grupo(&c, Modo::Face, |p| p.x > 2.0),
        grupo(&c, Modo::Vertice, |p| p.x > 2.0),
        // Pontos soltos, sem nenhuma face inteira.
        grupo(&c, Modo::Vertice, |p| p.x > 9.99),
    ];
    let pontos: Vec<DVec3> = (c.objetos[0].malha.posicoes.iter())
        .map(|p| DVec3::from(p.map(f64::from)))
        .collect();
    for (k, r) in formas.iter().enumerate() {
        let a = Alcance::novo(r, &c, 0.0).unwrap();
        let mm = a.distancias("Bola", &pontos, 2.0);
        let dentro = a.dentro("Bola", &pontos);
        let zeros = mm.iter().map(|d| *d == 0.0).collect::<Vec<_>>();
        assert_eq!(zeros, dentro, "forma {k}");
        assert!(dentro.contains(&true) && mm.iter().any(|d| *d > 0.0 && *d <= 2.0));
        assert!(mm.iter().all(|d| *d <= 2.0 || d.is_infinite()));
    }
    let tudo = Alcance::tudo().distancias("Bola", &pontos, 1.0);
    assert!(tudo.iter().all(|d| *d == 0.0));
}
