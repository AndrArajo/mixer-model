//! As operações do motor, cada uma com o seu contrato.

mod apoio;
mod de_fora;
mod entre_pecas;
mod forma;
mod malha;
mod pilha;
mod registro;
mod selecao;
mod solido;

// As pastas só organizam: aqui dentro cada arquivo é chamado pelo próprio nome.
use de_fora::{entrada, logo, trocas};
use entre_pecas::{destacar, encaixar, pecas, repartir};
use forma::{copiar, deformar, escalar, espelhar, mover, repetir, traco};
use malha::{
    alisar, arrumar, corte, desencostar, furos, normais, refazer, sobras, subdividir_liso,
    superficie,
};
use solido::{criar, parede, por_formula, solidos, vao, volume};

pub(crate) use apoio::na_reta;
pub use apoio::{Direcao, Ima, Orientacao, Plano, Ponto};
pub(crate) use destacar::destacar;
pub(crate) use encaixar::{cabe, deitado as pino_deitado, torneada};
pub use escalar::{Eixo, Escalar};
pub use pilha::{com_modificadores, copias};
pub(crate) use refazer::reduzir;
pub use registro::registrar;

use crate::{
    Cena,
    obra::{Obra, em_f32},
    onde::{Curva, Onde, Pesos, suave},
    regiao::Forma,
    zona::Zona,
};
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
        let queda = |t: f64, nucleo: f64| 1.0 - suave((t - nucleo) / (1.0 - nucleo).max(1e-6));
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

/// O campo `regiao` das operações que mexem no lugar dos vértices.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Parte {
    Inteira(Inteira),
    Area(Area),
    Zona(NaZona),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Inteira {
    Tudo,
}

/// A própria zona do pedido, com a queda dita em mm.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NaZona {
    #[schemars(range(min = 0.0, max = 500.0))]
    pub queda_mm: f64,
    #[serde(default)]
    pub curva: Curva,
}

/// Quem se mexe e quanto.
pub enum Peso {
    /// Todos, por inteiro.
    Todos,
    /// Conforme o lugar.
    Lugar(Area),
    /// Conforme a área do pedido, na ordem das peças.
    Area(Pesos),
}

pub struct Quem {
    pub peso: Peso,
    /// O ponto que fica parado quando ninguém diz outro.
    pub centro: DVec3,
}

impl Quem {
    pub fn todos() -> Self {
        Self {
            peso: Peso::Todos,
            centro: DVec3::ZERO,
        }
    }

    pub fn e_todos(&self) -> bool {
        matches!(self.peso, Peso::Todos)
    }

    /// O peso do vértice `v` da peça de posição `k` no alvo, que está em `p`.
    pub fn de(&self, k: usize, v: usize, p: DVec3) -> f64 {
        match &self.peso {
            Peso::Todos => 1.0,
            Peso::Lugar(a) => a.peso(p),
            Peso::Area(l) => l.de(k, v),
        }
    }

    /// Os cantos da caixa da área.
    pub fn caixa(&self, cena: &Cena, alvo: &[usize]) -> (DVec3, DVec3) {
        let vazia = (DVec3::INFINITY, DVec3::NEG_INFINITY);
        let l = self.pontos(cena, alvo).into_iter();
        l.fold(vazia, |s, (p, _)| (s.0.min(p), s.1.max(p)))
    }

    /// Para onde a área olha, em média. Quem olha para todo lado não tem normal.
    pub fn normal(&self, cena: &Cena, alvo: &[usize]) -> Result<DVec3, String> {
        let n = match &self.peso {
            Peso::Area(p) => p.normal,
            _ => {
                let mut soma = DVec3::ZERO;
                for (k, &i) in alvo.iter().enumerate() {
                    let o = Obra::abrir(cena, i);
                    for (t, f) in o.t.iter().zip(0..) {
                        let v = t[0] as usize;
                        soma += o.vetor(f) * self.de(k, v, o.p[v]);
                    }
                }
                let certa = soma.length() > 1e-6;
                soma.normalize_or_zero() * f64::from(u8::from(certa))
            }
        };
        n.try_normalize()
            .ok_or_else(|| "a área olha para todos os lados: diga a direção em x,y,z".into())
    }

