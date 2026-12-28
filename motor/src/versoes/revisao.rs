//! O critério de um trabalho: o que uma versão precisa cumprir além de não quebrar.

use crate::{analise::Relatorio, camadas::Config, regra::Forca, regras::conta};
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

/// As de sempre, na ordem da resposta. O limite e a força vêm da configuração que valeu na
/// análise.
const REGRAS: [&str; 9] = [
    "furos",
    "arestas_ruins",
    "cascas_no_ar",
    "paredes_finas",
    "tomba",
    "balanco_pct",
    "fios_finos",
    "faces_sem_area",
    "faces_que_se_cruzam",
];

impl Criterio {
    pub fn limitar(&mut self, regra: &str, limite: f64) -> Result<(), String> {
        if !REGRAS.contains(&regra) {
            return Err(format!(
                "não conheço a regra {regra}. Existem: {}. Regra sua muda em regras.json, na \
                 pasta mixer do trabalho",
                REGRAS.join(", ")
            ));
        }
        self.limites.insert(regra.into(), limite);
        Ok(())
    }

    /// Mede cada regra na versão. Sem base, vale o que a própria versão tem.
    pub fn revisar(&self, versao: &Relatorio, base: Option<&Relatorio>) -> Vec<Regra> {
        let ligada = |n: &&str| {
            let r = versao.regras.get(*n);
            r.is_none_or(|r| r.forca != Forca::Desligada)
        };
        let das_nove = REGRAS.into_iter().filter(ligada).map(|nome| {
            // A soma no fim troca o zero negativo pelo comum.
            let pior = |r: &Relatorio| {
                r.pecas
                    .iter()
                    .map(|p| conta(nome, p, 0.0))
                    .fold(0.0, f64::max)
                    + 0.0
            };
            let valor = pior(versao);
            let da_base = base.map_or(valor, |b| pior(b) + folga(nome, pior(b)));
            // O que só avisa não reprova por si: conta se piorou. O balanço sempre contou.
            let absoluto = versao
                .regras
                .get(nome)
                .filter(|r| r.forca == Forca::Impede || nome == "balanco_pct");
            let do_modo = match self.modo {
                Modo::Basico => da_base,
                Modo::Avancado => absoluto.map_or(da_base, |r| r.limite),
            };
            let limite = self.limites.get(nome).copied().unwrap_or(do_modo);
            Regra {
                nome: nome.into(),
                valor,
                limite,
                certo: valor <= limite,
            }
        });
        let fabrica = Config::padrao().regras().unwrap_or_default();
        let nova = |n: &str| !fabrica.iter().any(|r| r.0 == n);
        // Regra de quem configurou vale do mesmo jeito nos dois modos: foi pedida por escrito.
        let mut proprias: BTreeMap<&str, Regra> = BTreeMap::new();
        for a in versao.avaliadas.iter().filter(|a| nova(&a.regra)) {
            if a.forca != Forca::Impede {
                continue;
            }
            let r = proprias.entry(&a.regra).or_insert_with(|| Regra {
                nome: a.regra.clone(),
                valor: a.valor,
                limite: a.limite,
                certo: a.certo,
            });
            if r.certo && !a.certo {
                (r.valor, r.certo) = (a.valor, false);
            }
        }
        das_nove.chain(proprias.into_values()).collect()
    }
}
