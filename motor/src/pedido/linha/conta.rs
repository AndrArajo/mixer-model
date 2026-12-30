//! Conta simples num valor, como `parede_min + 0.4`: números, nomes de medidas, `+ - * /` e
//! parênteses.

use super::{
    condicao::{CAMPOS, Campo},
    letras::{Fila, Tipo},
};
use crate::frase::limpo;
use std::fmt;

/// Qual das muitas medidas de uma área: a parede não é igual em todo lugar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Qual {
    Tipica,
    Menor,
    Maior,
    Media,
}

const QUAIS: [(&str, Qual); 4] = [
    ("típica", Qual::Tipica),
    ("menor", Qual::Menor),
    ("maior", Qual::Maior),
    ("média", Qual::Media),
];

/// Uma medida lida em outra área: `menor parede de "braço direito"`.
#[derive(Clone, Debug, PartialEq)]
pub struct De {
    /// Sem dizer, é a típica.
    pub qual: Option<Qual>,
    pub campo: &'static Campo,
    pub area: String,
}

impl De {
    fn qual(t: &str) -> Option<Qual> {
        QUAIS.iter().find(|q| limpo(q.0) == limpo(t)).map(|q| q.1)
    }

    /// Quantas palavras vêm antes do `de "ÁREA"`, se é uma medida que vem.
    fn vem(f: &Fila) -> Option<usize> {
        let tem = |k: usize| {
            let texto = matches!(f.letra(k + 1).map(|l| &l.tipo), Some(Tipo::Texto(_)));
            texto && (0..=k).all(|i| f.e_palavra(i)) && limpo(f.escrito(k)) == "de"
        };
        [1, 2].into_iter().find(|&k| tem(k))
    }

    fn ler(f: &mut Fila, palavras: usize) -> Result<Self, String> {
        let (a, b) = (f.escrito(0), f.escrito(1));
        let (qual, campo) = match (palavras, Self::qual(a), Self::qual(b)) {
            (1, ..) => (None, a),
            (_, Some(q), _) => (Some(q), b),
            (_, _, Some(q)) => (Some(q), a),
            _ => {
                return Err(format!(
                    "não entendi {a} {b}: use menor, maior, média ou típica"
                ));
            }
        };
        let campo = Campo::ler(campo, &CAMPOS)?;
        if campo.texto || campo.nome == "parte" {
            return Err(format!("{} não é uma medida", campo.nome));
        }
        if qual.is_some() && campo.nome != "parede" {
            return Err(format!(
                "{} de uma área é uma medida só: tire o {a}",
                campo.nome
            ));
        }
        f.i += palavras + 1;
        let area = f.aspas().unwrap_or_default();
        if area.trim().is_empty() {
            return Err(format!("{} de qual área?", campo.nome));
        }
        Ok(Self { qual, campo, area })
    }
}

impl fmt::Display for De {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if let Some((n, _)) = QUAIS.iter().find(|q| Some(q.1) == self.qual) {
            write!(f, "{n} ")?;
        }
        write!(f, "{} de {}", self.campo.nome, serde_json::json!(self.area))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Conta {
    Numero(f64),
    /// Um número do perfil ou uma medida anotada no trabalho.
    Nome(String),
    /// Uma medida de outra área.
    De(De),
    Menos(Box<Conta>),
    Dois(Box<Conta>, char, Box<Conta>),
}

impl Conta {
    /// O texto inteiro tem de ser a conta.
    pub fn ler(texto: &str) -> Result<Self, String> {
        let mut f = Fila::nova(texto)?;
        let c = Self::da_fila(&mut f)?;
        f.come("mm");
        if f.acabou() {
            Ok(c)
        } else {
            Err(format!("sobrou {} na conta", f.aqui()))
        }
    }

    pub(crate) fn da_fila(f: &mut Fila) -> Result<Self, String> {
        Self::seguidas(f, &["+", "-"], |f| {
            Self::seguidas(f, &["*", "/"], Self::uma)
        })
    }

    fn seguidas(
        f: &mut Fila,
        sinais: &[&str],
        lado: impl Fn(&mut Fila) -> Result<Self, String>,
    ) -> Result<Self, String> {
        let mut c = lado(f)?;
        while let Some(s) = sinais.iter().find(|s| f.e_sinal(0, s)) {
            f.i += 1;
            let s = s.chars().next().unwrap_or('+');
            c = Self::Dois(Box::new(c), s, Box::new(lado(f)?));
        }
        Ok(c)
    }

