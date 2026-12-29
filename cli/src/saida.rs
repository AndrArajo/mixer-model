//! Como um comando termina: o que ele diz e o código de saída. 0 passa, 1 não passa, 2 erro de
//! uso ou de configuração.

use motor::frase::Parada;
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

impl From<&str> for Falha {
    fn from(e: &str) -> Self {
        Self::Erro(e.into())
    }
}

impl From<Parada> for Falha {
    fn from(e: Parada) -> Self {
        Self::Erro(e.into())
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

/// O comando que só faz ou só mede não tem recusa: o que falha nele é erro.
impl From<Result<String, String>> for Saida {
    fn from(r: Result<String, String>) -> Self {
        r.map_err(Falha::Erro).into()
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
