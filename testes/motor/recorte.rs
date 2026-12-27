//! O pedaço da peça que entra na conta de sólidos, e a tampa que o fecha por fora.

use glam::DVec3;
use motor::{
    Arvore, Malha, Vizinhanca, formas,
    obra::{Obra, em_f32},
    recorte::{Recorte, caixa_de, na_caixa, so_estas},
    solidos::{Conta, combinar},
};

fn caixa(c: [f64; 3], r: f64) -> (DVec3, DVec3) {
    let c = DVec3::from(c);
    (c - DVec3::splat(r), c + DVec3::splat(r))
}

fn malha(r: &Recorte) -> Malha {
    Malha {
        posicoes: r.p.iter().map(|p| em_f32(*p)).collect(),
        triangulos: r.t.clone(),
        ..Malha::default()
    }
}

/// Fechado, só com as faces perto, e o dentro e o fora iguais aos da peça em toda a caixa.
#[track_caller]
fn confere(m: &Malha, (min, max): (DVec3, DVec3)) -> usize {
    let o = Obra::de(m);
    let r = Recorte::novo(&o, (min, max));
    let pedaco = malha(&r);
    let v = Vizinhanca::nova(&pedaco);
    assert!(v.arestas().iter().all(|a| !a.e_borda()), "aberto");
    let (a, b) = (Arvore::nova(m), Arvore::nova(&pedaco));
    for k in 0..125 {
        let f = DVec3::new(f64::from(k % 5), f64::from(k / 5 % 5), f64::from(k / 25)) / 4.0;
        let p = min + (max - min) * (f * 0.98 + DVec3::new(0.011, 0.007, 0.013));
        assert_eq!(a.voltas(p), b.voltas(p), "{p}");
    }
    r.faces.len()
}

#[test]
fn o_pedaco_tem_o_mesmo_dentro_e_fora_que_a_peca() {
    let bola = formas::esfera([0.0; 3], 10.0, 5);
    // Na beira, no meio e fora da bola.
    for (c, r) in [
        ([10.0, 0.0, 0.0], 2.0),
        ([-6.0, -6.0, 5.0], 1.5),
        ([0.0, 0.0, -10.0], 3.0),
        ([0.0; 3], 2.0),
    ] {
        let n = confere(&bola, caixa(c, r));
        assert!(n < bola.triangulos.len() / 4, "{c:?}: {n} faces");
    }
    // Fora da bola não há pedaço nenhum: vem a peça inteira, e a conta não corta nada.
    assert_eq!(
        confere(&bola, caixa([14.0, 0.0, 0.0], 1.0)),
        bola.triangulos.len()
    );
    // Atravessando uma haste: a borda são dois anéis, um de cada lado.
    let mut haste = Obra::de(&formas::caixa(2.0, 2.0, 40.0));
    for _ in 0..6 {
        let l = (0..haste.t.len()).flat_map(|f| motor::obra::lados(&haste.t[f]));
        let l: std::collections::BTreeSet<_> = l.collect();
        let l = l
            .into_iter()
            .map(|e| (e, haste.entre(e[0], e[1], 0.5)))
            .collect();
        haste.partir(&l);
        haste.compactar();
    }
    let haste = haste.malha();
    let n = confere(&haste, caixa([0.0, 0.0, 20.0], 1.5));
    assert!(n < haste.triangulos.len() / 4, "{n}");
    // Quase a peça toda: vem inteira, sem tampa.
    let r = Recorte::novo(&Obra::de(&bola), caixa([0.0; 3], 11.0));
    assert_eq!(
        (r.faces.len(), r.t.len()),
        (bola.triangulos.len(), bola.triangulos.len())
    );
}

