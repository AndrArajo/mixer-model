//! Auxílio de tamanho 1: aumentar ou diminuir só a área pedida, com o centro e a queda
//! tirados dela, por fator ou pela medida final.

use crate::{
    boneco::cena,
    comum::{Pasta, consta, recusou},
    versoes::ficha,
};
use glam::DVec3;
use motor::{
    Cena, Malha, Objeto, formas,
    mapa::Mapa,
    plano::Plano,
    regiao::{Forma, Regiao, gravar_regioes},
    sessao::{Resultado, Sessao},
    terreno::Terreno,
    trabalho::{MAPA, Trabalho, gravar_json},
};
use serde_json::{Value, json};

/// O boneco com uma peça solta encostada na mão direita, como a chama de uma tocha.
fn com_chama() -> Cena {
    let mut c = cena().clone();
    let mut chama = Objeto::novo("Chama", formas::cubo(3.0));
    chama.posicao = [-21.0, 0.0, 18.0];
    c.objetos.push(chama);
    c
}

fn sessao(p: &Pasta, c: &Cena) -> Sessao {
    let t = Trabalho::criar(&p.0.join("t"), ficha(), c).unwrap();
    let posta = c.toda_no_lugar();
    let chao = Terreno::novo(&posta);
    let mut mapa = Mapa::novo(&chao).unwrap();
    let mut achadas = mapa.achar(&chao);
    for (nome, sinal) in [("mão direita", -1.0), ("mão esquerda", 1.0)] {
        let area = chao.onde(|i, f| {
            let l = chao.peles[i].cantos(f);
            i == 0 && l.iter().all(|p| p.x * sinal >= 14.0)
        });
        (mapa.nomear(&chao, &mut achadas, nome, &area, "teste", false)).unwrap();
    }
    gravar_json(&t.pasta.join(MAPA), &mapa).unwrap();
    Sessao::abrir(t).unwrap()
}

fn na(s: &mut Sessao, area: &str, op: Value) -> Result<Resultado, String> {
    let v = json!({"zona": {"area": area}, "operacoes": [op]});
    s.corrigir(&Plano::ler(&v).unwrap())
}

fn na_mao(p: [f32; 3]) -> bool {
    p[0] <= -14.0
}

/// Tamanho do que é da mão direita, em mm.
fn mao(m: &Malha) -> DVec3 {
    let l = m.posicoes.iter().filter(|p| na_mao(**p));
    let l = l.map(|p| DVec3::from(p.map(f64::from)));
    let vazia = (DVec3::INFINITY, DVec3::NEG_INFINITY);
    let (a, b) = l.fold(vazia, |s, p| (s.0.min(p), s.1.max(p)));
    b - a
}

#[test]
fn so_a_area_muda_de_tamanho() {
    let p = Pasta::nova("tamanho");
    let antes = com_chama();
    let mut s = sessao(&p, &antes);
    let r = na(
        &mut s,
        "mão direita",
        json!({"op": "escalar", "fator": 1.3}),
    )
    .unwrap();
    assert_eq!(r.motivos, [""; 0]);
    let depois = s.cena();
    assert_eq!(depois.objetos[1], antes.objetos[1], "a chama não muda");
    let (a, b) = (&antes.objetos[0].malha, &depois.objetos[0].malha);
    assert_eq!(a.triangulos, b.triangulos);
    let mut maior: f64 = 0.0;
    for (p, q) in a.posicoes.iter().zip(&b.posicoes) {
        let andou = DVec3::from(p.map(f64::from)).distance(DVec3::from(q.map(f64::from)));
        if na_mao(*p) {
            maior = maior.max(andou);
        } else {
            assert_eq!(p, q, "fora da mão ninguém se mexe");
        }
    }
    // A mão tem 10 mm a partir do punho: a ponta anda 30% disso.
    assert!((2.9..3.6).contains(&maior), "{maior}");
    let t = mao(b);
    assert!((t.x - 13.0).abs() < 0.01, "{t}");
    // Sem degrau: dois vértices ligados nunca se afastam mais do que o fator manda.
    for t in &a.triangulos {
        for k in 0..3 {
            let l = |m: &Malha| {
                let [p, q] = [t[k], t[(k + 1) % 3]].map(|v| m.posicoes[v as usize].map(f64::from));
                DVec3::from(p).distance(DVec3::from(q))
            };
            assert!(
                l(b) < l(a) * 1.9 && l(b) > l(a) * 0.5,
                "degrau: {} → {}",
                l(a),
                l(b)
            );
        }
    }
    // Menor também.
    s.desfazer().unwrap();
    let r = na(
        &mut s,
        "mão direita",
        json!({"op": "escalar", "fator": 0.8}),
    )
    .unwrap();
    assert_eq!(r.motivos, [""; 0]);
}

