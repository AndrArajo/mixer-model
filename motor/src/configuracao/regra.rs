//! As regras de impressão: uma medida, um limite, uma força e, se for o caso, uma área. As de
//! fábrica estão em `motor/padroes/regras.json`; a conta de cada medida fica em `medir::regras`.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Regra {
    /// O que se mede. A lista está em `medir::regras::MEDIDAS`.
    pub medida: String,
    pub forca: Forca,
    pub limite: f64,
    /// Só nesta área, com as palavras de sempre: `pontas da capa`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
    /// Só nestas peças, pelo nome inteiro ou pelo fim dele.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pecas: Vec<String>,
    /// O que dizer a quem lê, no lugar do nome da regra.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub diz: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Forca {
    /// Fora do limite, a peça não sai.
    Impede,
    Avisa,
    Desligada,
}
