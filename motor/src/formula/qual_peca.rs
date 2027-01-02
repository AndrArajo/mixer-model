//! Trocar uma medida sem dizer a peça: vale para todas as que a têm, se nelas o valor é o mesmo.

use super::{
    Valores,
    mudar::{mm, unidade},
};
use crate::{Cena, Objeto};

/// Até quanto, em mm, dois valores são o mesmo.
const IGUAL: f64 = 1e-9;

/// Uma medida que não vale o mesmo em todas as peças.
pub(crate) struct Discordam {
    /// A pergunta.
    pub motivo: String,
    pub pecas: Vec<String>,
}

/// `a, b ou c`, com `e` no lugar do `ou` quando é para juntar.
fn juntar(l: &[String], fim: &str) -> String {
    match l {
        [antes @ .., x] if !antes.is_empty() => format!("{} {fim} {x}", antes.join(", ")),
        _ => l.concat(),
    }
}

impl Discordam {
    /// O erro para quem escreve a operação.
    pub fn na_operacao(&self) -> String {
        let l: Vec<String> = self.pecas.iter().map(|p| format!("{p:?}")).collect();
        format!("{} Diga com \"peca\": {}", self.motivo, juntar(&l, "ou"))
    }

    /// O que escrever na linha para cada peça.
    pub fn saidas(&self) -> Vec<String> {
        let l = self.pecas.iter().map(|p| {
            if p.contains(|c: char| c.is_whitespace() || "\"':;#=".contains(c)) {
                format!("peca={p:?}")
            } else {
                format!("peca={p}")
            }
        });
        l.collect()
    }
}

impl Cena {
    /// As peças por fórmula que têm todas estas medidas.
    pub(crate) fn com_as_medidas(&self, nomes: &[&String]) -> Vec<usize> {
        let tem = |o: &Objeto| {
            let f = o.formula.as_ref();
            f.is_some_and(|f| nomes.iter().all(|n| f.tem_propria(n)))
        };
        let l = (0..self.objetos.len()).filter(|&i| tem(&self.objetos[i]));
        l.collect()
    }

    /// A primeira medida de `trocadas` que hoje vale coisas diferentes nas peças `quais`.
    pub(crate) fn discordam<'a>(
        &self,
        quais: &[usize],
        trocadas: impl Iterator<Item = &'a String>,
    ) -> Result<Option<Discordam>, String> {
        let mut l = Vec::new();
        for o in quais.iter().map(|&i| &self.objetos[i]) {
            if let Some(f) = &o.formula {
                let v = Valores::novos(f).map_err(|e| format!("{}: {e}", o.nome))?;
                l.push((&o.nome, v));
            }
        }
        for n in trocadas {
            let valem: Vec<f64> = l.iter().map(|x| x.1.medidas[n]).collect();
            if valem.iter().all(|v| (v - valem[0]).abs() <= IGUAL) {
                continue;
            }
            let diz = |(x, v): (&(&String, Valores), &f64)| {
                format!("{}{} em {}", mm(*v), unidade(n), x.0)
            };
            let cada: Vec<String> = l.iter().zip(&valem).map(diz).collect();
            return Ok(Some(Discordam {
                motivo: format!("{n} vale {}: em qual peça trocar?", juntar(&cada, "e")),
                pecas: l.iter().map(|x| x.0.clone()).collect(),
            }));
        }
        Ok(None)
    }
}
