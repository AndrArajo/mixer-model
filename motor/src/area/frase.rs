//! O pedido escrito por gente, como `camisa + costas - gola`, vira uma conta de áreas. Aqui
//! estão a conta, o que ela diz em português e as respostas que param o pedido. Quem lê o
//! texto é o `leitor.rs`.

pub(crate) use super::leitor::reservada;
pub use super::leitor::{Vocabulario, escolha, ler, limpo};

use crate::area::{lado::Lado, terreno::Defeito};
use std::fmt;

/// Por que o pedido parou.
#[derive(Clone, Debug, PartialEq)]
pub enum Parada {
    Erro(String),
    Pergunta(Pergunta),
}

/// O pedido serve para mais de uma área. Cada opção já é um pedido pronto.
#[derive(Clone, Debug, PartialEq)]
pub struct Pergunta {
    pub texto: String,
    pub opcoes: Vec<Opcao>,
}

/// Como termina a pergunta de quem ficou em dúvida entre áreas.
pub const REPITA: &str = "repita o pedido com uma delas, ou termine com \", opção N\"";

#[derive(Clone, Debug, PartialEq)]
pub struct Opcao {
    pub pedido: String,
    /// O que ela tem de diferente das outras.
    pub nota: String,
}

impl From<String> for Parada {
    fn from(e: String) -> Self {
        Self::Erro(e)
    }
}

impl From<&str> for Parada {
    fn from(e: &str) -> Self {
        Self::Erro(e.into())
    }
}

impl From<Parada> for String {
    fn from(p: Parada) -> Self {
        p.to_string()
    }
}

impl fmt::Display for Parada {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        const CABEM: usize = 7;
        let p = match self {
            Self::Erro(e) => return f.write_str(e),
            Self::Pergunta(p) => p,
        };
        f.write_str(&p.texto)?;
        for (n, o) in (1..).zip(&p.opcoes).take(CABEM) {
            write!(f, "\n  {n}) {}", o.pedido)?;
            if !o.nota.is_empty() {
                write!(f, ": {}", o.nota)?;
            }
        }
        if p.opcoes.len() > CABEM {
            write!(f, "\n  e mais {}", p.opcoes.len() - CABEM)?;
        }
        write!(f, "\n{REPITA}")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Para {
    Frente,
    Costas,
    Cima,
    Baixo,
    Direita,
    Esquerda,
}

impl Para {
    pub fn vetor(self) -> [f64; 3] {
        match self {
            Self::Frente => [0.0, -1.0, 0.0],
            Self::Costas => [0.0, 1.0, 0.0],
            Self::Cima => [0.0, 0.0, 1.0],
            Self::Baixo => [0.0, 0.0, -1.0],
            Self::Direita => [-1.0, 0.0, 0.0],
            Self::Esquerda => [1.0, 0.0, 0.0],
        }
    }

    pub(super) fn da_palavra(p: &str) -> Option<Self> {
        Some(match p {
            "frente" => Self::Frente,
            "costas" => Self::Costas,
            "cima" => Self::Cima,
            "baixo" => Self::Baixo,
            "direita" => Self::Direita,
            "esquerda" => Self::Esquerda,
            _ => return None,
        })
    }

    fn nome(self) -> &'static str {
        match self {
            Self::Frente => "da frente",
            Self::Costas => "das costas",
            Self::Cima => "de cima",
            Self::Baixo => "de baixo",
            Self::Direita => "da direita da figura",
            Self::Esquerda => "da esquerda da figura",
        }
    }
}

