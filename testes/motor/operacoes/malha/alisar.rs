//! Alisar com o sistema de equações: a faixa, o vinco e a emenda do tubo.

use crate::comum::recusou;
use crate::oficina::{abertos, faces, fazer, fazer_em, recusas, ruins};
use glam::DVec3;
use motor::{
    Arvore, Cena, Malha,
    alisamento::{Peso, harmonico},
    defeitos::cruzamentos,
    formas,
    obra::Obra,
    prontas,
};
use serde_json::json;
use std::collections::BTreeSet;

const MEIO: DVec3 = DVec3::new(0.0, 0.0, 10.0);

/// Uma esfera com um risco fundo na altura do meio.
fn riscada() -> Cena {
    let mut m = formas::esfera([0.0, 0.0, 10.0], 10.0, 5);
    for p in &mut m.posicoes {
        let q = DVec3::from(p.map(f64::from));
        if (q.z - 10.0).abs() < 0.5 && q.x > 0.0 {
            *p = motor::obra::em_f32(MEIO + (q - MEIO) * 0.95);
        }
    }
    Cena::de("bola", m)
}

fn da_esfera(m: &Malha) -> f64 {
    let l = m
        .posicoes
        .iter()
        .map(|p| (DVec3::from(p.map(f64::from)).distance(MEIO) - 10.0).abs());
    l.fold(0.0, f64::max)
}

#[track_caller]
fn sa(m: &Malha) {
    assert_eq!((abertos(m), ruins(m)), (0, 0));
    assert!(cruzamentos(&Arvore::nova(m)).is_empty());
}

#[test]
fn a_superficie_mais_lisa_entre_pontos_presos() {
    // Uma chapa com a beirada numa rampa: em qualquer ordem, o miolo vira a mesma rampa.
    let m = prontas::grade(10.0, 10.0, [10, 10]);
    for ordem in 1..=3 {
        for peso in [Peso::Igual, Peso::Angulo] {
            let mut o = Obra::de(&m);
            let livres: BTreeSet<u32> = (0..o.p.len() as u32)
                .filter(|&v| {
                    o.p[v as usize].truncate().abs().max_element() < 5.1 - f64::from(ordem)
                })
                .collect();
            assert!(!livres.is_empty());
            for (v, p) in o.p.iter_mut().enumerate() {
                p.z = if livres.contains(&(v as u32)) {
                    7.0
                } else {
                    p.x * 0.5
                };
            }
            let viz = o.vizinhanca();
            harmonico(&mut o, &viz, &livres, ordem, peso, 0.0).unwrap();
            let pior =
                o.p.iter()
                    .map(|p| (p.z - p.x * 0.5).abs())
                    .fold(0.0, f64::max);
            // Com pesos iguais, a malha torta puxa um pouco para o lado.
            assert!(pior < 0.35, "ordem {ordem} {peso:?}: {pior}");
        }
    }
    let mut o = Obra::de(&m);
    let viz = o.vizinhanca();
    harmonico(&mut o, &viz, &BTreeSet::new(), 2, Peso::Igual, 0.0).unwrap();
    assert_eq!(o.p, Obra::de(&m).p);
}

#[test]
fn a_faixa_volta_para_a_curva_da_figura() {
    let c = riscada();
    assert!(da_esfera(&c.objetos[0].malha) > 0.45);
    let onde = faces(&c, |p| (p.z - 10.0).abs() < 1.3 && p.x > -1.5);
    for lap in ["uniforme", "cot"] {
        let n = fazer_em(&c, "fairing_local", &json!({"laplaciano": lap}), &onde).unwrap();
        let m = &n.objetos[0].malha;
        sa(m);
        assert!(da_esfera(m) < 0.08, "{lap}: {}", da_esfera(m));
        let fora = |m: &Malha| {
            m.posicoes
                .iter()
                .filter(|p| p[2] > 11.8)
                .copied()
                .collect::<Vec<_>>()
        };
        assert_eq!(fora(m), fora(&c.objetos[0].malha));
    }
    // Só onde dobra, e só tirando o ruído.
    let n = fazer_em(
        &c,
        "fairing_local",
        &json!({"metodo": "limpar", "aspereza_graus": 20}),
        &onde,
    );
    assert!(da_esfera(&n.unwrap().objetos[0].malha) < 0.45);
    let n = fazer_em(
        &c,
        "fairing_local",
        &json!({"metodo": "taubin", "taubin": 30}),
        &onde,
    )
    .unwrap();
    sa(&n.objetos[0].malha);
    assert!(da_esfera(&n.objetos[0].malha) < 0.49);
    let n = fazer_em(&c, "fairing_local", &json!({"aneis": 2, "ordem": 3}), &onde).unwrap();
    sa(&n.objetos[0].malha);
}

#[test]
fn fairing_recusa_faixa_larga_e_casca_inteira() {
    let c = riscada();
    let faz = |p: serde_json::Value, serve: &dyn Fn(DVec3) -> bool| {
        fazer_em(&c, "fairing_local", &p, &faces(&c, serve))
    };
    recusou(faz(json!({}), &|p| p.z > 6.0), "perderia a forma");
    recusou(faz(json!({}), &|_| true), "casca inteira");
    recusou(
        faz(json!({"metodo": "limpar"}), &|p| p.z > 14.0),
        "nenhuma dobra acima de 30",
    );
    let uma: DVec3 = c.objetos[0]
        .malha
        .cantos(40)
        .map(DVec3::from)
        .iter()
        .sum::<DVec3>()
        / 3.0;
    recusou(
        faz(json!({}), &|p| p.distance(uma) < 1e-3),
        "estreita demais",
    );
    // Na figura inteira, a própria sessão recusa antes de começar.
    let r = motor::contrato::Registro::default();
    let e = r
        .contrato("fairing_local")
        .unwrap()
        .exigir(&c, &[0], &motor::zona::Zona::Tudo);
    recusou(e, "zona de verdade");
}

