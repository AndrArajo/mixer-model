//! Espelhar uma peça inteira ou copiar o outro lado da figura para uma área.

use crate::operacoes::{Eixo, Parte, Plano, Ponto, Quem, registro::operacao};
use crate::{
    Arvore, Cena,
    contrato::{Dado, Exigencia, Operacao},
    obra::{Obra, em_f32},
    onde::Onde,
};
use glam::DVec3;
use rayon::prelude::*;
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
    /// Quanto a área pode mudar, em mm. Se o outro lado for mais diferente, recusa.
    #[serde(default = "cinco")]
    #[schemars(range(min = 0.01, max = 50.0))]
    pub max_mm: f64,
    /// Só esta parte, com queda suave. Sem ela, a área do pedido.
    pub regiao: Option<Parte>,
}

/// Até quantas vezes a distância do ponto mais perto a reta da normal pode andar.
const RETO: f64 = 3.0;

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
        let malhas: Vec<_> = alvo.iter().map(|&i| cena.malha_no_lugar(i)).collect();
        let arvores: Vec<_> = malhas.iter().map(Arvore::nova).collect();
        let origem = Plano::refletir(plano, DVec3::ZERO);
        // O lugar em que o vértice, que olha para `n`, fica igual ao outro lado.
        let reflete = |p: DVec3, n: DVec3| -> Option<DVec3> {
            let (q, n) = (Plano::refletir(plano, p), Plano::refletir(plano, n) - origem);
            let l = arvores.iter().filter_map(|a| a.mais_perto(q, self.max_mm));
            let perto = l.min_by(|a, b| a.distancia.total_cmp(&b.distancia))?;
            // Andar pela normal acerta a ponta de um calombo; o ponto mais perto, só o lado
            // dele. Se a reta passa longe, vale o mais perto.
            let alcance = (perto.distancia * RETO).min(self.max_mm);
            let raios = arvores.iter().flat_map(|a| [n, -n].map(|d| a.raio(q, d, alcance)));
            let mesma = raios.flatten().filter(|b| b.normal.dot(n) > 0.0);
            let reta = mesma.min_by(|a, b| a.distancia.total_cmp(&b.distancia));
            Some(Plano::refletir(plano, reta.map_or(perto.ponto, |b| b.ponto)))
        };
        for (k, &i) in alvo.iter().enumerate() {
            let mut o = Obra::abrir(cena, i);
            let normais = o.normais(&|_| true);
            let novos: Option<Vec<DVec3>> = (o.p.par_iter().zip(normais).enumerate())
                .map(|(v, (&p, n))| {
                    let peso = quem.de(k, v, p);
                    if peso == 0.0 {
                        return Some(p);
                    }
                    let q = reflete(p, n)?;
                    Some(if em_f32(p) == em_f32(q) { p } else { p.lerp(q, peso) })
                })
                .collect();
            o.p = novos.ok_or_else(|| {
                format!(
                    "o outro lado do espelho é diferente demais: há ponto a mais de {} mm. \
                     Confira o plano ou aumente max_mm",
                    self.max_mm
                )
            })?;
            o.fechar(cena, i);
        }
        Ok(())
    }
}
