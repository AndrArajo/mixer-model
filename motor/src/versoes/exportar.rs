//! Entrega: grava os arquivos de impressão e confere o que foi gravado.

use crate::{
    Cena, arquivos,
    medida::sem_confirmar,
    trabalho::{Evento, Trabalho},
};
use std::path::PathBuf;

/// Grava a versão em `saida/`, um arquivo por formato, só com as peças visíveis.
///
/// Medida de encaixe sem confirmação bloqueia sempre. O que `impede` a impressão
/// também, a não ser que `forcar` traga o motivo.
pub fn exportar(
    t: &mut Trabalho,
    versao: &str,
    formatos: &[&str],
    impede: &[String],
    forcar: Option<&str>,
) -> Result<Vec<PathBuf>, String> {
    let faltam = sem_confirmar(&t.medidas()?);
    if !faltam.is_empty() {
        return Err(format!(
            "não exportei: medida de encaixe sem confirmação: {}. \
             Meça e confirme com `medida NOME confirmar`",
            faltam.join("; ")
        ));
    }
    if let Some(motivo) = t.descarte(versao) {
        return Err(format!(
            "não exportei: a {versao} foi descartada ({motivo})"
        ));
    }
    if !impede.is_empty() && forcar.is_none_or(|m| m.trim().is_empty()) {
        const CABEM: usize = 4;
        let resto = impede.len().saturating_sub(CABEM);
        let resto = (resto > 0).then(|| format!("e mais {resto}"));
        let l: Vec<String> = impede.iter().take(CABEM).cloned().chain(resto).collect();
        return Err(format!(
            "não exportei: {}. Para exportar assim mesmo: --forcar \"motivo\"",
            l.join("; ")
        ));
    }
    let cena = t.cena(versao)?.no_lugar();
    if cena.objetos.is_empty() {
        return Err("nenhuma peça visível para exportar".into());
    }
    let altura = {
        let m = cena.objetos.iter().map(|o| o.malha.medir());
        let vazia = (f64::INFINITY, f64::NEG_INFINITY);
        let (a, b) = m.fold(vazia, |s, m| (s.0.min(m.minimo[2]), s.1.max(m.maximo[2])));
        (b - a).round()
    };
    let pasta = t.pasta.join("saida");
    std::fs::create_dir_all(&pasta).map_err(|e| format!("{}: {e}", pasta.display()))?;
    let mut feitos = Vec::new();
    for f in formatos {
        let a = pasta.join(format!("{}_{versao}_{altura}mm.{f}", t.ficha.nome));
        arquivos::gravar(&cena, &a)?;
        // O 3MF não se lê de volta; os outros são reabertos e comparados.
        if *f != "3mf" {
            let lida = arquivos::ler(&a, None)?.cena;
            if cantos(&lida).ne(cantos(&cena)) {
                return Err(format!("{}: gravou diferente da figura", a.display()));
            }
        }
        feitos.push(a);
    }
    let nome = |a: &PathBuf| a.file_name().unwrap_or_default().to_string_lossy().into();
    t.anotar(Evento::Exportacao {
        versao: versao.into(),
        arquivos: feitos.iter().map(nome).collect(),
        forcada: forcar.filter(|_| !impede.is_empty()).map(str::to_owned),
    })?;
    Ok(feitos)
}

fn cantos(cena: &Cena) -> impl Iterator<Item = [[f64; 3]; 3]> + '_ {
    cena.malhas()
        .flat_map(|m| (0..m.triangulos.len()).map(|t| m.cantos(t)))
}
