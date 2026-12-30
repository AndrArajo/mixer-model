//! O problema que a pessoa olhou e aceitou, com o motivo. Continua aceito nas versões
//! seguintes, até piorar ou mudar de lugar: aí o motor volta a perguntar.

use crate::{
    data::agora,
    problemas::{Lista, Problema, mesmo, piorou},
    trabalho::{Trabalho, gravar_json, ler_json},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const ARQUIVO: &str = "aceitos.json";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Aceito {
    /// Como ele era quando foi aceito.
    pub problema: Problema,
    pub motivo: String,
    pub versao: String,
    pub em: String,
}

/// Pelo código do problema.
pub type Aceitos = BTreeMap<String, Aceito>;

/// Quantos pontos a mais, em parte dos de antes, já é um problema maior.
const CRESCEU: f64 = 1.25;

impl Aceito {
    /// Por que o aceite não vale mais para o problema de agora.
    pub fn mudou(&self, agora: &Problema) -> Option<&'static str> {
        let (era, e) = (&self.problema.achado, &agora.achado);
        if mesmo(era, e).is_none() {
            return Some("mudou de lugar");
        }
        let pontos = era.pontos.zip(e.pontos);
        let cresceu = pontos.is_some_and(|(a, b)| b as f64 > a as f64 * CRESCEU);
        (piorou(era, e) || cresceu || e.impede && !era.impede).then_some("piorou")
    }
}

impl Trabalho {
    pub fn aceitos(&self) -> Result<Aceitos, String> {
        ler_json(&self.pasta.join(ARQUIVO))
    }

    /// Aceita estes problemas da lista. Código que não está nela é erro, e nada é guardado.
    pub fn aceitar_problemas(
        &self,
        lista: &Lista,
        quais: &[String],
        motivo: &str,
    ) -> Result<Vec<String>, String> {
        if motivo.trim().is_empty() {
            return Err("falta o motivo: aceitar P3 porque \"...\"".into());
        }
        let mut todos = self.aceitos()?;
        let mut feitos = Vec::new();
        for c in quais {
            let p = lista.achar(c)?;
            feitos.push(p.codigo.clone());
            todos.insert(
                p.codigo.clone(),
                Aceito {
                    problema: p.clone(),
                    motivo: motivo.trim().into(),
                    versao: lista.versao.clone(),
                    em: agora(),
                },
            );
        }
        gravar_json(&self.pasta.join(ARQUIVO), &todos)?;
        Ok(feitos)
    }

    pub fn deixar_de_aceitar(&self, quais: &[String]) -> Result<(), String> {
        let mut todos = self.aceitos()?;
        for c in quais {
            if todos.remove(&c.trim().to_uppercase()).is_none() {
                let l: Vec<&str> = todos.keys().map(String::as_str).collect();
                return Err(match l.is_empty() {
                    true => format!("{c} não está aceito: não há nenhum aceito"),
                    false => format!("{c} não está aceito. Aceitos: {}", l.join(", ")),
                });
            }
        }
        gravar_json(&self.pasta.join(ARQUIVO), &todos)
    }
}

/// O que ainda pede uma decisão, o que já está aceito, e o que voltou a perguntar, com o porquê.
pub fn repartir<'a>(
    lista: &'a Lista,
    aceitos: &'a Aceitos,
) -> (Vec<&'a Problema>, Vec<&'a Aceito>, Vec<String>) {
    let (mut abertos, mut valem, mut voltaram) = (vec![], vec![], vec![]);
    for p in &lista.itens {
        match aceitos.get(&p.codigo) {
            None => abertos.push(p),
            Some(a) => match a.mudou(p) {
                None => valem.push(a),
                Some(porque) => {
                    abertos.push(p);
                    voltaram.push(format!(
                        "{} tinha sido aceito na {} (\"{}\"), e {porque}",
                        p.codigo, a.versao, a.motivo
                    ));
                }
            },
        }
    }
    (abertos, valem, voltaram)
}
