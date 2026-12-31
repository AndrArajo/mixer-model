//! A simetria do traço: espelhos em X, Y e Z e giros em volta de um eixo. As cópias de um
//! carimbo agem juntas, e um ponto em cima do espelho não sobe em dobro.

use crate::operacoes::{Eixo, Plano};
use glam::{DAffine3, DVec3};
use schemars::JsonSchema;
use serde::Deserialize;

/// Mais giros do que isto é erro de quem pediu.
const GIROS: u32 = 64;

#[derive(Clone, Debug, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Simetria {
    /// Por onde passam os espelhos e o eixo dos giros. O motor não adivinha o meio da figura.
    pub centro: [f64; 3],
    /// Espelha nestes eixos: `["x"]` repete o traço do outro lado, em X.
    #[serde(default)]
    pub eixos: Vec<Eixo>,
    /// Repete em volta de um eixo, a distâncias iguais.
    #[serde(default)]
    pub radial: Option<Radial>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Radial {
    pub eixo: Eixo,
    /// Quantos traços na volta inteira, contando o primeiro.
    #[schemars(range(min = 2, max = 64))]
    pub vezes: u32,
}

impl Simetria {
    /// Todas as cópias, com a do próprio traço em primeiro.
    pub fn copias(&self) -> Result<Vec<DAffine3>, String> {
        let c = DVec3::from(self.centro);
        if !c.is_finite() {
            return Err("o centro da simetria não é um lugar válido".into());
        }
        if self.eixos.is_empty() && self.radial.is_none() {
            return Err("a simetria não diz nem eixos nem radial".into());
        }
        let mut l = vec![DAffine3::IDENTITY];
        if let Some(r) = &self.radial {
            if !(2..=GIROS).contains(&r.vezes) {
                return Err(format!("radial de {}, e vai de 2 a {GIROS}", r.vezes));
            }
            let giro = |k: u32| {
                let a = std::f64::consts::TAU * f64::from(k) / f64::from(r.vezes);
                em_volta(c, DAffine3::from_axis_angle(r.eixo.vetor(), a))
            };
            l = (0..r.vezes).map(giro).collect();
        }
        for e in &self.eixos {
            let m = Plano::espelho((c, e.vetor()));
            l.extend(l.clone().iter().map(|g| m * *g));
        }
        // Meia volta em Z é o mesmo que espelhar em X e em Y: não repete.
        let mut fica: Vec<DAffine3> = Vec::with_capacity(l.len());
        for m in l {
            if !fica.iter().any(|f| f.abs_diff_eq(m, 1e-9)) {
                fica.push(m);
            }
        }
        Ok(fica)
    }
}

fn em_volta(c: DVec3, giro: DAffine3) -> DAffine3 {
    DAffine3::from_translation(c) * giro * DAffine3::from_translation(-c)
}
