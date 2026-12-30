//! Contorno plano feito de linhas e arcos, com furos, e a troca dos arcos por lados retos com
//! o erro sempre para o lado da folga.

use super::{Num, Valores};
use glam::DVec2;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

/// Um contorno fechado e os furos dele.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Contorno {
    pub fora: Curva,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub furos: Vec<Curva>,
}

/// Uma curva: `pontos`, `circulo` ou `retangulo`, um dos três.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Curva {
    /// Os cantos, na ordem. O último liga no primeiro.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pontos: Vec<Ponto>,
    /// O diâmetro.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub circulo: Option<Num>,
    /// Largura e altura.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retangulo: Option<[Num; 2]>,
    /// Raio de todos os cantos que não dizem o deles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub canto: Option<Num>,
    /// Quanto a curva inteira anda.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub em: Option<[Num; 2]>,
}

/// Um canto da curva: só o lugar, ou o lugar e como se chega nele.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Ponto {
    So([Num; 2]),
    Com(ComJeito),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ComJeito {
    pub em: [Num; 2],
    /// Raio do canto arredondado, entre duas retas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub canto: Option<Num>,
    /// Quanto o chanfro tira de cada uma das duas retas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chanfro: Option<Num>,
    /// Do ponto de antes até este vai um arco que passa por aqui.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub por: Option<[Num; 2]>,
}

/// Um pedaço da curva.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Trecho {
    Reta(DVec2, DVec2),
    Arco {
        meio: DVec2,
        raio: f64,
        de: f64,
        /// Quanto gira; positivo é no sentido anti-horário.
        gira: f64,
    },
}

/// Quantos lados um arco precisa para o erro ficar em `erro` mm.
pub(crate) fn lados(raio: f64, gira: f64, tangente: bool, erro: f64) -> u32 {
    let r = (erro / raio).min(0.5);
    let meio = if tangente {
        (1.0 / (1.0 + r)).acos()
    } else {
        (1.0 - r).acos()
    };
    let n = (gira.abs() / (2.0 * meio) - 1e-9).ceil().max(1.0) as u32;
    // Volta inteira em múltiplo de quatro: a peça tem a largura certa em X e em Y.
    if gira.abs() > TAU - 1e-9 {
        n.max(12).next_multiple_of(4)
    } else {
        // Nenhum lado vira mais de 45 graus: pino e furo pequenos continuam redondos.
        n.max((gira.abs() / (TAU / 8.0)).ceil() as u32)
    }
}

impl Trecho {
    pub fn comeco(&self) -> DVec2 {
        match *self {
            Self::Reta(a, _) => a,
            Self::Arco { meio, raio, de, .. } => meio + DVec2::from_angle(de) * raio,
        }
    }

    pub fn fim(&self) -> DVec2 {
        match *self {
            Self::Reta(_, b) => b,
            Self::Arco {
                meio,
                raio,
                de,
                gira,
            } => meio + DVec2::from_angle(de + gira) * raio,
        }
    }

    fn avesso(self) -> Self {
        match self {
            Self::Reta(a, b) => Self::Reta(b, a),
            Self::Arco {
                meio,
                raio,
                de,
                gira,
            } => Self::Arco {
                meio,
                raio,
                de: de + gira,
                gira: -gira,
            },
        }
    }

    /// O arco que sai de `a`, passa por `p` e chega em `b`.
    pub fn por(a: DVec2, p: DVec2, b: DVec2, onde: &str) -> Result<Self, String> {
        let (u, v) = (p - a, b - a);
        let d = 2.0 * u.perp_dot(v);
        if d.abs() < 1e-9 * (1.0 + u.length() * v.length()) {
            return Err(format!(
                "{onde}: os três pontos do arco estão na mesma reta"
            ));
        }
        let (uu, vv) = (u.length_squared(), v.length_squared());
        let c = DVec2::new(v.y * uu - u.y * vv, u.x * vv - v.x * uu) / d;
        let meio = a + c;
        let angulo = |q: DVec2| (q - meio).to_angle();
        let (de, passa, ate) = (angulo(a), angulo(p), angulo(b));
        let gira = (ate - de).rem_euclid(TAU);
        let gira = if (passa - de).rem_euclid(TAU) < gira {
            gira
        } else {
            gira - TAU
        };
        Ok(Self::Arco {
            meio,
            raio: c.length(),
            de,
            gira,
        })
    }

