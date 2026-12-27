//! Peças prontas para usar em qualquer trabalho: bases, pinos e acessórios. Cada uma é
//! um arquivo na pasta `biblioteca`, que fica fora do Git.

use crate::{Cena, arquivos, obra::Obra, operacoes::com_modificadores};
use glam::DVec3;
use std::path::{Path, PathBuf};

/// Onde ficam, a partir de onde o motor roda.
pub const PASTA: &str = "biblioteca";

/// O arquivo de uma peça guardada.
pub fn arquivo(nome: &str) -> Result<PathBuf, String> {
    arquivo_em(Path::new(PASTA), nome)
}

pub fn arquivo_em(pasta: &Path, nome: &str) -> Result<PathBuf, String> {
    let a = pasta.join(format!("{}.mixer", limpo(nome)?));
    if a.is_file() {
        return Ok(a);
    }
    let l: Vec<String> = listar(pasta)?.into_iter().map(|p| p.0).collect();
    let ha = if l.is_empty() {
        "ela está vazia".into()
    } else {
        format!("há: {}", l.join(", "))
    };
    Err(format!("não há {nome} na biblioteca; {ha}"))
}

fn limpo(nome: &str) -> Result<&str, String> {
    let nome = nome.trim();
    if nome.is_empty() || nome.starts_with('.') || nome.contains(['/', '\\']) {
        return Err(format!(
            "\"{nome}\" não serve de nome: use letras, números e espaços"
        ));
    }
    Ok(nome)
}

/// As peças guardadas e a medida de cada uma, em ordem de nome.
pub fn listar(pasta: &Path) -> Result<Vec<(String, [f64; 3])>, String> {
    let Ok(l) = std::fs::read_dir(pasta) else {
        return Ok(vec![]);
    };
    let mut saida = Vec::new();
    for a in l.flatten().map(|a| a.path()) {
        if a.extension().is_none_or(|e| e != "mixer") {
            continue;
        }
        let nome = a
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let cena = arquivos::ler(&a, None)?.cena.no_lugar();
        let vazia = (DVec3::INFINITY, DVec3::NEG_INFINITY);
        let (a, b) = cena.malhas().map(|m| m.medir()).fold(vazia, |s, m| {
            (
                s.0.min(DVec3::from(m.minimo)),
                s.1.max(DVec3::from(m.maximo)),
            )
        });
        saida.push((nome, (b - a).to_array()));
    }
    saida.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(saida)
}

/// Guarda uma peça da cena, parada no chão e com o meio em X = 0 e Y = 0.
pub fn guardar(pasta: &Path, cena: &Cena, peca: &str, nome: &str) -> Result<PathBuf, String> {
    let i = cena.peca(peca)?;
    let a = pasta.join(format!("{}.mixer", limpo(nome)?));
    if a.exists() {
        return Err(format!("já há {nome} na biblioteca: escolha outro nome"));
    }
    let pronta = com_modificadores(cena)?;
    let mut o = Obra::abrir(&pronta, i);
    let vazia = (DVec3::INFINITY, DVec3::NEG_INFINITY);
    let (min, max) = o.p.iter().fold(vazia, |s, p| (s.0.min(*p), s.1.max(*p)));
    if !min.is_finite() {
        return Err(format!("{peca} não tem triângulos"));
    }
    let base = ((min + max) / 2.0).with_z(min.z);
    o.p.iter_mut().for_each(|p| *p -= base);
    o.mexida();
    let mut so = Cena {
        materiais: cena.materiais.clone(),
        imagens: cena.imagens.clone(),
        ..Cena::de(nome.trim(), crate::Malha::default())
    };
    o.fechar(&mut so, 0);
    so.so_o_usado();
    std::fs::create_dir_all(pasta).map_err(|e| format!("{}: {e}", pasta.display()))?;
    arquivos::gravar(&so, &a)?;
    Ok(a)
}
