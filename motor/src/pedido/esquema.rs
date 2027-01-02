//! Confere um JSON contra o esquema publicado pelo contrato e explica o esquema
//! em português. O manual e os limites saem do mesmo lugar, então não divergem.

use crate::camadas::perto;
use serde_json::{Map, Value};

/// Com que o exemplo começa, dentro de um erro.
pub(crate) const EXEMPLO: &str = "Exemplo: ";

/// O erro com o exemplo dele. O que já acaba em pergunta não ganha outro ponto.
pub(crate) fn dar_exemplo(erro: &str, exemplo: &str) -> String {
    let ponto = if erro.ends_with(['?', '.', '!']) {
        ""
    } else {
        "."
    };
    format!("{erro}{ponto} {EXEMPLO}{exemplo}")
}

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
    com_exemplo(uma_so(v, e, raiz, onde), e)
}

/// O erro ganha o exemplo que o esquema traz, se outro de dentro ainda não o deu.
fn com_exemplo(r: Result<(), String>, e: &Value) -> Result<(), String> {
    r.map_err(|m| match e["exemplo"].as_str() {
        Some(x) if !m.contains(EXEMPLO) => dar_exemplo(&m, x),
        _ => m,
    })
}

/// Um valor contra um pedaço que já não é referência.
fn uma_so(v: &Value, e: &Value, raiz: &Value, onde: &str) -> Result<(), String> {
    let nome = if onde.is_empty() { "o pedido" } else { onde };
    if opcoes(e).is_some() {
        let mut l = Vec::new();
        abrir(e, raiz, &mut l);
        if l.iter().any(|o| no(v, o, raiz, onde).is_ok()) {
            return Ok(());
        }
        return Err(nenhuma(v, (e, &l), raiz, onde));
    }
    if !tipo_certo(v, e) {
        return Err(format!("{nome} precisa ser {}", ou(&o_que_quer(e, false))));
    }
    let fixos = e["enum"].as_array().cloned();
    if let Some(l) = fixos.or_else(|| e.get("const").map(|c| vec![c.clone()]))
        && !l.contains(v)
    {
        return Err(so_aceita(nome, v, e, &l));
    }
    if let Some(n) = v.as_f64() {
        if let Some(m) = teto(e).filter(|m| n > *m) {
            return Err(format!("{nome} = {n} está fora do limite: até {m}"));
        }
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

/// Os outros nomes que os campos aceitam, cada um com o campo em que vira.
fn apelidos(e: &Value) -> impl Iterator<Item = (&str, &str)> {
    let l = e["apelidos"].as_array().into_iter().flatten();
    l.filter_map(|a| Some((a[0].as_str()?, a[1].as_str()?)))
}

/// `repetir (ou vezes)`: o campo, escrito como `dito`, com os outros nomes dele.
fn com_apelidos(dito: &str, campo: &str, e: &Value) -> String {
    let l: Vec<&str> = apelidos(e).filter(|a| a.1 == campo).map(|a| a.0).collect();
    if l.is_empty() {
        return dito.into();
    }
    let l = l.join(", ");
    let lista = e["apelidos"].as_array().into_iter().flatten();
    let nota = lista.filter(|a| a[1] == campo).find_map(|a| a[2].as_str());
    let nota = nota.map_or(String::new(), |n| format!(", {n}"));
    format!("{dito} (ou {l}{nota})")
}

/// Os outros nomes em cada forma dos passos de uma fórmula: `cone: diametro_topo (ou topo)`.
fn das_formas(e: &Value, raiz: &Value) -> Option<String> {
    let passo = seguir(&seguir(e, raiz)["items"], raiz);
    apelidos(passo).next()?;
    let mut l = Vec::new();
    abrir(&passo["properties"]["forma"], raiz, &mut l);
    let diz = l.iter().filter_map(|f| {
        let mut campos: Vec<&str> = apelidos(f).map(|a| a.1).collect();
        campos.dedup();
        let campos: Vec<String> = campos.iter().map(|c| com_apelidos(c, c, f)).collect();
        let tipo = f["properties"]["tipo"]["const"].as_str()?;
        (!campos.is_empty()).then(|| format!("{tipo}: {}", campos.join(", ")))
    });
    Some(diz.collect::<Vec<_>>().join("; "))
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
            return Err(format!("falta {}{diz}", com_apelidos(&caminho(k), k, e)));
        }
    }
    for (k, v) in o {
        match campos.get(k) {
            Some(c) => no(v, c, raiz, &caminho(k))?,
            None if e["additionalProperties"] == false => {
                // Quem já disse um campo não o errou ao escrever este.
                let livres = campos.keys().map(String::as_str);
                let livres = livres.chain(apelidos(e).map(|a| a.0));
                let dica = perto(k, livres.filter(|c| !o.contains_key(*c)));
                let l: Vec<String> = campos.keys().map(|c| com_apelidos(c, c, e)).collect();
                let dica = dica.map_or(String::new(), |x| format!(" Quis dizer {x}?"));
                return Err(format!(
                    "não conheço {}.{dica} Aceito: {}",
                    caminho(k),
                    l.join(", ")
                ));
            }
            // Um nome qualquer, como o de uma medida: o que vai dentro também se confere.
            None if e["additionalProperties"].is_object() => {
                no(v, &e["additionalProperties"], raiz, &caminho(k))?;
            }
            None => {}
        }
    }
    Ok(())
}