    fn uma(f: &mut Fila) -> Result<Self, String> {
        if f.sinal("-") {
            return Ok(Self::Menos(Box::new(Self::uma(f)?)));
        }
        if f.sinal("(") {
            let c = Self::da_fila(f)?;
            f.exige(")", "para fechar a conta")?;
            return Ok(c);
        }
        if let Some(k) = De::vem(f) {
            return De::ler(f, k).map(Self::De);
        }
        if let Some(t) = f.aspas() {
            return Ok(Self::Nome(t));
        }
        if f.e_palavra(0) {
            let p = f.escrito(0);
            f.i += 1;
            // `folga(deslizante)` é um nome só: a folga daquele encaixe.
            if limpo(p) == "folga" && f.e_sinal(0, "(") && f.e_palavra(1) && f.e_sinal(2, ")") {
                let nome = format!("folga({})", f.escrito(1));
                f.i += 3;
                return Ok(Self::Nome(nome));
            }
            // `0.4mm` é 0.4: conta de impressão é sempre em mm.
            let n = p.strip_suffix("mm").and_then(|n| n.parse::<f64>().ok());
            if n.is_none() && p.contains(['-', '/']) {
                return Err(format!("em {p}, ponha espaço em volta do sinal da conta"));
            }
            return Ok(n.map_or_else(|| Self::Nome(p.into()), Self::Numero));
        }
        let n = f.numero()?;
        // No fim da conta, quem confere a unidade é quem a pediu.
        let segue = ["+", "-", "*", "/", ")"].iter().any(|s| f.e_sinal(1, s));
        if segue {
            f.come("mm");
        }
        Ok(Self::Numero(n))
    }

    /// Se o que vem é a medida de outra área, e não uma palavra solta.
    pub(super) fn vem_medida(f: &Fila) -> bool {
        De::vem(f).is_some()
    }

    /// As medidas de outras áreas que ela usa.
    pub fn medidas(&self, l: &mut Vec<De>) {
        match self {
            Self::De(d) => l.push(d.clone()),
            Self::Menos(c) => c.medidas(l),
            Self::Dois(a, _, b) => {
                a.medidas(l);
                b.medidas(l);
            }
            Self::Numero(_) | Self::Nome(_) => {}
        }
    }

    /// Se é conta de verdade, e não um número ou um nome sozinho.
    pub fn tem_sinal(&self) -> bool {
        !matches!(self, Self::Numero(_) | Self::Nome(_))
    }

    /// Faz a conta. `de` diz quanto vale cada nome.
    pub fn valor(&self, de: &dyn Fn(&str) -> Result<f64, String>) -> Result<f64, String> {
        let v = match self {
            Self::Numero(n) => *n,
            Self::Nome(n) => de(n)?,
            Self::De(d) => de(&d.to_string())?,
            Self::Menos(c) => -c.valor(de)?,
            Self::Dois(a, s, b) => {
                let (a, b) = (a.valor(de)?, b.valor(de)?);
                match s {
                    '+' => a + b,
                    '-' => a - b,
                    '*' => a * b,
                    _ => a / b,
                }
            }
        };
        if !v.is_finite() {
            return Err(format!("a conta {self} não dá um número"));
        }
        // 0.8 + 0.4 é 1.2, e não 1.2000000000000002.
        Ok((v * 1e9).round() / 1e9)
    }

    fn forca(&self) -> u8 {
        match self {
            Self::Dois(_, '+' | '-', _) => 0,
            Self::Dois(..) => 1,
            _ => 2,
        }
    }
}

impl fmt::Display for Conta {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let com = |c: &Self, forca: u8| {
            if c.forca() < forca {
                format!("({c})")
            } else {
                c.to_string()
            }
        };
        match self {
            Self::Numero(n) => write!(f, "{n}"),
            Self::Nome(n) => {
                let so = Fila::nova(n).is_ok_and(|q| {
                    matches!(q.letra(0), Some(x) if x.tipo == Tipo::Palavra && x.ate == n.len())
                });
                let so = so || n.starts_with("folga(");
                let so = so && matches!(Self::ler(n), Ok(Self::Nome(m)) if m == *n);
                if so {
                    f.write_str(n)
                } else {
                    write!(f, "{}", serde_json::json!(n))
                }
            }
            Self::De(d) => write!(f, "{d}"),
            Self::Menos(c) => write!(f, "-{}", com(c, 2)),
            // `a - (b - c)` não é `a - b - c`.
            Self::Dois(a, s, b) => {
                write!(
                    f,
                    "{} {s} {}",
                    com(a, self.forca()),
                    com(b, self.forca() + 1)
                )
            }
        }
    }
}
