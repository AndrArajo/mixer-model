//! Copiar a peça inteira nela mesma: espelho com costura no meio, fila e roda.

use crate::operacoes::{Eixo, Plano, corte::espelhar_e_colar, registro::operacao};
use crate::{
    Cena,
    contrato::{Dado, Operacao},
    obra::Obra,
    onde::Onde,
};
use glam::{DAffine3, DQuat, DVec3};
use schemars::JsonSchema;
use serde::Deserialize;

const CABEM: usize = 8_000_000;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Espelho {
    /// O espelho é o plano X = tantos mm.
    #[schemars(range(min = -1000.0, max = 1000.0))]
    pub plano_x: Option<f64>,
    /// Um espelho em qualquer direção: `ponto` e `normal`.
    pub plano: Option<Plano>,
    /// Vértice a até tantos mm do seu reflexo vira um só com ele.
    #[serde(default = "milesimo")]
    #[schemars(range(min = 0.0, max = 5.0))]
    pub unir_mm: f64,
}

fn milesimo() -> f64 {
    0.001
}

operacao! {
    Espelho: "espelho",
    "junta à peça a cópia espelhada dela, costurando no meio",
    ["espelho", "completar metade", "copiar outro lado", "simetria"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 1000.0;

    fn copias(&self) -> Vec<DAffine3> {
        let p = Plano::um_so(self.plano_x, self.plano.as_ref());
        p.map(Plano::espelho).into_iter().collect()
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let (c, n) = Plano::um_so(self.plano_x, self.plano.as_ref())?;
        inteiras(cena, alvo, onde)?;
        for &i in alvo {
            let mut o = Obra::abrir(cena, i);
            let d: Vec<f64> = o
                .p
                .iter()
                .map(|p| (*p - c).dot(n))
                .map(|d| if d.abs() * 2.0 <= self.unir_mm { 0.0 } else { d })
                .collect();
            espelhar_e_colar(&mut o, (c, n), &d);
            o.fechar(cena, i);
        }
        Ok(())
    }
}

/// Estas operações agem na peça inteira: área é erro.
pub(in crate::operacoes) fn inteiras(
    cena: &Cena,
    alvo: &[usize],
    onde: &Onde,
) -> Result<(), String> {
    if onde.dita()
        || onde
            .pedacos(cena, alvo)?
            .iter()
            .any(|x| x.1.faces.contains(&false))
    {
        return Err("isto vale para a peça inteira: separe a área antes, com separar".into());
    }
    Ok(())
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Repetir {
    /// Quantas ao todo, contando a original.
    #[schemars(range(min = 2, max = 1000))]
    pub vezes: u32,
    /// Quantos mm cada uma fica da anterior.
    #[serde(default)]
    #[schemars(inner(range(min = -1000.0, max = 1000.0)))]
    pub passo: [f64; 3],
    /// Quantos graus cada uma gira a mais que a anterior.
    #[serde(default)]
    #[schemars(range(min = -360.0, max = 360.0))]
    pub graus: f64,
    /// Em volta de que eixo elas giram.
    #[serde(default = "em_z")]
    pub eixo: Eixo,
    /// Por onde passa o eixo do giro.
    #[serde(default)]
    pub centro: [f64; 3],
}

fn em_z() -> Eixo {
    Eixo::Z
}

operacao! {
    Repetir: "repetir",
    "repete a peça em fila ou em roda, tudo numa peça só",
    ["repetir", "fila", "em volta", "roda", "várias iguais", "matriz"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 1000.0;

    fn copias(&self) -> Vec<DAffine3> {
        (1..self.vezes).map(|n| self.copia(n)).collect()
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        if self.passo == [0.0; 3] && self.graus == 0.0 {
            return Err("diga passo ou graus: as cópias ficariam no mesmo lugar".into());
        }
        inteiras(cena, alvo, onde)?;
        for &i in alvo {
            let uma = Obra::abrir(cena, i);
            cabe(uma.t.len().saturating_mul(self.vezes as usize))?;
            let mut o = uma.clone();
            for n in 1..self.vezes {
                let copia = self.copia(n);
                let mut outra = uma.clone();
                outra.p.iter_mut().for_each(|p| *p = copia.transform_point3(*p));
                outra.mexida();
                o.juntar(&outra);
            }
            o.fechar(cena, i);
        }
        Ok(())
    }
}

impl Repetir {
    /// O lugar da cópia `n`: gira em volta do centro e anda.
    fn copia(&self, n: u32) -> DAffine3 {
        let c = DVec3::from(self.centro);
        let graus = self.graus * f64::from(n);
        let giro = DQuat::from_axis_angle(self.eixo.vetor(), graus.to_radians());
        let passo = DVec3::from(self.passo) * f64::from(n);
        DAffine3::from_rotation_translation(giro, c - giro * c + passo)
    }
}

pub(in crate::operacoes) fn cabe(seriam: usize) -> Result<(), String> {
    if seriam > CABEM {
        return Err(format!("daria {seriam} triângulos; o limite é {CABEM}"));
    }
    Ok(())
}
