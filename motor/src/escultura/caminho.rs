//! O traço: de alguns pontos até a lista de batidas do pincel. Aqui ainda não há malha.

use super::{
    pincel::{Pincel, TETO_MM},
    simetria::Simetria,
};
use glam::DVec3;
use schemars::JsonSchema;
use serde::Deserialize;

/// Mais pontos do que isto num traço é erro de quem gerou.
pub const PONTOS: usize = 10_000;
/// Mais batidas do que isto num traço, contando as cópias da simetria, demora demais.
pub const CARIMBOS: usize = 5_000;

#[derive(Clone, Debug, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Traco {
    /// O nome de um pincel salvo, o pincel escrito, ou `{"base": "nome", ...}` com o que muda.
    #[schemars(with = "serde_json::Value")]
    pub pincel: serde_json::Value,
    #[serde(default)]
    pub tipo: Tipo,
    /// Cada um é `[x, y, z]`, ou `{"em": [x, y, z], "pressao": 0.6, "t": 0.12}`.
    pub pontos: Vec<Ponto>,
    /// Segura a mão que treme.
    #[serde(default)]
    pub estabilizador: Option<Estabilizador>,
    /// Espalha as batidas ao acaso, sempre do mesmo jeito para a mesma semente.
    #[serde(default)]
    pub tremor: Option<Tremor>,
    #[serde(default)]
    pub tracejado: Option<Tracejado>,
    #[serde(default)]
    pub simetria: Option<Simetria>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Tipo {
    /// Liga os pontos por retas.
    #[default]
    Continuo,
    /// Uma batida em cada ponto, sem preencher o meio. Com `acumular`, elas somam onde se
    /// cobrem, até 10 mm por traço; o que passaria disso é recusado.
    Pontos,
    /// Batidas a tempo certo: parado no lugar, continua batendo. Pede `t` nos pontos. Com
    /// `acumular`, as batidas somam como em `pontos`, com o mesmo teto de 10 mm.
    Aerografo(Ritmo),
    /// Uma batida só, no primeiro ponto, com o raio até o segundo.
    Ancorado,
    /// Uma reta entre dois pontos.
    Linha,
    /// Uma curva lisa que passa em todos os pontos.
    Curva,
}

