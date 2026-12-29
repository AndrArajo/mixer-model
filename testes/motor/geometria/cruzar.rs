//! Faces que se atravessam onde a malha mudou, e a volta de quem atravessou.

use crate::oficina::fazer;
use glam::DVec3;
use motor::{
    Arvore, Cena, Malha,
    cruzar::{acompanhar, pares, recuar},
    defeitos::cruzamentos,
    formas,
    obra::Obra,
};
use serde_json::json;
use std::collections::BTreeSet;

/// Duas chapas picadas, uma `vao` mm acima da outra, e o primeiro vértice da de cima.
fn chapas(vao: f32) -> (Obra, usize) {
    let c = Cena::de("chapa", formas::caixa(10.0, 10.0, 1.0));
    let c = fazer(&c, "subdividir", &json!({"vezes": 3})).unwrap();
    let baixo = c.objetos[0].malha.clone();
    let mut cima = baixo.clone();
    cima.posicoes.iter_mut().for_each(|p| p[2] += 1.0 + vao);
    let n = baixo.posicoes.len();
    (Obra::de(&formas::juntar(&[baixo, cima])), n)
}

fn cruzadas(o: &Obra) -> usize {
    let m: Malha = o.malha();
    cruzamentos(&Arvore::nova(&m)).len()
}

#[test]
fn so_conta_os_pares_das_faces_tocadas() {
    let (mut o, n) = chapas(0.5);
    let todas: BTreeSet<u32> = (0..o.t.len() as u32).collect();
    assert!(pares(&o, &todas).is_empty() && pares(&o, &BTreeSet::new()).is_empty());
    // Um ponto da chapa de cima desce e fura a de baixo.
    let v = (n..o.p.len())
        .find(|&v| o.p[v].distance(DVec3::new(0.0, 0.0, 1.5)) < 0.01)
        .unwrap();
    o.p[v].z = 0.5;
    let l = pares(&o, &todas);
    assert_eq!(l.len(), cruzadas(&o));
    assert!(!l.is_empty() && l.iter().all(|x| x[0] < x[1]));
    let dele: BTreeSet<u32> = todas
        .iter()
        .copied()
        .filter(|&f| o.t[f as usize].contains(&(v as u32)))
        .collect();
    assert_eq!(pares(&o, &dele), l);
    // Quem está longe do furo não tem par nenhum, e face morta não conta.
    let longe = todas
        .iter()
        .copied()
        .filter(|&f| o.cantos(f).iter().all(|p| p.x > 3.0));
    assert!(pares(&o, &longe.collect()).is_empty());
    dele.iter().for_each(|&f| o.matar(f));
    assert!(pares(&o, &dele).is_empty());
}

#[test]
fn quem_atravessou_volta_e_o_resto_fica() {
    let (mut o, n) = chapas(0.5);
    let antes = o.p.clone();
    recuar(&mut o, &antes);
    assert_eq!(o.p, antes);
    // A chapa de cima desce no meio até passar pela de baixo; a beira desce pouco.
    for p in &mut o.p[n..] {
        p.z -= if p.x.abs() < 2.0 && p.y.abs() < 2.0 {
            0.9
        } else {
            0.1
        };
    }
    let pedido = o.p.clone();
    assert!(cruzadas(&o) > 0);
    recuar(&mut o, &antes);
    assert_eq!(cruzadas(&o), 0);
    for (v, p) in o.p.iter().enumerate() {
        let beira = p.x.abs() > 4.0;
        assert!(!beira || *p == pedido[v], "{p}");
    }
    assert!(
        o.p[n..]
            .iter()
            .zip(&antes[n..])
            .any(|(p, q)| q.z - p.z > 0.2)
    );

    // O que já se atravessava antes não prende ninguém.
    let (mut o, n) = chapas(-0.5);
    let (antes, havia) = (o.p.clone(), cruzadas(&o));
    assert!(havia > 0);
    o.p[n..].iter_mut().for_each(|p| p.x += 0.01);
    let pedido = o.p.clone();
    recuar(&mut o, &antes);
    let ficou = o.p.iter().zip(&pedido).filter(|x| x.0 == x.1).count();
    assert!(
        ficou * 2 > o.p.len() && cruzadas(&o) <= havia + 40,
        "{ficou} {}",
        cruzadas(&o)
    );
}

/// A chapa de cima sobe 1 mm inteira, menos um ponto, que desce e fura a de baixo. Recuar o
/// deixaria parado no meio dos que subiram: uma farpa. Acompanhando, ele sobe com eles.
#[test]
fn quem_dobrou_a_malha_passa_a_andar_com_os_vizinhos() {
    let (mut o, n) = chapas(0.5);
    let antes = o.p.clone();
    let v = (n..o.p.len())
        .find(|&v| o.p[v].distance(DVec3::new(0.0, 0.0, 1.5)) < 0.01)
        .unwrap();
    o.p[n..].iter_mut().for_each(|p| p.z += 1.0);
    o.p[v].z -= 2.0;
    assert!(cruzadas(&o) > 0);
    let viz = o.vizinhanca();
    acompanhar(&mut o, &antes, &viz);
    assert_eq!(cruzadas(&o), 0);
    let subiu = |v: usize| o.p[v].z - antes[v].z;
    assert!((n..o.p.len()).all(|v| subiu(v) > 0.9), "{}", subiu(v));
    assert_eq!(o.p[..n], antes[..n]);
    // Sem dobra nova, ninguém é mexido.
    let certo = o.p.clone();
    acompanhar(&mut o, &antes, &viz);
    assert_eq!(o.p, certo);
}
