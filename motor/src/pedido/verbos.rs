//! Os pedidos simples, o nível de cima: "engrossar o indicador até 1,6 mm". Cada um tem um
//! esquema, como as operações, e vira um plano delas. O que faltar vem do perfil e é dito na
//! resposta. Os do motor estão em `simples.rs`, `parecidos.rs`,
//! `de_pecas.rs` e `por_formula.rs`.

pub use super::simples::{
    Alisar, Consertar, Em, Encaixar, Engrossar, Mover, Prende, Preparo, Reto, Separar, Unir,
};

pub use super::de_pecas::{Deitar, Ligar, Passar};
pub use super::parecidos::{Aumentar, Como, Igualar, IrPara};
pub use super::por_formula::{Construir, Contornar, Esculpir, Trocar};

use super::contrato::Uso;
use crate::{
    Cena, consertar::Quais, esquema, formula::apelidos::Ditos, guia::Guia, plugin::Plugin,
};
use glam::DVec3;
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use std::{path::PathBuf, sync::Arc};

/// O campo que escolhe outro jeito de fazer o pedido.
pub const COM: &str = "com";

/// O manual de um pedido simples.
#[derive(Clone, Debug, PartialEq)]
pub struct Verbo {
    pub nome: String,
    pub descricao: String,
    pub serve_para: Vec<String>,
    /// Esquema JSON dos campos, com a unidade e os limites de cada um.
    pub parametros: Arc<Value>,
    /// O jeito de escrever, depois do nome do trabalho.
    pub exemplo: String,
}

impl Verbo {
    pub fn manual(&self) -> String {
        let mut l = vec![format!("{}: {}", self.nome, self.descricao)];
        l.extend(esquema::explicar(&self.parametros));
        l.push(format!("exemplo: pedir NOME {}", self.exemplo));
        l.join("\n")
    }

    /// Troca texto por número, lista ou sim e não, como o esquema pede, e confere tudo.
    pub fn conferir(&self, campos: &Value) -> Result<Value, String> {
        let o = campos.as_object().ok_or("o pedido é um grupo de campos")?;
        let mut certo = Map::new();
        for (k, v) in o {
            let e = &self.parametros["properties"][k];
            let v = match v {
                Value::String(t) => arrumar(k, t, e)?,
                v => v.clone(),
            };
            certo.insert(k.clone(), v);
        }
        let mut v = Value::Object(certo);
        let ditos = Ditos::trocar(&self.nome, &mut v);
        let ditos = ditos.map_err(|e| format!("{}: {e}", self.nome))?;
        esquema::conferir(&v, &self.parametros).map_err(|e| {
            let e = ditos.no_erro(e);
            match e.contains(esquema::EXEMPLO) {
                true => format!("{}: {e}", self.nome),
                false => esquema::dar_exemplo(&format!("{}: {e}", self.nome), &self.exemplo),
            }
        })?;
        Ok(v)
    }
}

/// `1,6`, `1.6mm` e `1.6 mm` são 1,6. Unidade diferente da do campo é recusada: ninguém
/// adivinha se 2 cm era mesmo 2 cm.
pub(super) fn arrumar(campo: &str, t: &str, e: &Value) -> Result<Value, String> {
    let quer = |t: &str| match &e["type"] {
        Value::String(x) => x == t,
        Value::Array(l) => l.iter().any(|x| x == t),
        _ => false,
    };
    let limpo = t.trim();
    if quer("number") || quer("integer") {
        let fim = limpo.find(|c: char| !(c.is_ascii_digit() || ".,+-".contains(c)));
        let (numero, unidade) = limpo.split_at(fim.unwrap_or(limpo.len()));
        let certa = e["unidade"].as_str().unwrap_or_default();
        let unidade = unidade.trim();
        if !unidade.is_empty() && !unidade.eq_ignore_ascii_case(certa) && !numero.is_empty() {
            return Err(match certa {
                "" => format!("{campo} é um número sem unidade, e veio {t}"),
                c => format!("{campo} é em {c}, e veio {t}"),
            });
        }
        let n = numero.replace(',', ".");
        let erro = || format!("{campo} precisa ser um número, e veio {t}");
        if quer("integer")
            && let Ok(n) = n.parse::<i64>()
        {
            return Ok(json!(n));
        }
        let n = n.parse::<f64>().ok().filter(|n| n.is_finite());
        return Ok(json!(n.ok_or_else(erro)?));
    }
    if quer("boolean") {
        return match limpo.to_lowercase().as_str() {
            "sim" | "true" => Ok(json!(true)),
            "não" | "nao" | "false" => Ok(json!(false)),
            _ => Err(format!("{campo} é sim ou não, e veio {t}")),
        };
    }
    if quer("array") {
        let l = limpo.split(',').map(str::trim).filter(|p| !p.is_empty());
        return Ok(json!(l.collect::<Vec<_>>()));
    }
    Ok(json!(t))
}

/// Por que não deu, e o que fazer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recusa {
    pub motivo: String,
    pub saidas: Vec<String>,
}

impl From<String> for Recusa {
    fn from(motivo: String) -> Self {
        Self {
            motivo,
            saidas: vec![],
        }
    }
}

impl From<&str> for Recusa {
    fn from(motivo: &str) -> Self {
        motivo.to_owned().into()
    }
}

