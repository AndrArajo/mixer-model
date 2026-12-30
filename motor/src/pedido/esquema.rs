//! Confere um JSON contra o esquema publicado pelo contrato e explica o esquema
//! em português. O manual e os limites saem do mesmo lugar, então não divergem.

use crate::camadas::perto;
use serde_json::{Map, Value};

/// Diz o primeiro valor que o esquema não aceita.
pub fn conferir(valor: &Value, esquema: &Value) -> Result<(), String> {
    no(valor, esquema, esquema, "")
}

pub(crate) fn seguir<'a>(e: &'a Value, raiz: &'a Value) -> &'a Value {
    let alvo = e["$ref"].as_str().and_then(|r| r.strip_prefix('#'));
    alvo.and_then(|p| raiz.pointer(p)).unwrap_or(e)
}

pub(crate) fn opcoes(e: &Value) -> Option<&Vec<Value>> {
    e["anyOf"].as_array().or_else(|| e["oneOf"].as_array())
}

/// Confere só um pedaço, dentro do esquema inteiro.
pub(crate) fn no(v: &Value, e: &Value, raiz: &Value, onde: &str) -> Result<(), String> {
    let e = seguir(e, raiz);
    let nome = if onde.is_empty() { "o pedido" } else { onde };
    if let Some(l) = opcoes(e) {
        let mut erros = Vec::new();
        for o in l {
            match no(v, o, raiz, onde) {
                Ok(()) => return Ok(()),
                Err(m) if !erros.contains(&m) => erros.push(m),
                Err(_) => {}
            }
        }
        return Err(erros.join(", ou "));
    }
    let certo = |t: &str| match t {
        "object" => v.is_object(),
        "array" => v.is_array(),
        "string" => v.is_string(),
        "boolean" => v.is_boolean(),
        "integer" => v.is_i64() || v.is_u64(),
        "number" => v.is_number(),
        "null" => v.is_null(),
        _ => false,
    };
    let tipos = tipos(e);
    if !tipos.is_empty() && !tipos.iter().any(|t| certo(t)) {
        let quer: Vec<&str> = tipos.iter().map(|t| em_portugues(t)).collect();
        return Err(format!("{nome} precisa ser {}", quer.join(" ou ")));
    }
    let fixos = e["enum"].as_array().cloned();
    if let Some(l) = fixos.or_else(|| e.get("const").map(|c| vec![c.clone()]))
        && !l.contains(v)
    {
        let l: Vec<String> = l.iter().map(Value::to_string).collect();
        return Err(format!("{nome} só aceita {}", l.join(", ")));
    }
    if let Some(n) = v.as_f64() {
        let baixo = e["minimum"].as_f64().is_some_and(|m| n < m)
            || e["exclusiveMinimum"].as_f64().is_some_and(|m| n <= m);
        if baixo || e["maximum"].as_f64().is_some_and(|m| n > m) {
            return Err(format!("{nome} = {n} está fora do limite: {}", faixa(e)));
        }
    }
    if let Some(l) = v.as_array() {
        let n = l.len() as u64;
        let (min, max) = (e["minItems"].as_u64(), e["maxItems"].as_u64());
        if min.is_some_and(|m| n < m) || max.is_some_and(|m| n > m) {
            return Err(format!(
                "{nome} precisa ter {}, veio {n}",
                quantos(min, max)
            ));
        }
        for (i, x) in l.iter().enumerate() {
            no(x, &e["items"], raiz, &format!("{nome}[{i}]"))?;
        }
    }
    if let Some(o) = v.as_object() {
        objeto(o, e, raiz, onde)?;
    }
    Ok(())
}

fn objeto(o: &Map<String, Value>, e: &Value, raiz: &Value, onde: &str) -> Result<(), String> {
    let vazio = Map::new();
    let campos = e["properties"].as_object().unwrap_or(&vazio);
    let caminho = |k: &str| match onde {
        "" => k.to_owned(),
        _ => format!("{onde}.{k}"),
    };
    for k in e["required"].as_array().into_iter().flatten() {
        let k = k.as_str().unwrap_or_default();
        if !o.contains_key(k) {
            // A primeira frase do que ele é: só o nome não diz o que escrever.
            let diz = campos.get(k).and_then(|c| c["description"].as_str());
            let diz = diz
                .and_then(|d| d.split(['.', '\n']).next())
                .unwrap_or_default();
            let diz = match diz.is_empty() {
                true => String::new(),
                false => format!(" ({})", diz.to_lowercase()),
            };
            return Err(format!("falta {}{diz}", caminho(k)));
        }
    }
    for (k, v) in o {
        match campos.get(k) {
            Some(c) => no(v, c, raiz, &caminho(k))?,
            None if e["additionalProperties"] == false => {
                let l: Vec<&str> = campos.keys().map(String::as_str).collect();
                let dica = perto(k, l.iter().copied());
                let dica = dica.map_or(String::new(), |x| format!(" Quis dizer {x}?"));
                return Err(format!(
                    "não conheço {}.{dica} Aceito: {}",
                    caminho(k),
                    l.join(", ")
                ));
            }
            None => {}
        }
    }
    Ok(())
}

