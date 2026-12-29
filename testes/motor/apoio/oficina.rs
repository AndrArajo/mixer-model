//! O que os testes das operações dividem: chamar uma operação numa cena, com ou sem
//! área, e escolher vértices, arestas e faces pelo lugar.

use crate::comum::recusou;
use glam::DVec3;
use motor::{
    Cena, Malha,
    contrato::Registro,
    onde::Onde,
    regiao::Regiao,
    selecao::{Defeito, Mesa, Modo},
    zona::Zona,
};
use serde_json::Value;
use std::collections::BTreeMap;

/// Faz a operação em todas as peças, só na área dada.
pub fn fazer_em(cena: &Cena, op: &str, p: &Value, onde: &Onde) -> Result<Cena, String> {
    let alvo: Vec<usize> = (0..cena.objetos.len()).collect();
    fazer_nas(cena, op, p, &alvo, onde)
}

pub fn fazer_nas(
    cena: &Cena,
    op: &str,
    p: &Value,
    alvo: &[usize],
    onde: &Onde,
) -> Result<Cena, String> {
    let mut c = cena.clone();
    let r = Registro::default();
    r.chamar(op, p)?.aplicar_em(&mut c, alvo, onde)?;
    c.verificar()?;
    Ok(c)
}

/// Em todas as peças inteiras.
pub fn fazer(cena: &Cena, op: &str, p: &Value) -> Result<Cena, String> {
    fazer_em(cena, op, p, &Onde::tudo())
}

/// Só na peça de nome dado.
pub fn na_peca(cena: &Cena, peca: &str, op: &str, p: &Value) -> Result<Cena, String> {
    fazer_nas(cena, op, p, &[cena.peca(peca)?], &Onde::tudo())
}

/// Cada pedido precisa ser recusado com o texto dado.
#[track_caller]
pub fn recusas(cena: &Cena, l: &[(&str, Value, &str)]) {
    for (op, p, diz) in l {
        recusou(fazer(cena, op, p), diz);
    }
}

/// O grupo dos elementos cujo meio passa em `serve`, com as peças no lugar delas.
pub fn grupo(cena: &Cena, modo: Modo, serve: impl Fn(DVec3) -> bool) -> Regiao {
    let posta = cena.toda_no_lugar();
    let mesa = Mesa::nova(&posta, modo);
    let mut e = mesa.tudo();
    let serve: Vec<bool> = mesa.meios(&e).into_iter().map(serve).collect();
    let marcas = e.iter_mut().flatten();
    marcas.zip(serve).for_each(|(m, s)| *m = s);
    mesa.guardar(&e, 1.0).unwrap()
}

/// A região como área de uma operação.
pub fn area(cena: &Cena, r: &Regiao) -> Onde {
    let regioes = BTreeMap::from([("a".to_owned(), r.clone())]);
    let z = Zona::ler(&serde_json::json!({"regiao": "a"})).unwrap();
    z.achar(&cena.toda_no_lugar(), &regioes, 1.0)
        .unwrap()
        .onde(true)
}

pub fn faces(cena: &Cena, serve: impl Fn(DVec3) -> bool) -> Onde {
    area(cena, &grupo(cena, Modo::Face, serve))
}

pub fn arestas(cena: &Cena, serve: impl Fn(DVec3) -> bool) -> Onde {
    area(cena, &grupo(cena, Modo::Aresta, serve))
}

pub fn vertices(cena: &Cena, serve: impl Fn(DVec3) -> bool) -> Onde {
    area(cena, &grupo(cena, Modo::Vertice, serve))
}

/// Os cantos da caixa da peça `i`, em coordenadas da cena.
pub fn caixa(cena: &Cena, i: usize) -> [[f64; 3]; 2] {
    let d = cena.malha_no_lugar(i).medir();
    [d.minimo, d.maximo]
}

#[track_caller]
pub fn perto(a: [f64; 3], b: [f64; 3]) {
    let d = DVec3::from(a).distance(DVec3::from(b));
    assert!(d < 1e-3, "{a:?} devia ser {b:?}");
}

/// Quantos lados abertos a malha tem.
pub fn abertos(m: &Malha) -> usize {
    motor::Vizinhanca::nova(m)
        .arestas()
        .iter()
        .filter(|a| a.e_borda())
        .count()
}

/// Quantas arestas têm três faces ou mais, ou duas viradas uma contra a outra.
pub fn ruins(m: &Malha) -> usize {
    let cena = Cena::de("m", m.clone());
    let mesa = Mesa::nova(&cena, Modo::Aresta);
    [Defeito::Ramificada, Defeito::Virada]
        .map(|d| mesa.quantas(&mesa.com_defeito(d)))
        .iter()
        .sum()
}
