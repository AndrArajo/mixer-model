//! As operações do motor, cada uma com o seu contrato.

mod escalar;

pub use escalar::Escalar;

use crate::Cena;
use glam::DVec3;
use rayon::prelude::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Onde a operação age, com queda suave até a borda. É o `regiao` dos planos
/// antigos. A zona do plano é outra coisa: ela só diz onde é permitido mexer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "tipo", rename_all = "snake_case", deny_unknown_fields)]
pub enum Area {
    Esfera {
        centro: [f64; 3],
        #[schemars(range(min = 0.01, max = 1000.0))]
        raio: f64,
        /// Parte do raio que muda por inteiro.
        #[serde(default = "meio")]
        #[schemars(range(min = 0.0, max = 1.0))]
        nucleo: f64,
    },
    Caixa {
        min: [f64; 3],
        max: [f64; 3],
        /// Em mm, para fora da caixa.
        #[serde(default = "um")]
        #[schemars(range(min = 0.0, max = 100.0))]
        borda: f64,
    },
}

fn meio() -> f64 {
    0.5
}

fn um() -> f64 {
    1.0
}

impl Area {
    /// De 0 (não muda) a 1 (muda por inteiro).
    pub fn peso(&self, p: DVec3) -> f64 {
        let queda = |t: f64, nucleo: f64| {
            let s = ((t - nucleo) / (1.0 - nucleo).max(1e-6)).clamp(0.0, 1.0);
            1.0 - s * s * (3.0 - 2.0 * s)
        };
        match self {
            Self::Esfera {
                centro,
                raio,
                nucleo,
            } => queda(p.distance(DVec3::from(*centro)) / raio, *nucleo),
            Self::Caixa { min, max, borda } => {
                let (a, b) = (DVec3::from(*min), DVec3::from(*max));
                queda(p.distance(p.max(a).min(b)) / borda.max(1e-6), 0.0)
            }
        }
    }

    pub fn centro(&self) -> DVec3 {
        match self {
            Self::Esfera { centro, .. } => DVec3::from(*centro),
            Self::Caixa { min, max, .. } => (DVec3::from(*min) + DVec3::from(*max)) / 2.0,
        }
    }
}

/// Leva cada vértice das peças para onde `f` mandar, em coordenadas da cena.
#[allow(clippy::cast_possible_truncation)]
fn mover(cena: &mut Cena, alvo: &[usize], f: impl Fn(DVec3) -> DVec3 + Sync) {
    for &i in alvo {
        let ida = cena.matriz(i);
        let volta = ida.inverse();
        let parada = ida == glam::DAffine3::IDENTITY;
        cena.objetos[i].malha.posicoes.par_iter_mut().for_each(|p| {
            let q = DVec3::from(p.map(f64::from));
            let r = if parada {
                f(q)
            } else {
                let q = ida.transform_point3(q);
                let r = f(q);
                // Quem não anda não pode perder casas na ida e volta.
                if r == q {
                    return;
                }
                volta.transform_point3(r)
            };
            *p = r.to_array().map(|c| c as f32);
        });
    }
}
