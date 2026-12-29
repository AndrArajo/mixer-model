//! A operação `desencostar`: duas superfícies que se tocam numa aresta saem fechadas no STL.

use crate::{
    entre::em,
    oficina::{abertos, fazer, recusas, ruins},
};
use motor::{Cena, Malha, analise::analisar, formas, imprimir, soldar};
use serde_json::json;

/// Dois cubos que dividem uma aresta, cada um com os vértices dele.
fn dois() -> Cena {
    let b = em(formas::cubo(10.0), [10.0, 10.0, 0.0]);
    Cena::de("a", formas::juntar(&[formas::cubo(10.0), b]))
}

/// A malha como o fatiador a lê do STL: pontos no mesmo lugar viram um.
fn no_stl(m: &Malha) -> Malha {
    let (posicoes, novo) = soldar(&m.posicoes);
    let t = m.triangulos.iter().map(|t| t.map(|v| novo[v as usize]));
    Malha {
        posicoes,
        triangulos: t.collect(),
        ..Malha::default()
    }
}

#[test]
fn a_aresta_dividida_se_separa() {
    let c = dois();
    assert!(ruins(&no_stl(&c.objetos[0].malha)) > 0);
    let n = fazer(&c, "desencostar", &json!({})).unwrap();
    let (a, b) = (&c.objetos[0].malha, &n.objetos[0].malha);
    let s = no_stl(b);
    assert_eq!((abertos(&s), ruins(&s)), (0, 0));
    // Só os quatro vértices da aresta andam, e quase nada.
    let anda =
        |(p, q): (&[f32; 3], &[f32; 3])| (0..3).map(|i| (p[i] - q[i]).abs()).fold(0.0, f32::max);
    let l: Vec<f32> = a.posicoes.iter().zip(&b.posicoes).map(anda).collect();
    assert_eq!(l.iter().filter(|d| **d > 0.0).count(), 4);
    assert!(l.iter().all(|d| *d < 0.003));
    assert!((a.medir().volume - b.medir().volume).abs() < 0.4);
    recusas(
        &n,
        &[("desencostar", json!({}), "nenhuma superfície encosta")],
    );
}

/// Aresta sem tamanho some, junto com as duas faces que não teriam área no STL.
#[test]
fn aresta_sem_tamanho_vira_um_ponto() {
    let mut m = formas::esfera([0.0; 3], 10.0, 2);
    let [a, b, _] = m.triangulos[0];
    m.posicoes[b as usize] = m.posicoes[a as usize];
    let c = Cena::de("a", m);
    let n = fazer(&c, "desencostar", &json!({})).unwrap();
    let (a, b) = (&c.objetos[0].malha, &n.objetos[0].malha);
    assert_eq!(b.triangulos.len(), a.triangulos.len() - 2);
    assert_eq!((abertos(b), ruins(b)), (0, 0));
}

/// Uma folha dobrada, frente contra frente, presa numa aresta: sai inteira.
#[test]
fn folha_dobrada_sai() {
    let mut m = formas::cubo(10.0);
    let [a, b, _] = m.triangulos[0];
    let ponta = m.posicoes.len() as u32;
    m.posicoes.push([0.0, 0.0, 30.0]);
    m.triangulos.extend([[a, b, ponta], [b, a, ponta]]);
    let c = Cena::de("a", m);
    assert!(ruins(&c.objetos[0].malha) > 0);
    let n = fazer(&c, "desencostar", &json!({})).unwrap();
    let b = &n.objetos[0].malha;
    assert_eq!((b.triangulos.len(), abertos(b), ruins(b)), (12, 0, 0));
}

/// Um telhado: o triângulo `xz`, de y = -5 a 5.
fn telhado(xz: [[f32; 2]; 3]) -> Malha {
    let p = |y: f32| xz.map(|[x, z]| [x, y, z]);
    Malha {
        posicoes: [p(-5.0), p(5.0)].concat(),
        triangulos: vec![
            [0, 1, 2],
            [3, 5, 4],
            [0, 3, 4],
            [0, 4, 1],
            [1, 4, 5],
            [1, 5, 2],
            [2, 5, 3],
            [2, 3, 0],
        ],
        ..Malha::default()
    }
}

/// Dois telhados com a mesma cumeeira e o mesmo lado para fora, como na fumaça da sololeving:
/// recuar os dois igual os deixaria no mesmo lugar.
#[test]
fn folhas_que_se_cruzam_na_aresta_se_separam() {
    let a = telhado([[0.0, 10.0], [-5.0, 0.0], [5.0, 0.0]]);
    let b = telhado([[0.0, 10.0], [-2.0, 1.0], [8.0, 1.0]]);
    assert!(a.medir().volume > 0.0 && b.medir().volume > 0.0);
    let c = Cena::de("a", formas::juntar(&[a, b]));
    assert_eq!(ruins(&no_stl(&c.objetos[0].malha)), 1);
    let n = fazer(&c, "desencostar", &json!({})).unwrap();
    let s = no_stl(&n.objetos[0].malha);
    assert_eq!((abertos(&s), ruins(&s)), (0, 0));
}

/// Quando é a própria malha que tem quatro faces na aresta, afastar não resolve.
#[test]
fn aresta_ruim_de_verdade_nao_some() {
    let c = Cena::de("a", no_stl(&dois().objetos[0].malha));
    // Encosta em mais um cubo, para haver o que afastar.
    let mais = em(formas::cubo(10.0), [10.0, -10.0, 0.0]);
    let junta = formas::juntar(&[c.objetos[0].malha.clone(), mais]);
    assert!(ruins(&junta) > 0);
    let havia = ruins(&junta);
    // Separa o cubo a mais, e a aresta que já nasceu ruim continua à vista de quem confere.
    let n = fazer(&Cena::de("a", junta), "desencostar", &json!({})).unwrap();
    assert_eq!(ruins(&n.objetos[0].malha), havia);
}

#[test]
fn imprimir_propoe_o_conserto() {
    let c = dois();
    let (r, _) = analisar(&c, "fdm").unwrap();
    let p = motor::contrato::Uso::padrao().unwrap().perfil;
    let l = imprimir::diagnosticar(&r, &p, 3);
    let a = l.iter().find(|a| a.como == "desencostar").unwrap();
    assert!(a.impede && a.problema.contains("encosta nela mesma"));
    let ops = imprimir::plano(&l).unwrap()["operacoes"].clone();
    assert!(
        ops.as_array()
            .unwrap()
            .iter()
            .any(|o| o["op"] == "desencostar")
    );
}
