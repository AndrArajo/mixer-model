//! Mover, girar, puxar e inflar, na figura, numa peça ou numa área.

use crate::operacoes::{
    Direcao, Ima, Orientacao, Parte, Ponto, Quem, apoio::Rumo, escalar::conferir_lado, mover,
    registro::operacao,
};
use crate::{
    Cena,
    contrato::{Dado, Operacao, mais_perto_de},
    obra::Obra,
    onde::Onde,
    zona::Zona,
};
use glam::{DQuat, DVec3, EulerRot};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

/// Ninguém anda mais do que isto num pedido, em mm.
const LONGE: f64 = 1000.0;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Girar {
    /// Quantos graus, no sentido contrário ao do relógio de quem olha contra o eixo.
    #[schemars(range(min = -360.0, max = 360.0))]
    pub graus: f64,
    /// Em volta de quê: `x`, `y`, `z`, `normal` ou três números. Sem dizer, Z.
    pub eixo: Option<Direcao>,
    /// De quem são os eixos: da cena, da peça, da normal da área ou de uma vista.
    #[serde(default)]
    pub orientacao: Orientacao,
    /// Ponto que fica parado. Sem ele, onde a área se prende ou o meio da peça.
    pub centro: Option<Ponto>,
    /// Só esta parte, com queda suave. Sem ela, a área do pedido ou a peça inteira.
    pub regiao: Option<Parte>,
}

/// O centro pedido ou, sem ele, onde a área se prende e o meio de quem não é área.
fn centro(p: Option<&Ponto>, quem: &Quem, cena: &Cena, alvo: &[usize]) -> Result<DVec3, String> {
    match p {
        Some(p) => p.achar(quem, cena, alvo),
        None if quem.e_todos() => {
            let (a, b) = quem.caixa(cena, alvo);
            Ok((a + b) / 2.0)
        }
        None => Ok(quem.centro),
    }
}