    /// Os pontos do trecho, sem o último. O material fica à esquerda de quem anda: com
    /// `cheio`, os lados nunca saem dele; sem, nunca entram.
    pub fn pontos(&self, cheio: bool, erro: f64, n: Option<u32>, l: &mut Vec<DVec2>) {
        let Self::Arco {
            meio,
            raio,
            de,
            gira,
        } = *self
        else {
            l.push(self.comeco());
            return;
        };
        let tangente = (gira > 0.0) != cheio;
        let n = n.unwrap_or_else(|| lados(raio, gira, tangente, erro));
        let passo = gira / f64::from(n);
        let r = if tangente {
            raio / (passo / 2.0).cos()
        } else {
            raio
        };
        let em = |k: f64, r: f64| meio + DVec2::from_angle(de + passo * k) * r;
        if gira.abs() > TAU - 1e-9 {
            l.extend((0..n).map(|k| em(f64::from(k), r)));
        } else if tangente {
            l.push(em(0.0, raio));
            l.extend((0..n).map(|k| em(f64::from(k) + 0.5, r)));
        } else {
            l.extend((0..n).map(|k| em(f64::from(k), r)));
        }
    }

    fn lados(&self, cheio: bool, erro: f64) -> u32 {
        match *self {
            Self::Reta(..) => 1,
            Self::Arco { raio, gira, .. } => lados(raio, gira, (gira > 0.0) != cheio, erro),
        }
    }

    /// `n` pontos do trecho, espaçados por igual e bem em cima dele, sem o último.
    pub fn andar(&self, n: u32, l: &mut Vec<DVec2>) {
        let pontos = (0..n).map(|k| {
            let t = f64::from(k) / f64::from(n);
            match *self {
                Self::Reta(a, b) => a.lerp(b, t),
                Self::Arco {
                    meio,
                    raio,
                    de,
                    gira,
                } => meio + DVec2::from_angle(de + gira * t) * raio,
            }
        });
        l.extend(pontos);
    }

    pub fn comprimento(&self) -> f64 {
        match *self {
            Self::Reta(a, b) => a.distance(b),
            Self::Arco { raio, gira, .. } => raio * gira.abs(),
        }
    }
}

/// Duas vezes a área com sinal de um laço.
pub(crate) fn dobro_da_area(l: &[DVec2]) -> f64 {
    let n = l.len();
    (0..n).map(|i| l[i].perp_dot(l[(i + 1) % n])).sum()
}

impl Curva {
    pub fn circulo(d: impl Into<Num>) -> Self {
        Self {
            circulo: Some(d.into()),
            ..Self::default()
        }
    }

    pub fn retangulo(l: impl Into<Num>, a: impl Into<Num>) -> Self {
        Self {
            retangulo: Some([l.into(), a.into()]),
            ..Self::default()
        }
    }

