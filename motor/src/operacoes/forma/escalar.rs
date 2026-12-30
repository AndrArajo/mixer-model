//! Aumenta ou diminui a figura, uma peça ou uma área.

use crate::operacoes::{Parte, Peso, Ponto, Quem, mover, registro::operacao};
use crate::{
    Cena,
    contrato::{Dado, Operacao, mais_perto_de},
    onde::Onde,
    zona::Zona,
};
use glam::DVec3;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

/// Maior lado da figura que ainda faz sentido imprimir, em mm.
const MAIOR_LADO: f64 = 1000.0;
const MENOR_LADO: f64 = 1.0;
/// A medida pedida precisa sair com menos erro do que isto, em mm.
const ERRO: f64 = 0.001;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Escalar {
    /// 1,1 aumenta 10%. Três números: um por eixo. Com `medida_mm`, o tamanho final da
    /// área ou da peça, no `eixo` ou no maior lado.
    pub fator: Fator,
    /// Ponto que fica parado, em x,y,z ou pelo nome. Sem ele vale a origem, no chão; numa área, onde ela se
    /// prende no resto; com `regiao`, o meio dela.
    pub centro: Option<Ponto>,
    /// Só esta parte, com queda suave. Sem ela, a área do pedido ou a peça inteira.
    pub regiao: Option<Parte>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Fator {
    Igual(#[schemars(range(min = 0.001, max = 1000.0))] f64),
    PorEixo(#[schemars(inner(range(min = 0.001, max = 1000.0)))] [f64; 3]),
    Medida(Medida),
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Medida {
    #[schemars(range(min = 0.1, max = 1000.0))]
    pub medida_mm: f64,
    pub eixo: Option<Eixo>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Eixo {
    X,
    Y,
    Z,
}

impl Eixo {
    pub fn vetor(self) -> DVec3 {
        DVec3::AXES[self as usize]
    }
}

/// Acha o fator que leva os pontos à medida pedida. Cada ponto vem com o seu peso.
fn fator_da_medida(m: &Medida, c: DVec3, pontos: &[(DVec3, f64)]) -> Result<f64, String> {
    let lado = |f: f64| {
        let l = pontos
            .iter()
            .map(|&(p, w)| escalado(p, c, DVec3::splat(f), w));
        let vazia = (DVec3::INFINITY, DVec3::NEG_INFINITY);
        let (a, b) = l.fold(vazia, |s, p| (s.0.min(p), s.1.max(p)));
        m.eixo
            .map_or((b - a).max_element(), |e| (b - a)[e as usize])
    };
    let (mut de, mut ate) = (0.01_f64, 100.0_f64);
    for _ in 0..60 {
        let meio = (de * ate).sqrt();
        if lado(meio) < m.medida_mm {
            de = meio;
        } else {
            ate = meio;
        }
    }
    let f = (de * ate).sqrt();
    if (lado(f) - m.medida_mm).abs() > ERRO {
        return Err(format!(
            "não dá para chegar a {} mm: hoje são {:.2} mm, e o que se prende no resto da \
             figura não muda de tamanho",
            m.medida_mm,
            lado(1.0)
        ));
    }
    Ok(f)
}

fn escalado(p: DVec3, c: DVec3, f: DVec3, peso: f64) -> DVec3 {
    if peso == 0.0 {
        p
    } else {
        c + (p - c) * (DVec3::ONE + (f - 1.0) * peso)
    }
}

/// O maior lado da figura inteira precisa continuar imprimível.
pub(in crate::operacoes) fn conferir_lado(cena: &Cena) -> Result<(), String> {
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

operacao! {
    Escalar: "escalar",
    "aumenta ou diminui a figura, uma peça ou uma área",
    ["aumentar", "diminuir", "altura", "tamanho", "maior", "menor", "esticar", "encolher"],
    altera [Dado::Forma], exige [], ate MAIOR_LADO;

    fn zona(&self) -> Option<Zona> {
        self.regiao.as_ref().and_then(Parte::zona)
    }

    fn folga(&self) -> f64 {
        MAIOR_LADO
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let mut quem = Parte::quem(self.regiao.as_ref(), cena, alvo, onde)?;
        let c = match &self.centro {
            Some(p) => p.achar(&quem, cena, alvo)?,
            None => quem.centro,
        };
        let achar = |quem: &Quem| {
            Ok::<_, String>(match &self.fator {
                Fator::Igual(f) => DVec3::splat(*f),
                Fator::PorEixo(f) => DVec3::from(*f),
                Fator::Medida(m) => DVec3::splat(fator_da_medida(m, c, &quem.pontos(cena, alvo))?),
            })
        };
        let mut f = achar(&quem);
        if self.regiao.is_none() && let Peso::Area(p) = &quem.peso {
            // Começa na queda mais curta e só alonga enquanto a mudança pedir mais. O
            // fator da medida depende da queda: por isso as voltas.
            let mut queda = p.queda_para(0.0);
            for _ in 0..40 {
                let Peso::Area(p) = &mut quem.peso else { break };
                p.com_queda(queda);
                f = achar(&quem);
                let Peso::Area(p) = &quem.peso else { break };
                let muda = f.as_ref().map_or(f64::MAX, |f| (*f - 1.0).abs().max_element());
                let precisa = p.queda_para(muda);
                if precisa <= queda * 1.001 {
                    break;
                }
                queda = precisa;
            }
        }
        let f = f?;
        mover(cena, alvo, &quem, |p, peso| escalado(p, c, f, peso));
        conferir_lado(cena)
    }

    fn menores(&self) -> Vec<Value> {
        match &self.fator {
            Fator::Igual(f) => mais_perto_de(1.0, *f).into_iter().map(|f| json!({"fator": f})).collect(),
            _ => vec![],
        }
    }
}
