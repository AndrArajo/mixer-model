//! Vários valores numa linha só: ensaia cada um sem mudar nada, e guarda as linhas para o
//! `escolher` de depois.

use super::{
    linha::{e_json, ler, seguida},
    pedir::Partida,
};
use crate::{
    olhar::lado,
    trabalho::{curto, json_de},
};
use motor::{
    Cena,
    contrato::Registro,
    linha::{Linha, MAIOR, variantes},
    sessao::Sessao,
    trabalho::{gravar_json, ler_json},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;

const ARQUIVO: &str = "opcoes.json";
/// Quantos triângulos, somando todas as opções, cabem numa imagem sem encher a memória.
const CABEM: usize = 16_000_000;

/// As linhas que `escolher N` faz.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Guardadas {
    /// A figura em que foram ensaiadas.
    lugar: String,
    linhas: Vec<String>,
}

/// O que cada opção deu, e a linha pronta de cada uma.
pub(super) struct Ensaio {
    pub texto: String,
    pub linhas: Vec<String>,
}

/// Cada opção de `{a | b | c}` ou do JSON com `opcoes`. Vazio: a linha não tem escolha.
pub(super) fn opcoes(texto: &str, r: &Registro) -> Result<Vec<(String, Linha)>, String> {
    let t = texto.trim();
    if e_json(t) {
        let v = json_de(t)?;
        let l = v.get("opcoes").and_then(Value::as_array);
        if l.is_some_and(|l| l.len() > MAIOR) {
            return Err(format!("cabem {MAIOR} opções"));
        }
        let uma = |v: &Value| Linha::de_json(v).map(|l| (curto(&l.escrever(r), 80), l));
        return l.into_iter().flatten().map(uma).collect();
    }
    let l = variantes(t)?.into_iter();
    l.map(|(nome, t)| Ok((nome, ler(&t, r)?))).collect()
}

/// Ensaia cada opção sem mudar nada. `destino` pede a imagem e diz onde ela fica.
pub(super) fn ensaiar(
    s: &mut Sessao,
    lidas: Vec<(String, Linha)>,
    destino: Option<PathBuf>,
) -> Result<Ensaio, String> {
    if !lidas.iter().all(|l| l.1.simular) {
        return Err("vários valores só com `simular` na frente: depois, `escolher 2`".into());
    }
    let com_imagem = destino.is_some() || lidas.iter().any(|l| l.1.imagem);
    let sem_sombra = lidas.iter().any(|l| l.1.sem_sombra);
    let uma = s.cena().triangulos().max(1);
    if com_imagem && uma * (lidas.len() + 1) > CABEM {
        return Err(format!(
            "com imagem cabem {} opções desta figura por vez, e são {}",
            (CABEM / uma).saturating_sub(1),
            lidas.len()
        ));
    }
    let versao = s.trabalho.estado.atual.clone();
    let (mut sai, mut linhas) = (Vec::new(), Vec::new());
    let mut cenas: Vec<(String, Cena)> = Vec::new();
    for (i, (nome, mut l)) in lidas.into_iter().enumerate() {
        l.imagem = com_imagem;
        let p = Partida::de(&s.trabalho, &versao, l.perfil.as_deref(), s.autorizado)?;
        let r = p.seguir(s, &l, true)?;
        let n = i + 1;
        sai.push(match &r.recusa {
            Some(e) => format!("{n}) {nome}: não passou: {}", curto(&e.motivo, 160)),
            None => {
                let t = seguida(&r, &s.trabalho.ficha.nome).join(" · ");
                format!("{n}) {nome}: {}", curto(&t, 220))
            }
        });
        if let Some([antes, depois]) = r.cenas {
            if cenas.is_empty() {
                cenas.push(("antes".into(), antes));
            }
            cenas.push((format!("{n}) {nome}"), depois));
        }
        (l.simular, l.imagem, l.sem_sombra) = (false, false, false);
        linhas.push(l.escrever(&s.registro));
    }
    let g = Guardadas {
        lugar: s.lugar(),
        linhas,
    };
    gravar_json(&s.trabalho.pasta.join(ARQUIVO), &g)?;
    if cenas.len() > 1 {
        let destino = destino.unwrap_or_else(|| s.trabalho.pasta.join("opcoes.png"));
        let j = lado::Jeito {
            sem_sombra,
            ajudar: false,
        };
        lado::lado_a_lado(cenas, &destino, j)?;
        sai.push(format!("imagem {}", destino.display()));
    }
    sai.push("só simulei: nada mudou. Para ficar com uma: escolher 2".into());
    Ok(Ensaio {
        texto: sai.join("\n"),
        linhas: g.linhas,
    })
}

/// A linha da opção `n`, se a figura ainda é a do ensaio.
pub(super) fn escolhida(s: &Sessao, n: usize) -> Result<String, String> {
    let a: PathBuf = s.trabalho.pasta.join(ARQUIVO);
    let g: Guardadas = ler_json(&a)?;
    if g.linhas.is_empty() {
        return Err("não há opção guardada: ensaie com `simular ... {1.2 | 1.6}`".into());
    }
    if g.lugar != s.lugar() {
        return Err(format!(
            "as opções foram ensaiadas na {}, e a figura agora é {}: ensaie de novo",
            g.lugar,
            s.lugar()
        ));
    }
    let l = n.checked_sub(1).and_then(|n| g.linhas.get(n));
    l.cloned()
        .ok_or_else(|| format!("não há opção {n}: são {}", g.linhas.len()))
}
