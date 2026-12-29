//! O corte que separa uma área do resto da figura: por que plano ele passa, se a emenda
//! aparece de frente, que espessura há ali e onde cabem os pinos.

use crate::{
    Arvore, Malha,
    defeitos::Grupos,
    encaixe::Pinos,
    operacoes::cabe,
    pele::{Faces, Pele},
    poligono::eixos,
};
use glam::{DMat3, DVec2, DVec3};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::BTreeMap;

/// Um plano que separa a área do resto. `normal` olha para dentro da área.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Corte {
    pub ponto: [f64; 3],
    pub normal: [f64; 3],
    /// Até onde a borda da área vai, do ponto para os lados.
    pub raio_mm: f64,
    /// Quanto a borda da área sai do plano.
    pub desvio_mm: f64,
    /// Quanto da emenda se vê de frente, de 0 a 1.
    pub aparece: f64,
    /// Em quantos lugares separados a área se prende no resto.
    pub emendas: usize,
}

/// Anel com menos do que esta parte da borda é só o serrilhado dela.
const SERRILHADO: f64 = 0.05;
/// Borda mais torta do que esta parte do raio não vira um corte plano.
const TORTA: f64 = 0.4;

/// Borda com mais do que esta parte do lado errado do corte: a área continua do outro lado.
const DO_OUTRO_LADO: f64 = 0.2;
/// Em vários lugares, a borda sai do plano no máximo esta parte do raio.
const NO_MESMO_PLANO: f64 = 0.1;

/// Um pedaço da borda da área.
#[derive(Clone, Copy)]
pub(crate) struct Pedaco {
    pub meio: DVec3,
    pub mm: f64,
    vertices: [u32; 2],
    /// Para onde a área vai dali.
    para: DVec3,
}

/// Os pontos em que a área encosta no resto.
pub(crate) fn borda(pele: &Pele, area: &Faces) -> Vec<Pedaco> {
    let mut l = Vec::new();
    for f in (0..pele.faces() as u32).filter(|&f| area[f as usize]) {
        for (_, [a, b]) in pele.lados(f).filter(|l| !area[l.0 as usize]) {
            let (p, q) = (pele.ponto(a), pele.ponto(b));
            let meio = p.midpoint(q);
            l.push(Pedaco {
                meio,
                mm: p.distance(q),
                vertices: [a, b],
                para: (pele.centro(f) - meio).normalize_or_zero(),
            });
        }
    }
    l
}

/// Em quantos lugares a área se prende. O anel que fica dentro de outro é a parede de dentro
/// de uma figura oca, e a emenda é uma só.
fn emendas(l: &[Pedaco]) -> usize {
    let maior = l
        .iter()
        .flat_map(|x| x.vertices)
        .max()
        .map_or(0, |v| v as usize + 1);
    let mut g = Grupos::novo(maior);
    l.iter().for_each(|x| g.unir(x.vertices[0], x.vertices[1]));
    let mut aneis = BTreeMap::<u32, Vec<Pedaco>>::new();
    for x in l {
        aneis.entry(g.raiz(x.vertices[0])).or_default().push(*x);
    }
    let mm = |l: &[Pedaco]| l.iter().map(|x| x.mm).sum::<f64>();
    let total = mm(l);
    let mut aneis: Vec<Vec<Pedaco>> = (aneis.into_values())
        .filter(|l| mm(l) > total * SERRILHADO)
        .collect();
    aneis.sort_by(|a, b| mm(b).total_cmp(&mm(a)));
    let fora: Vec<Option<Volta>> = aneis.iter().map(|l| Volta::nova(l)).collect();
    let dentro = |k: usize| {
        let p = aneis[k][0].meio;
        fora[..k].iter().flatten().any(|v| v.contem(p))
    };
    (0..aneis.len()).filter(|&k| !dentro(k)).count()
}

/// Um anel visto de frente, para saber o que fica dentro dele.
struct Volta {
    meio: DVec3,
    normal: DVec3,
    raio: f64,
    pontos: Vec<DVec2>,
}