/// As opções de uma união, com as de dentro de outra união na mesma lista.
fn abrir<'a>(e: &'a Value, raiz: &'a Value, l: &mut Vec<&'a Value>) {
    let e = seguir(e, raiz);
    match opcoes(e) {
        Some(o) => o.iter().for_each(|o| abrir(o, raiz, l)),
        None => l.push(e),
    }
}

/// Os valores que uma opção aceita, quando são contados.
fn fixos(e: &Value) -> Vec<Value> {
    let l = e["enum"].as_array().cloned();
    l.or_else(|| e.get("const").map(|c| vec![c.clone()]))
        .unwrap_or_default()
}

/// Por que o valor não serve em nenhuma das opções: só o que interessa a quem o escreveu.
fn nenhuma(v: &Value, (e, l): (&Value, &[&Value]), raiz: &Value, onde: &str) -> String {
    let nome = if onde.is_empty() { "o pedido" } else { onde };
    // "null" é só o jeito do esquema dizer que o campo é opcional.
    let l: Vec<&Value> = l.iter().copied().filter(|o| o["type"] != "null").collect();
    let serve: Vec<&Value> = l.iter().copied().filter(|o| tipo_certo(v, o)).collect();
    if serve.is_empty() {
        let mut quer: Vec<String> = Vec::new();
        for q in l.iter().flat_map(|o| o_que_quer(o, true)) {
            if !quer.contains(&q) {
                quer.push(q);
            }
        }
        let exemplo = l.iter().find_map(|o| o["exemplo"].as_str());
        let erro = format!("{nome} precisa ser {}", ou(&quer));
        return exemplo.map_or_else(|| erro.clone(), |x| dar_exemplo(&erro, x));
    }
    if v.is_object()
        && let Some(m) = pela_etiqueta(v, &serve, raiz, onde)
    {
        return m;
    }
    if serve.iter().all(|o| !fixos(o).is_empty()) {
        let l: Vec<Value> = serve.iter().flat_map(|o| fixos(o)).collect();
        return so_aceita(nome, v, e, &l);
    }
    let mut erros: Vec<String> = Vec::new();
    for m in serve.iter().filter_map(|o| no(v, o, raiz, onde).err()) {
        if !erros.contains(&m) {
            erros.push(m);
        }
    }
    erros.join(", ou ")
}

/// Quando um campo diz qual das opções é, como o `tipo` de uma forma, só vale o erro dela.
fn pela_etiqueta(v: &Value, l: &[&Value], raiz: &Value, onde: &str) -> Option<String> {
    let campos = l.iter().filter_map(|o| o["properties"].as_object());
    let campo = campos.flatten().find(|(_, c)| c.get("const").is_some())?.0;
    let dela = |o: &Value| o["properties"][campo].get("const").cloned();
    let ha: Vec<Value> = l.iter().filter_map(|o| dela(o)).collect();
    let aqui = match onde {
        "" => campo.clone(),
        _ => format!("{onde}.{campo}"),
    };
    match v.get(campo) {
        Some(x) => Some(match l.iter().find(|o| dela(o).as_ref() == Some(x)) {
            Some(o) => no(v, o, raiz, onde).err()?,
            None => so_aceita(&aqui, x, &Value::Null, &ha),
        }),
        None if ha.len() == l.len() => {
            let ha: Vec<String> = ha.iter().map(Value::to_string).collect();
            Some(format!("falta {aqui}: {}", ou(&ha)))
        }
        None => None,
    }
}

