//! Os pincéis salvos em `pinceis.json`, e como um traço diz qual usa.

use super::pincel::Pincel;
use crate::{camadas::parecido, esquema};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::OnceLock};

/// Os pincéis da configuração, pelo nome.
pub type Pinceis = BTreeMap<String, Value>;

/// O que um pincel aceita, tirado da própria estrutura.
pub(crate) fn aceita() -> &'static Value {
    static E: OnceLock<Value> = OnceLock::new();
    E.get_or_init(|| schemars::schema_for!(Pincel).to_value())
}

/// O pincel escrito por inteiro, já conferido.
pub(crate) fn abrir(v: &Value) -> Result<Pincel, String> {
    esquema::conferir(v, aceita())?;
    let p: Pincel = serde_json::from_value(v.clone()).map_err(|e| e.to_string())?;
    p.abrir()?;
    Ok(p)
}

fn salvo<'a>(nome: &str, salvos: &'a Pinceis) -> Result<&'a Value, String> {
    salvos.get(nome).ok_or_else(|| {
        let l = salvos.keys().map(String::as_str);
        format!("não conheço o pincel {nome}. {}", parecido(nome, l))
    })
}

fn por_cima(para: &mut Value, de: &Value) {
    match (para, de) {
        (Value::Object(p), Value::Object(d)) => {
            for (k, v) in d {
                por_cima(p.entry(k.as_str()).or_insert(Value::Null), v);
            }
        }
        (p, d) => *p = d.clone(),
    }
}

/// O pincel que o traço pede: o nome de um salvo, um escrito por inteiro, ou `base` com o que
/// muda nele.
pub fn escolher(v: &Value, salvos: &Pinceis) -> Result<Pincel, String> {
    let erro = |e: String| format!("pincel: {e}");
    let inteiro = match v {
        Value::String(nome) => salvo(nome, salvos).map_err(erro)?.clone(),
        Value::Object(o) if o.contains_key("base") => {
            let mut muda = o.clone();
            let base = muda.remove("base").unwrap_or_default();
            let nome = base.as_str().ok_or("pincel: base é o nome de um salvo")?;
            let mut p = salvo(nome, salvos).map_err(erro)?.clone();
            por_cima(&mut p, &Value::Object(muda));
            p
        }
        Value::Object(_) => v.clone(),
        _ => return Err("pincel é um nome ou um grupo de campos".into()),
    };
    abrir(&inteiro).map_err(erro)
}

/// Troca o nome pelo pincel inteiro em cada traço: o pedido guardado não muda quando alguém
/// muda o pincel salvo. O que não der para achar fica como está, e quem faz o traço recusa.
pub fn por_extenso(tracos: &mut Value, salvos: &Pinceis) {
    for t in tracos.as_array_mut().into_iter().flatten() {
        if let Some(p) = t.get_mut("pincel")
            && let Ok(inteiro) = escolher(p, salvos)
        {
            *p = json!(inteiro);
        }
    }
}
