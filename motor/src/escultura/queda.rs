//! A queda do pincel: quanto cada ponto acompanha, do centro até a borda do carimbo.

use crate::{camera::Camera, onde::Curva};
use glam::DVec3;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Mais pontos do que isto numa curva é erro de quem gerou.
const PONTOS_DA_CURVA: usize = 16;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Queda {
    /// `suave`, `esfera`, `raiz`, `inversa`, `aguda`, `linear`, `constante`, ou a sua: de 2 a
    /// 16 pontos `[d, peso]`, com `d` de 0 na borda a 1 no centro.
    pub curva: Desenho,
    /// Parte do raio, a partir do centro, que anda por inteiro.
    #[schemars(range(min = 0.0, max = 0.95))]
    pub miolo: f64,
    /// Como se mede a distância até o centro.
    pub forma: Alcance,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Desenho {
    Pronta(Curva),
    Propria(Vec<[f64; 2]>),
}

impl Default for Desenho {
    fn default() -> Self {
        Self::Pronta(Curva::Suave)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Alcance {
    /// Em volta do centro, para todo lado.
    #[default]
    Bola,
    /// Só pelo que se vê de uma vista: o carimbo vira um cilindro.
    Vista(Projetada),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Projetada {
    /// De onde se olha, como em `ver`: `frente`, `costas`...
    pub de: String,
    /// Até quantos mm para a frente e para trás do centro. Sem isto pegaria as costas.
    #[schemars(range(min = 0.1, max = 200.0))]
    pub fundo_mm: f64,
}

/// A curva própria já com a inclinação em cada ponto.
#[derive(Clone, Debug, PartialEq)]
struct Suavizada {
    pontos: Vec<[f64; 2]>,
    inclinacao: Vec<f64>,
}

/// Cúbica que passa nos pontos e nunca sobe nem desce além deles: Fritsch e Carlson (1980),
/// com a média harmônica de Fritsch e Butland (1984).
fn suavizar(pontos: &[[f64; 2]]) -> Suavizada {
    let h: Vec<f64> = pontos.windows(2).map(|p| p[1][0] - p[0][0]).collect();
    let s: Vec<f64> = (pontos.windows(2).zip(&h))
        .map(|(p, h)| (p[1][1] - p[0][1]) / h)
        .collect();
    let n = pontos.len();
    // Na ponta, a parábola pelos três primeiros, sem inverter o lado nem passar da conta.
    let ponta = |h0: f64, h1: f64, s0: f64, s1: f64| {
        let m = ((2.0 * h0 + h1) * s0 - h0 * s1) / (h0 + h1);
        if m * s0 <= 0.0 {
            0.0
        } else if s0 * s1 < 0.0 && m.abs() > 3.0 * s0.abs() {
            3.0 * s0
        } else {
            m
        }
    };
    let inclinacao = (0..n).map(|k| {
        if n == 2 {
            s[0]
        } else if k == 0 {
            ponta(h[0], h[1], s[0], s[1])
        } else if k == n - 1 {
            ponta(h[k - 1], h[k - 2], s[k - 1], s[k - 2])
        } else if s[k - 1] * s[k] <= 0.0 {
            0.0
        } else {
            let (a, b) = (2.0 * h[k] + h[k - 1], h[k] + 2.0 * h[k - 1]);
            (a + b) / (a / s[k - 1] + b / s[k])
        }
    });
    Suavizada {
        inclinacao: inclinacao.collect(),
        pontos: pontos.to_vec(),
    }
}

impl Suavizada {
    fn em(&self, d: f64) -> f64 {
        let k = self.pontos.partition_point(|p| p[0] <= d);
        let k = k.clamp(1, self.pontos.len() - 1);
        let ([x0, y0], [x1, y1]) = (self.pontos[k - 1], self.pontos[k]);
        let h = x1 - x0;
        let t = (d - x0) / h;
        let (m0, m1) = (self.inclinacao[k - 1] * h, self.inclinacao[k] * h);
        let (t2, t3) = (t * t, t * t * t);
        let y = (2.0 * t3 - 3.0 * t2 + 1.0) * y0
            + (t3 - 2.0 * t2 + t) * m0
            + (3.0 * t2 - 2.0 * t3) * y1
            + (t3 - t2) * m1;
        y.clamp(0.0, 1.0)
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Conta {
    Pronta(Curva),
    Propria(Suavizada),
}

/// A queda conferida, pronta para a conta.
#[derive(Clone, Debug, PartialEq)]
pub struct Aberta {
    conta: Conta,
    miolo: f64,
    /// Para onde a vista olha e até que fundo, na projetada.
    vista: Option<(DVec3, f64)>,
}

impl Queda {
    pub fn abrir(&self) -> Result<Aberta, String> {
        if !(0.0..=0.95).contains(&self.miolo) {
            return Err(format!("miolo = {}, e vai de 0 a 0,95", self.miolo));
        }
        let conta = match &self.curva {
            Desenho::Pronta(c) => Conta::Pronta(*c),
            Desenho::Propria(l) => {
                conferir_curva(l)?;
                Conta::Propria(suavizar(l))
            }
        };
        let vista = match &self.forma {
            Alcance::Bola => None,
            Alcance::Vista(v) => {
                if !(0.1..=200.0).contains(&v.fundo_mm) {
                    return Err(format!("fundo_mm = {}, e vai de 0,1 a 200", v.fundo_mm));
                }
                let c = Camera::da_vista(&v.de, DVec3::ZERO)?;
                Some((c.base().z_axis, v.fundo_mm))
            }
        };
        Ok(Aberta {
            conta,
            miolo: self.miolo,
            vista,
        })
    }
}

fn conferir_curva(l: &[[f64; 2]]) -> Result<(), String> {
    let n = l.len();
    if !(2..=PONTOS_DA_CURVA).contains(&n) {
        return Err(format!(
            "a curva tem {n} pontos, e precisa de 2 a {PONTOS_DA_CURVA}"
        ));
    }
    if let Some(p) = l.iter().find(|p| !(0.0..=1.0).contains(&p[1])) {
        return Err(format!("a curva tem peso {}, e ele vai de 0 a 1", p[1]));
    }
    let sobe = l.windows(2).all(|p| p[1][0] - p[0][0] >= 1e-3);
    if !sobe || l[0][0] != 0.0 || l[n - 1][0] != 1.0 {
        return Err(
            "a curva vai de d = 0, na borda, até d = 1, no centro, com d sempre crescendo".into(),
        );
    }
    Ok(())
}

impl Aberta {
    /// O peso a `d` da borda, em parte do raio: 0 na borda, 1 no centro.
    pub fn em(&self, d: f64) -> f64 {
        if d.is_nan() || d <= 0.0 {
            return 0.0;
        }
        let d = (d / (1.0 - self.miolo)).min(1.0);
        match &self.conta {
            Conta::Pronta(c) => c.em(d),
            Conta::Propria(c) => c.em(d),
        }
    }

    /// O quanto o ponto `q`, medido a partir do centro, está para dentro do carimbo de raio
    /// `r`. Zero ou menos é fora. `olho` é o do carimbo, que a simetria pode ter virado.
    pub fn dentro(&self, q: DVec3, r: f64, olho: Option<DVec3>) -> f64 {
        let d2 = match self.vista.map(|(v, fundo)| (olho.unwrap_or(v), fundo)) {
            None => q.length_squared(),
            Some((v, fundo)) => {
                let k = q.dot(v);
                if k.abs() > fundo {
                    return 0.0;
                }
                (q - v * k).length_squared()
            }
        };
        if d2 >= r * r {
            0.0
        } else {
            1.0 - d2.sqrt() / r
        }
    }

    /// A maior distância do centro em que ainda se mexe.
    pub fn alcance(&self, r: f64) -> f64 {
        self.vista.map_or(r, |(_, fundo)| r.hypot(fundo))
    }

    /// Para o olho, na projetada.
    pub fn olho(&self) -> Option<DVec3> {
        self.vista.map(|v| v.0)
    }

    /// Se a borda do carimbo faz um degrau na superfície.
    pub fn tem_degrau(&self) -> bool {
        self.em(1e-9) > 1e-3
    }
}