impl Volta {
    fn nova(l: &[Pedaco]) -> Option<Self> {
        let total: f64 = l.iter().map(|x| x.mm).sum();
        let meio = l.iter().map(|x| x.meio * x.mm).sum::<DVec3>() / total;
        let normal = normal_de(l, meio)?;
        let [x, y] = eixos(normal);
        let gira = |x: &DVec2| x.y.atan2(x.x);
        let plano = |p: DVec3| DVec2::new((p - meio).dot(x), (p - meio).dot(y));
        let mut pontos: Vec<DVec2> = l.iter().map(|q| plano(q.meio)).collect();
        pontos.sort_by(|a, b| gira(a).total_cmp(&gira(b)));
        Some(Self {
            meio,
            normal,
            raio: l.iter().map(|x| x.meio.distance(meio)).fold(0.0, f64::max),
            pontos,
        })
    }

    /// Se o ponto está perto do plano do anel e mais perto do meio do que ele, naquela direção.
    fn contem(&self, p: DVec3) -> bool {
        let q = p - self.meio;
        if q.dot(self.normal).abs() > self.raio * TORTA {
            return false;
        }
        let [x, y] = eixos(self.normal);
        let q = DVec2::new(q.dot(x), q.dot(y));
        let vira = |r: &&DVec2| q.angle_to(**r).abs();
        let l = self.pontos.iter();
        l.min_by(|a, b| vira(a).total_cmp(&vira(b)))
            .is_some_and(|r| q.length() < r.length())
    }
}

/// A direção em que os pontos menos se espalham: a normal do plano que passa por eles.
fn normal_de(l: &[Pedaco], c: DVec3) -> Option<DVec3> {
    let mut m = DMat3::ZERO;
    for x in l {
        let d = x.meio - c;
        m += DMat3::from_cols(d * d.x, d * d.y, d * d.z) * x.mm;
    }
    // Multiplicar muitas vezes pela adjunta leva para a direção menor.
    let menor = DMat3::from_cols(
        m.y_axis.cross(m.z_axis),
        m.z_axis.cross(m.x_axis),
        m.x_axis.cross(m.y_axis),
    );
    let colunas = [menor.x_axis, menor.y_axis, menor.z_axis];
    let maior = colunas
        .into_iter()
        .max_by(|a, b| a.length().total_cmp(&b.length()));
    let mut n = maior?.try_normalize()?;
    for _ in 0..50 {
        n = (menor * n).try_normalize()?;
    }
    Some(n)
}

/// Acha o corte. `area` são as faces que saem. Erro diz por que não há um corte certo.
pub fn achar(m: &Malha, area: &Faces) -> Result<Corte, String> {
    achar_em(&Pele::nova(m), &Arvore::nova(m), area)
}

/// O mesmo, para quem já tem a malha pronta para as buscas.
pub(super) fn achar_em(pele: &Pele, arvore: &Arvore, area: &Faces) -> Result<Corte, String> {
    let l = borda(pele, area);
    let total: f64 = l.iter().map(|x| x.mm).sum();
    if total <= 0.0 {
        return Err(if area.contains(&true) {
            "a área já é um pedaço solto, sem emenda com o resto".into()
        } else {
            "a área está vazia".into()
        });
    }
    let emendas = emendas(&l);
    let c = l.iter().map(|x| x.meio * x.mm).sum::<DVec3>() / total;
    let n = normal_de(&l, c).ok_or("a borda da área é uma linha, e não uma volta")?;
    // Para o lado da área: o meio dela, pesado pelo tamanho das faces.
    let (mut meio, mut mm2) = (DVec3::ZERO, 0.0);
    for f in (0..pele.faces() as u32).filter(|&f| area[f as usize]) {
        meio += pele.centro(f) * pele.area(f);
        mm2 += pele.area(f);
    }
    let n = if (meio / mm2 - c).dot(n) < 0.0 { -n } else { n };
    let raio = l.iter().map(|x| x.meio.distance(c)).fold(0.0, f64::max);
    let sai = l.iter().map(|x| (x.meio - c).dot(n).abs());
    let desvio = sai.fold(0.0, f64::max);
    // Duas pernas se cortam juntas, pelo mesmo plano. Uma fatia do meio, não: ela se prende em
    // cima e embaixo.
    let volta = l.iter().filter(|x| x.para.dot(n) < -0.5).map(|x| x.mm);
    if volta.sum::<f64>() > total * DO_OUTRO_LADO {
        return Err("a área se prende no resto dos dois lados: um corte só não a solta".into());
    }
    if emendas > 1 && desvio > raio * NO_MESMO_PLANO {
        return Err(format!(
            "a área se prende no resto em {emendas} lugares, que não ficam no mesmo plano"
        ));
    }
    if desvio > raio * TORTA {
        return Err(format!(
            "a borda da área não é plana: sai {desvio:.1} mm do plano, numa volta de {raio:.1} mm"
        ));
    }
    Ok(Corte {
        ponto: c.to_array(),
        normal: n.to_array(),
        raio_mm: raio,
        desvio_mm: desvio,
        aparece: a_vista(arvore, &l),
        emendas,
    })
}

