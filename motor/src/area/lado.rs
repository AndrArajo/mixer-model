//! Lado é sempre o da figura, que olha para -Y e tem a direita em -X. A resposta
//! diz também onde ele aparece na imagem, que na vista de frente é ao contrário.

use crate::Camera;
use glam::DVec3;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lado {
    Direita,
    Esquerda,
    /// Dos dois lados do meio da figura.
    Meio,
}

impl Lado {
    pub fn nome(self) -> &'static str {
        match self {
            Self::Direita => "direita da figura",
            Self::Esquerda => "esquerda da figura",
            Self::Meio => "no meio da figura",
        }
    }

    /// O lado que tem quase tudo, dados os mm² à direita e à esquerda da figura.
    pub fn da_divisao([direita, esquerda]: [f64; 2]) -> Self {
        const QUASE_TUDO: f64 = 0.85;
        let total = direita + esquerda;
        if direita >= total * QUASE_TUDO && direita > 0.0 {
            Self::Direita
        } else if esquerda >= total * QUASE_TUDO && esquerda > 0.0 {
            Self::Esquerda
        } else {
            Self::Meio
        }
    }

    /// O outro lado.
    #[must_use]
    pub fn oposto(self) -> Self {
        match self {
            Self::Direita => Self::Esquerda,
            Self::Esquerda => Self::Direita,
            Self::Meio => Self::Meio,
        }
    }

    /// Onde este lado cai na imagem de uma das [`crate::VISTAS`].
    pub fn na_vista(self, vista: &str) -> Result<&'static str, String> {
        let c = Camera::da_vista(vista, DVec3::ZERO)?;
        let para = match self {
            Self::Direita => DVec3::NEG_X,
            Self::Esquerda => DVec3::X,
            Self::Meio => return Ok("no meio"),
        };
        let (x, z) = (para.dot(c.direita.into()), para.dot(c.frente.into()));
        Ok(if x.abs() > 0.5 {
            if x > 0.0 { "à direita" } else { "à esquerda" }
        } else if z < 0.0 {
            "de frente para quem olha"
        } else {
            "atrás, escondido"
        })
    }

    /// "direita da figura, à esquerda na vista de frente".
    pub fn por_extenso(self) -> String {
        match self.na_vista("frente") {
            Ok(onde) if self != Self::Meio => {
                format!("{}, {onde} na vista de frente", self.nome())
            }
            _ => self.nome().into(),
        }
    }
}