fn tipos(e: &Value) -> Vec<&str> {
    match &e["type"] {
        Value::String(t) => vec![t],
        Value::Array(l) => l.iter().filter_map(Value::as_str).collect(),
        _ => vec![],
    }
}

fn em_portugues(tipo: &str) -> &str {
    match tipo {
        "object" => "um grupo de campos",
        "array" => "uma lista",
        "string" => "um texto",
        "boolean" => "true ou false",
        "integer" => "um número inteiro",
        "number" => "um número",
        _ => "vazio",
    }
}

fn quantos(min: Option<u64>, max: Option<u64>) -> String {
    match (min, max) {
        (Some(a), Some(b)) if a == b => format!("{a} itens"),
        (Some(a), Some(b)) => format!("de {a} a {b} itens"),
        (Some(a), None) => format!("pelo menos {a} item(ns)"),
        (_, b) => format!("até {} itens", b.unwrap_or_default()),
    }
}

fn faixa(e: &Value) -> String {
    let n = |k: &str| e[k].as_f64();
    let acima = n("exclusiveMinimum").map(|m| format!("maior que {m}"));
    match (
        acima.or(n("minimum").map(|m| format!("de {m}"))),
        n("maximum"),
    ) {
        (Some(a), Some(b)) => format!("{a} até {b}"),
        (Some(a), None) => format!("{a} em diante").replace("de ", "a partir de "),
        (None, Some(b)) => format!("até {b}"),
        (None, None) => String::new(),
    }
}

/// O que o valor pode ser, numa linha curta.
fn forma(e: &Value, raiz: &Value) -> String {
    let e = seguir(e, raiz);
    if let Some(l) = opcoes(e) {
        // "null" é só o jeito do esquema dizer que o campo é opcional.
        let l = l.iter().filter(|o| o["type"] != "null");
        let l: Vec<String> = l.map(|o| forma(o, raiz)).collect();
        return l.join(", ou ");
    }
    if let Some(l) = e["enum"].as_array() {
        let l: Vec<String> = l.iter().map(Value::to_string).collect();
        return l.join(" | ");
    }
    if let Some(c) = e.get("const") {
        return c.to_string();
    }
    let t = tipos(e).into_iter().find(|t| *t != "null").unwrap_or("");
    match t {
        "array" => {
            let itens = quantos(e["minItems"].as_u64(), e["maxItems"].as_u64());
            format!("lista com {itens}: {}", forma(&e["items"], raiz))
        }
        "object" => {
            let campos = e["properties"].as_object().into_iter().flatten();
            let l: Vec<String> = campos
                .map(|(k, c)| match c.get("const") {
                    Some(c) => format!("{k}: {c}"),
                    None => k.clone(),
                })
                .collect();
            format!("{{{}}}", l.join(", "))
        }
        "" => "qualquer valor".into(),
        _ => [em_portugues(t).to_owned(), faixa(e)]
            .join(" ")
            .trim()
            .into(),
    }
}

/// Uma linha por parâmetro: nome, o que aceita, limite e para que serve.
pub fn explicar(esquema: &Value) -> Vec<String> {
    let obrigatorios = esquema["required"].as_array().cloned().unwrap_or_default();
    let campos = esquema["properties"].as_object().into_iter().flatten();
    campos
        .map(|(k, c)| {
            let texto = c["description"].as_str().unwrap_or_default();
            let falta = if obrigatorios.iter().any(|o| o == k) {
                "obrigatório"
            } else {
                "opcional"
            };
            let texto = texto.replace('\n', " ");
            let unidade = c["unidade"]
                .as_str()
                .map_or(String::new(), |u| format!(" {u}"));
            format!("{k} ({falta}): {}{unidade}. {texto}", forma(c, esquema))
                .trim_end()
                .to_owned()
        })
        .collect()
}