    /// Os trechos, com os cantos já arredondados. Aberta, a linha começa no primeiro ponto e
    /// acaba no último.
    pub(crate) fn trechos(
        &self,
        v: &Valores,
        onde: &str,
        aberta: bool,
    ) -> Result<Vec<Trecho>, String> {
        let par = |que: &str, p: &[Num; 2]| -> Result<DVec2, String> {
            let c = |k: usize| v.de(&format!("{onde}, {que}, {}", ["x", "y"][k]), &p[k]);
            Ok(DVec2::new(c(0)?, c(1)?))
        };
        let anda = self.em.as_ref().map_or(Ok(DVec2::ZERO), |p| par("em", p))?;
        let geral = v.talvez(&format!("{onde}, canto"), self.canto.as_ref())?;
        let quantos = usize::from(!self.pontos.is_empty())
            + usize::from(self.circulo.is_some())
            + usize::from(self.retangulo.is_some());
        if quantos != 1 {
            return Err(format!(
                "{onde}: diga pontos, circulo ou retangulo, um dos três"
            ));
        }
        if let Some(d) = &self.circulo {
            let raio = v.positivo(&format!("{onde}, circulo"), d)? / 2.0;
            return Ok(vec![Trecho::Arco {
                meio: anda,
                raio,
                de: 0.0,
                gira: TAU,
            }]);
        }
        /// Um canto pronto para ligar: lugar, raio, chanfro e o ponto do arco que chega nele.
        struct Canto {
            p: DVec2,
            canto: f64,
            chanfro: f64,
            por: Option<DVec2>,
        }
        let mut l: Vec<Canto> = Vec::new();
        if let Some([a, b]) = &self.retangulo {
            let a = v.positivo(&format!("{onde}, largura"), a)? / 2.0;
            let b = v.positivo(&format!("{onde}, altura"), b)? / 2.0;
            for (x, y) in [(-a, -b), (a, -b), (a, b), (-a, b)] {
                l.push(Canto {
                    p: anda + DVec2::new(x, y),
                    canto: geral,
                    chanfro: 0.0,
                    por: None,
                });
            }
        }
        for (i, p) in self.pontos.iter().enumerate() {
            let que = format!("ponto {}", i + 1);
            l.push(match p {
                Ponto::So(p) => Canto {
                    p: anda + par(&que, p)?,
                    canto: geral,
                    chanfro: 0.0,
                    por: None,
                },
                Ponto::Com(c) => Canto {
                    p: anda + par(&que, &c.em)?,
                    canto: match &c.canto {
                        Some(n) => v.talvez(&format!("{onde}, {que}, canto"), Some(n))?,
                        None if c.chanfro.is_some() => 0.0,
                        None => geral,
                    },
                    chanfro: v.talvez(&format!("{onde}, {que}, chanfro"), c.chanfro.as_ref())?,
                    por: c
                        .por
                        .as_ref()
                        .map(|p| par(&format!("{que}, por"), p).map(|p| anda + p))
                        .transpose()?,
                },
            });
        }
        let n = l.len();
        let arcos = l.iter().any(|c| c.por.is_some());
        if n < 2 || (!aberta && n < 3 && !arcos) {
            return Err(format!("{onde}: faltam pontos para fechar a curva"));
        }
        for i in 0..n - usize::from(aberta) {
            if l[i].p.distance(l[(i + 1) % n].p) < 1e-6 {
                return Err(format!("{onde}: o ponto {} está repetido", i + 1));
            }
        }
        // Quanto cada canto come das duas retas dele, e o trecho que entra no lugar.
        let mut corte: Vec<(f64, Option<Trecho>)> = Vec::new();
        for (i, c) in l.iter().enumerate() {
            let ponta = aberta && (i == 0 || i == n - 1);
            if (c.canto == 0.0 && c.chanfro == 0.0) || ponta {
                corte.push((0.0, None));
                continue;
            }
            let (antes, depois) = (&l[(i + n - 1) % n], &l[(i + 1) % n]);
            if c.por.is_some() || depois.por.is_some() {
                if self.canto.is_some() && c.canto == geral {
                    corte.push((0.0, None));
                    continue;
                }
                return Err(format!(
                    "{onde}: canto e chanfro no ponto {} só entre duas retas",
                    i + 1
                ));
            }
            let a = (antes.p - c.p).normalize();
            let b = (depois.p - c.p).normalize();
            let meio = a.angle_to(b).abs() / 2.0;
            if meio > TAU / 4.0 - 1e-9 {
                corte.push((0.0, None));
                continue;
            }
            if c.chanfro > 0.0 {
                let d = c.chanfro;
                corte.push((d, Some(Trecho::Reta(c.p + a * d, c.p + b * d))));
                continue;
            }
            let d = c.canto / meio.tan();
            let centro = c.p + (a + b).normalize() * (c.canto / meio.sin());
            let de = (c.p + a * d - centro).to_angle();
            let ate = (c.p + b * d - centro).to_angle();
            let mut gira = (ate - de).rem_euclid(TAU);
            if gira > TAU / 2.0 {
                gira -= TAU;
            }
            corte.push((
                d,
                Some(Trecho::Arco {
                    meio: centro,
                    raio: c.canto,
                    de,
                    gira,
                }),
            ));
        }
        let mut fim = Vec::new();
        for i in 0..n - usize::from(aberta) {
            let j = (i + 1) % n;
            let (a, b) = (l[i].p, l[j].p);
            if let Some(p) = l[j].por {
                fim.push(Trecho::por(a, p, b, &format!("{onde}, ponto {}", j + 1))?);
            } else {
                let (x, y) = (corte[i].0, corte[j].0);
                let resta = a.distance(b) - x - y;
                if resta < -1e-9 {
                    return Err(format!(
                        "{onde}: o canto não cabe entre os pontos {} e {}: faltam {:.3} mm",
                        i + 1,
                        j + 1,
                        -resta
                    ));
                }
                let d = (b - a).normalize();
                if resta > 1e-9 {
                    fim.push(Trecho::Reta(a + d * x, b - d * y));
                }
            }
            fim.extend(corte[j].1);
        }
        Ok(fim)
    }
}

