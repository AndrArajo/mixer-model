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
use std::collections::{BTreeMap, BTreeSet};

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
/// O corte por uma volta só pode deixar para trás no máximo esta parte da área.
const SOBRA: f64 = 0.15;
/// Até onde, em mm, a borda pode ficar de um plano escrito por quem pede: a conferência aceita
/// mudança até 10 mm fora da área.
const PERTO_DO_PLANO: f64 = 9.0;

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

/// Os lugares em que a área se prende, do maior ao menor. O anel que fica dentro de outro é a
/// parede de dentro de uma figura oca, e vai junto com o de fora: a emenda é uma só.
fn emendas(l: &[Pedaco]) -> Vec<Vec<Pedaco>> {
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
    let mut sai: Vec<(usize, Vec<Pedaco>)> = Vec::new();
    for (k, l) in aneis.into_iter().enumerate() {
        let p = l[0].meio;
        let dono = |x: &&mut (usize, Vec<Pedaco>)| fora[x.0].as_ref().is_some_and(|v| v.contem(p));
        match sai.iter_mut().find(dono) {
            Some(x) => x.1.extend(l),
            None => sai.push((k, l)),
        }
    }
    sai.into_iter().map(|x| x.1).collect()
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

/// O meio da área, pesado pelo tamanho das faces.
fn meio_da_area(pele: &Pele, area: &Faces) -> DVec3 {
    let (mut meio, mut mm2) = (DVec3::ZERO, 0.0);
    for f in (0..pele.faces() as u32).filter(|&f| area[f as usize]) {
        meio += pele.centro(f) * pele.area(f);
        mm2 += pele.area(f);
    }
    meio / mm2
}

fn a_borda(pele: &Pele, area: &Faces) -> Result<Vec<Pedaco>, String> {
    let l = borda(pele, area);
    if l.iter().map(|x| x.mm).sum::<f64>() > 0.0 {
        return Ok(l);
    }
    Err(if area.contains(&true) {
        "a área já é um pedaço solto, sem emenda com o resto".into()
    } else {
        "a área está vazia".into()
    })
}

/// O plano que passa pela maior parte de uma volta, sem se deixar puxar pela ponta que desce.
fn plano_da_volta(l: &[Pedaco]) -> Option<(DVec3, DVec3)> {
    const RODADAS: usize = 30;
    let mut l = l.to_vec();
    let mm: Vec<f64> = l.iter().map(|x| x.mm).collect();
    let mut plano = None;
    for _ in 0..RODADAS {
        let total: f64 = l.iter().map(|x| x.mm).sum();
        let c = l.iter().map(|x| x.meio * x.mm).sum::<DVec3>() / total;
        let n = normal_de(&l, c)?;
        plano = Some((c, n));
        // Quem está longe do plano pesa menos na próxima conta.
        for (x, mm) in l.iter_mut().zip(&mm) {
            x.mm = mm / (x.meio - c).dot(n).abs().max(0.05);
        }
    }
    plano
}

/// Quanto sai junto com a área sem ser dela, em mm², quando só esta volta é cortada: o que se
/// liga nela pelas outras voltas.
fn vai_junto(pele: &Pele, area: &Faces, volta: &[Pedaco]) -> f64 {
    let cortadas: BTreeSet<[u32; 2]> = volta.iter().map(|x| par(x.vertices)).collect();
    let mut foi = area.clone();
    let mut fila: Vec<u32> = (0..pele.faces() as u32)
        .filter(|&f| area[f as usize])
        .collect();
    let mut mm2 = 0.0;
    while let Some(f) = fila.pop() {
        for (g, v) in pele.lados(f) {
            if !foi[g as usize] && !cortadas.contains(&par(v)) {
                foi[g as usize] = true;
                mm2 += pele.area(g);
                fila.push(g);
            }
        }
    }
    mm2
}

fn par([a, b]: [u32; 2]) -> [u32; 2] {
    [a.min(b), a.max(b)]
}

/// Quando a borda inteira não cabe num plano: o corte por uma das voltas dela, como a do
/// pescoço. O que a área tem do outro lado fica para trás, e tem de ser pouco.
fn por_uma_volta(pele: &Pele, arvore: &Arvore, area: &Faces, l: &[Vec<Pedaco>]) -> Option<Corte> {
    const VOLTAS: usize = 4;
    let meio = meio_da_area(pele, area);
    let uma = |l: &Vec<Pedaco>| {
        let (c, n) = plano_da_volta(l)?;
        let n = if (meio - c).dot(n) < 0.0 { -n } else { n };
        let (mut toda, mut sobra) = (0.0, 0.0);
        for f in (0..pele.faces() as u32).filter(|&f| area[f as usize]) {
            toda += pele.area(f);
            sobra += if (pele.centro(f) - c).dot(n) < 0.0 {
                pele.area(f)
            } else {
                0.0
            };
        }
        let corte = no_plano(arvore, l, c, n);
        let serve = corte.desvio_mm <= corte.raio_mm * TORTA
            && sobra <= toda * SOBRA
            && vai_junto(pele, area, l) <= toda * SOBRA;
        serve.then(|| (sobra, inclinado(pele, arvore, area, l, corte)))
    };
    let l = l.iter().take(VOLTAS).filter_map(uma);
    l.min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
}

/// Gira e desloca o plano até ele deixar o mínimo do lado errado. O da borda erra quando ela é
/// torta: numa cabeça inclinada, a parte de trás dela ficaria no corpo, como uma aba.
struct Inclinar {
    /// O meio de cada face que pode ficar do lado errado, e quanto ela pesa: com sinal de mais
    /// é da área, e de menos, não é.
    faces: Vec<(DVec3, f64)>,
    raio: f64,
    /// Quanto a área toda pesa.
    toda: f64,
}

impl Inclinar {
    /// O que não é da área só conta até esta distância, em raios: o resto o corte não alcança.
    const ALCANCE: f64 = 2.0;
    /// Fora da emenda, o que fica do lado errado é uma aba. Dentro, é só mais ou menos pescoço.
    const ABA: f64 = 3.0;
    /// Com menos do que esta parte da área do lado errado, o plano já está bom.
    const BOM: f64 = 0.02;
    /// Até onde se gira para cada lado, em graus, e se desloca, em raios.
    const GRAUS: f64 = 32.0;
    const RAIOS: f64 = 0.4;

    fn novo(pele: &Pele, area: &Faces, (c, n): (DVec3, DVec3), raio: f64) -> Self {
        // De fora, só o que se liga na área por cima do corte iria junto com ela. O braço ao
        // lado passa da altura do pescoço e continua no corpo.
        let mut perto = area.clone();
        let mut fila: Vec<u32> = (0..pele.faces() as u32)
            .filter(|&f| area[f as usize])
            .collect();
        while let Some(f) = fila.pop() {
            for (g, _) in pele.lados(f) {
                let p = pele.centro(g) - c;
                let vai = p.length() <= raio * Self::ALCANCE && p.dot(n) > -raio * Self::RAIOS;
                if vai && !perto[g as usize] {
                    perto[g as usize] = true;
                    fila.push(g);
                }
            }
        }
        let l = (0..pele.faces() as u32)
            .into_par_iter()
            .filter(|&f| perto[f as usize]);
        let l = l.map(|f| {
            let p = pele.centro(f);
            let longe = p.distance(c) > raio;
            let peso = pele.area(f) * if longe { Self::ABA } else { 1.0 };
            (p, if area[f as usize] { peso } else { -peso })
        });
        let faces: Vec<(DVec3, f64)> = l.collect();
        let toda = faces.iter().map(|x| x.1.max(0.0)).sum();
        Self { faces, raio, toda }
    }

    fn errado(&self, c: DVec3, n: DVec3) -> f64 {
        let l = self
            .faces
            .iter()
            .filter(|x| ((x.0 - c).dot(n) < 0.0) == (x.1 > 0.0));
        l.map(|x| x.1.abs()).sum()
    }

    /// O plano que sai de (`c`, `n`) girando `g` graus em cada eixo e andando `d` raios.
    fn plano(&self, (c, n): (DVec3, DVec3), [a, b, d]: [f64; 3]) -> (DVec3, DVec3) {
        let [x, y] = eixos(n);
        let n = (n + x * a.to_radians().tan() + y * b.to_radians().tan()).normalize();
        (c + n * (d * self.raio), n)
    }

    fn melhor(&self, de: (DVec3, DVec3)) -> (DVec3, DVec3) {
        const PASSOS: i32 = 4;
        const MEIOS: usize = 6;
        if self.errado(de.0, de.1) <= self.toda * Self::BOM {
            return de;
        }
        let conta = |g: [f64; 3]| {
            let (c, n) = self.plano(de, g);
            // Entre dois quase iguais, vale o que gira menos.
            let gira = g[0].abs().max(g[1].abs()) / Self::GRAUS + g[2].abs();
            (self.errado(c, n) + self.toda * 1e-3 * gira, g)
        };
        let passo = [Self::GRAUS, Self::GRAUS, Self::RAIOS].map(|x| x / f64::from(PASSOS));
        let lado = -PASSOS..=PASSOS;
        let mut l = Vec::new();
        for a in lado.clone() {
            for b in lado.clone() {
                l.extend(lado.clone().map(|d| [a, b, d].map(f64::from)));
            }
        }
        let menor = |l: Vec<[f64; 3]>| {
            let l: Vec<_> = l.into_par_iter().map(conta).collect();
            l.into_iter().min_by(|a, b| a.0.total_cmp(&b.0))
        };
        let l = l
            .into_iter()
            .map(|g| [0, 1, 2].map(|k| g[k] * passo[k]))
            .collect();
        let Some(mut melhor) = menor(l) else {
            return de;
        };
        let mut passo = passo.map(|p| p / 2.0);
        for _ in 0..MEIOS {
            let perto = (0..27).map(|i| {
                let vai = [i % 3, i / 3 % 3, i / 9].map(|k| f64::from(k - 1));
                [0, 1, 2].map(|k| melhor.1[k] + vai[k] * passo[k])
            });
            if let Some(x) = menor(perto.collect()).filter(|x| x.0 < melhor.0) {
                melhor = x;
            }
            passo = passo.map(|p| p / 2.0);
        }
        self.plano(de, melhor.1)
    }
}

/// O mesmo corte, com o plano que deixa menos do lado errado, se a borda continuar perto dele.
fn inclinado(pele: &Pele, arvore: &Arvore, area: &Faces, l: &[Pedaco], corte: Corte) -> Corte {
    let (c, n) = (DVec3::from(corte.ponto), DVec3::from(corte.normal));
    let (d, m) = Inclinar::novo(pele, area, (c, n), corte.raio_mm).melhor((c, n));
    if (d, m) == (c, n) {
        return corte;
    }
    let novo = no_plano(arvore, l, d, m);
    if novo.desvio_mm > PERTO_DO_PLANO {
        return corte;
    }
    Corte {
        emendas: corte.emendas,
        ..novo
    }
}

fn no_plano(arvore: &Arvore, l: &[Pedaco], c: DVec3, n: DVec3) -> Corte {
    let maior = |f: &dyn Fn(&Pedaco) -> f64| l.iter().map(f).fold(0.0, f64::max);
    Corte {
        ponto: c.to_array(),
        normal: n.to_array(),
        raio_mm: maior(&|x| x.meio.distance(c)),
        desvio_mm: maior(&|x| (x.meio - c).dot(n).abs()),
        aparece: a_vista(arvore, l),
        emendas: 1,
    }
}

/// O corte por um plano escrito: o ponto, para onde ele olha, ou os dois. O que faltar sai da
/// borda da área.
pub fn no_escrito(
    m: &Malha,
    area: &Faces,
    ponto: Option<DVec3>,
    normal: Option<DVec3>,
) -> Result<Corte, String> {
    let (pele, arvore) = (Pele::nova(m), Arvore::nova(m));
    let l = a_borda(&pele, area)?;
    let volta = emendas(&l).into_iter().next().unwrap_or_default();
    let achado = plano_da_volta(&volta).ok_or("a borda da área é uma linha, e não uma volta");
    let c = ponto.map_or_else(|| achado.map(|p| p.0), Ok)?;
    let n = match normal {
        Some(n) => n.try_normalize().ok_or("a direção não pode ser 0,0,0")?,
        None => achado?.1,
    };
    let n = if (meio_da_area(&pele, area) - c).dot(n) < 0.0 {
        -n
    } else {
        n
    };
    let perto = |x: &Pedaco| (x.meio - c).dot(n).abs() <= PERTO_DO_PLANO;
    let l: Vec<Pedaco> = l.into_iter().filter(perto).collect();
    if l.is_empty() {
        return Err(format!(
            "a borda da área fica a mais de {PERTO_DO_PLANO} mm desse plano: o corte não passa por ela"
        ));
    }
    Ok(no_plano(&arvore, &l, c, n))
}

/// O mesmo, para quem já tem a malha pronta para as buscas.
pub(super) fn achar_em(pele: &Pele, arvore: &Arvore, area: &Faces) -> Result<Corte, String> {
    let l = a_borda(pele, area)?;
    let voltas = emendas(&l);
    da_borda_toda(pele, arvore, area, (&l, voltas.len()))
        .map(|c| {
            if c.emendas > 1 {
                c
            } else {
                inclinado(pele, arvore, area, &l, c)
            }
        })
        .or_else(|e| por_uma_volta(pele, arvore, area, &voltas).ok_or(e))
}

/// O corte pelo plano que passa por toda a borda.
fn da_borda_toda(
    pele: &Pele,
    arvore: &Arvore,
    area: &Faces,
    (l, emendas): (&[Pedaco], usize),
) -> Result<Corte, String> {
    let total: f64 = l.iter().map(|x| x.mm).sum();
    let c = l.iter().map(|x| x.meio * x.mm).sum::<DVec3>() / total;
    let n = normal_de(l, c).ok_or("a borda da área é uma linha, e não uma volta")?;
    let n = if (meio_da_area(pele, area) - c).dot(n) < 0.0 {
        -n
    } else {
        n
    };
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
        aparece: a_vista(arvore, l),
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
