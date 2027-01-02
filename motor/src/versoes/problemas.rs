//! A lista de problemas de um trabalho. Cada um ganha um código (P1, P2...) que continua o
//! mesmo de uma versão para a outra enquanto o problema estiver lá, e que nunca é reusado.

use crate::{
    camadas::perto,
    imprimir::Achado,
    trabalho::{gravar_json, ler_json},
};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, path::Path};

/// Fica na pasta do trabalho.
const ARQUIVO: &str = "problemas.json";
/// Dois achados a menos disto, em mm, são o mesmo, por menor que seja a área deles.
const MESMO_LUGAR: f64 = 2.0;
/// Quanto a medida pode piorar por conta de arredondamento: parte dela e um valor fixo.
const RUIDO: (f64, f64) = (0.1, 0.02);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Problema {
    /// O P1, P2... desta figura. No JSON, `codigo` é o nome da regra, que não muda nunca.
    #[serde(rename = "id")]
    pub codigo: String,
    #[serde(flatten)]
    pub achado: Achado,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Lista {
    pub versao: String,
    pub perfil: String,
    /// Quantos códigos já foram dados.
    pub dados: usize,
    pub itens: Vec<Problema>,
}

/// A distância entre dois achados que podem ser o mesmo problema.
pub(super) fn mesmo(a: &Achado, b: &Achado) -> Option<f64> {
    if (&a.peca, &a.regra, &a.de) != (&b.peca, &b.regra, &b.de) {
        return None;
    }
    match (a.centro, b.centro) {
        (None, None) => Some(0.0),
        (Some(p), Some(q)) => {
            let raio = |a: &Achado| a.raio_mm.unwrap_or(0.0);
            let d = DVec3::from(p).distance(DVec3::from(q));
            (d <= raio(a).max(raio(b)).max(MESMO_LUGAR)).then_some(d)
        }
        _ => None,
    }
}

/// Quanto a medida passa do limite.
fn falta(a: &Achado) -> f64 {
    let v = a.valor.zip(a.limite);
    v.map_or(0.0, |(v, l)| (v - l).abs())
}

/// Se `depois` é bem pior do que `antes`, e não só outro arredondamento.
pub(super) fn piorou(antes: &Achado, depois: &Achado) -> bool {
    falta(depois) > falta(antes) * (1.0 + RUIDO.0) + RUIDO.1
}

impl Lista {
    pub fn ler(pasta: &Path) -> Result<Self, String> {
        let a = pasta.join(ARQUIVO);
        if a.is_file() {
            ler_json(&a)
        } else {
            Ok(Self::default())
        }
    }

    pub fn gravar(&self, pasta: &Path) -> Result<(), String> {
        gravar_json(&pasta.join(ARQUIVO), self)
    }

    /// A lista de outra medição: o que já estava aqui fica com o código que tinha.
    pub fn seguinte(&self, versao: &str, perfil: &str, achados: Vec<Achado>) -> Self {
        let mut pares: Vec<(f64, usize, usize)> = Vec::new();
        for (i, a) in achados.iter().enumerate() {
            for (j, b) in self.itens.iter().enumerate() {
                pares.extend(mesmo(a, &b.achado).map(|d| (d, j, i)));
            }
        }
        pares.sort_by(|a, b| a.0.total_cmp(&b.0).then((a.1, a.2).cmp(&(b.1, b.2))));
        let mut codigos: Vec<Option<String>> = vec![None; achados.len()];
        let mut usados = BTreeSet::new();
        for (_, j, i) in pares {
            if codigos[i].is_none() && usados.insert(j) {
                codigos[i] = Some(self.itens[j].codigo.clone());
            }
        }
        let mut dados = self.dados;
        let itens = achados.into_iter().zip(codigos).map(|(achado, c)| {
            let codigo = c.unwrap_or_else(|| {
                dados += 1;
                format!("P{dados}")
            });
            Problema { codigo, achado }
        });
        let itens = itens.collect();
        Self {
            versao: versao.into(),
            perfil: perfil.into(),
            dados,
            itens,
        }
    }

    /// Esta lista com o que a de outra versão tem a mais, para os códigos dela não se perderem.
    #[must_use]
    pub fn com_os_de(mut self, outra: &Self) -> Self {
        let falta = |p: &&Problema| self.itens.iter().all(|q| q.codigo != p.codigo);
        let novos: Vec<Problema> = outra.itens.iter().filter(falta).cloned().collect();
        self.itens.extend(novos);
        self.dados = self.dados.max(outra.dados);
        self
    }

    pub fn achar(&self, codigo: &str) -> Result<&Problema, String> {
        let nome = codigo.trim().to_uppercase();
        if let Some(p) = self.itens.iter().find(|p| p.codigo == nome) {
            return Ok(p);
        }
        let numero = nome.strip_prefix('P').and_then(|n| n.parse::<usize>().ok());
        if numero.is_some_and(|n| n > 0 && n <= self.dados) {
            return Err(format!(
                "{nome} não existe mais na {}: já foi consertado ou sumiu com outra mudança",
                self.versao
            ));
        }
        let l: Vec<&str> = self.itens.iter().map(|p| p.codigo.as_str()).collect();
        Err(match (l.is_empty(), perto(&nome, l.iter().copied())) {
            (true, _) => format!("não há problema nenhum na {}", self.versao),
            (_, Some(x)) if numero.is_none() => {
                format!("{codigo} não é código de problema. É como {x}")
            }
            _ => format!("não conheço {codigo}. Existem: {}", l.join(", ")),
        })
    }

    /// O que esta lista tem e a de `antes` não tinha: problema em lugar novo, ou o de antes
    /// bem pior. Um pedaço que sobrou do mesmo problema não é novo.
    pub fn novos<'a>(&'a self, antes: &Self) -> Vec<&'a Problema> {
        let novo = |p: &&Problema| match antes.itens.iter().find(|a| a.codigo == p.codigo) {
            Some(a) => piorou(&a.achado, &p.achado),
            None => {
                let mut l = antes.itens.iter();
                !l.any(|a| mesmo(&a.achado, &p.achado).is_some())
            }
        };
        self.itens.iter().filter(novo).collect()
    }

    /// Se o problema de `antes` sumiu ou diminuiu, no número ou na metade do lugar.
    pub fn melhorou(&self, antes: &Problema) -> bool {
        match self.itens.iter().find(|p| p.codigo == antes.codigo) {
            None => true,
            Some(p) => {
                let (era, e) = (antes.achado.pontos, p.achado.pontos);
                let metade = era.zip(e).is_some_and(|(era, e)| e * 2 <= era);
                metade || piorou(&p.achado, &antes.achado)
            }
        }
    }

    /// Quantos impedem de imprimir e quantos só avisam.
    pub fn contar(&self) -> (usize, usize) {
        let n = self.itens.iter().filter(|p| p.achado.impede).count();
        (n, self.itens.len() - n)
    }
}