/// Um laço trocado por lados retos.
pub(crate) type Laco = Vec<DVec2>;

fn em_pontos(l: &[Trecho], cheio: bool, erro: f64, n: Option<&[u32]>) -> Laco {
    let mut p = Vec::new();
    for (i, t) in l.iter().enumerate() {
        t.pontos(cheio, erro, n.map(|n| n[i]), &mut p);
    }
    p.dedup_by(|a, b| a.distance(*b) < 1e-9);
    while p.len() > 1 && p[0].distance(p[p.len() - 1]) < 1e-9 {
        p.pop();
    }
    p
}

/// Vira os trechos para o material ficar à esquerda: por fora anti-horário, nos furos horário.
fn orientar(mut l: Vec<Trecho>, fora: bool) -> Vec<Trecho> {
    let area = dobro_da_area(&em_pontos(&l, true, 0.05, None));
    if (area > 0.0) != fora {
        l.reverse();
        l.iter_mut().for_each(|t| *t = t.avesso());
    }
    l
}

fn cruza(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> bool {
    let lado = |p: DVec2, q: DVec2, r: DVec2| (q - p).perp_dot(r - p);
    lado(a, b, c) * lado(a, b, d) < 0.0 && lado(c, d, a) * lado(c, d, b) < 0.0
}

pub(crate) fn dentro(p: DVec2, l: &[DVec2]) -> bool {
    let n = l.len();
    let bate = |i: &usize| {
        let (a, b) = (l[*i], l[(i + 1) % n]);
        (a.y > p.y) != (b.y > p.y) && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y)
    };
    (0..n).filter(bate).count() % 2 == 1
}

/// Recusa contorno que se cruza, furo que sai dele e furo que bate em outro.
pub(crate) fn conferir(l: &[Laco], onde: &str) -> Result<(), String> {
    let mut s: Vec<(DVec2, DVec2)> = Vec::new();
    for l in l {
        if l.len() < 3 || dobro_da_area(l).abs() < 1e-9 {
            return Err(format!("{onde}: o contorno não tem área"));
        }
        s.extend((0..l.len()).map(|i| (l[i], l[(i + 1) % l.len()])));
    }
    // Em ordem de X, cada lado só é comparado com os que começam antes de ele acabar.
    let caixa = |(a, b): &(DVec2, DVec2)| (a.x.min(b.x), a.x.max(b.x));
    s.sort_by(|a, b| caixa(a).0.total_cmp(&caixa(b).0));
    for (i, a) in s.iter().enumerate() {
        let ate = caixa(a).1;
        for b in s[i + 1..].iter().take_while(|b| caixa(b).0 <= ate) {
            if cruza(a.0, a.1, b.0, b.1) {
                return Err(format!(
                    "{onde}: o contorno se cruza perto de {:.2},{:.2}",
                    a.0.x, a.0.y
                ));
            }
        }
    }
    // Um furo que cresceu mais do que o contorno não cruza nada: ele o engole.
    let Some((fora, furos)) = l.split_first() else {
        return Ok(());
    };
    for (i, f) in furos.iter().enumerate() {
        let em_outro = |g: &Laco| dentro(f[0], g) || dentro(g[0], f);
        if !dentro(f[0], fora) || furos[..i].iter().any(em_outro) {
            return Err(format!(
                "{onde}: o furo {} não cabe no contorno, ou bate em outro furo",
                i + 1
            ));
        }
    }
    Ok(())
}

