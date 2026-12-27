//! Lê e grava `.stl`.

use super::tudo_junto;
use crate::{Cena, Malha, soldar};
use rayon::prelude::*;
use std::io::{self, Write};

const CABECALHO: usize = 84;
const POR_TRIANGULO: usize = 50;

pub fn ler(dados: &[u8]) -> Result<Malha, String> {
    let n = dados
        .get(80..CABECALHO)
        .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let certo = CABECALHO + n * POR_TRIANGULO;
    // Há STL binário que começa com "solid": quem decide é o tamanho.
    let cantos: Vec<[[f32; 3]; 3]> = if dados.len() == certo {
        dados[CABECALHO..]
            .par_chunks_exact(POR_TRIANGULO)
            .map(|t| bytemuck::pod_read_unaligned(&t[12..48]))
            .collect()
    } else if dados.trim_ascii_start().starts_with(b"solid") {
        texto(dados)?
    } else if dados.len() > certo && n > 0 {
        return Err(format!(
            "sobram {} bytes depois do último triângulo",
            dados.len() - certo
        ));
    } else {
        return Err("arquivo cortado ou não é STL".into());
    };
    let (posicoes, indices) = soldar(cantos.as_flattened());
    Ok(Malha {
        posicoes,
        triangulos: indices.as_chunks().0.to_vec(),
        ..Malha::default()
    })
}

fn texto(dados: &[u8]) -> Result<Vec<[[f32; 3]; 3]>, String> {
    let texto = String::from_utf8_lossy(dados);
    let mut cantos: Vec<[f32; 3]> = Vec::new();
    for (i, linha) in texto.lines().enumerate() {
        let mut p = linha.split_ascii_whitespace();
        if p.next() == Some("vertex") {
            let mut c = [0.0; 3];
            for c in &mut c {
                *c = p
                    .next()
                    .and_then(|t| t.parse().ok())
                    .ok_or_else(|| format!("linha {}: vértice inválido", i + 1))?;
            }
            cantos.push(c);
        }
    }
    let (triangulos, sobra) = cantos.as_chunks();
    if !sobra.is_empty() || !texto.contains("endsolid") {
        return Err("arquivo cortado no meio".into());
    }
    Ok(triangulos.to_vec())
}

pub fn gravar(cena: &Cena, w: &mut impl Write) -> io::Result<()> {
    let m = tudo_junto(cena);
    let mut cabecalho = [0; 80];
    let assinatura = b"Mixer Model, mm, Z para cima";
    cabecalho[..assinatura.len()].copy_from_slice(assinatura);
    w.write_all(&cabecalho)?;
    let n = u32::try_from(m.triangulos.len()).map_err(io::Error::other)?;
    w.write_all(&n.to_le_bytes())?;
    let normais = m.normais_das_faces();
    let mut bloco = vec![0; m.triangulos.len() * POR_TRIANGULO];
    bloco
        .par_chunks_exact_mut(POR_TRIANGULO)
        .zip(&m.triangulos)
        .zip(&normais)
        .for_each(|((b, t), normal)| {
            b[..12].copy_from_slice(bytemuck::bytes_of(normal));
            let cantos = t.map(|v| m.posicoes[v as usize]);
            b[12..48].copy_from_slice(bytemuck::bytes_of(&cantos));
        });
    w.write_all(&bloco)
}