/// O que escolhe um pedaço de uma área.
#[derive(Clone, Debug, PartialEq)]
pub enum Filtro {
    Lado(Lado),
    Direcao(Para),
    /// Em mm a partir do chão.
    Altura([f64; 2]),
    /// Uma parte de quatro, três ou duas, contada a partir de um lado da área.
    Fatia(u32, Para),
    Cor(&'static str),
    CorExata([u8; 3]),
    CorEm([f64; 3]),
    /// Em mm.
    Parede([f64; 2]),
    Defeito(Defeito),
}

impl Filtro {
    /// Fala do lugar, e não do que a superfície é.
    pub(super) fn de_lugar(&self) -> bool {
        matches!(
            self,
            Self::Lado(_) | Self::Direcao(_) | Self::Altura(_) | Self::Fatia(..)
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ajuste {
    Crescer {
        mm: f64,
        ate_a_costura: bool,
    },
    Encolher(f64),
    /// Tira o que passa da borda natural da parte.
    Costura,
    Alisar(f64),
    MaiorPedaco,
    Tapar,
}

/// A conta que o pedido quer dizer.
#[derive(Clone, Debug, PartialEq)]
pub enum No {
    Tudo,
    Nome(String),
    Peca(String),
    /// Área guardada em `regioes.json`.
    Regiao(String),
    Parte(u32),
    /// A parte que passa por este ponto.
    Em([f64; 3]),
    Casca([f64; 3]),
    /// Até tantos mm de um ponto, andando pela superfície.
    PertoDoPonto(f64, [f64; 3]),
    /// Até tantos mm em volta de uma área, sem ela.
    PertoDe(f64, Box<No>),
    Filtra(Box<No>, Filtro),
    Soma(Box<No>, Box<No>),
    Tira(Box<No>, Box<No>),
    TiraFiltro(Box<No>, Filtro),
    Cruza(Box<No>, Box<No>),
    Ajusta(Box<No>, Ajuste),
}

impl No {
    /// O mesmo pedido, feito para uma parte só: onde ele fala da figura inteira, como em
    /// "só a metade de cima", passa a falar dela.
    #[must_use]
    pub fn na_parte(self, n: u32) -> Self {
        let em = |a: Box<Self>| Box::new(a.na_parte(n));
        match self {
            Self::Tudo => Self::Parte(n),
            Self::PertoDe(mm, a) => Self::PertoDe(mm, em(a)),
            Self::Filtra(a, f) => Self::Filtra(em(a), f),
            Self::Soma(a, b) => Self::Soma(em(a), em(b)),
            Self::Tira(a, b) => Self::Tira(em(a), em(b)),
            Self::TiraFiltro(a, f) => Self::TiraFiltro(em(a), f),
            Self::Cruza(a, b) => Self::Cruza(em(a), em(b)),
            Self::Ajusta(a, x) => Self::Ajusta(em(a), x),
            outro => outro,
        }
    }

    /// As peças, quando o pedido é o nome de uma ou uma soma delas, e mais nada.
    pub fn so_pecas(&self) -> Option<Vec<&str>> {
        match self {
            Self::Peca(n) => Some(vec![n]),
            Self::Soma(a, b) => Some([a.so_pecas()?, b.so_pecas()?].concat()),
            _ => None,
        }
    }

    /// Se o pedido chama esta peça pelo nome, em qualquer lugar dele.
    pub(crate) fn cita(&self, peca: &str) -> bool {
        match self {
            Self::Peca(n) => n == peca,
            Self::PertoDe(_, a)
            | Self::Filtra(a, _)
            | Self::TiraFiltro(a, _)
            | Self::Ajusta(a, _) => a.cita(peca),
            Self::Soma(a, b) | Self::Tira(a, b) | Self::Cruza(a, b) => a.cita(peca) || b.cita(peca),
            _ => false,
        }
    }

    /// As peças que o pedido chama pelo nome. Quando ele tira ou cruza com uma parte, é a
    /// superfície da parte que diz até onde a área vai, e a peça não conta.
    pub(crate) fn pecas_ditas(&self) -> Vec<&str> {
        match self {
            Self::Peca(n) => vec![n],
            Self::Filtra(a, _) | Self::TiraFiltro(a, _) | Self::Ajusta(a, _) => a.pecas_ditas(),
            Self::Soma(a, b) => [a.pecas_ditas(), b.pecas_ditas()].concat(),
            Self::Tira(a, b) | Self::Cruza(a, b) => match (a.so_pecas(), b.so_pecas()) {
                (Some(a), Some(b)) => [a, b].concat(),
                _ => vec![],
            },
            _ => vec![],
        }
    }

    /// Se o pedido parte da figura inteira, como em "só a metade de cima".
    pub(crate) fn diz_tudo(&self) -> bool {
        match self {
            Self::Tudo => true,
            Self::Filtra(a, _) | Self::TiraFiltro(a, _) | Self::Ajusta(a, _) => a.diz_tudo(),
            Self::Tira(a, _) => a.diz_tudo(),
            Self::Soma(a, b) => a.diz_tudo() || b.diz_tudo(),
            _ => false,
        }
    }
}

/// Número como se escreve em português, sem zeros sobrando.
pub(crate) fn mm(n: f64) -> String {
    format!("{}", (n * 100.0).round() / 100.0).replace('.', ",")
}

fn faixa([a, b]: [f64; 2]) -> String {
    match (a.is_finite() && a > 0.0, b.is_finite()) {
        (true, true) => format!("de {} a {} mm", mm(a), mm(b)),
        (true, false) => format!("acima de {} mm", mm(a)),
        _ => format!("abaixo de {} mm", mm(b)),
    }
}

fn ponto([x, y, z]: [f64; 3]) -> String {
    format!("{x}, {y}, {z}")
}

impl fmt::Display for Filtro {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Lado(l) => write!(f, "a parte à {}", l.nome()),
            Self::Direcao(p) => write!(f, "a face {}", p.nome()),
            Self::Altura(l) => write!(f, "a altura {}", faixa(*l)),
            Self::Fatia(n, p) => {
                let n = ["metade", "terço", "quarto"][*n as usize - 2];
                let artigo = if n == "metade" { "a" } else { "o" };
                write!(f, "{artigo} {n} {}", p.nome())
            }
            Self::Cor(n) => write!(f, "o que é {n}"),
            Self::CorExata([r, g, b]) => write!(f, "a cor #{r:02X}{g:02X}{b:02X}"),
            Self::CorEm(p) => write!(f, "a cor do ponto {}", ponto(*p)),
            Self::Parede(l) => write!(f, "a parede {}", faixa(*l)),
            Self::Defeito(d) => f.write_str(match d {
                Defeito::Furos => "a borda dos furos",
                Defeito::ArestasRuins => "as arestas ruins",
                Defeito::Cruzamentos => "as faces que se cruzam",
                Defeito::CascasSoltas => "as cascas soltas",
            }),
        }
    }
}

impl fmt::Display for No {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        // Um grupo dentro de outra conta ganha parênteses, para não enganar.
        let junto = |n: &Self| match n {
            Self::Soma(..) | Self::Tira(..) | Self::Cruza(..) => format!("({n})"),
            _ => n.to_string(),
        };
        match self {
            Self::Tudo => f.write_str("a figura inteira"),
            Self::Nome(n) => f.write_str(n),
            Self::Peca(n) => write!(f, "a peça {n}"),
            Self::Regiao(n) => write!(f, "a região {n}"),
            Self::Parte(n) => write!(f, "parte {n}"),
            Self::Em(p) => write!(f, "a parte em {}", ponto(*p)),
            Self::Casca(p) => write!(f, "a casca em {}", ponto(*p)),
            Self::PertoDoPonto(d, p) => write!(f, "até {} mm do ponto {}", mm(*d), ponto(*p)),
            Self::PertoDe(d, n) => write!(f, "até {} mm em volta de {n}", mm(*d)),
            Self::Filtra(n, filtro) if **n == Self::Tudo => write!(f, "{filtro}, na figura toda"),
            Self::Filtra(n, filtro) => write!(f, "{n}, só {filtro}"),
            Self::Soma(a, b) => write!(f, "{a} mais {}", junto(b)),
            Self::Tira(a, b) => write!(f, "{a}, sem {}", junto(b)),
            Self::TiraFiltro(a, filtro) => write!(f, "{a}, sem {filtro}"),
            Self::Cruza(a, b) => write!(f, "o que {} e {} têm em comum", junto(a), junto(b)),
            Self::Ajusta(n, a) => match a {
                Ajuste::Crescer {
                    mm: d,
                    ate_a_costura,
                } => {
                    let ate = if *ate_a_costura {
                        " até a costura"
                    } else {
                        ""
                    };
                    write!(f, "{n}, mais {} mm em volta{ate}", mm(*d))
                }
                Ajuste::Encolher(d) => write!(f, "{n}, menos {} mm na borda", mm(*d)),
                Ajuste::Costura => write!(f, "{n}, sem o que passa da costura"),
                Ajuste::Alisar(d) => write!(f, "{n}, com a borda alisada em {} mm", mm(*d)),
                Ajuste::MaiorPedaco => write!(f, "{n}, só o maior pedaço"),
                Ajuste::Tapar => write!(f, "{n}, com os buracos tapados"),
            },
        }
    }
}