impl Tipo {
    /// Se as batidas vêm de um risco só, e não uma a uma.
    pub(super) fn ligado(self) -> bool {
        !matches!(self, Self::Pontos | Self::Aerografo(_))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Ritmo {
    #[schemars(range(min = 0.1, max = 1000.0))]
    pub por_segundo: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Estabilizador {
    /// De 0, que não faz nada, a 0,95.
    #[schemars(range(min = 0.0, max = 0.95))]
    pub forca: f64,
    /// Desvio menor do que isto, em mm, não mexe o pincel.
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 50.0))]
    pub folga_mm: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Tremor {
    /// Até onde a batida foge, em parte do raio.
    #[schemars(range(min = 0.0, max = 1.0))]
    pub parte: f64,
    #[serde(default)]
    pub semente: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Tracejado {
    #[schemars(range(min = 0.1, max = 500.0))]
    pub cheio_mm: f64,
    #[schemars(range(min = 0.1, max = 500.0))]
    pub vao_mm: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Ponto {
    So([f64; 3]),
    Com(Medido),
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Medido {
    pub em: [f64; 3],
    /// Da caneta, de 0 a 1.
    #[serde(default = "inteira")]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub pressao: f64,
    /// Em segundos, desde o começo do traço.
    #[serde(default)]
    pub t: Option<f64>,
    /// Para onde a superfície olhava ali. Se em outra versão ela olhar para outro lado, o
    /// traço é recusado.
    #[serde(default)]
    pub olha: Option<[f64; 3]>,
}

fn inteira() -> f64 {
    1.0
}

impl Ponto {
    pub fn medido(&self) -> Medido {
        match *self {
            Self::Com(m) => m,
            Self::So(em) => Medido {
                em,
                pressao: 1.0,
                t: None,
                olha: None,
            },
        }
    }
}

/// Uma batida antes de encostar na superfície.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Batida {
    pub em: DVec3,
    pub raio: f64,
    pub forca: f64,
    /// O quanto ela foge, em mm, e para que lado, em radianos.
    pub foge: Option<[f64; 2]>,
}

/// Um ponto do caminho.
#[derive(Clone, Copy, Debug)]
struct No {
    em: DVec3,
    q: f64,
    t: f64,
}

impl No {
    fn entre(a: Self, b: Self, k: f64) -> Self {
        Self {
            em: a.em.lerp(b.em, k),
            q: a.q + (b.q - a.q) * k,
            t: a.t + (b.t - a.t) * k,
        }
    }
}

/// O número `n` da sequência SplitMix64 (Steele, Lea e Flood, 2014). Sai direto da posição, e
/// não da ordem em que as batidas são feitas.
pub fn sorte(semente: u64, n: u64) -> u64 {
    let passo = 0x9e37_79b9_7f4a_7c15_u64;
    let mut z = semente.wrapping_add(passo.wrapping_mul(n.wrapping_add(1)));
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// O mesmo, de 0 até quase 1.
fn parte(semente: u64, n: u64) -> f64 {
    (sorte(semente, n) >> 11) as f64 / (1_u64 << 53) as f64
}

fn na_faixa(nome: &str, v: f64, a: f64, b: f64) -> Result<(), String> {
    if (a..=b).contains(&v) {
        return Ok(());
    }
    Err(format!("{nome} = {v}, e vai de {a} a {b}"))
}

impl Traco {
    /// As batidas, na ordem.
    pub fn batidas(&self, p: &Pincel) -> Result<Vec<Batida>, String> {
        let nos = self.conferir()?;
        let e = p.espacamento;
        let raio = |q| p.raio_com(q);
        let bater = |n: No| Batida {
            em: n.em,
            raio: raio(n.q),
            forca: p.forca_com(n.q),
            foge: None,
        };
        let soltas = |l: Vec<No>| l.into_iter().map(&bater).collect();
        let mut l: Vec<Batida> = match self.tipo {
            Tipo::Pontos => soltas(nos),
            Tipo::Aerografo(r) => soltas(no_ritmo(&nos, r.por_segundo)?),
            Tipo::Ancorado => {
                let r = nos[0].em.distance(nos[1].em);
                na_faixa("o raio do traço ancorado", r, 0.1, 50.0)?;
                let b = bater(nos[1]);
                vec![Batida {
                    em: nos[0].em,
                    raio: r,
                    ..b
                }]
            }
            Tipo::Continuo | Tipo::Linha | Tipo::Curva => {
                let mut nos = nos;
                if self.tipo == Tipo::Curva {
                    nos = alisar(&nos, p.raio_mm * e / 4.0)?;
                }
                if let Some(s) = self.estabilizador {
                    nos = segurar(&nos, s, p.raio_mm * e)?;
                }
                let l = repartir(&nos, e, &raio)?;
                let liga = |s: f64| {
                    let t = self.tracejado.as_ref();
                    // A folga é para a conta que dá 1,9999 no lugar de 2.
                    t.is_none_or(|t| (s + 1e-9) % (t.cheio_mm + t.vao_mm) < t.cheio_mm)
                };
                let l = l.into_iter().filter(|x| liga(x.1));
                l.map(|x| bater(x.0)).collect()
            }
        };
        if let Some(t) = self.tremor {
            for (b, n) in l.iter_mut().zip(0..) {
                let (a, c) = (parte(t.semente, 2 * n), parte(t.semente, 2 * n + 1));
                // A raiz espalha por igual no disco.
                let longe = t.parte * b.raio * a.sqrt();
                b.foge = Some([longe, c * std::f64::consts::TAU]);
            }
        }
        l.retain(|b| b.forca > 0.0);
        if l.is_empty() {
            return Err("o traço tem pressão zero do começo ao fim".into());
        }
        cabem(l.len())?;
        Ok(l)
    }

    /// O mais que este traço leva um ponto, em mm. As batidas soltas que acumulam podem cair
    /// todas no mesmo lugar, até o teto.
    pub fn altura(&self, p: &Pincel, batidas: &[Batida]) -> f64 {
        let uma = p.efeito.altura();
        if !p.acumular || self.tipo.ligado() {
            return uma;
        }
        let soma: f64 = batidas.iter().map(|b| b.forca).sum();
        (soma * uma).min(TETO_MM)
    }

    fn conferir(&self) -> Result<Vec<No>, String> {
        let n = self.pontos.len();
        if n == 0 || n > PONTOS {
            return Err(format!("o traço tem {n} pontos, e vai de 1 a {PONTOS}"));
        }
        let ligado = self.tipo.ligado() && self.tipo != Tipo::Ancorado;
        for (nome, tem) in [
            ("estabilizador", self.estabilizador.is_some()),
            ("tracejado", self.tracejado.is_some()),
        ] {
            if tem && !ligado {
                return Err(format!("{nome} só vale em traço contínuo, linha ou curva"));
            }
        }
        if matches!(self.tipo, Tipo::Ancorado | Tipo::Linha) && n != 2 {
            return Err(format!(
                "traço ancorado ou linha pede 2 pontos, e vieram {n}"
            ));
        }
        if self.tipo == Tipo::Curva && n < 2 {
            return Err("a curva pede 2 pontos ou mais".into());
        }
        if let Some(s) = self.estabilizador {
            na_faixa("a força do estabilizador", s.forca, 0.0, 0.95)?;
            na_faixa("folga_mm", s.folga_mm, 0.0, 50.0)?;
        }
        if let Some(t) = self.tremor {
            na_faixa("a parte do tremor", t.parte, 0.0, 1.0)?;
        }
        if let Some(t) = self.tracejado {
            na_faixa("cheio_mm", t.cheio_mm, 0.1, 500.0)?;
            na_faixa("vao_mm", t.vao_mm, 0.1, 500.0)?;
        }
        let no_tempo = matches!(self.tipo, Tipo::Aerografo(_));
        let mut antes = f64::NEG_INFINITY;
        let mut nos = Vec::with_capacity(n);
        for (p, k) in self.pontos.iter().zip(1..) {
            let m = p.medido();
            let em = DVec3::from(m.em);
            if !em.is_finite() {
                return Err(format!("o ponto {k} do traço não é um lugar válido"));
            }
            na_faixa(&format!("a pressão do ponto {k}"), m.pressao, 0.0, 1.0)?;
            let t = match m.t {
                Some(t) if t.is_finite() && t >= antes => t,
                None if !no_tempo => 0.0,
                Some(t) if !no_tempo && t.is_finite() => t,
                None => return Err(format!("o aerógrafo pede `t` no ponto {k}")),
                Some(t) => {
                    return Err(format!("t = {t} no ponto {k}, e o tempo não volta atrás"));
                }
            };
            antes = t;
            nos.push(No {
                em,
                q: m.pressao,
                t,
            });
        }
        Ok(nos)
    }
}

fn cabem(n: usize) -> Result<(), String> {
    if n <= CARIMBOS {
        return Ok(());
    }
    Err(format!(
        "o traço dá {n} batidas, e o limite é {CARIMBOS}. Aumente o raio ou o espaçamento, ou \
         divida o traço"
    ))
}

/// As batidas do aerógrafo: onde a mão estava a cada tempo.
fn no_ritmo(nos: &[No], por_segundo: f64) -> Result<Vec<No>, String> {
    na_faixa("por_segundo", por_segundo, 0.1, 1000.0)?;
    let (a, b) = (nos[0].t, nos[nos.len() - 1].t);
    let n = ((b - a) * por_segundo + 1e-9).floor() as usize + 1;
    cabem(n)?;
    Ok((0..n)
        .map(|k| {
            let t = a + k as f64 / por_segundo;
            let i = nos.partition_point(|n| n.t <= t).clamp(1, nos.len());
            match nos.get(i) {
                Some(&d) => {
                    let c = nos[i - 1];
                    No::entre(c, d, (t - c.t) / (d.t - c.t))
                }
                None => nos[i - 1],
            }
        })
        .collect())
}

/// Sem os pontos repetidos, que não têm direção nem comprimento.
fn sem_repetir(nos: &[No]) -> Vec<No> {
    let mut l = nos.to_vec();
    l.dedup_by(|b, a| a.em.distance(b.em) < 1e-9);
    l
}

/// Catmull-Rom centrípeta por todos os pontos (Yuksel, Schaefer e Keyser, 2011): a única da
/// família sem bico nem laço dentro de um trecho.
fn alisar(nos: &[No], passo: f64) -> Result<Vec<No>, String> {
    let nos = sem_repetir(nos);
    let n = nos.len();
    if n < 3 {
        return Ok(nos);
    }
    let total: f64 = nos.windows(2).map(|p| p[0].em.distance(p[1].em)).sum();
    cabem((total / passo / 4.0) as usize)?;
    // Nas pontas, um vizinho de mentira, do outro lado.
    let em = |i: isize| match i {
        -1 => nos[0].em * 2.0 - nos[1].em,
        i if i as usize == n => nos[n - 1].em * 2.0 - nos[n - 2].em,
        i => nos[i as usize].em,
    };
    let mut l = vec![nos[0]];
    for i in 0..n - 1 {
        let k = i as isize;
        let p = [em(k - 1), em(k), em(k + 1), em(k + 2)];
        let mut t = [0.0; 4];
        for j in 1..4 {
            t[j] = t[j - 1] + p[j].distance(p[j - 1]).sqrt().max(1e-6);
        }
        let partes = (p[1].distance(p[2]) / passo).ceil().clamp(8.0, 1000.0) as usize;
        for j in 1..=partes {
            let f = j as f64 / partes as f64;
            let no = No::entre(nos[i], nos[i + 1], f);
            if j == partes {
                l.push(nos[i + 1]);
                continue;
            }
            let x = t[1] + (t[2] - t[1]) * f;
            let entre = |a: DVec3, b: DVec3, ta: f64, tb: f64| a.lerp(b, (x - ta) / (tb - ta));
            let a = [0, 1, 2].map(|j| entre(p[j], p[j + 1], t[j], t[j + 1]));
            let b = [0, 1].map(|j| entre(a[j], a[j + 1], t[j], t[j + 2]));
            l.push(No {
                em: entre(b[0], b[1], t[1], t[2]),
                ..no
            });
        }
    }
    Ok(l)
}

/// Média que esquece aos poucos, com o caminho já em passos iguais: assim não depende da
/// velocidade da mão.
fn segurar(nos: &[No], s: Estabilizador, passo: f64) -> Result<Vec<No>, String> {
    let nos = sem_repetir(nos);
    let total: f64 = nos.windows(2).map(|p| p[0].em.distance(p[1].em)).sum();
    let n = (total / passo).ceil() as usize;
    cabem(n)?;
    let mut l = vec![nos[0]];
    let mut em = nos[0].em;
    let (mut i, mut andado) = (0, 0.0);
    for k in 1..=n {
        let s_mm = total * k as f64 / n as f64;
        let mut d = nos[i].em.distance(nos[i + 1].em);
        while andado + d < s_mm && i + 2 < nos.len() {
            andado += d;
            i += 1;
            d = nos[i].em.distance(nos[i + 1].em);
        }
        let p = No::entre(nos[i], nos[i + 1], ((s_mm - andado) / d).min(1.0));
        if p.em.distance(em) > s.folga_mm {
            em += (p.em - em) * (1.0 - s.forca);
        }
        l.push(No { em, ..p });
    }
    Ok(l)
}

/// Uma batida a cada `e` raios, do começo ao fim, com os mm já andados em cada uma. O
/// espaço fica em `e` ou um pouco menos, para a última cair no fim.
fn repartir(nos: &[No], e: f64, raio: &impl Fn(f64) -> f64) -> Result<Vec<(No, f64)>, String> {
    let nos = sem_repetir(nos);
    // Quantos espaços cabem até cada ponto. O raio muda em linha reta de um ponto ao outro,
    // então a soma de `ds / (e·r)` é um logaritmo.
    let trechos: Vec<(f64, f64, f64)> = (nos.windows(2))
        .map(|p| (p[0].em.distance(p[1].em), raio(p[0].q), raio(p[1].q)))
        .collect();
    let cabe = |&(mm, a, b): &(f64, f64, f64)| {
        let k = (b - a) / a;
        if k.abs() < 1e-6 {
            mm / (e * a)
        } else {
            mm * k.ln_1p() / (e * (b - a))
        }
    };
    let total: f64 = trechos.iter().map(cabe).sum();
    if trechos.is_empty() {
        return Ok(vec![(nos[0], 0.0)]);
    }
    let n = (total - 1e-9).ceil().max(1.0) as usize;
    cabem(n.saturating_add(1))?;
    let vao = total / n as f64;
    let mut l = vec![(nos[0], 0.0)];
    let (mut i, mut antes, mut mm_antes) = (0, 0.0, 0.0);
    for j in 1..=n {
        let u = vao * j as f64;
        while i + 1 < trechos.len() && antes + cabe(&trechos[i]) < u {
            antes += cabe(&trechos[i]);
            mm_antes += trechos[i].0;
            i += 1;
        }
        let (mm, a, b) = trechos[i];
        let k = (b - a) / a;
        let s = if k.abs() < 1e-6 {
            (u - antes) * e * a
        } else {
            ((u - antes) * e * (b - a) / mm).exp_m1() * mm / k
        };
        let f = (s / mm).clamp(0.0, 1.0);
        l.push((No::entre(nos[i], nos[i + 1], f), mm_antes + f * mm));
    }
    Ok(l)
}
