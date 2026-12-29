//! Engrossar só onde falta e deixar a peça oca com parede certa.

use crate::oficina::{abertos, faces, fazer, fazer_em, recusas, ruins};
use glam::DVec3;
use motor::{
    Arvore, Cena, Malha,
    conferencia::{Regras, conferir},
    contrato::Dado,
    defeitos::{Cascas, Papel, cruzamentos},
    formas,
    impressao::Espessura,
    zona::Alcance,
};
use serde_json::json;
use std::collections::BTreeMap;

/// O que a conferência automática diz, com parede mínima de 1,2 mm.
#[track_caller]
fn conferida(antes: &Cena, depois: &Cena) {
    let regras = Regras {
        zona: &Alcance::tudo(),
        travas: &BTreeMap::new(),
        altera: &[Dado::Forma],
        mudanca_max_mm: 5.0,
        parede_min_mm: Some(1.2),
    };
    let c = conferir(&antes.toda_no_lugar(), &depois.toda_no_lugar(), &regras);
    assert!(c.passou(), "{:?}", c.motivos);
}

#[track_caller]
fn sa(m: &Malha) {
    assert_eq!((abertos(m), ruins(m)), (0, 0));
    assert!(cruzamentos(&Arvore::nova(m)).is_empty());
}

/// A menor parede nos vértices em que `serve`.
fn parede(m: &Malha, serve: impl Fn(DVec3) -> bool) -> f64 {
    let a = Arvore::nova(m);
    let c = Cascas::nova(&a);
    let e = Espessura::nova(&a, &c);
    let l = (0..m.posicoes.len() as u32)
        .filter(|&v| serve(DVec3::from(m.posicoes[v as usize].map(f64::from))));
    l.filter_map(|v| e.no_vertice(v)).fold(f64::MAX, f64::min)
}

/// Uma chapa fina presa num bloco grosso.
fn aba() -> Cena {
    let mut aba = formas::caixa(20.0, 10.0, 0.6);
    aba.posicoes.iter_mut().for_each(|p| {
        p[0] += 14.0;
        p[2] += 5.0;
    });
    let mut c = Cena::de("bloco", formas::caixa(10.0, 10.0, 10.0));
    c.objetos.push(motor::Objeto::novo("aba", aba));
    let c = crate::oficina::na_peca(
        &c,
        "bloco",
        "booleana",
        &json!({"conta": "unir", "com": "aba"}),
    )
    .unwrap();
    let mut c = c;
    for _ in 0..2 {
        c = fazer(&c, "subdividir", &json!({"vezes": 2})).unwrap();
    }
    c
}

#[test]
fn engrossa_so_onde_falta() {
    let c = aba();
    let na_aba = |p: DVec3| (8.0..21.0).contains(&p.x) && p.y.abs() < 3.0;
    assert!(parede(&c.objetos[0].malha, na_aba) < 0.61);
    let n = fazer(&c, "engrossar", &json!({"minimo_mm": 1.2})).unwrap();
    conferida(&c, &n);
    let m = &n.objetos[0].malha;
    sa(m);
    let p = parede(m, na_aba);
    assert!((1.18..1.5).contains(&p), "{p}");
    // O bloco, que já era grosso, não se mexe longe da aba.
    let bloco = |m: &Malha| {
        m.posicoes
            .iter()
            .filter(|p| p[0] < 0.0)
            .copied()
            .collect::<Vec<_>>()
    };
    assert_eq!(bloco(m), bloco(&c.objetos[0].malha));
    // Só na área pedida.
    let onde = faces(&c, |p| p.x > 16.0);
    let n = fazer_em(&c, "engrossar", &json!({"minimo_mm": 1.2}), &onde).unwrap();
    let meio = |p: DVec3| (8.0..12.0).contains(&p.x) && p.y.abs() < 3.0;
    assert!(parede(&n.objetos[0].malha, meio) < 0.61);
    let n = fazer(
        &c,
        "engrossar",
        &json!({"minimo_mm": 1.2,
        "regiao": {"tipo": "caixa", "min": [18, -9, 4], "max": [30, 9, 7], "borda": 2.0}}),
    )
    .unwrap();
    assert!(parede(&n.objetos[0].malha, meio) < 0.61);
}

#[test]
fn engrossar_nao_atravessa_o_vizinho() {
    // Duas chapas de 0,6 com 0,2 mm de vão entre elas.
    let mut b = formas::caixa(20.0, 20.0, 0.6);
    b.posicoes.iter_mut().for_each(|p| p[2] += 0.8);
    let c = Cena::de(
        "chapas",
        formas::juntar(&[formas::caixa(20.0, 20.0, 0.6), b]),
    );
    let c = fazer(&c, "subdividir", &json!({"vezes": 4})).unwrap();
    let n = fazer(&c, "engrossar", &json!({"minimo_mm": 1.2, "iteracoes": 8})).unwrap();
    sa(&n.objetos[0].malha);
    conferida(&c, &n);
}

