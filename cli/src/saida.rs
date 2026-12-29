//! Como um comando termina: o que ele diz e o código de saída. 0 passa, 1 não passa, 2 erro de
//! uso ou de configuração. Os comandos da v0.7.0 ainda saem com 1 em qualquer falha.

use std::fmt;

/// Por que não deu.
#[derive(Clone, Debug, PartialEq)]
pub enum Falha {
    /// A conta foi feita, e a resposta é não.
    Nao(String),
    /// Nem deu para fazer a conta: uso, configuração, arquivo ou plug-in.
    Erro(String),
}

impl From<String> for Falha {
    fn from(e: String) -> Self {
        Self::Erro(e)
    }
}

impl fmt::Display for Falha {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (Self::Nao(t) | Self::Erro(t)) = self;
        f.write_str(t)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Saida {
    pub texto: String,
    pub codigo: u8,
    /// Vai para a saída de erro.
    pub erro: bool,
}

impl Saida {
    fn nova(texto: String, codigo: u8, erro: bool) -> Self {
        Self {
            texto,
            codigo,
            erro,
        }
    }
}

impl From<Result<String, String>> for Saida {
    fn from(r: Result<String, String>) -> Self {
        match r {
            Ok(t) => Self::nova(t, 0, false),
            Err(e) => Self::nova(e, 1, true),
        }
    }
}

/// O texto e se a figura passa: a lista do que está errado não é um erro do comando.
impl From<Result<(String, bool), Falha>> for Saida {
    fn from(r: Result<(String, bool), Falha>) -> Self {
        match r {
            Ok((t, passa)) => Self::nova(t, u8::from(!passa), false),
            Err(Falha::Nao(e)) => Self::nova(e, 1, true),
            Err(Falha::Erro(e)) => Self::nova(e, 2, true),
        }
    }
}

impl From<Result<String, Falha>> for Saida {
    fn from(r: Result<String, Falha>) -> Self {
        r.map(|t| (t, true)).into()
    }
}