/// De onde uma pessoa olha a figura, que olha para -Y: de frente, dos lados e de cima.
const OLHOS: [[f64; 3]; 6] = [
    [0.0, -1.0, 0.0],
    [-0.7, -0.7, 0.0],
    [0.7, -0.7, 0.0],
    [0.0, -0.8, 0.6],
    [-0.5, -0.6, 0.6],
    [0.5, -0.6, 0.6],
];

/// A parte da emenda que alguma das vistas de frente alcança.
fn a_vista(a: &Arvore, l: &[Pedaco]) -> f64 {
    let pula = l.len().div_ceil(400);
    let l: Vec<_> = l.iter().step_by(pula).collect();
    let ve = |p: DVec3| {
        OLHOS.iter().any(|d| {
            let d = DVec3::from(*d).normalize();
            a.raio(p + d * 0.05, d, 1e4).is_none()
        })
    };
    let v: f64 = l.par_iter().filter(|x| ve(x.meio)).map(|x| x.mm).sum();
    v / l.iter().map(|x| x.mm).sum::<f64>()
}

/// A face em que as duas peças se encostam: pontos espalhados nela, e quanto cada um está da
/// superfície da figura.
pub struct Face {
    pontos: Vec<(DVec3, f64)>,
    normal: DVec3,
    pub area_mm2: f64,
}

impl Face {
    /// `tampa` são os triângulos que fecham o corte e `m`, a figura antes dele.
    pub fn nova(m: &Arvore, tampa: &[[DVec3; 3]], normal: DVec3) -> Self {
        let [x, y] = eixos(normal);
        let plano = |p: DVec3| DVec2::new(p.dot(x), p.dot(y));
        let l: Vec<[DVec2; 3]> = tampa.iter().map(|t| t.map(plano)).collect();
        let dobro = |t: &[DVec2; 3]| (t[1] - t[0]).perp_dot(t[2] - t[0]).abs();
        let area_mm2 = l.iter().map(dobro).sum::<f64>() / 2.0;
        // Uns dois mil pontos bastam para achar o meio de qualquer face.
        let passo = (area_mm2 / 2000.0).sqrt().max(0.05);
        let alto = tampa.first().map_or(0.0, |t| t[0].dot(normal));
        let mut casas = std::collections::BTreeSet::new();
        for t in &l {
            let (min, max) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
            let (de, ate) = (
                (min / passo).floor().as_ivec2(),
                (max / passo).ceil().as_ivec2(),
            );
            for j in de.y..=ate.y {
                for i in de.x..=ate.x {
                    let p = DVec2::new(i.into(), j.into()) * passo;
                    let s = [0, 1, 2].map(|k| (t[(k + 1) % 3] - t[k]).perp_dot(p - t[k]));
                    if s.iter().all(|s| *s >= 0.0) || s.iter().all(|s| *s <= 0.0) {
                        casas.insert([i, j]);
                    }
                }
            }
        }
        let longe = area_mm2.sqrt() + 1.0;
        let casas: Vec<[i32; 2]> = casas.into_iter().collect();
        let pontos = casas.par_iter().map(|&[i, j]| {
            let p = x * f64::from(i) * passo + y * f64::from(j) * passo + normal * alto;
            (p, m.mais_perto(p, longe).map_or(longe, |q| q.distancia))
        });
        Self {
            pontos: pontos.collect(),
            normal,
            area_mm2,
        }
    }