    /// Todos os pontos da área, até os que não se mexem, com o peso de cada um.
    pub fn pontos(&self, cena: &Cena, alvo: &[usize]) -> Vec<(DVec3, f64)> {
        let mut l = Vec::new();
        for (k, &i) in alvo.iter().enumerate() {
            let m = cena.matriz(i);
            let p = cena.objetos[i].malha.posicoes.iter().enumerate();
            let p = p.map(|(v, p)| {
                let p = m.transform_point3(DVec3::from(p.map(f64::from)));
                (p, self.de(k, v, p))
            });
            match &self.peso {
                Peso::Area(a) if a.dentro[k].is_empty() => {}
                Peso::Area(a) => l.extend(p.zip(&a.dentro[k]).filter(|x| *x.1).map(|x| x.0)),
                _ => l.extend(p.filter(|x| x.1 > 0.0)),
            }
        }
        l
    }
}

impl Parte {
    /// A área que o próprio parâmetro diz. Quem escreveu "tudo" já disse a dele.
    pub fn zona(&self) -> Option<Zona> {
        Some(match self {
            Self::Inteira(_) => Zona::Tudo,
            Self::Zona(_) => return None,
            Self::Area(Area::Esfera { centro, raio, .. }) => Zona::Forma(Forma::Esfera {
                centro: *centro,
                raio: *raio,
            }),
            Self::Area(Area::Caixa { min, max, borda }) => Zona::Forma(Forma::Caixa {
                min: min.map(|c| c - borda),
                max: max.map(|c| c + borda),
            }),
        })
    }

    /// Junta o `regiao` da operação com a área do pedido. Sem nenhum dos dois, todos se
    /// mexem: se a zona for só um limite, a conferência é que vai dizer que saiu dela.
    pub fn quem(
        parte: Option<&Self>,
        cena: &Cena,
        alvo: &[usize],
        onde: &Onde,
    ) -> Result<Quem, String> {
        let queda = match parte {
            Some(Self::Area(a)) => {
                return Ok(Quem {
                    centro: a.centro(),
                    peso: Peso::Lugar(a.clone()),
                });
            }
            Some(Self::Zona(z)) if onde.e_tudo() => {
                return Err(format!(
                    "queda_mm = {} é a queda na borda da área, e a zona é a figura inteira",
                    z.queda_mm
                ));
            }
            Some(Self::Zona(z)) => Some((z.queda_mm, z.curva)),
            None if onde.dita() => None,
            _ => {
                return Ok(Quem::todos());
            }
        };
        let curva = queda.map_or(Curva::Suave, |q| q.1);
        let p = onde.pesar(cena, alvo, queda.map(|q| q.0), curva)?;
        Ok(Quem {
            centro: p.centro,
            peso: Peso::Area(p),
        })
    }
}

/// Leva cada vértice das peças para onde `f` mandar, em coordenadas da cena. Quem tem
/// peso zero nem é perguntado.
fn mover(cena: &mut Cena, alvo: &[usize], quem: &Quem, f: impl Fn(DVec3, f64) -> DVec3 + Sync) {
    for (k, &i) in alvo.iter().enumerate() {
        let ida = cena.matriz(i);
        let volta = ida.inverse();
        let parada = ida == glam::DAffine3::IDENTITY;
        let l = cena.objetos[i].malha.posicoes.par_iter_mut().enumerate();
        l.for_each(|(v, p)| {
            let q = DVec3::from(p.map(f64::from));
            let q = if parada { q } else { ida.transform_point3(q) };
            let peso = quem.de(k, v, q);
            let r = if peso == 0.0 { q } else { f(q, peso) };
            // Quem não anda não pode perder casas na ida e volta.
            if r != q {
                let r = if parada { r } else { volta.transform_point3(r) };
                *p = em_f32(r);
            }
        });
    }
}
