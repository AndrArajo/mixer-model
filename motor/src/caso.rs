//! Leitura dos casos reais gravados pelo conversor (formato em `conversor/converter.py`).

use crate::Malha;
use serde::Deserialize;
use std::{fs, path::Path};

#[derive(Debug, Deserialize)]
pub struct Caso {
    pub antes: String,
    pub depois: String,
    pub motivo: String,
    pub operacoes: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct Versao {
    formato: u32,
    pub objetos: Vec<Objeto>,
    pub imagens: Vec<Imagem>,
}

#[derive(Debug, Deserialize)]
pub struct Objeto {
    pub nome: String,
    arquivo: String,
    vertices: usize,
    triangulos: usize,
    uv: Option<String>,
    materiais: Vec<serde_json::Value>,
    conferencia: Conferencia,
}

/// Medidas feitas pelo conversor, para o motor comparar com as dele.
#[derive(Debug, Deserialize)]
struct Conferencia {
    minimo: [f64; 3],
    maximo: [f64; 3],
    area: f64,
    volume: f64,
}

#[derive(Debug, Deserialize)]
pub struct Imagem {
    pub nome: String,
    /// Vazio quando a imagem já faltava no `.blend`.
    pub arquivo: Option<String>,
}

/// Objeto lido por inteiro.
#[derive(Debug)]
pub struct Lido {
    pub malha: Malha,
    /// Um por triângulo.
    pub material: Vec<u16>,
    /// Três por triângulo; vazio se o objeto não tem UV.
    pub uv: Vec<[[f32; 2]; 3]>,
}

/// Lê `caso.json` e confere se o plano ao lado é um JSON válido.
pub fn ler_caso(pasta: &Path) -> Result<Caso, String> {
    let _: serde_json::Value = json(&pasta.join("plano.json"))?;
    json(&pasta.join("caso.json"))
}

pub fn ler_versao(pasta: &Path) -> Result<Versao, String> {
    let v: Versao = json(&pasta.join("versao.json"))?;
    if v.formato != 1 {
        return Err(format!("formato {} desconhecido", v.formato));
    }
    Ok(v)
}

impl Objeto {
    /// Lê a malha e recusa se ela não bater com o que o conversor mediu.
    pub fn ler(&self, pasta: &Path) -> Result<Lido, String> {
        let erro = |m: String| format!("{}: {m}", self.nome);
        let bytes = ler(&pasta.join(&self.arquivo))?;
        let (nv, nt) = (self.vertices, self.triangulos);
        let tam_uv = if self.uv.is_some() { nt * 24 } else { 0 };
        if bytes.len() != nv * 12 + nt * 14 + tam_uv {
            return Err(erro("arquivo com tamanho errado".into()));
        }
        let (pos, resto) = bytes.split_at(nv * 12);
        let (tri, resto) = resto.split_at(nt * 12);
        let (mat, uv) = resto.split_at(nt * 2);

        let lido = Lido {
            malha: Malha {
                posicoes: trios(pos, f32::from_le_bytes),
                triangulos: trios(tri, u32::from_le_bytes),
            },
            material: mat
                .as_chunks()
                .0
                .iter()
                .map(|b| u16::from_le_bytes(*b))
                .collect(),
            uv: uv
                .as_chunks::<24>()
                .0
                .iter()
                .map(|t| {
                    let n = |i: usize| f32::from_le_bytes([t[i], t[i + 1], t[i + 2], t[i + 3]]);
                    [[n(0), n(4)], [n(8), n(12)], [n(16), n(20)]]
                })
                .collect(),
        };
        lido.malha.verificar().map_err(erro)?;
        self.conferir(&lido).map_err(erro)?;
        Ok(lido)
    }

    fn conferir(&self, lido: &Lido) -> Result<(), String> {
        let (m, c) = (lido.malha.medir(), &self.conferencia);
        if m.minimo != c.minimo || m.maximo != c.maximo {
            return Err("caixa diferente da medida no conversor".into());
        }
        let perto = |a: f64, b: f64| (a - b).abs() <= 1e-9 * c.area.max(c.volume.abs()).max(1.0);
        if !perto(m.area, c.area) || !perto(m.volume, c.volume) {
            return Err("área ou volume diferente do medido no conversor".into());
        }
        if lido.uv.iter().flatten().flatten().any(|c| !c.is_finite()) {
            return Err("UV inválido".into());
        }
        // Sem material na lista, o Blender ainda grava índice 0.
        let limite = self.materiais.len().max(1);
        if lido.material.iter().any(|&i| usize::from(i) >= limite) {
            return Err("triângulo com material que não existe".into());
        }
        Ok(())
    }
}

fn trios<T>(bytes: &[u8], de: fn([u8; 4]) -> T) -> Vec<[T; 3]> {
    bytes
        .as_chunks::<12>()
        .0
        .iter()
        .map(|t| [0, 4, 8].map(|i| de([t[i], t[i + 1], t[i + 2], t[i + 3]])))
        .collect()
}

fn ler(arquivo: &Path) -> Result<Vec<u8>, String> {
    fs::read(arquivo).map_err(|e| format!("{}: {e}", arquivo.display()))
}

fn json<T: for<'a> Deserialize<'a>>(arquivo: &Path) -> Result<T, String> {
    serde_json::from_slice(&ler(arquivo)?).map_err(|e| format!("{}: {e}", arquivo.display()))
}
