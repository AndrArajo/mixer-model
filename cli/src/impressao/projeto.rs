//! Comando `conferir-projeto`: todas as peças, encaixes e zonas livres num veredito só.

use crate::{
    config::config_de,
    opcoes::Opcoes,
    pecas::{CABEM, cortar},
    plugin::autorizacao,
    saida::Falha,
    trabalho::uso,
};
use motor::{
    imprimir::Achado,
    projeto::{Malhas, Projeto, conferir_projeto},
    trabalho::gravar_json,
};
use std::{fs, path::Path};

pub fn conferir(args: &[&str]) -> Result<String, Falha> {
    let o = Opcoes::ler(args, &["json", "autorizar"], &[])?;
    let &[arquivo] = &o.livres[..] else {
        return uso("conferir-projeto ARQ.json [--json SAIDA.json] [--autorizar fora,dinheiro]");
    };
    let saida = o.valor("json").map(Path::new);
    if saida.is_some_and(|s| s.canonicalize().ok() == Path::new(arquivo).canonicalize().ok()) {
        return Err("--json: é o próprio arquivo do projeto".into());
    }
    let texto = fs::read_to_string(arquivo).map_err(|e| format!("{arquivo}: {e}"))?;
    let p = Projeto::ler(&texto).map_err(|e| format!("{arquivo}: {e}"))?;
    let pasta = Path::new(arquivo).parent().unwrap_or(Path::new(""));
    let config = config_de(arquivo)?;
    let malhas = Malhas::abrir(&p, pasta)?;
    // Os plug-ins, se houver, trabalham ao lado da resposta, e não do projeto.
    let rascunho = saida.map_or_else(std::env::temp_dir, |s| s.with_extension("plugins"));
    let autorizado = autorizacao(o.valor("autorizar"))?;
    let r = conferir_projeto(&p, &malhas, &config, &rascunho, autorizado)?;
    if let Some(s) = saida {
        gravar_json(s, &r)?;
    }
    let ruins = r.problemas.iter().filter(|a| a.impede).count();
    let mut l = vec![format!(
        "{}: {} peça(s), {} encaixe(s), {} zona(s) livre(s); impede {ruins}, avisos {}",
        if r.passa { "passa" } else { "NÃO passa" },
        r.pecas.len(),
        r.encaixes.len(),
        r.zonas.len(),
        r.problemas.len() - ruins
    )];
    if !r.lidas.is_empty() {
        let lidas = r.lidas.iter().map(|(n, v)| format!("{n} de {v}"));
        l.push(format!("lido: {}", lidas.collect::<Vec<_>>().join("; ")));
    }
    l.push(cortar(r.problemas.iter().map(uma_linha).collect(), CABEM));
    let t = l.join("\n").trim_end().to_owned();
    if r.passa { Ok(t) } else { Err(Falha::Nao(t)) }
}

fn uma_linha(a: &Achado) -> String {
    let que = if a.impede { "impede" } else { "avisa" };
    let quem = match &a.com {
        Some(b) => format!("{} × {b}: ", a.peca),
        None if a.peca.is_empty() => String::new(),
        None => format!("{}: ", a.peca),
    };
    format!("{que}: {quem}{}", a.problema)
}