/// A figura e os números que valem para o pedido.
pub struct Mesa<'a> {
    pub cena: &'a Cena,
    /// A mesma, com as peças no lugar.
    pub posta: &'a Cena,
    pub guia: &'a Guia,
    pub uso: &'a Uso,
    /// O arquivo de uma versão do trabalho.
    pub versao: &'a dyn Fn(&str) -> Result<PathBuf, String>,
}

/// As duas peças de um encaixe que o pedido fez, para conferir a montagem.
#[derive(Clone, Debug, PartialEq)]
pub struct Par {
    pub pecas: [String; 2],
    /// Para onde a segunda sai.
    pub eixo: DVec3,
    /// O tipo de encaixe entre as faces.
    pub tipo: String,
    /// O vão pedido entre elas.
    pub vao_mm: f64,
    /// O que os furos tiram, menos o que os pinos põem.
    pub tirado_mm3: f64,
    /// As faces do encontro nasceram agora, do corte. As de `encaixar` já existiam.
    pub cortado: bool,
}

/// O que o pedido virou.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Montado {
    pub plano: Option<Value>,
    /// Depois do plano, consertar isto.
    pub conserta: Option<Quais>,
    pub par: Option<Par>,
    /// Cada valor que valeu e de onde ele veio.
    pub valores: Vec<String>,
    /// O pedido não disse a área: mostrar onde dá para cortar.
    pub propor: bool,
}

/// Um pedido simples do motor. Os campos dele são os do JSON.
pub trait Simples: DeserializeOwned + JsonSchema + 'static {
    const NOME: &'static str;
    const DESCRICAO: &'static str;
    const SERVE_PARA: &'static [&'static str];
    const EXEMPLO: &'static str;

    fn montar(&self, m: &Mesa) -> Result<Montado, Recusa>;

    /// O mesmo pedido com menos força, do mais forte ao mais fraco: é por aqui que se acha
    /// até onde dá. Cada um traz só os campos que mudam.
    fn menores(&self, _uso: &Uso) -> Vec<Value> {
        vec![]
    }
}

type Montar = Box<dyn Fn(&Mesa) -> Result<Montado, Recusa>>;
type Menores = Box<dyn Fn(&Uso) -> Vec<Value>>;

/// O que se faz com um pedido já conferido.
pub(super) struct Pronto {
    pub montar: Montar,
    pub menores: Menores,
}

pub(super) type Preparar = fn(&Value) -> Result<Pronto, String>;

pub(super) fn verbo<S: Simples>() -> (Verbo, Preparar) {
    let mut parametros = schemars::schema_for!(S).to_value();
    parametros["properties"][COM] = json!({
        "type": "string",
        "description": "O plug-in que faz este pedido, no lugar do motor.",
    });
    let v = Verbo {
        nome: S::NOME.into(),
        descricao: S::DESCRICAO.into(),
        serve_para: S::SERVE_PARA.iter().map(|t| (*t).into()).collect(),
        parametros: Arc::new(parametros),
        exemplo: S::EXEMPLO.into(),
    };
    let preparar: Preparar = |v| {
        let s = || serde_json::from_value::<S>(v.clone()).map_err(|e| e.to_string());
        let (a, b) = (s()?, s()?);
        Ok(Pronto {
            montar: Box::new(move |m| a.montar(m)),
            menores: Box::new(move |u| b.menores(u)),
        })
    };
    (v, preparar)
}

/// O pedido que um plug-in acrescenta: os campos dele e a área, que nenhum pedido dispensa.
pub(super) fn de_fora(p: &Plugin) -> Verbo {
    let f = &p.ficha;
    let mut e = f.parametros.clone();
    if !e.is_object() {
        e = json!({"type": "object", "additionalProperties": false});
    }
    if !e["properties"].is_object() {
        e["properties"] = json!({});
    }
    let area = "A área: palavras, nome, \"tudo\" ou centro e raio.";
    e["properties"]["em"] =
        json!({"anyOf": [{"type": "string"}, {"type": "object"}], "description": area});
    e["properties"]["peca"] = json!({"type": "string", "description": "Só nesta peça."});
    let mut falta = e["required"].as_array().cloned().unwrap_or_default();
    falta.push(json!("em"));
    e["required"] = json!(falta);
    Verbo {
        nome: p.composto(),
        descricao: f.descricao.clone(),
        serve_para: f.serve_para.clone(),
        parametros: Arc::new(e),
        exemplo: format!("{} \"ÁREA\"", p.composto()),
    }
}

/// Os pedidos do motor, na ordem em que o manual os mostra.
pub(super) fn da_casa() -> Vec<(Verbo, Preparar)> {
    vec![
        verbo::<Consertar>(),
        verbo::<Separar>(),
        verbo::<Unir>(),
        verbo::<Engrossar>(),
        verbo::<Alisar>(),
        verbo::<Mover>(),
        verbo::<Encaixar>(),
        verbo::<Preparo>(),
        verbo::<Igualar>(),
        verbo::<Aumentar>(),
        verbo::<IrPara>(),
        verbo::<Como>(),
        verbo::<Passar>(),
        verbo::<Ligar>(),
        verbo::<Deitar>(),
        verbo::<Construir>(),
        verbo::<Trocar>(),
        verbo::<Esculpir>(),
        verbo::<Contornar>(),
    ]
}
