//! Os nomes da linha dentro de `passos`: `topo` é o `diametro_topo` do cone, e `x` é o primeiro
//! número de `posicao`. A troca é feita no JSON, antes de tudo: o que se guarda usa os de sempre,
//! e o erro volta com o nome que a pessoa escreveu.

use schemars::Schema;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

type Nomes = [(&'static str, &'static str)];

/// O nome da linha e o campo em que ele vira, em cada forma. O `tubo` do anel não está aqui: na
/// linha ele é a grossura, e nos passos, o raio.
const DAS_FORMAS: [(&str, &Nomes); 6] = [
    (
        "caixa",
        &[
            ("largura", "lados"),
            ("fundo", "lados"),
            ("altura", "lados"),
            ("chanfro", "chanfro_topo"),
        ],
    ),
    ("cilindro", &DE_CIMA),
    ("furo", &DE_CIMA),
    ("cone", &[("topo", "diametro_topo")]),
    ("anel", &[("diametro", "raio")]),
    (
        "rosca",
        &[
            ("rosca", "norma"),
            ("altura", "comprimento"),
            ("chanfro", "entrada_topo"),
        ],
    ),
];
const DE_CIMA: [(&str, &str); 2] = [("canto", "canto_topo"), ("chanfro", "chanfro_topo")];
const DO_PASSO: [(&str, &str); 4] = [
    ("x", "posicao"),
    ("y", "posicao"),
    ("z", "posicao"),
    ("vezes", "repetir"),
];
const EIXOS: [&str; 3] = ["x", "y", "z"];

/// Os pedidos e as operações em que `passos` é uma fórmula.
const COM_PASSOS: [&str; 3] = ["construir", "peca_formula", "juntar_formula"];

fn da_forma(tipo: &Value) -> &'static Nomes {
    let l = DAS_FORMAS.iter().find(|f| *tipo == f.0);
    l.map_or(&[], |f| f.1)
}

fn no_esquema(s: &mut Schema, l: &Nomes) {
    let l = l.iter().map(|(dito, campo)| match *campo {
        // Só este não é o mesmo número com outro nome.
        "raio" => json!([dito, campo, "o dobro dele"]),
        _ => json!([dito, campo]),
    });
    let l: Vec<Value> = l.collect();
    if !l.is_empty() {
        s.insert("apelidos".into(), json!(l));
    }
}

/// Põe no esquema de cada forma os outros nomes dos campos dela.
pub(super) fn nas_formas(s: &mut Schema) {
    let l = s.get_mut("oneOf").and_then(Value::as_array_mut);
    for f in l.into_iter().flatten() {
        let nomes = da_forma(&f["properties"]["tipo"]["const"]);
        if let Ok(f) = f.try_into() {
            no_esquema(f, nomes);
        }
    }
}

pub(super) fn no_passo(s: &mut Schema) {
    no_esquema(s, &DO_PASSO);
}

/// Um nome da linha que alguém escreveu.
#[derive(Clone, Debug)]
struct Dito {
    /// `passos[0].forma`
    onde: String,
    /// O campo guardado, como o esquema fala dele: `lados[0]`.
    campo: &'static str,
    /// O mesmo, como a conta fala: `lado x`.
    na_conta: &'static str,
    dito: &'static str,
}

/// Os nomes da linha de um pedido, para o erro falar com eles.
#[derive(Clone, Debug, Default)]
pub struct Ditos {
    l: Vec<Dito>,
    /// Os nomes de sempre que também foram escritos: na conta, não se sabe de qual se fala.
    de_sempre: BTreeSet<String>,
}

fn tem_letra(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_alphanumeric() || c == '_')
}

/// Troca `de` por `para` onde ele é uma palavra inteira, com o começo que `serve`.
fn trocar(t: &str, de: &str, para: &str, serve: impl Fn(Option<char>) -> bool) -> String {
    let mut fim = String::new();
    let mut resto = t;
    while let Some(i) = resto.find(de) {
        let depois = &resto[i + de.len()..];
        fim.push_str(&resto[..i]);
        let certo = serve(fim.chars().last()) && !tem_letra(depois.chars().next());
        fim.push_str(if certo { para } else { de });
        resto = depois;
    }
    fim + resto
}

impl Ditos {
    /// Troca os nomes da linha pelos de sempre em `v[passos]`, se `nome` é um pedido ou uma
    /// operação de fórmula.
    pub fn trocar(nome: &str, v: &mut Value) -> Result<Self, String> {
        if COM_PASSOS.contains(&nome) {
            Self::nos_passos(v)
        } else {
            Ok(Self::default())
        }
    }

    /// O mesmo, numa fórmula.
    pub(super) fn nos_passos(v: &mut Value) -> Result<Self, String> {
        let mut d = Self::default();
        if let Some(l) = v.get_mut("passos") {
            d.lista(l, "passos")?;
        }
        Ok(d)
    }

    pub fn nenhum(&self) -> bool {
        self.l.is_empty()
    }

    /// O erro com os nomes que a pessoa escreveu.
    pub fn no_erro(&self, erro: String) -> String {
        if erro.contains("passos[") {
            return self.l.iter().fold(erro, |e, d| {
                let (de, para) = (
                    format!("{}.{}", d.onde, d.campo),
                    format!("{}.{}", d.onde, d.dito),
                );
                trocar(&e, &de, &para, |c| c != Some('.') && !tem_letra(c))
            });
        }
        let l = self.l.iter();
        let l = l.filter(|d| !self.de_sempre.contains(d.na_conta));
        l.fold(erro, |e, d| {
            // O número que a conta mostra é a metade do que a pessoa escreveu.
            let para = match d.campo {
                "raio" => "diametro / 2",
                _ => d.dito,
            };
            trocar(&e, d.na_conta, para, |c| c == Some(' '))
        })
    }

