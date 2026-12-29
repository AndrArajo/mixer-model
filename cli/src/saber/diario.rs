//! Comandos do que ficou anotado: `diario`, `historico` e `ver`, que mostra um pedaço de um JSON.

use crate::{
    opcoes::Opcoes,
    trabalho::{curto, json_de, olhar, separar, uso},
};
use motor::{data::agora, trabalho::Fim};
use serde_json::{Value, json};
use std::{
    fmt::Write as _,
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
};

const DIARIO: &str = "DIARIO.md";

/// Lista grande só em `--todas`: a resposta padrão cabe em 10 linhas.
pub fn em_dez(l: Vec<String>, resto: &str) -> String {
    const CABEM: usize = 9;
    let n = l.len();
    let mut s = l.into_iter().take(CABEM).collect::<Vec<_>>().join("\n");
    if n > CABEM {
        let _ = write!(s, "\ne mais {} ({resto})", n - CABEM);
    }
    s
}

/// Um pedaço de um JSON, sem despejar o arquivo inteiro na tela.
pub fn ver(args: &[&str]) -> Result<String, String> {
    let (arquivo, caminho) = match *args {
        [a] => (a, ""),
        [a, c] => (a, c),
        _ => return uso("ver ARQUIVO.json [caminho.dentro.dele]"),
    };
    let v = json_de(arquivo)?;
    let mut no = &v;
    for k in caminho.split('.').filter(|k| !k.is_empty()) {
        let achou = match no {
            Value::Array(l) => k.parse::<usize>().ok().and_then(|i| l.get(i)),
            no => no.get(k),
        };
        no = achou.ok_or_else(|| format!("não há {k} aí. Existe: {}", nomes(no)))?;
    }
    let resumo = |v: &Value| match v {
        Value::Array(l) if l.len() > 4 => format!("lista de {}", l.len()),
        Value::Object(o) if o.len() > 4 => format!("{{{}}}", curto(&nomes(v), 100)),
        v => curto(&v.to_string(), 160),
    };
    Ok(match no {
        Value::Object(o) => {
            let l = o.iter().map(|(k, v)| format!("{k}: {}", resumo(v)));
            em_dez(l.collect(), "diga o caminho")
        }
        Value::Array(l) => {
            let l = l.iter().enumerate();
            let l = l.map(|(i, v)| format!("{i}: {}", resumo(v)));
            em_dez(l.collect(), "diga o número")
        }
        Value::String(t) => curto(t, 1000),
        v => v.to_string(),
    })
}

fn nomes(v: &Value) -> String {
    match v {
        Value::Object(o) => o.keys().cloned().collect::<Vec<_>>().join(", "),
        Value::Array(l) => format!("de 0 a {}", l.len().saturating_sub(1)),
        _ => "nada".into(),
    }
}

pub fn anotar_no_diario(pasta: &Path, titulo: &str, texto: &str) -> Result<(), String> {
    let a = pasta.join(DIARIO);
    let erro = |e: std::io::Error| format!("{}: {e}", a.display());
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&a)
        .map_err(erro)?;
    write!(f, "## {titulo}\n{}\n\n{}\n\n", agora(), texto.trim()).map_err(erro)
}

pub fn diario(args: &[&str]) -> Result<String, String> {
    match *args {
        [alvo] => {
            let (pasta, _) = separar(alvo);
            let t = fs::read_to_string(pasta.join(DIARIO)).unwrap_or_default();
            let l = t.lines().filter(|l| l.starts_with("## ")).rev();
            let l: Vec<String> = l.map(|l| curto(&l[3..], 120)).collect();
            if l.is_empty() {
                return Ok("diário vazio".into());
            }
            Ok(em_dez(l, &format!("em {}", pasta.join(DIARIO).display())))
        }
        [alvo, titulo, texto] => {
            let (t, _) = olhar(alvo)?;
            anotar_no_diario(&t.pasta, titulo, texto)?;
            Ok(format!("anotado em {}", t.pasta.join(DIARIO).display()))
        }
        _ => uso("diario NOME [\"título\" \"texto\"]"),
    }
}

/// Cada tentativa numa linha JSON: pedido, medidas, resultado e se foi aprovada.
pub fn historico(args: &[&str]) -> Result<String, String> {
    let o = Opcoes::ler(args, &["saida"], &[])?;
    let &[alvo] = &o.livres[..] else {
        return uso("historico NOME [--saida ARQUIVO.jsonl]");
    };
    let (t, _) = olhar(alvo)?;
    let l = t.tentativas_julgadas();
    if let Some(saida) = o.valor("saida") {
        let mut texto = String::new();
        for (t, aprovada) in &l {
            let mut v = json!(t);
            v["aprovada"] = json!(aprovada);
            let _ = writeln!(texto, "{v}");
        }
        fs::write(saida, texto).map_err(|e| format!("{saida}: {e}"))?;
    }
    let conta = |f: &dyn Fn(&Fim, Option<bool>) -> bool| {
        l.iter().filter(|(t, a)| f(&t.resultado, *a)).count()
    };
    let mut s = format!(
        "{} tentativa(s). Conferência: {} aceita(s), {} recusada(s). Você: {} aprovada(s), {} reprovada(s)",
        l.len(),
        conta(&|f, _| *f == Fim::Aceita),
        conta(&|f, _| *f != Fim::Aceita),
        conta(&|_, a| a == Some(true)),
        conta(&|_, a| a == Some(false)),
    );
    if let Some(saida) = o.valor("saida") {
        let _ = write!(s, "\ngravadas em {saida}");
    }
    Ok(s)
}
