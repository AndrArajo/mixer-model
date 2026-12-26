use super::{Area, mover};
use crate::{
    Cena,
    contrato::{Dado, Exigencia, Operacao},
    regiao::Forma,
    zona::Zona,
};
use glam::DVec3;
use schemars::JsonSchema;
use serde::Deserialize;

/// Maior lado da figura que ainda faz sentido imprimir, em mm.
const MAIOR_LADO: f64 = 1000.0;
const MENOR_LADO: f64 = 1.0;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Escalar {
    /// 1,1 aumenta 10%. Com três números, um para cada eixo.
    pub fator: Fator,
    /// Ponto que fica parado. Sem ele vale a origem, no chão; com `regiao`, o meio dela.
    pub centro: Option<[f64; 3]>,
    /// Só esta parte, com queda suave. Sem ela, a peça inteira.
    pub regiao: Option<Parte>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Fator {
    Igual(#[schemars(range(min = 0.001, max = 1000.0))] f64),
    PorEixo(#[schemars(inner(range(min = 0.001, max = 1000.0)))] [f64; 3]),
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Parte {
    Inteira(Inteira),
    Area(Area),
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Inteira {
    Tudo,
}

impl Escalar {
    fn area(&self) -> Option<&Area> {
        match &self.regiao {
            Some(Parte::Area(a)) => Some(a),
            _ => None,
        }
    }
}

impl Operacao for Escalar {
    const NOME: &'static str = "escalar";
    const DESCRICAO: &'static str = "aumenta ou diminui a figura, uma peça ou uma área";
    const SERVE_PARA: &'static [&'static str] = &[
        "aumentar", "diminuir", "altura", "tamanho", "maior", "menor", "esticar", "encolher",
    ];
    const ALTERA: &'static [Dado] = &[Dado::Forma];
    const EXIGE: &'static [Exigencia] = &[];
    const MUDANCA_MAX_MM: f64 = MAIOR_LADO;

    fn zona(&self) -> Option<Zona> {
        let Parte::Area(a) = self.regiao.as_ref()? else {
            // Quem escreveu "tudo" já disse a área.
            return Some(Zona::Tudo);
        };
        Some(Zona::Forma(match *a {
            Area::Esfera { centro, raio, .. } => Forma::Esfera { centro, raio },
            Area::Caixa { min, max, borda } => Forma::Caixa {
                min: min.map(|c| c - borda),
                max: max.map(|c| c + borda),
            },
        }))
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let f = match self.fator {
            Fator::Igual(f) => DVec3::splat(f),
            Fator::PorEixo(f) => DVec3::from(f),
        };
        let area = self.area();
        let meio = area.map_or(DVec3::ZERO, Area::centro);
        let c = self.centro.map_or(meio, DVec3::from);
        mover(cena, alvo, |p| {
            let peso = area.map_or(1.0, |a| a.peso(p));
            if peso == 0.0 {
                p
            } else {
                c + (p - c) * (DVec3::ONE + (f - 1.0) * peso)
            }
        });
        let (mut a, mut b) = (DVec3::INFINITY, DVec3::NEG_INFINITY);
        for i in 0..cena.objetos.len() {
            if !cena.objetos[i].malha.posicoes.is_empty() {
                let m = cena.malha_no_lugar(i).medir();
                a = a.min(m.minimo.into());
                b = b.max(m.maximo.into());
            }
        }
        let lado = (b - a).max_element();
        if !(MENOR_LADO..=MAIOR_LADO).contains(&lado) {
            return Err(format!(
                "a figura ficaria com {lado:.1} mm; o limite é de {MENOR_LADO} a {MAIOR_LADO} mm"
            ));
        }
        Ok(())
    }
}