    fn lista(&mut self, l: &mut Value, onde: &str) -> Result<(), String> {
        for (i, p) in l.as_array_mut().into_iter().flatten().enumerate() {
            if let Some(p) = p.as_object_mut() {
                self.passo(p, &format!("{onde}[{i}]"))?;
            }
        }
        Ok(())
    }

    fn anotar(&mut self, onde: &str, l: [&'static str; 3]) {
        let [dito, campo, na_conta] = l;
        self.l.push(Dito {
            onde: onde.into(),
            campo,
            na_conta,
            dito,
        });
    }

    /// Troca os nomes de um passo pelos de sempre, com os da forma e os dos passos de dentro.
    pub(crate) fn passo(&mut self, p: &mut Map<String, Value>, onde: &str) -> Result<(), String> {
        conferir(p, &DO_PASSO, onde)?;
        if p.contains_key("posicao") {
            let l = ["posicao, x", "posicao, y", "posicao, z"];
            self.de_sempre.extend(l.map(str::to_owned));
        }
        let em = EIXOS.map(|e| p.remove(e));
        if em.iter().any(Option::is_some) {
            for (k, e) in EIXOS.iter().enumerate().filter(|x| em[x.0].is_some()) {
                let campo = ["posicao[0]", "posicao[1]", "posicao[2]"][k];
                let na_conta = ["posicao, x", "posicao, y", "posicao, z"][k];
                self.anotar(onde, [e, campo, na_conta]);
            }
            p.insert("posicao".into(), json!(em.map(|v| v.unwrap_or(json!(0.0)))));
        }
        if let Some(v) = p.remove("vezes") {
            self.anotar(onde, ["vezes", "repetir.vezes", "vezes"]);
            let mut r = json!({ "vezes": v });
            if let Some(v) = numa_conta(&v) {
                r["gira"] = json!(format!("360 / {v}"));
            }
            p.insert("repetir".into(), r);
        }
        if let Some(f) = p.get_mut("forma").and_then(Value::as_object_mut) {
            self.forma(f, &format!("{onde}.forma"))?;
        }
        Ok(())
    }

    fn forma(&mut self, f: &mut Map<String, Value>, onde: &str) -> Result<(), String> {
        let nomes = da_forma(f.get("tipo").unwrap_or(&Value::Null));
        conferir(f, nomes, onde)?;
        self.de_sempre.extend(f.keys().cloned());
        if f.contains_key("lados") {
            let l = ["lado x", "lado y", "lado z"];
            self.de_sempre.extend(l.map(str::to_owned));
        }
        for (dito, campo) in nomes.iter().filter(|n| n.1 != "lados") {
            let Some(v) = f.remove(*dito) else { continue };
            // O anel se diz pelo diâmetro, e a forma quer o raio.
            let v = match numa_conta(&v).filter(|_| *campo == "raio") {
                Some(c) => json!(format!("{c} / 2")),
                None => v,
            };
            self.anotar(onde, [dito, campo, campo]);
            f.insert((*campo).into(), v);
        }
        if nomes.iter().any(|n| n.1 == "lados" && f.contains_key(n.0)) {
            self.lados(f, onde)?;
        }
        if f.get("tipo").is_some_and(|t| t == "conjunto")
            && let Some(l) = f.get_mut("passos")
        {
            self.lista(l, &format!("{onde}.passos"))?;
        }
        Ok(())
    }

    /// `largura`, `fundo` e `altura` da caixa. Sem o fundo, ela é quadrada.
    fn lados(&mut self, f: &mut Map<String, Value>, onde: &str) -> Result<(), String> {
        for c in ["largura", "altura"] {
            if !f.contains_key(c) {
                return Err(format!("falta {onde}.{c}"));
            }
        }
        let mut tirar = |c, l| {
            let v = f.remove(c)?;
            self.anotar(onde, l);
            Some(v)
        };
        let x = tirar("largura", ["largura", "lados[0]", "lado x"]).unwrap_or_default();
        let y = tirar("fundo", ["fundo", "lados[1]", "lado y"]).unwrap_or_else(|| x.clone());
        let z = tirar("altura", ["altura", "lados[2]", "lado z"]).unwrap_or_default();
        f.insert("lados".into(), json!([x, y, z]));
        Ok(())
    }
}

/// O número ou a conta, pronto para entrar noutra. O que não é nem um nem outro fica para o
/// esquema recusar.
fn numa_conta(v: &Value) -> Option<String> {
    match v {
        Value::Number(n) => Some(n.to_string()),
        Value::String(t) if t.chars().all(|c| c.is_alphanumeric() || c == '_') => Some(t.clone()),
        Value::String(t) => Some(format!("({t})")),
        _ => None,
    }
}

/// O nome da linha e o de sempre juntos: nenhum dos dois vence.
fn conferir(o: &Map<String, Value>, l: &Nomes, onde: &str) -> Result<(), String> {
    match (l.iter()).find(|(a, b)| o.contains_key(*a) && o.contains_key(*b)) {
        Some((a, b)) => Err(format!(
            "{onde}: diga {a} ou {b}, um dos dois: são a mesma coisa"
        )),
        None => Ok(()),
    }
}