impl Contorno {
    pub fn de(fora: Curva) -> Self {
        Self {
            fora,
            furos: vec![],
        }
    }

    pub(crate) fn trechos(&self, v: &Valores, onde: &str) -> Result<Vec<Vec<Trecho>>, String> {
        let mut l = vec![orientar(self.fora.trechos(v, onde, false)?, true)];
        for (i, f) in self.furos.iter().enumerate() {
            let onde = format!("{onde}, furo {}", i + 1);
            l.push(orientar(f.trechos(v, &onde, false)?, false));
        }
        Ok(l)
    }

    /// Os laços em lados retos: o de fora anti-horário e os furos horários.
    pub(crate) fn lacos(
        &self,
        v: &Valores,
        onde: &str,
        cheio: bool,
        erro: f64,
    ) -> Result<Vec<Laco>, String> {
        let l = self.trechos(v, onde)?;
        let l: Vec<Laco> = l.iter().map(|t| em_pontos(t, cheio, erro, None)).collect();
        for (i, f) in l.iter().enumerate().skip(1) {
            if !f.iter().all(|p| dentro(*p, &l[0])) {
                return Err(format!("{onde}: o furo {i} sai do contorno"));
            }
        }
        conferir(&l, onde)?;
        Ok(l)
    }

    /// Os laços de dois contornos, ponto a ponto. Com os mesmos trechos nos dois, cada canto
    /// liga no canto de mesmo número; senão, liga por quanto já se andou na volta.
    pub(crate) fn par(
        [a, b]: [&Self; 2],
        v: &Valores,
        onde: &str,
        cheio: bool,
        erro: f64,
    ) -> Result<Vec<[Laco; 2]>, String> {
        let x = a.trechos(v, &format!("{onde}, de"))?;
        let y = b.trechos(v, &format!("{onde}, ate"))?;
        if x.len() != y.len() {
            return Err(format!(
                "{onde}: um contorno tem {} furo(s) e o outro, {}",
                x.len() - 1,
                y.len() - 1
            ));
        }
        let mut fim = Vec::new();
        for (x, y) in x.iter().zip(&y) {
            let reta = |t: &Trecho| matches!(t, Trecho::Reta(..));
            let iguais = x.len() == y.len()
                && x.iter()
                    .zip(y)
                    .all(|(a, b)| reta(a) == reta(b) && mesmo_giro(a, b));
            if iguais {
                let n: Vec<u32> = (x.iter().zip(y))
                    .map(|(a, b)| a.lados(cheio, erro).max(b.lados(cheio, erro)))
                    .collect();
                let l = [x, y].map(|t| em_pontos(t, cheio, erro, Some(&n)));
                if l[0].len() == l[1].len() {
                    fim.push(l);
                    continue;
                }
            }
            let l = [x, y].map(|t| em_pontos(t, cheio, erro, None));
            fim.push(por_volta(l));
        }
        for k in 0..2 {
            let l: Vec<Laco> = fim.iter().map(|p| p[k].clone()).collect();
            conferir(&l, onde)?;
        }
        Ok(fim)
    }
}