#[test]
fn a_conta_no_pedaco_e_a_da_peca_inteira() {
    let bola = Obra::de(&formas::esfera([0.0; 3], 10.0, 5));
    let volume = |o: &Obra| {
        let mut o = o.clone();
        o.compactar();
        o.malha().medir().volume
    };
    // Dois sólidos dentro da bola e fora dela: o que se soma e o que se tira dá o cubo.
    let mut cubo = Obra::de(&formas::cubo(4.0));
    cubo.p
        .iter_mut()
        .for_each(|p| *p += DVec3::new(9.0, 1.0, -2.0));
    let faz = |c| volume(&combinar(&bola, &cubo, c).unwrap().obra);
    let (unir, tirar, comum) = (
        faz(Conta::Unir),
        faz(Conta::Subtrair),
        faz(Conta::Intersectar),
    );
    let (b, c) = (volume(&bola), 64.0);
    assert!((unir + comum - b - c).abs() < 0.05, "{unir} {comum} {b}");
    assert!((tirar + comum - b).abs() < 0.05, "{tirar} {comum} {b}");
    assert!(comum > 5.0 && comum < 60.0, "{comum}");
    // Longe do cubo nenhuma face mudou de lugar na lista.
    let n = combinar(&bola, &cubo, Conta::Unir).unwrap().obra;
    let longe = |f: usize| bola.cantos(f as u32).iter().all(|p| p.x < 5.0);
    assert!(
        (0..bola.t.len())
            .filter(|&f| longe(f))
            .all(|f| n.t[f] == bola.t[f] && !n.mortas[f])
    );
}

#[test]
fn a_malha_menor_guarda_de_quem_era_cada_vertice() {
    let o = Obra::de(&formas::esfera([0.0; 3], 5.0, 3));
    let l = na_caixa(&o, caixa([5.0, 0.0, 0.0], 1.0));
    assert!(!l.is_empty() && l.len() < 100 && l.is_sorted());
    let (m, era) = so_estas(&o, &l);
    for (t, f) in m.triangulos.iter().zip(&l) {
        assert_eq!(t.map(|v| era[v as usize]), o.t[*f as usize]);
    }
    let c = caixa_de(m.posicoes.iter().map(|p| DVec3::from(p.map(f64::from))));
    assert!(c.0.x > 2.0 && c.1.x <= 5.0);
    assert!(na_caixa(&o, caixa([50.0, 0.0, 0.0], 1.0)).is_empty());
}

/// Duas bolas que se tocam num vértice só. A forma entra perto dele: parte das faces dali vai
/// para a conta e parte fica, e a malha não pode abrir entre elas.
#[test]
fn o_vertice_de_duas_superficies_nao_se_parte_na_beira_do_pedaco() {
    let mut m = formas::esfera([0.0; 3], 10.0, 4);
    let z = |v: &usize| m.posicoes[*v][2];
    let topo = (0..m.posicoes.len())
        .max_by(|a, b| z(a).total_cmp(&z(b)))
        .unwrap();
    let t = m.posicoes[topo];
    let n = m.posicoes.len() as u32;
    // Meia volta em torno do topo: a segunda bola fica em cima da primeira.
    let outra: Vec<[f32; 3]> = (m.posicoes.iter())
        .map(|p| [p[0], 2.0 * t[1] - p[1], 2.0 * t[2] - p[2]])
        .collect();
    let faces: Vec<[u32; 3]> = (m.triangulos.iter())
        .map(|f| f.map(|v| if v as usize == topo { v } else { v + n }))
        .collect();
    m.posicoes.extend(outra);
    m.triangulos.extend(faces);
    let mut bolas = Obra::de(&m);
    bolas.sem_soltos();
    let topo = DVec3::from(t.map(f64::from));
    for k in 0..16 {
        let mut cubo = Obra::de(&formas::cubo(1.0));
        let onde = topo + DVec3::new(0.9 + f64::from(k) * 0.12, 0.05, -0.4);
        cubo.p.iter_mut().for_each(|p| *p += onde);
        for conta in [Conta::Unir, Conta::Subtrair] {
            let mut o = combinar(&bolas, &cubo, conta).unwrap().obra;
            assert!(
                o.arestas_ruins().is_empty(),
                "{k}: {} arestas ruins",
                o.arestas_ruins().len()
            );
            o.compactar();
            let abertos = motor::Vizinhanca::nova(&o.malha());
            assert!(abertos.arestas().iter().all(|a| !a.e_borda()), "{k}");
        }
    }
}