/// `x só aceita "a", "b"`, com o parecido. `quais`, no esquema, cala o que só o motor escreve.
fn so_aceita(nome: &str, v: &Value, e: &Value, l: &[Value]) -> String {
    let dica = v.as_str().and_then(|v| {
        let l: Vec<&str> = l.iter().filter_map(Value::as_str).collect();
        perto(v, l.iter().copied()).map(|x| format!(". Quis dizer {x}?"))
    });
    let quais = e["quais"].as_str().map(str::to_owned);
    let quais = quais.unwrap_or_else(|| {
        let l: Vec<String> = l.iter().map(Value::to_string).collect();
        l.join(", ")
    });
    format!("{nome} só aceita {quais}{}", dica.unwrap_or_default())
}

/// O maior número que cabe no tipo do campo: o esquema só o diz pelo nome.
fn teto(e: &Value) -> Option<f64> {
    Some(match e["format"].as_str()? {
        "uint8" => f64::from(u8::MAX),
        "uint16" => f64::from(u16::MAX),
        "uint32" => f64::from(u32::MAX),
        "int32" => f64::from(i32::MAX),
        _ => return None,
    })
}

fn tipo_certo(v: &Value, e: &Value) -> bool {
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
    let l = tipos(e);
    l.is_empty() || l.into_iter().any(certo)
}

/// O que escrever ali, uma opção em cada item. `campos` diz o que não pode faltar num grupo.
fn o_que_quer(e: &Value, campos: bool) -> Vec<String> {
    if let Some(q) = e["quer"].as_str() {
        return vec![q.into()];
    }
    let l = fixos(e);
    if !l.is_empty() {
        return l.iter().map(Value::to_string).collect();
    }
    let tipos = tipos(e);
    let so_nulo = tipos == ["null"];
    let l = tipos.into_iter().filter(|t| so_nulo || *t != "null");
    l.map(|t| match e["required"].as_array() {
        Some(l) if campos && t == "object" && !l.is_empty() => {
            let l: Vec<&str> = l.iter().filter_map(Value::as_str).collect();
            format!("um grupo com {}", l.join(", "))
        }
        _ => em_portugues(t).into(),
    })
    .collect()
}

/// `a, b ou c`.
fn ou(l: &[String]) -> String {
    match l {
        [antes @ .., fim] if !antes.is_empty() => format!("{} ou {fim}", antes.join(", ")),
        _ => l.concat(),
    }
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
    if opcoes(e).is_some() {
        let mut l = Vec::new();
        abrir(e, raiz, &mut l);
        l.retain(|o| o["type"] != "null");
        let contados: Vec<Value> = l.iter().flat_map(|o| fixos(o)).collect();
        if l.iter().all(|o| !fixos(o).is_empty()) {
            let l: Vec<String> = contados.iter().map(Value::to_string).collect();
            return l.join(" | ");
        }
        let l: Vec<String> = l.into_iter().map(|o| forma(o, raiz)).collect();
        return l.join(", ou ");
    }
    if let Some(q) = e["quer"].as_str() {
        return q.into();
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
            let itens = match (e["minItems"].as_u64(), e["maxItems"].as_u64()) {
                (None, None) => String::new(),
                (a, b) => format!(" com {}", quantos(a, b)),
            };
            format!("lista{itens}: {}", forma(&e["items"], raiz))
        }
        // Um nome qualquer, e o que vai nele.
        "object" if e["properties"].is_null() => match &e["additionalProperties"] {
            d @ Value::Object(_) => format!("{{NOME: {}}}", forma(d, raiz)),
            _ => "um grupo de campos".into(),
        },
        "object" => {
            let campos = e["properties"].as_object().into_iter().flatten();
            let l: Vec<String> = campos
                .map(|(k, c)| match c.get("const") {
                    Some(c) => format!("{k}: {c}"),
                    None => com_apelidos(k, k, e),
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
            let mut texto = texto.replace('\n', " ");
            if let Some(l) = das_formas(c, esquema) {
                texto += &format!(" Outros nomes em cada forma: {l}.");
            }
            let unidade = c["unidade"]
                .as_str()
                .map_or(String::new(), |u| format!(" {u}"));
            format!("{k} ({falta}): {}{unidade}. {texto}", forma(c, esquema))
                .trim_end()
                .to_owned()
        })
        .collect()
}