#[test]
fn engrossar_recusa_o_que_ja_e_grosso_ou_nao_tem_como() {
    let c = Cena::de("cubo", formas::cubo(10.0));
    recusas(
        &c,
        &[
            (
                "engrossar",
                json!({"minimo_mm": 1.2}),
                "já tem 1.2 mm de parede",
            ),
            ("engrossar", json!({"minimo_mm": 90}), "20"),
            ("engrossar", json!({}), "minimo_mm"),
        ],
    );
    // Oito chapas empilhadas quase sem vão: as do meio não têm para onde crescer.
    let l: Vec<Malha> = (0..8_u8)
        .map(|k| {
            let mut m = formas::caixa(20.0, 20.0, 0.6);
            m.posicoes
                .iter_mut()
                .for_each(|p| p[2] += 0.65 * f32::from(k));
            m
        })
        .collect();
    let c = Cena::de("pilha", formas::juntar(&l));
    let c = fazer(&c, "subdividir", &json!({"vezes": 3})).unwrap();
    recusas(
        &c,
        &[(
            "engrossar",
            json!({"minimo_mm": 3.0}),
            "continuam abaixo de 3 mm",
        )],
    );
}

#[test]
fn oca_com_a_parede_pedida() {
    let c = Cena::de("cubo", formas::cubo(20.0));
    let n = fazer(&c, "casca", &json!({"parede_mm": 2.0})).unwrap();
    let m = &n.objetos[0].malha;
    sa(m);
    let l = Cascas::nova(&Arvore::nova(m)).lista;
    assert_eq!(l.len(), 2);
    assert_eq!(l[1].papel, Papel::Vazio);
    let v = m.medir().volume;
    assert!((v - (8000.0 - 4096.0)).abs() < 40.0, "{v}");
    let p = parede(m, |_| true);
    assert!((p - 2.0).abs() < 0.05, "{p}");
    // Por fora, os oito cantos de antes.
    assert!(
        c.objetos[0]
            .malha
            .posicoes
            .iter()
            .all(|p| m.posicoes.contains(p))
    );
    // Duas cascas que se cruzam têm um vazio só, sem parede no meio.
    let n = fazer(
        &Cena::de("bolas", formas::duas_esferas()),
        "casca",
        &json!({"parede_mm": 2.0}),
    );
    let m = &n.unwrap().objetos[0].malha;
    let vazios = Cascas::nova(&Arvore::nova(m))
        .lista
        .into_iter()
        .filter(|c| c.papel == Papel::Vazio);
    assert_eq!(vazios.count(), 1);
}

#[test]
fn oca_recusa_peca_fina_e_aberta() {
    let c = Cena::de("chapa", formas::chapa_fina(2.0));
    recusas(
        &c,
        &[
            ("casca", json!({"parede_mm": 1.5}), "não sobra vazio"),
            (
                "casca",
                json!({"parede_mm": 1.0, "voxel_mm": 0.8}),
                "grosso demais",
            ),
        ],
    );
    let folha = Cena::de("folha", motor::prontas::grade(10.0, 10.0, [2, 2]));
    recusas(
        &folha,
        &[(
            "casca",
            json!({"parede_mm": 1.0}),
            "fina demais para ficar oca",
        )],
    );
    let furada = Cena::de("bola", formas::malha_furada());
    let r = motor::contrato::Registro::default();
    let e = r
        .contrato("casca")
        .unwrap()
        .exigir(&furada, &[0], &motor::zona::Zona::Tudo);
    crate::comum::recusou(e, "malha fechada");
}