    /// A face de duas peças que já se encostam, por pontos dela e a área de cada um. `m` são
    /// as duas fundidas.
    pub fn de_pontos(m: &Arvore, l: &[(DVec3, f64)], normal: DVec3) -> Self {
        let area_mm2: f64 = l.iter().map(|p| p.1).sum();
        let longe = area_mm2.sqrt() + 1.0;
        let l: Vec<DVec3> = l
            .iter()
            .step_by(l.len().div_ceil(2000).max(1))
            .map(|p| p.0)
            .collect();
        let pontos = l.par_iter();
        let pontos = pontos.map(|&p| (p, m.mais_perto(p, longe).map_or(longe, |q| q.distancia)));
        Self {
            pontos: pontos.collect(),
            normal,
            area_mm2,
        }
    }

    /// A maior bola que cabe na face, de lado a lado.
    pub fn espessura_mm(&self) -> f64 {
        self.pontos.iter().map(|p| p.1).fold(0.0, f64::max) * 2.0
    }

    /// Os centros dos pinos, até `quantos`, o mais longe que dá um do outro. Cada furo precisa
    /// de parede em volta e de fundo nas duas peças.
    pub fn lugares(
        &self,
        m: &Arvore,
        c: &Pinos,
        (diametro, entra, folga): (f64, f64, f64),
        quantos: usize,
    ) -> Vec<DVec3> {
        // Um pouco mais do que `pinos` exige, para a conta dele não recusar o que esta aceitou.
        let furo = diametro / 2.0 + folga + 0.05;
        let raio = furo + c.parede_mm;
        let cabe = |p: DVec3| {
            let lados = [self.normal, -self.normal];
            (lados.into_iter()).all(|n| cabe(m, p, n, furo, entra + c.fundo_mm, c.parede_mm))
        };
        let l: Vec<(DVec3, f64)> = (self.pontos.par_iter())
            .filter(|x| x.1 > raio && cabe(x.0))
            .copied()
            .collect();
        let Some(meio) = l.iter().max_by(|x, y| x.1.total_cmp(&y.1)).map(|x| x.0) else {
            return vec![];
        };
        // O mais longe do meio, depois o mais longe de todos os que já entraram.
        let mut postos: Vec<DVec3> = Vec::new();
        while postos.len() < quantos {
            let nota = |p: DVec3| {
                let d = postos.iter().map(|q: &DVec3| q.distance(p));
                d.reduce(f64::min).unwrap_or_else(|| p.distance(meio))
            };
            let melhor = l.iter().max_by(|x, y| nota(x.0).total_cmp(&nota(y.0)));
            let Some(p) = melhor.map(|x| x.0) else { break };
            if !postos.is_empty() && nota(p) < raio * 2.0 {
                break;
            }
            postos.push(p);
        }
        // Um só vai no meio, onde há mais material.
        if postos.len() < 2 {
            postos = vec![meio];
        }
        postos
    }

    /// O maior pino que cabe, para dar uma saída a quem pediu um grande demais.
    pub fn maior_pino(&self, m: &Arvore, c: &Pinos, pedido: f64, resto: (f64, f64)) -> Option<f64> {
        /// O pino mais fino que a operação `pinos` aceita.
        const FINO: f64 = 0.8;
        (1..=9)
            .map(|k| (pedido * f64::from(10 - k)).floor() / 10.0)
            .take_while(|d| *d >= FINO)
            .find(|&d| !self.lugares(m, c, (d, resto.0, resto.1), 1).is_empty())
    }
}
