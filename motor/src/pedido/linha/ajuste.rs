//! Troca o que foi escrito numa linha pelo que o campo espera: a conta vira número, `P1` vira
//! lista de um. Nome que não existe e valor do tipo errado param aqui, antes de mexer.

use super::{Conta, Linha, Passo, Senao};
use crate::{
    contrato::{Registro, Uso},
    esquema::{opcoes, seguir},
    frase::limpo,
    medida::Medidas,
    verbos::arrumar,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Quanto vale cada nome que uma conta pode usar.
#[derive(Clone, Debug, Default)]
pub struct Nomes(BTreeMap<String, f64>);

impl Nomes {
    /// Os números do perfil, com ou sem `_mm`, e as medidas anotadas no trabalho.
    pub fn novos(uso: &Uso, medidas: &Medidas) -> Self {
        let mut l = BTreeMap::new();
        let perfil = json!(uso.perfil);
        for (k, v) in perfil.as_object().into_iter().flatten() {
            if let Some(v) = v.as_f64() {
                l.insert(k.clone(), v);
                l.insert(k.trim_end_matches("_mm").into(), v);
            }
        }
        // A medida que alguém anotou vale mais do que o número do perfil.
        l.extend(medidas.iter().map(|(k, m)| (limpo(k), m.valor_mm)));
        Self(l)
    }

    /// Guarda mais um valor, que passa a valer nas contas.
    pub fn por(&mut self, nome: &str, valor: f64) {
        self.0.insert(limpo(nome), valor);
    }

    /// Os que se escrevem direto na conta, em ordem.
    pub fn lista(&self) -> impl Iterator<Item = &str> {
        let l = self.0.keys().map(String::as_str);
        l.filter(|k| !k.ends_with("_mm") && !k.contains('"'))
    }

    pub fn valor(&self, nome: &str) -> Result<f64, String> {
        self.0.get(&limpo(nome)).copied().ok_or_else(|| {
            let l: Vec<&str> = self.lista().collect();
            format!("não sei quanto vale {nome}. Existem: {}", l.join(", "))
        })
    }
}

fn quer(e: &Value, tipo: &str) -> bool {
    match &e["type"] {
        Value::String(x) => x == tipo,
        Value::Array(l) => l.iter().any(|x| x == tipo),
        _ => false,
    }
}

/// Como [`quer`], olhando também os tipos que o campo aceita no lugar do primeiro.
fn aceita(raiz: &Value, e: &Value, tipo: &str) -> bool {
    let e = seguir(e, raiz);
    quer(e, tipo) || opcoes(e).is_some_and(|l| l.iter().any(|e| aceita(raiz, e, tipo)))
}

impl Passo {
    /// Os campos no tipo que o contrato pede. Cada conta feita vai para `contas`.
    fn ajustar(
        &mut self,
        registro: &Registro,
        nomes: &Nomes,
        contas: &mut Vec<String>,
    ) -> Result<(), String> {
        let verbo;
        let esquema = if self.operacao {
            // Quem erra o nome pode ter errado o de um pedido ou o de uma operação.
            let c = registro.contrato(&self.nome);
            &c.map_err(|e| match registro.verbo(&self.nome) {
                Err(p) if p.contains("Quis dizer") => p,
                _ => e,
            })?
            .parametros
        } else {
            verbo = registro.verbo(&self.nome)?;
            &*verbo.parametros
        };
        for (k, v) in &mut self.campos {
            let e = &esquema["properties"][k];
            let aceita = |tipo: &str| aceita(esquema, e, tipo);
            let numero = aceita("number") || aceita("integer");
            let erro = |m: String| format!("{}: {m}", self.nome);
            match v {
                Value::String(t) if numero && !aceita("string") => {
                    // `2cm` também se lê como nome: quem confere a unidade é o `arrumar`.
                    let numero = |c: &Conta| match c {
                        Conta::Numero(_) => true,
                        Conta::Nome(n) => n.starts_with(|c: char| c.is_ascii_digit()),
                        _ => false,
                    };
                    let conta = Conta::ler(t).ok().filter(|c| !numero(c));
                    *v = match conta {
                        Some(c) => {
                            let n = c.valor(&|n| nomes.valor(n));
                            let n = n.map_err(|e| erro(format!("{k}: {e}")))?;
                            contas.push(format!("{k}={n} ({c})"));
                            if quer(e, "integer") && !quer(e, "number") && n.fract() == 0.0 {
                                json!(n as i64)
                            } else {
                                json!(n)
                            }
                        }
                        None => arrumar(k, t, e).map_err(erro)?,
                    };
                }
                Value::String(t) if quer(e, "array") && !quer(e, "string") => *v = json!([t]),
                Value::Array(l) if numero && !aceita("array") && l.len() == 2 => {
                    return Err(erro(format!(
                        "{k} é um número só, e decimal vai com ponto: {k}={}.{}",
                        l[0], l[1]
                    )));
                }
                Value::Number(n) if quer(e, "string") && !numero => *v = json!(n.to_string()),
                _ => {}
            }
        }
        Ok(())
    }
}

impl Linha {
    /// A linha pronta para rodar, com as contas feitas, e o que cada conta deu.
    pub fn ajustar(
        &self,
        registro: &Registro,
        nomes: &Nomes,
    ) -> Result<(Self, Vec<String>), String> {
        let (mut l, mut contas) = (self.clone(), Vec::new());
        for p in &mut l.passos {
            p.ajustar(registro, nomes, &mut contas)?;
            let mut dela = (p.operacao, p.nome.clone());
            for s in &mut p.senao {
                let campos = match s {
                    Senao::Perguntar => continue,
                    Senao::Campos(c) => c,
                    Senao::Acao {
                        operacao,
                        nome,
                        campos,
                    } => {
                        dela = (*operacao, nome.clone());
                        campos
                    }
                };
                let mut q = Passo {
                    lugar: None,
                    operacao: dela.0,
                    nome: dela.1.clone(),
                    campos: std::mem::take(campos),
                    senao: vec![],
                };
                q.ajustar(registro, nomes, &mut contas)?;
                *campos = q.campos;
            }
        }
        Ok((l, contas))
    }
}
