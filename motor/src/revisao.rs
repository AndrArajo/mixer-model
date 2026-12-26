//! O critério de um trabalho: o que uma versão precisa cumprir além de não quebrar.

use crate::analise::{Peca, Relatorio};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Modo {
    /// Nada pode ficar pior do que na base.
    #[default]
    Basico,
    /// Além disso, nada pode impedir a impressão.
    Avancado,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Criterio {
    pub modo: Modo,
    /// Limites próprios deste trabalho. Valem no lugar dos do modo.
    pub limites: BTreeMap<String, f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Regra {
    pub nome: String,
    pub valor: f64,
    pub limite: f64,
    pub certo: bool,
}

/// Quanto uma regra pode subir contra a base sem contar como piora. Só mudar o
/// tamanho já mexe nestas contas: nas duas figuras reais, aumentar 5% levou as
/// faces que se cruzam de 526 para 571. Quem partiu de zero continua em zero.
fn folga(regra: &str, base: f64) -> f64 {
    match regra {
        // Em pontos de porcentagem: a faixa que encosta na mesa tem altura fixa.
        "balanco_pct" => 1.0,
        "paredes_finas" | "fios_finos" | "faces_que_se_cruzam" => base.min(base * 0.1 + 5.0),
        _ => 0.0,
    }
}

/// Nome, conta por peça e limite do modo avançado, quando há um.
type Conta = (&'static str, fn(&Peca) -> f64, Option<f64>);

const REGRAS: [Conta; 9] = [
    ("furos", |p| p.defeitos.furos.len() as f64, Some(0.0)),
    (
        "arestas_ruins",
        |p| (p.defeitos.arestas_ramificadas + p.defeitos.arestas_viradas) as f64,
        Some(0.0),
    ),
    ("cascas_no_ar", |p| p.cascas_no_ar as f64, Some(0.0)),
    (
        "paredes_finas",
        |p| {
            p.parede
                .regioes_finas
                .iter()
                .filter(|m| m.pontos >= 8)
                .count() as f64
        },
        Some(0.0),
    ),
    (
        "tomba",
        |p| f64::from(u8::from(!p.apoio.estavel)),
        Some(0.0),
    ),
    ("balanco_pct", |p| p.balanco.pct, Some(15.0)),
    (
        "fios_finos",
        |p| p.parede.saliencias_finas.len() as f64,
        None,
    ),
    ("faces_sem_area", |p| p.defeitos.faces_sem_area as f64, None),
    (
        "faces_que_se_cruzam",
        |p| p.faces_que_se_cruzam as f64,
        None,
    ),
];

impl Criterio {
    pub fn limitar(&mut self, regra: &str, limite: f64) -> Result<(), String> {
        if !REGRAS.iter().any(|r| r.0 == regra) {
            let l: Vec<&str> = REGRAS.iter().map(|r| r.0).collect();
            return Err(format!(
                "não conheço a regra {regra}. Existem: {}",
                l.join(", ")
            ));
        }
        self.limites.insert(regra.into(), limite);
        Ok(())
    }

    /// Mede cada regra na versão. Sem base, vale o que a própria versão tem.
    pub fn revisar(&self, versao: &Relatorio, base: Option<&Relatorio>) -> Vec<Regra> {
        REGRAS
            .iter()
            .map(|&(nome, conta, absoluto)| {
                // A soma no fim troca o zero negativo pelo comum.
                let pior = |r: &Relatorio| r.pecas.iter().map(conta).fold(0.0, f64::max) + 0.0;
                let valor = pior(versao);
                let da_base = base.map_or(valor, |b| pior(b) + folga(nome, pior(b)));
                let do_modo = match self.modo {
                    Modo::Basico => da_base,
                    Modo::Avancado => absoluto.unwrap_or(da_base),
                };
                let limite = self.limites.get(nome).copied().unwrap_or(do_modo);
                Regra {
                    nome: nome.into(),
                    valor,
                    limite,
                    certo: valor <= limite,
                }
            })
            .collect()
    }
}