fn mesmo_giro(a: &Trecho, b: &Trecho) -> bool {
    match (a, b) {
        (Trecho::Arco { gira: x, .. }, Trecho::Arco { gira: y, .. }) => (x > &0.0) == (y > &0.0),
        _ => true,
    }
}

/// Dois laços com os mesmos pontos ao longo da volta. O segundo começa no ponto que está na
/// direção do começo do primeiro.
fn por_volta([a, b]: [Laco; 2]) -> [Laco; 2] {
    let meio = |l: &Laco| l.iter().sum::<DVec2>() / l.len() as f64;
    let (ma, mb) = (meio(&a), meio(&b));
    let para = (a[0] - ma).normalize_or(DVec2::X);
    // O ponto do contorno `b` naquela direção, mesmo no meio de um lado.
    let mut melhor = (f64::NEG_INFINITY, 0, 0.0);
    for i in 0..b.len() {
        let (p, q) = (b[i] - mb, b[(i + 1) % b.len()] - mb);
        let (x, y) = (para.perp_dot(p), para.perp_dot(q));
        let t = if (x - y).abs() < 1e-12 {
            0.0
        } else {
            x / (x - y)
        };
        let r = p + (q - p) * t.clamp(0.0, 1.0);
        let longe = r.normalize_or_zero().dot(para);
        if longe > melhor.0 + 1e-9 {
            melhor = (longe, i, t.clamp(0.0, 1.0));
        }
    }
    let (_, i, t) = melhor;
    let mut girado: Laco = Vec::new();
    let q = b[i].lerp(b[(i + 1) % b.len()], t);
    girado.push(q);
    girado.extend((1..=b.len()).map(|k| b[(i + k) % b.len()]));
    girado.dedup_by(|a, b| a.distance(*b) < 1e-9);
    while girado.len() > 1 && girado[0].distance(girado[girado.len() - 1]) < 1e-9 {
        girado.pop();
    }
    let volta = |l: &Laco| -> Vec<f64> {
        let mut s = vec![0.0];
        for i in 0..l.len() {
            s.push(s[i] + l[i].distance(l[(i + 1) % l.len()]));
        }
        let fim = s[l.len()];
        s.iter().map(|x| x / fim).collect()
    };
    let (sa, sb) = (volta(&a), volta(&girado));
    let mut todos: Vec<f64> = sa.iter().chain(&sb).copied().filter(|t| *t < 1.0).collect();
    todos.sort_by(f64::total_cmp);
    todos.dedup_by(|a, b| (*a - *b).abs() < 1e-7);
    let em = |l: &Laco, s: &[f64], t: f64| {
        let i = s.partition_point(|x| *x <= t).clamp(1, l.len()) - 1;
        let k = ((t - s[i]) / (s[i + 1] - s[i])).clamp(0.0, 1.0);
        l[i].lerp(l[(i + 1) % l.len()], k)
    };
    [
        todos.iter().map(|t| em(&a, &sa, *t)).collect(),
        todos.iter().map(|t| em(&girado, &sb, *t)).collect(),
    ]
}

/// O laço com cada lado `d` mm para dentro do material. Um lado que sumiria é recusado.
pub(crate) fn recuar(l: &[DVec2], d: f64, onde: &str) -> Result<Laco, String> {
    let n = l.len();
    let lado = |i: usize| (l[(i + 1) % n] - l[i]).normalize();
    let novo: Laco = (0..n)
        .map(|i| {
            let (a, b) = (lado((i + n - 1) % n).perp(), lado(i).perp());
            l[i] + (a + b) * (d / (1.0 + a.dot(b)).max(0.05))
        })
        .collect();
    for i in 0..n {
        let (a, b) = (l[(i + 1) % n] - l[i], novo[(i + 1) % n] - novo[i]);
        if a.normalize().dot(b) < -1e-7 {
            return Err(format!(
                "{onde}: o canto, o chanfro ou a inclinação não cabe no contorno perto de \
                 {:.2},{:.2}",
                l[i].x, l[i].y
            ));
        }
    }
    Ok(novo)
}
