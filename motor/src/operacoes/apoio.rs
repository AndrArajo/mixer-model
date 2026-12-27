//! Os apoios de quem edita: ponto de referência, direção, eixo da peça, da vista ou da
//! normal, ímã e o desenho da queda.

use super::Quem;
use crate::{Arvore, Camera, Cena, ponto_no_triangulo};
use glam::{DAffine3, DMat3, DVec3};
use schemars::JsonSchema;
use serde::Deserialize;

/// Um ponto da cena: três números, ou um lugar com nome.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Ponto {
    Xyz([f64; 3]),
    Nome(Lugar),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Lugar {
    /// O zero da cena, no chão.
    Origem,
    /// O meio da caixa da área ou da peça.
    Meio,
    /// O meio da caixa, no ponto mais baixo.
    Base,
    Topo,
    /// Onde a área se prende no resto da peça.
    Borda,
    /// A origem da própria peça.
    Peca,
}

impl Ponto {
    pub fn achar(&self, quem: &Quem, cena: &Cena, alvo: &[usize]) -> Result<DVec3, String> {
        let lugar = match self {
            Self::Xyz(p) => return Ok(DVec3::from(*p)),
            Self::Nome(l) => l,
        };
        let caixa = || quem.caixa(cena, alvo);
        Ok(match lugar {
            Lugar::Origem => DVec3::ZERO,
            Lugar::Borda => quem.centro,
            Lugar::Peca => cena.matriz(alvo[0]).translation,
            Lugar::Meio => (caixa().0 + caixa().1) / 2.0,
            Lugar::Base | Lugar::Topo => {
                let (a, b) = caixa();
                let z = if *lugar == Lugar::Base { a.z } else { b.z };
                ((a + b) / 2.0).with_z(z)
            }
        })
    }
}

/// Uma direção: três números, ou um nome.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Direcao {
    Xyz([f64; 3]),
    Nome(Rumo),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Rumo {
    X,
    Y,
    Z,
    /// Para onde a área olha.
    Normal,
}

/// De quem são os eixos X, Y e Z do pedido.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Orientacao {
    #[default]
    Global,
    /// Da peça.
    Local,
    /// Z para onde a área olha.
    Normal,
    /// De quem olha a figura: X para a direita da tela, Y para cima e Z para o olho.
    Vista(String),
}

impl Orientacao {
    pub fn base(&self, quem: &Quem, cena: &Cena, alvo: &[usize]) -> Result<DMat3, String> {
        Ok(match self {
            Self::Global => DMat3::IDENTITY,
            Self::Local => {
                let m = cena.matriz(alvo[0]).matrix3;
                let l = [m.x_axis, m.y_axis, m.z_axis].map(DVec3::normalize_or_zero);
                DMat3::from_cols(l[0], l[1], l[2])
            }
            Self::Normal => {
                let z = quem.normal(cena, alvo)?;
                let x = z.any_orthonormal_vector();
                DMat3::from_cols(x, z.cross(x), z)
            }
            Self::Vista(v) => Camera::da_vista(v, DVec3::ZERO)?.base(),
        })
    }
}

impl Direcao {
    /// A direção com tamanho 1, nos eixos de `base`.
    pub fn achar(
        &self,
        base: DMat3,
        quem: &Quem,
        cena: &Cena,
        alvo: &[usize],
    ) -> Result<DVec3, String> {
        let d = match self {
            Self::Xyz(d) => base * DVec3::from(*d),
            Self::Nome(Rumo::X) => base.x_axis,
            Self::Nome(Rumo::Y) => base.y_axis,
            Self::Nome(Rumo::Z) => base.z_axis,
            Self::Nome(Rumo::Normal) => quem.normal(cena, alvo)?,
        };
        d.try_normalize()
            .ok_or_else(|| "a direção não pode ser 0,0,0".into())
    }
}