/// Um bloco com o tampo cortado em quadradinhos.
fn bloco() -> Cena {
    let c = Cena::de("bloco", formas::caixa(16.0, 16.0, 4.0));
    fazer(&c, "subdividir", &json!({"vezes": 5})).unwrap()
}

#[test]
fn o_corpo_sobe_ate_o_tubo() {
    let c = bloco();
    // O tubo de raio 0,5 encosta no tampo, em z = 4.
    let p = json!({"p0": [-5, 0, 4.4], "p1": [5, 0, 4.4], "k": 0.6, "max_mm": 1.2});
    let n = fazer(&c, "emenda_tubo_smin", &p).unwrap();
    let m = &n.objetos[0].malha;
    sa(m);
    let alto = |x: f64, y: f64| {
        let l = m.posicoes.iter().map(|p| DVec3::from(p.map(f64::from)));
        let l = l.filter(|p| p.z > 3.0 && (p.x - x).abs() < 0.3 && (p.y - y).abs() < 0.2);
        l.map(|p| p.z - 4.0).fold(0.0, f64::max)
    };
    assert!(alto(0.0, 0.5) > 0.08, "{}", alto(0.0, 0.5));
    assert!(alto(0.0, 1.0) < alto(0.0, 0.5));
    assert!(alto(0.0, 3.0) == 0.0 && alto(7.5, 0.0) == 0.0);
    // Com a rampa, começa do nada e cresce.
    let mut p = p;
    p["rampa"] = json!({"eixo": "x", "de": -2.0, "ate": 2.0});
    let n = fazer(&c, "emenda_tubo_smin", &p).unwrap();
    let sobe = |x: f64| {
        let l = n.objetos[0]
            .malha
            .posicoes
            .iter()
            .filter(|p| (f64::from(p[0]) - x).abs() < 0.2);
        l.map(|p| f64::from(p[2]) - 4.0).fold(0.0, f64::max)
    };
    assert!(sobe(-3.5) == 0.0 && sobe(3.5) > 0.08);
    recusas(
        &c,
        &[
            (
                "emenda_tubo_smin",
                json!({"p0": [0, 0, 30], "p1": [5, 0, 30]}),
                "nenhum ponto da superfície",
            ),
            (
                "emenda_tubo_smin",
                json!({"p0": [0, 0, 4], "p1": [0, 0, 4]}),
                "o mesmo ponto",
            ),
            (
                "emenda_tubo_smin",
                json!({"p0": [0, 0, 4], "p1": [1, 0, 4],
                "rampa": {"eixo": "x", "de": 1, "ate": 1}}),
                "de e ate diferentes",
            ),
        ],
    );
}

/// Uma chapa fininha paira logo acima do tampo, ao lado do tubo: o corpo que sobe para a
/// solda para antes dela. No próprio tubo ele entra, que é o que a solda pede.
#[test]
fn a_solda_entra_no_tubo_e_nao_em_quem_esta_ao_lado() {
    let p = json!({"p0": [-5, 0, 4.4], "p1": [5, 0, 4.4], "k": 0.6, "max_mm": 1.2});
    let com = |outra: motor::Malha| {
        let bloco = bloco().objetos.remove(0).malha;
        Cena::de("bloco", formas::juntar(&[bloco, outra]))
    };
    let mut chapa = formas::caixa(6.0, 1.0, 0.2);
    let z = chapa.medir().minimo[2] as f32;
    for q in &mut chapa.posicoes {
        q[1] += 1.0;
        q[2] += 4.03 - z;
    }
    let c = com(chapa);
    let n = fazer(&c, "emenda_tubo_smin", &p).unwrap();
    sa(&n.objetos[0].malha);
    let sobe = |n: &Cena, x: f64| {
        let l = n.objetos[0]
            .malha
            .posicoes
            .iter()
            .zip(&c.objetos[0].malha.posicoes);
        let l = l.filter(|(q, _)| (f64::from(q[0]) - x).abs() < 0.6);
        l.map(|(q, era)| f64::from(q[2] - era[2]))
            .fold(0.0, f64::max)
    };
    assert!(sobe(&n, 4.4) > 0.08, "{}", sobe(&n, 4.4));

    let mut tubo = motor::prontas::cone(0.5, 0.5, 10.0, 48);
    let meio = tubo.medir();
    let meio = (meio.minimo[2] + meio.maximo[2]) as f32 / 2.0;
    for q in &mut tubo.posicoes {
        *q = [q[2] - meio, q[1], 4.4 - q[0]];
    }
    let c = com(tubo);
    let n = fazer(&c, "emenda_tubo_smin", &p).unwrap();
    let alto = |c: &Cena| {
        let l = c.objetos[0].malha.posicoes.iter();
        l.filter(|q| q[0].abs() < 1.0 && (0.5..0.8).contains(&q[1].abs()))
            .map(|q| q[2])
            .fold(0.0, f32::max)
    };
    // Sobe o mesmo que sem o tubo na peça, e o tubo não sai do lugar.
    let sem = fazer(&bloco(), "emenda_tubo_smin", &p).unwrap();
    assert!(
        alto(&sem) > 4.04 && (alto(&n) - alto(&sem)).abs() < 1e-4,
        "{} {}",
        alto(&n),
        alto(&sem)
    );
    let k = bloco().objetos[0].malha.posicoes.len();
    assert_eq!(
        n.objetos[0].malha.posicoes[k..],
        c.objetos[0].malha.posicoes[k..]
    );
}