#[test]
fn a_medida_final_vai_em_mm() {
    let p = Pasta::nova("medida-final");
    let mut s = sessao(&p, &com_chama());
    let op = json!({"op": "escalar", "fator": {"medida_mm": 12.5}});
    assert_eq!(na(&mut s, "mão direita", op).unwrap().motivos, [""; 0]);
    assert!((mao(&s.cena().objetos[0].malha).x - 12.5).abs() < 0.002);
    s.desfazer().unwrap();
    let op = json!({"op": "escalar", "fator": {"medida_mm": 6.5, "eixo": "z"}});
    assert_eq!(na(&mut s, "mão direita", op).unwrap().motivos, [""; 0]);
    assert!((mao(&s.cena().objetos[0].malha).z - 6.5).abs() < 0.002);
    s.desfazer().unwrap();
    // Na figura inteira também.
    let op = json!({"op": "escalar", "fator": {"medida_mm": 54, "eixo": "z"}});
    assert_eq!(na(&mut s, "tudo", op).unwrap().motivos, [""; 0]);
    let m = s.cena().objetos[0].malha.medir();
    assert!((m.maximo[2] - 54.0).abs() < 0.001 && m.minimo[2] == 0.0);
}

#[test]
fn a_medida_impossivel_e_recusada() {
    let p = Pasta::nova("impossivel");
    let mut s = sessao(&p, &com_chama());
    // A mão se prende num punho de 3 mm: menos do que isso ela não fica.
    let op = json!({"op": "escalar", "fator": {"medida_mm": 1.0, "eixo": "z"}});
    let r = na(&mut s, "mão direita", op).unwrap();
    consta(&r.motivos, "não dá para chegar a 1 mm: hoje são 5.00 mm");
    let op = json!({"op": "escalar", "fator": {"medida_mm": 0}});
    recusou(
        na(&mut s, "mão direita", op),
        "fator.medida_mm = 0 está fora do limite",
    );
    recusou(
        na(&mut s, "mão", json!({"op": "escalar", "fator": 1.2})),
        "serve para 2 áreas",
    );
    let tudo = json!({"op": "escalar", "fator": 1.2, "regiao": "tudo"});
    let r = na(&mut s, "mão direita", tudo).unwrap();
    consta(&r.motivos, "mudou fora da zona");
    assert_eq!(s.cena(), &com_chama());
}

#[test]
fn a_queda_pode_ser_dita_e_a_zona_em_numeros_so_limita() {
    let p = Pasta::nova("queda-dita");
    let mut s = sessao(&p, &com_chama());
    let op = |q: f64| json!({"op": "escalar", "fator": 1.2, "regiao": {"queda_mm": q}});
    let andou = |s: &Sessao| {
        let l = cena().objetos[0].malha.posicoes.iter();
        let l = l.zip(&s.cena().objetos[0].malha.posicoes);
        l.filter(|(p, q)| p != q).count()
    };
    assert_eq!(na(&mut s, "mão direita", op(0.0)).unwrap().motivos, [""; 0]);
    let seco = andou(&s);
    s.desfazer().unwrap();
    assert_eq!(na(&mut s, "mão direita", op(8.0)).unwrap().motivos, [""; 0]);
    assert!(seco >= andou(&s));
    s.desfazer().unwrap();
    consta(
        &na(&mut s, "tudo", op(2.0)).unwrap().motivos,
        "queda_mm = 2 é a queda na borda da área, e a zona é a figura inteira",
    );
    // Uma região guardada vale como a área com nome.
    let topo = Forma::Caixa {
        min: [-3.0, -3.0, 20.5],
        max: [3.0, 3.0, 27.0],
    };
    let mut l = s.trabalho.regioes().unwrap();
    l.insert("topo".into(), Regiao::nova(topo));
    gravar_regioes(&s.trabalho.pasta.join("regioes.json"), &l).unwrap();
    let v = json!({"zona": "topo", "operacoes": [{"op": "escalar", "fator": 1.2}]});
    let r = s.corrigir(&Plano::ler(&v).unwrap()).unwrap();
    assert_eq!(r.motivos, [""; 0]);
    let m = s.cena().objetos[0].malha.medir();
    assert!(m.maximo[2] > 28.0 && m.minimo[2] == 0.0);
}

