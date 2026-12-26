//! Leitura dos casos reais gravados pelo conversor (formato em `conversor/converter.py`).

use crate::{Cena, Imagem, Malha, Material, Objeto};
use glam::{DAffine3, DMat4};
use serde::Deserialize;
use std::{fs, path::Path};

#[derive(Debug, Deserialize)]
pub struct Caso {
    pub antes: String,
    pub depois: String,
    pub motivo: String,
    pub operacoes: Vec<String>,
}

#[derive(Deserialize)]
struct Versao {
    formato: u32,
    objetos: Vec<Peca>,
    imagens: Vec<Figura>,
}

#[derive(Deserialize)]
struct Peca {
    nome: String,
    arquivo: String,
    vertices: usize,
    triangulos: usize,
    uv: Option<String>,
    materiais: Vec<Tinta>,
    /// Uma linha da matriz por vez.
    matriz: [[f64; 4]; 4],
    visivel: bool,
    conferencia: Conferencia,
}

#[derive(Deserialize)]
struct Tinta {
    nome: Option<String>,
    cor: [f32; 4],
    imagem_cor: Option<String>,
}

/// Medidas feitas pelo conversor, para o motor comparar com as dele.
#[derive(Deserialize)]
struct Conferencia {
    minimo: [f64; 3],
    maximo: [f64; 3],
    area: f64,
    volume: f64,
}

#[derive(Deserialize)]
struct Figura {
    nome: String,
    /// Vazio quando a imagem já faltava no `.blend`.
    arquivo: Option<String>,
}

/// Lê `caso.json` e confere se o plano ao lado é um JSON válido.
pub fn ler_caso(pasta: &Path) -> Result<Caso, String> {
    let _: serde_json::Value = json(&pasta.join("plano.json"))?;
    json(&pasta.join("caso.json"))
}

/// Abre uma versão inteira. Recusa se a malha não bater com o que o conversor mediu.
pub fn abrir_versao(pasta: &Path) -> Result<Cena, String> {
    let versao: Versao = json(&pasta.join("versao.json"))?;
    if versao.formato != 2 {
        return Err(format!(
            "{}: converta de novo com ./dev converter",
            pasta.display()
        ));
    }
    let mut cena = Cena::default();
    for f in versao.imagens {
        if let Some(a) = f.arquivo {
            let dados = ler(&pasta.join("../../imagens").join(a))?;
            cena.imagens.push(Imagem {
                nome: f.nome,
                dados,
            });
        }
    }
    for p in versao.objetos {
        let erro = |m: String| format!("{}, {}: {m}", pasta.display(), p.nome);
        let mut malha = p.ler(pasta).map_err(erro)?;
        // No Blender o número vale para a lista da peça; na cena, para a lista geral.
        let mut troca = Vec::new();
        for t in &p.materiais {
            let imagem = |n: &String| cena.imagens.iter().position(|i| i.nome == *n);
            let m = Material {
                nome: t.nome.clone().unwrap_or_else(|| "sem material".into()),
                cor: t.cor.map(|c| c.clamp(0.0, 1.0)),
                imagem: t.imagem_cor.as_ref().and_then(imagem),
            };
            let igual = cena.materiais.iter().position(|x| *x == m);
            troca.push(igual.unwrap_or_else(|| {
                cena.materiais.push(m);
                cena.materiais.len() - 1
            }));
        }
        if troca.is_empty() {
            malha.material.clear();
        }
        for m in &mut malha.material {
            let novo = troca
                .get(usize::from(*m))
                .and_then(|&n| u16::try_from(n).ok());
            *m = novo.ok_or_else(|| erro("triângulo com material que não existe".into()))?;
        }
        let matriz = DAffine3::from_mat4(DMat4::from_cols_array_2d(&p.matriz).transpose());
        let (escala, rotacao, posicao) = matriz.to_scale_rotation_translation();
        cena.objetos.push(Objeto {
            posicao: posicao.to_array(),
            rotacao: rotacao.to_array(),
            escala: escala.to_array(),
            visivel: p.visivel,
            ..Objeto::novo(p.nome.clone(), malha)
        });
        if !cena
            .matriz(cena.objetos.len() - 1)
            .abs_diff_eq(matriz, 1e-9)
        {
            return Err(erro("matriz torta, que não é giro com escala".into()));
        }
    }
    cena.verificar()
        .map_err(|m| format!("{}: {m}", pasta.display()))?;
    Ok(cena)
}

impl Peca {
    fn ler(&self, pasta: &Path) -> Result<Malha, String> {
        let bytes = ler(&pasta.join(&self.arquivo))?;
        let (nv, nt) = (self.vertices, self.triangulos);
        let tam_uv = if self.uv.is_some() { nt * 24 } else { 0 };
        if bytes.len() != nv * 12 + nt * 14 + tam_uv {
            return Err("arquivo com tamanho errado".into());
        }
        let (pos, resto) = bytes.split_at(nv * 12);
        let (tri, resto) = resto.split_at(nt * 12);
        let (mat, uv) = resto.split_at(nt * 2);
        let malha = Malha {
            posicoes: bytemuck::pod_collect_to_vec(pos),
            triangulos: bytemuck::pod_collect_to_vec(tri),
            material: bytemuck::pod_collect_to_vec(mat),
            uv: bytemuck::pod_collect_to_vec(uv),
            ..Malha::default()
        };
        malha.verificar()?;
        let (m, c) = (malha.medir(), &self.conferencia);
        if m.minimo != c.minimo || m.maximo != c.maximo {
            return Err("caixa diferente da medida no conversor".into());
        }
        let perto = |a: f64, b: f64| (a - b).abs() <= 1e-9 * c.area.max(c.volume.abs()).max(1.0);
        if !perto(m.area, c.area) || !perto(m.volume, c.volume) {
            return Err("área ou volume diferente do medido no conversor".into());
        }
        Ok(malha)
    }
}

fn ler(arquivo: &Path) -> Result<Vec<u8>, String> {
    fs::read(arquivo).map_err(|e| format!("{}: {e}", arquivo.display()))
}

fn json<T: for<'a> Deserialize<'a>>(arquivo: &Path) -> Result<T, String> {
    serde_json::from_slice(&ler(arquivo)?).map_err(|e| format!("{}: {e}", arquivo.display()))
}
