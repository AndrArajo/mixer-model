//! De onde vêm as linhas do terminal: do teclado, com setas e Tab, ou de um arquivo.

use motor::{
    contrato::Registro,
    linha::{Saber, completar},
};
use rustyline::{
    CompletionType, Config, Context, Editor, Helper,
    completion::{Completer, Pair},
    error::ReadlineError,
    highlight::Highlighter,
    hint::Hinter,
    history::MemHistory,
    validate::Validator,
};
use std::io::{BufRead, IsTerminal, stdin, stdout};

/// O que cada comando do terminal é, para o Tab também completar.
pub const COMANDOS: [&str; 10] = [
    "ajuda", "desfazer", "gravar", "imagem", "info", "json", "nomes", "onde", "refazer", "sair",
];

/// Completa a linha com o que a figura e a escrita têm.
pub struct Ajudante {
    pub registro: Registro,
    pub saber: Saber,
}

impl Ajudante {
    /// Onde começa o pedaço trocado e o que cabe no lugar.
    pub fn completar(&self, linha: &str) -> (usize, Vec<String>) {
        // `json em "capa"...`: o resto é uma linha como as outras.
        let pula = linha.strip_prefix("json ").map_or(0, |_| "json ".len());
        let c = completar(&linha[pula..], &self.registro, &self.saber);
        let (de, mut l) = (c.de + pula, c.opcoes);
        if de == 0 && !linha.is_empty() {
            // Alguns também são ordens, e já vieram.
            let ja = |c: &str| l.iter().any(|o| o.trim() == c);
            let dele = COMANDOS.iter().filter(|c| c.starts_with(linha) && !ja(c));
            let dele: Vec<String> = dele.map(|c| (*c).to_owned()).collect();
            l.extend(dele);
        }
        (de, l)
    }
}

impl Completer for Ajudante {
    type Candidate = Pair;

    fn complete(
        &self,
        linha: &str,
        ate: usize,
        _: &Context<'_>,
    ) -> rustyline::Result<(usize, Vec<Pair>)> {
        let (de, l) = self.completar(&linha[..ate]);
        let par = |t: String| Pair {
            display: t
                .trim()
                .trim_end_matches('"')
                .trim_start_matches('"')
                .into(),
            replacement: t,
        };
        Ok((de, l.into_iter().map(par).collect()))
    }
}

impl Hinter for Ajudante {
    type Hint = String;
}
impl Highlighter for Ajudante {}
impl Validator for Ajudante {}
impl Helper for Ajudante {}

type Editando = Editor<Ajudante, MemHistory>;

fn editor(ajudante: Ajudante) -> rustyline::Result<Editando> {
    let c = Config::builder()
        .completion_type(CompletionType::List)
        .build();
    let mut e = Editor::with_history(c, MemHistory::new())?;
    e.set_helper(Some(ajudante));
    Ok(e)
}

/// Ctrl-C só limpa a linha, e Ctrl-D termina.
fn digitada(e: &mut Editando) -> rustyline::Result<Option<String>> {
    match e.readline("> ") {
        Err(ReadlineError::Interrupted) => Ok(Some(String::new())),
        Err(ReadlineError::Eof) => Ok(None),
        l => {
            let l = l?;
            e.add_history_entry(l.as_str())?;
            Ok(Some(l))
        }
    }
}

/// O teclado de verdade ou, sem terminal, as linhas que vierem.
pub enum Teclado<'a> {
    Teclas(Box<Editando>),
    Linhas(&'a mut dyn BufRead),
}

impl<'a> Teclado<'a> {
    /// `linhas` só vale quando não há alguém digitando.
    pub fn novo(ajudante: Ajudante, linhas: &'a mut dyn BufRead) -> Result<Self, String> {
        if stdin().is_terminal() && stdout().is_terminal() {
            let e = editor(ajudante).map(Box::new).map(Self::Teclas);
            return e.map_err(|e| e.to_string());
        }
        Ok(Self::Linhas(linhas))
    }

    /// A próxima linha, ou nada quando acabou.
    pub fn linha(&mut self) -> Result<Option<String>, String> {
        let l = match self {
            Self::Linhas(e) => e.lines().next().transpose().map_err(Into::into),
            Self::Teclas(e) => digitada(e),
        };
        l.map_err(|e| e.to_string())
    }

    /// Depois de um pedido, as peças podem ser outras.
    pub fn saber(&mut self, saber: Saber) {
        if let Self::Teclas(e) = self
            && let Some(a) = e.helper_mut()
        {
            a.saber = saber;
        }
    }
}