#[test]
fn area_solta_muda_inteira() {
    // A área que é uma peça inteira não tem borda: não há queda nenhuma.
    let p = Pasta::nova("solta");
    let mut s = sessao(&p, &com_chama());
    let v = json!({"zona": {"tipo": "casca", "centro": [-21, 0, 21]},
        "operacoes": [{"op": "escalar", "fator": 2, "objeto": "Chama", "regiao": {"queda_mm": 1}}]});
    let r = s.corrigir(&Plano::ler(&v).unwrap()).unwrap();
    consta(&r.motivos, "mudou fora da zona");
    let mut l = s.trabalho.regioes().unwrap();
    let casca = Forma::Casca {
        centro: [-21.0, 0.0, 21.0],
    };
    l.insert("fogo".into(), Regiao::nova(casca));
    gravar_regioes(&s.trabalho.pasta.join("regioes.json"), &l).unwrap();
    let v =
        json!({"zona": "fogo", "operacoes": [{"op": "escalar", "fator": 2, "objeto": "Chama"}]});
    let r = s.corrigir(&Plano::ler(&v).unwrap()).unwrap();
    assert_eq!(r.motivos, [""; 0]);
    let d = s.cena().malha_no_lugar(1).medir();
    assert_eq!((d.minimo[2], d.maximo[2]), (16.5, 22.5));
    // Pedir a área numa peça em que ela não está é erro.
    let v =
        json!({"zona": "fogo", "operacoes": [{"op": "escalar", "fator": 2, "objeto": "Figura"}]});
    let r = s.corrigir(&Plano::ler(&v).unwrap()).unwrap();
    consta(&r.motivos, "não passa por nenhuma das peças pedidas");
}

/// Mudança pequena tem queda curta, e a área cresce quase o que foi pedido. Mudança grande
/// tem queda longa, para não abrir degrau. A resposta diz de quanto para quanto.
#[test]
fn a_queda_acompanha_a_mudanca() {
    let c = Cena::de("Bola", formas::esfera([0.0, 0.0, 10.0], 10.0, 5));
    let cima = Regiao::nova(Forma::Caixa {
        min: [-20.0, -20.0, 10.0],
        max: [20.0, 20.0, 40.0],
    });
    let onde = crate::oficina::area(&c, &cima);
    let mut w = onde.pesar(&c, &[0], None, Default::default()).unwrap();
    let mut inteiros = |fator: f64| {
        let queda = w.queda_para(fator - 1.0);
        w.com_queda(queda);
        // Nem no pior lugar um vértice se afasta do vizinho mais de 0,35 mm por mm, fora o
        // que o próprio fator manda.
        let m = &c.objetos[0].malha;
        let andou = |v: u32| {
            let p = DVec3::from(m.posicoes[v as usize].map(f64::from));
            (p - w.centro) * (fator - 1.0) * w.de(0, v as usize)
        };
        for t in &m.triangulos {
            for [a, b] in motor::obra::lados(t) {
                let [p, q] = [a, b].map(|v| DVec3::from(m.posicoes[v as usize].map(f64::from)));
                let estica = andou(a).distance(andou(b)) / p.distance(q);
                assert!(estica < 0.4 + fator - 1.0, "{fator}: {estica}");
            }
        }
        w.por_peca[0].iter().filter(|w| **w == 1.0).count()
    };
    let (pouco, muito) = (inteiros(1.05), inteiros(1.2));
    assert!(pouco as f64 > muito as f64 * 1.2, "{pouco} {muito}");

    let p = Pasta::nova("queda-certa");
    let mut s = sessao(&p, &com_chama());
    let op = json!({"op": "escalar", "fator": 1.3});
    let r = na(&mut s, "mão direita", op).unwrap();
    consta(&r.avisos, "escalar: a área foi de 10,0 × ");
    consta(&r.avisos, " para 13,0 × ");
}
