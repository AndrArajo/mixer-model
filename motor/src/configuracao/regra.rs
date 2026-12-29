//! As regras de impressão: uma medida, um limite, uma força e, se for o caso, uma área. As de
//! fábrica estão em `motor/padroes/regras.json`; a conta de cada medida fica em `medir::regras`.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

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

/// Um programa de fora que olha a figura inteira, como em `regras.json`: só o nome, ou o nome
/// com os parâmetros dele.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Examinador {
    pub nome: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parametros: Option<Value>,
}

impl Examinador {
    pub fn ler(v: &Value) -> Result<Self, String> {
        let erro =
            || "cada um é o nome do plug-in ou {\"nome\": ..., \"parametros\": {...}}".to_owned();
        let (nome, parametros) = match v {
            Value::String(n) => (n.as_str(), None),
            Value::Object(o) => {
                if o.keys().any(|k| k != "nome" && k != "parametros") {
                    return Err(erro());
                }
                let p = o.get("parametros");
                if p.is_some_and(|p| !p.is_object()) {
                    return Err(erro());
                }
                (
                    o.get("nome").and_then(Value::as_str).unwrap_or(""),
                    p.cloned(),
                )
            }
            _ => return Err(erro()),
        };
        if nome.trim().is_empty() {
            return Err(erro());
        }
        Ok(Self {
            nome: nome.into(),
            parametros,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Forca {
    /// Fora do limite, a peça não sai.
    Impede,
    Avisa,
    Desligada,
}