operacao! {
    Girar: "girar",
    "gira a figura, uma peça ou uma área em volta de um eixo",
    ["girar", "rodar", "virar", "inclinar", "torta"],
    altera [Dado::Forma], exige [], ate LONGE;

    fn zona(&self) -> Option<Zona> {
        self.regiao.as_ref().and_then(Parte::zona)
    }

    fn folga(&self) -> f64 {
        LONGE
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let quem = Parte::quem(self.regiao.as_ref(), cena, alvo, onde)?;
        let base = self.orientacao.base(&quem, cena, alvo)?;
        let eixo = self.eixo.unwrap_or(Direcao::Nome(Rumo::Z));
        let eixo = eixo.achar(base, &quem, cena, alvo)?;
        let c = centro(self.centro.as_ref(), &quem, cena, alvo)?;
        let angulo = self.graus.to_radians();
        mover(cena, alvo, &quem, |p, peso| {
            c + DQuat::from_axis_angle(eixo, angulo * peso) * (p - c)
        });
        Ok(())
    }

    fn menores(&self) -> Vec<Value> {
        let l = mais_perto_de(0.0, self.graus).into_iter();
        l.map(|g| json!({"graus": g})).collect()
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Puxar {
    /// Quantos mm em cada eixo.
    #[schemars(inner(range(min = -1000.0, max = 1000.0)))]
    pub vetor: [f64; 3],
    /// De quem são os eixos: da cena, da peça, da normal da área ou de uma vista.
    #[serde(default)]
    pub orientacao: Orientacao,
    /// Encaixe: `passo_mm`, ou `vertice`, `aresta` ou `face` de outra peça a até tantos mm.
    pub ima: Option<Ima>,
    /// Ponto que o ímã leva até o encaixe. Sem ele, o meio da área ou da peça.
    pub referencia: Option<Ponto>,
    /// Só esta parte, com queda suave. Sem ela, a área do pedido ou a peça inteira.
    pub regiao: Option<Parte>,
}

operacao! {
    Puxar: "puxar",
    "move a figura, uma peça ou uma área em mm",
    ["mover", "puxar", "empurrar", "arrastar", "afastar", "deslocar"],
    altera [Dado::Forma], exige [], ate LONGE;

    fn zona(&self) -> Option<Zona> {
        self.regiao.as_ref().and_then(Parte::zona)
    }

    fn folga(&self) -> f64 {
        LONGE
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let quem = Parte::quem(self.regiao.as_ref(), cena, alvo, onde)?;
        let mut v = self.orientacao.base(&quem, cena, alvo)? * DVec3::from(self.vetor);
        if let Some(i) = &self.ima {
            let meio = self.referencia.unwrap_or(Ponto::Nome(crate::operacoes::apoio::Lugar::Meio));
            v = i.puxar(meio.achar(&quem, cena, alvo)?, v, cena, alvo)?;
        }
        mover(cena, alvo, &quem, |p, peso| p + v * peso);
        Ok(())
    }

    fn menores(&self) -> Vec<Value> {
        let parte = |f: f64| self.vetor.map(|v| (v * f * 100.0).round() / 100.0);
        let l = [0.75, 0.5, 0.25].map(parte).into_iter();
        l.filter(|v| *v != [0.0; 3]).map(|v| json!({"vetor": v})).collect()
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Inflar {
    /// Quantos mm cada ponto anda para fora. Negativo murcha.
    #[schemars(range(min = -50.0, max = 50.0))]
    pub mm: f64,
    /// Só esta parte, com queda suave. Sem ela, a área do pedido ou a peça inteira.
    pub regiao: Option<Parte>,
}

operacao! {
    Inflar: "inflar",
    "engorda ou emagrece a superfície, cada ponto para onde ele olha",
    ["inflar", "engordar", "emagrecer", "encher", "murchar", "volume"],
    altera [Dado::Forma], exige [], ate 50.0;

    fn zona(&self) -> Option<Zona> {
        self.regiao.as_ref().and_then(Parte::zona)
    }

    fn folga(&self) -> f64 {
        self.mm.abs() + 0.01
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let quem = Parte::quem(self.regiao.as_ref(), cena, alvo, onde)?;
        for (k, &i) in alvo.iter().enumerate() {
            let mut o = Obra::abrir(cena, i);
            let n = o.normais(&|_| true);
            for (v, (p, n)) in o.p.iter_mut().zip(n).enumerate() {
                *p += n * self.mm * quem.de(k, v, *p);
            }
            o.fechar(cena, i);
        }
        Ok(())
    }

    fn menores(&self) -> Vec<Value> {
        let l = mais_perto_de(0.0, self.mm).into_iter();
        l.map(|mm| json!({"mm": mm})).collect()
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Transformar {
    /// Altura final da figura, em mm. Vem antes de `escala`.
    #[schemars(range(min = 1.0, max = 1000.0))]
    pub altura_mm: Option<f64>,
    /// Vezes o tamanho em cada eixo.
    #[schemars(inner(range(min = 0.001, max = 1000.0)))]
    pub escala: Option<[f64; 3]>,
    /// Graus em volta de X, depois de Y e depois de Z, pelo meio da figura.
    #[schemars(inner(range(min = -360.0, max = 360.0)))]
    pub rotacao_graus: Option<[f64; 3]>,
    /// Quantos mm em cada eixo, por último.
    #[schemars(inner(range(min = -1000.0, max = 1000.0)))]
    pub mover: Option<[f64; 3]>,
    /// Deixar o ponto mais baixo em Z = 0. Sem dizer, sim.
    pub apoiar_chao: Option<bool>,
    /// Deixar o meio da figura em X = 0 e Y = 0.
    #[serde(default)]
    pub centralizar_xy: bool,
}

operacao! {
    Transformar: "transformar",
    "muda de uma vez a altura, a escala, o giro e o lugar das peças inteiras",
    ["transformar", "altura", "posicionar", "chão", "centralizar", "girar", "mover"],
    altera [Dado::Forma], exige [], ate LONGE;

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        if onde.dita() {
            return Err("transformar vale para a peça inteira. Numa área, use escalar, girar ou \
                        puxar"
                .into());
        }
        let quem = Quem::todos();
        let (a, b) = quem.caixa(cena, alvo);
        let meio = (a + b) / 2.0;
        let mut escala = self.escala.map_or(DVec3::ONE, DVec3::from);
        if let Some(h) = self.altura_mm {
            if b.z - a.z <= 0.0 {
                return Err("a figura não tem altura para esticar".into());
            }
            escala *= h / (b.z - a.z);
        }
        let [x, y, z] = self.rotacao_graus.unwrap_or_default().map(f64::to_radians);
        let giro = DQuat::from_euler(EulerRot::ZYX, z, y, x);
        mover(cena, alvo, &quem, |p, _| meio + giro * ((p - meio) * escala));
        let (a, b) = quem.caixa(cena, alvo);
        let mut passo = DVec3::ZERO;
        if self.apoiar_chao.unwrap_or(true) {
            passo.z = -a.z;
        }
        if self.centralizar_xy {
            passo -= ((a + b) / 2.0).with_z(0.0);
        }
        passo += self.mover.map_or(DVec3::ZERO, DVec3::from);
        if passo != DVec3::ZERO {
            mover(cena, alvo, &quem, |p, _| p + passo);
        }
        conferir_lado(cena)
    }
}
