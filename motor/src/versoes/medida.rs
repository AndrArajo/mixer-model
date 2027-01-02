//! Medida com origem: de onde veio o número e se alguém confirmou.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
// `calculada` só o motor escreve: o erro não a oferece.
#[schemars(extend("quais" = r#""medida", "foto", "pesquisa" ou "estimada""#))]
pub enum Fonte {
    /// Você mediu, com paquímetro ou régua.
    Medida,
    Foto,
    Pesquisa,
    Estimada,
    /// O motor calculou na própria figura.
    Calculada,
}

impl Fonte {
    pub fn ler(nome: &str) -> Result<Self, String> {
        serde_json::from_value(nome.into()).map_err(|_| {
            "a origem é medida, foto, pesquisa, estimada ou calculada (só pelo motor)".into()
        })
    }

    pub fn em_texto(self) -> &'static str {
        match self {
            Self::Medida => "você mediu",
            Self::Foto => "tirada de foto",
            Self::Pesquisa => "achada em pesquisa",
            Self::Estimada => "estimada",
            Self::Calculada => "calculada pelo motor",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Medida {
    pub valor_mm: f64,
    pub fonte: Fonte,
    pub confirmada: bool,
    /// Uma peça precisa entrar em outra: errar aqui perde a impressão.
    pub encaixe: bool,
    pub nota: String,
    pub em: String,
}

/// Medidas de um trabalho, por nome.
pub type Medidas = BTreeMap<String, Medida>;

/// As de encaixe que ninguém confirmou. Com alguma, não se exporta.
pub fn sem_confirmar(m: &Medidas) -> Vec<String> {
    m.iter()
        .filter(|(_, m)| m.encaixe && !m.confirmada)
        .map(|(n, m)| format!("{n} = {} mm ({})", m.valor_mm, m.fonte.em_texto()))
        .collect()
}
