//! Os testes do pincel: chapas e esferas, em que a altura certa sai da equação.

mod barro;
mod blocos;
mod borda;
mod caminho;
mod queda;
mod simetria;
mod tracar;

use glam::DVec3;
use motor::{
    Cena, Malha,
    escultura::{barro::Barro, caminho::Traco, pincel::Pincel},
};
use serde_json::{Value, json};

/// Uma chapa sem espessura, com `n` × `n` quadrados de `passo` mm e o meio em (0, 0, z).
pub fn folha(n: u32, passo: f64, z: f64) -> Malha {
    let mut m = Malha::default();
    let em = |i: u32| ((f64::from(i) - f64::from(n) / 2.0) * passo) as f32;
    for y in 0..=n {
        m.posicoes.extend((0..=n).map(|x| [em(x), em(y), z as f32]));
    }
    for y in 0..n {
        for x in 0..n {
            let a = y * (n + 1) + x;
            let (b, c, d) = (a + 1, a + n + 1, a + n + 2);
            m.triangulos.extend([[a, b, d], [a, d, c]]);
        }
    }
    m
}

pub fn cena(m: Malha) -> Cena {
    Cena::de("Figura", m)
}

pub fn aberto(c: &Cena) -> Barro {
    Barro::abrir(c, 0, vec![]).unwrap()
}

/// Um relevo de raio e altura dados, com o que mais vier em `muda`.
pub fn pincel(raio: f64, mm: f64, muda: Value) -> Pincel {
    let mut v = json!({"raio_mm": raio, "efeito": {"tipo": "relevo", "mm": mm}});
    let muda = muda.as_object().cloned().unwrap_or_default();
    v.as_object_mut().unwrap().extend(muda);
    serde_json::from_value(v).unwrap()
}

/// Um traço pelos pontos dados, com o que mais vier em `muda`.
pub fn traco(pontos: Value, muda: Value) -> Traco {
    let mut v = json!({"pincel": "", "pontos": pontos});
    let muda = muda.as_object().cloned().unwrap_or_default();
    v.as_object_mut().unwrap().extend(muda);
    serde_json::from_value(v).unwrap()
}

/// Onde os vértices ficaram.
pub fn pontos(b: &Barro, c: &Cena) -> Vec<DVec3> {
    let n = c.objetos[0].malha.posicoes.len() as u32;
    (0..n).map(|v| b.ponto(v)).collect()
}

/// As posições gravadas, bit a bit.
pub fn bits(b: &Barro, c: &Cena) -> Vec<[u32; 3]> {
    let mut c = c.clone();
    b.fechar(&mut c);
    let l = c.objetos[0].malha.posicoes.iter();
    l.map(|p| p.map(f32::to_bits)).collect()
}

/// A maior altura perto de (x, y).
pub fn altura(l: &[DVec3], x: f64, y: f64) -> f64 {
    let perto = |p: &&DVec3| (p.x - x).hypot(p.y - y) < 0.13;
    let l = l.iter().filter(perto).map(|p| p.z);
    l.fold(f64::NEG_INFINITY, f64::max)
}
