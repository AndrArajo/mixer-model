//! Espelhar uma peça inteira ou copiar o outro lado da figura para uma área.

use super::copiar::{encostar, so_estas};
use crate::operacoes::{Eixo, Parte, Plano, Ponto, Quem, registro::operacao};
use crate::zona::Zona;
use crate::{
    Cena,
    contrato::{Dado, Exigencia, Operacao},
    obra::Obra,
    onde::Onde,
};
use glam::DVec3;
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Espelhar {
    /// O eixo que troca de lado: `x` troca a direita com a esquerda.
    pub eixo: Eixo,
    /// Ponto por onde passa o espelho. Sem ele, o meio da peça.
    pub centro: Option<Ponto>,
}

operacao! {
    Espelhar: "espelhar",
    "vira a peça inteira como num espelho",
    ["espelhar", "espelho", "inverter lado", "trocar lado"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 1000.0;

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        if onde.dita() {
            return Err("espelhar vira a peça inteira. Para copiar o outro lado numa área, \
                        use espelhar_regiao".into());
        }
        let quem = Quem::todos();
        let meio = Ponto::Nome(crate::operacoes::apoio::Lugar::Meio);
        let c = self.centro.unwrap_or(meio).achar(&quem, cena, alvo)?;
        let plano = (c, self.eixo.vetor());
        for &i in alvo {
            let mut o = Obra::abrir(cena, i);
            o.p.iter_mut().for_each(|p| *p = Plano::refletir(plano, *p));
            o.avesso();
            o.fechar(cena, i);
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EspelharRegiao {
    /// O espelho é o plano X = tantos mm, que separa a direita da esquerda.
    #[schemars(range(min = -1000.0, max = 1000.0))]
    pub plano_x: Option<f64>,
    /// Um espelho em qualquer direção: `ponto` e `normal`.
    pub plano: Option<Plano>,
    /// A área de lá que serve de modelo, em palavras. O que não tem par nela acompanha os
    /// vizinhos. Sem isto, vale tudo o que estiver do outro lado do espelho.
    pub de: Option<String>,
    /// Quanto a área pode mudar, em mm. Se o outro lado for mais diferente, recusa.
    #[serde(default = "cinco")]
    #[schemars(range(min = 0.01, max = 50.0))]
    pub max_mm: f64,
    /// Só esta parte, com queda suave. Sem ela, a área do pedido.
    pub regiao: Option<Parte>,
}

fn cinco() -> f64 {
    5.0
}

operacao! {
    EspelharRegiao: "espelhar_regiao",
    "deixa a área igual ao que está do outro lado do espelho, sem mudar os triângulos",
    ["espelhar", "simetria", "igualar", "outro lado", "igual ao outro"],
    altera [Dado::Forma], exige [Exigencia::ZonaLocal], ate 50.0;

    fn folga(&self) -> f64 {
        self.max_mm
    }

    fn modelo(&self) -> Option<Zona> {
        self.de.clone().map(Zona::Area)
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let plano = match (self.plano_x, &self.plano) {
            (Some(x), None) => (DVec3::X * x, DVec3::X),
            (None, Some(p)) => p.abrir()?,
            _ => return Err("diga onde fica o espelho: plano_x ou plano, um só".into()),
        };
        let quem = Parte::quem(self.regiao.as_ref(), cena, alvo, onde)?;
        if quem.e_todos() {
            return Err("diga a área que vai ficar igual ao outro lado".into());
        }
        let malhas: Vec<_> = match onde.modelo() {
            Some(l) => (0..cena.objetos.len()).map(|i| so_estas(cena.malha_no_lugar(i), &l[i])).collect(),
            None => alvo.iter().map(|&i| cena.malha_no_lugar(i)).collect(),
        };
        encostar(cena, alvo, &quem, &malhas, Some(plano), self.max_mm)
    }
}
