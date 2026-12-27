//! Comando `biblioteca`: guardar uma peça para usar em outros trabalhos.

use crate::trabalho::{curto, olhar, separar, uso};
use motor::{
    arquivos,
    biblioteca::{PASTA, arquivo_em, guardar, listar},
};
use std::path::Path;

pub fn biblioteca(args: &[&str]) -> Result<String, String> {
    biblioteca_em(args, Path::new(PASTA))
}

pub fn biblioteca_em(args: &[&str], pasta: &Path) -> Result<String, String> {
    match *args {
        [] => {
            let l = listar(pasta)?;
            if l.is_empty() {
                return Ok(
                    "a biblioteca está vazia: mixer biblioteca guardar NOME PEÇA COMO".into(),
                );
            }
            let l: Vec<String> = l
                .iter()
                .map(|(n, [x, y, z])| format!("{n} ({x:.1} × {y:.1} × {z:.1} mm)"))
                .collect();
            Ok(format!(
                "{} peça(s): {}",
                l.len(),
                curto(&l.join(", "), 900)
            ))
        }
        ["guardar", alvo, peca, nome] => {
            let (onde, _) = separar(alvo);
            let cena = if onde.join("trabalho.json").exists() {
                let (t, v) = olhar(alvo)?;
                t.cena(&v)?
            } else {
                arquivos::ler(Path::new(alvo), None)?.cena
            };
            guardar(pasta, &cena, peca, nome)?;
            Ok(format!(
                "{nome} guardada. Para usar: --op '{{\"op\":\"trazer\",\"pronta\":\"{nome}\"}}'"
            ))
        }
        ["apagar", nome] => {
            let a = arquivo_em(pasta, nome)?;
            std::fs::remove_file(&a).map_err(|e| format!("{}: {e}", a.display()))?;
            Ok(format!("{nome} saiu da biblioteca"))
        }
        _ => uso(
            "biblioteca\n     mixer biblioteca guardar NOME|ARQUIVO PEÇA COMO\n     mixer biblioteca apagar NOME",
        ),
    }
}