/// As figuras têm lascas viradas de lado. Uma delas não faz do ponto uma quina: ele anda o
/// mesmo que os vizinhos, e não o dobro, que na peça impressa seria uma farpa.
#[test]
fn a_lasca_nao_vira_farpa() {
    let mut m = formas::caixa(20.0, 20.0, 0.6);
    m = fazer(&Cena::de("chapa", m), "subdividir", &json!({"vezes": 4}))
        .unwrap()
        .objetos
        .remove(0)
        .malha;
    let topo = m.medir().maximo[2] as f32;
    let no_topo = |m: &Malha, f: usize| {
        let c = m.cantos(f);
        c.iter()
            .all(|p| (p[2] - f64::from(topo)).abs() < 1e-4 && p[0].abs() < 6.0 && p[1].abs() < 6.0)
    };
    let f = (0..m.triangulos.len()).find(|&f| no_topo(&m, f)).unwrap();
    let [a, b, _] = m.triangulos[f];
    let tem = |t: &[u32; 3], x: u32, y: u32| (0..3).any(|k| t[k] == x && t[(k + 1) % 3] == y);
    let g = m.triangulos.iter().position(|t| tem(t, b, a)).unwrap();
    // Um ponto quase em cima de `a`, um pouco mais baixo: a face entre os dois fica de lado.
    let [pa, pb] = [a, b].map(|v| m.posicoes[v as usize]);
    let w = m.posicoes.len() as u32;
    m.posicoes
        .push([0, 1, 2].map(|k| pa[k] + (pb[k] - pa[k]) * 0.01 - if k == 2 { 0.04 } else { 0.0 }));
    for (f, x, y) in [(f, a, b), (g, b, a)] {
        let t = m.triangulos[f];
        let k = (0..3).find(|&k| t[k] == x && t[(k + 1) % 3] == y).unwrap();
        let c = t[(k + 2) % 3];
        m.triangulos[f] = [x, w, c];
        m.triangulos.push([w, y, c]);
    }
    let c = Cena::de("chapa", m);
    sa(&c.objetos[0].malha);
    let n = fazer(&c, "engrossar", &json!({"minimo_mm": 1.2})).unwrap();
    let (era, m) = (&c.objetos[0].malha, &n.objetos[0].malha);
    sa(m);
    conferida(&c, &n);
    let subiu: Vec<f32> = (era.posicoes.iter().zip(&m.posicoes))
        .filter(|(p, _)| p[2] > topo - 0.1 && p[0].abs() < 7.0 && p[1].abs() < 7.0)
        .map(|(p, q)| q[2] - p[2])
        .collect();
    let (menor, maior) = subiu
        .iter()
        .fold((f32::MAX, 0.0_f32), |s, x| (s.0.min(*x), s.1.max(*x)));
    assert!(menor > 0.25 && maior < 0.42, "de {menor} a {maior}");
}

/// Numa chapa ondulada, um lado que cresce chega perto do outro. Onde afinaria, ele anda como
/// os vizinhos ou volta. Numa sanfona fechada não há para onde crescer, e a operação recusa.
#[test]
fn engrossar_uma_chapa_ondulada() {
    let onda = |comprimento: f64, vezes: u32, alto: f32, volta: f32| {
        let c = Cena::de("onda", formas::caixa(comprimento, comprimento / 2.0, 0.6));
        let mut c = fazer(&c, "subdividir", &json!({"vezes": vezes})).unwrap();
        let p = &mut c.objetos[0].malha.posicoes;
        p.iter_mut()
            .for_each(|p| p[2] += alto * (p[0] * std::f32::consts::TAU / volta).sin());
        c
    };
    // Quanto mais fechada a onda, mais pontos ficam finos no fundo da dobra. E a segunda só
    // afinaria com a malha bem fina.
    for (vezes, alto, sobra) in [(4, 1.0, 0.14), (5, 2.0, 0.24)] {
        let c = onda(8.0, vezes, alto, 8.0);
        let n = fazer(&c, "engrossar", &json!({"minimo_mm": 1.2})).unwrap();
        sa(&n.objetos[0].malha);
        conferida(&c, &n);
        let finos = |c: &Cena| {
            let a = Arvore::nova(&c.objetos[0].malha);
            let k = Cascas::nova(&a);
            let e = Espessura::nova(&a, &k).em_todos();
            e.iter().filter(|t| **t < 1.15).count()
        };
        let (era, e) = (finos(&c), finos(&n));
        assert!((e as f64) < era as f64 * sobra, "{e} de {era}");
    }
    recusas(
        &onda(16.0, 5, 1.0, 4.0),
        &[(
            "engrossar",
            json!({"minimo_mm": 1.2}),
            "não há para onde crescer",
        )],
    );
}

/// Uma chapa de 8 vértices, em que todos estão na quina, também engrossa.
#[test]
fn engrossar_chapa_de_poucos_triangulos() {
    let c = Cena::de("a", formas::caixa(30.0, 30.0, 0.7));
    let c = fazer(&c, "engrossar", &json!({"minimo_mm": 1.2})).unwrap();
    let (r, _) = motor::analise::analisar(&c, "fdm").unwrap();
    assert!(
        r.pecas[0].parede.minima_mm.unwrap() >= 1.18,
        "{:?}",
        r.pecas[0].parede
    );
}