/// Encaixa o destino num passo certo ou em outra peça.
#[derive(Clone, Debug, PartialEq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Ima {
    /// O deslocamento vira múltiplo de tantos mm em cada eixo.
    PassoMm(f64),
    /// O ponto de referência gruda no vértice mais perto de outra peça.
    Vertice(f64),
    /// Gruda na aresta mais perto.
    Aresta(f64),
    /// Gruda na superfície mais perto.
    Face(f64),
}

impl Ima {
    /// Troca o deslocamento de quem sai de `de`. O número de cada encaixe é até quantos
    /// mm do destino ele procura.
    pub fn puxar(
        &self,
        de: DVec3,
        passo: DVec3,
        cena: &Cena,
        alvo: &[usize],
    ) -> Result<DVec3, String> {
        let alcance = match *self {
            Self::PassoMm(mm) if mm > 0.0 => return Ok((passo / mm).round() * mm),
            Self::Vertice(mm) | Self::Aresta(mm) | Self::Face(mm) if mm > 0.0 => mm,
            _ => return Err("o ímã precisa de uma medida maior que zero".into()),
        };
        let destino = de + passo;
        let mut melhor: Option<(f64, DVec3)> = None;
        let mut provar = |p: DVec3| {
            let d = p.distance(destino);
            if d <= alcance && melhor.is_none_or(|m| d < m.0) {
                melhor = Some((d, p));
            }
        };
        for i in (0..cena.objetos.len()).filter(|i| !alvo.contains(i)) {
            let m = cena.malha_no_lugar(i);
            let a = Arvore::nova(&m);
            let r = DVec3::splat(alcance);
            for f in a.na_caixa(destino - r, destino + r) {
                let c = a.cantos(f);
                match self {
                    Self::Vertice(_) => c.into_iter().for_each(&mut provar),
                    Self::Face(_) => provar(ponto_no_triangulo(destino, c)),
                    _ => (0..3).for_each(|k| provar(na_reta(destino, c[k], c[(k + 1) % 3]))),
                }
            }
        }
        let achou = melhor.ok_or(format!(
            "o ímã não achou nada de outra peça a até {alcance} mm do destino"
        ))?;
        Ok(achou.1 - de)
    }
}

pub fn na_reta(p: DVec3, a: DVec3, b: DVec3) -> DVec3 {
    let u = b - a;
    let t = (p - a).dot(u) / u.length_squared().max(1e-30);
    a + u * t.clamp(0.0, 1.0)
}

/// Um plano: um ponto dele e para onde olha.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Plano {
    pub ponto: [f64; 3],
    pub normal: [f64; 3],
}

impl Plano {
    /// O ponto e a normal com tamanho 1.
    pub fn abrir(&self) -> Result<(DVec3, DVec3), String> {
        let n = DVec3::from(self.normal).try_normalize();
        let n = n.ok_or("a normal do plano não pode ser 0,0,0")?;
        Ok((DVec3::from(self.ponto), n))
    }

    /// O plano X = `x` ou `plano`: um dos dois, e só um.
    pub fn um_so(x: Option<f64>, plano: Option<&Self>) -> Result<(DVec3, DVec3), String> {
        match (x, plano) {
            (Some(x), None) => Ok((DVec3::X * x, DVec3::X)),
            (None, Some(p)) => p.abrir(),
            _ => Err("diga onde fica o espelho: plano_x ou plano, um só".into()),
        }
    }

    /// O espelho no plano que passa em `c` e olha para `n`.
    pub fn espelho((c, n): (DVec3, DVec3)) -> DAffine3 {
        let p = |v| Self::refletir((c, n), v);
        let zero = p(DVec3::ZERO);
        let [x, y, z] = DVec3::AXES.map(|v| p(v) - zero);
        DAffine3::from_mat3_translation(DMat3::from_cols(x, y, z), zero)
    }

    pub fn refletir((c, n): (DVec3, DVec3), p: DVec3) -> DVec3 {
        p - n * (2.0 * (p - c).dot(n))
    }
}
