//! Onde uma operação age: as faces da área pedida e quanto cada vértice dela
//! acompanha a mudança. A queda sai da própria área: zero na borda, para não abrir
//! degrau, e um inteiro no miolo.

use crate::{
    Cena,
    area::{
        pele::{Faces, Pele},
        travadas::Travada,
    },
    defeitos::Grupos,
};
use glam::DVec3;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Parte da profundidade da área que a queda ocupa, quando ninguém diz outra.
const QUEDA: f64 = 0.75;
/// E a menor que ela pode ser, para a borda nunca virar uma quina.
const QUEDA_MINIMA: f64 = 0.1;
/// Quanto a queda pode esticar a superfície, em mm por mm. Mais do que isto já se vê, e
/// afina a parede perto da borda.
const ESTICA: f64 = 0.35;

/// A área numa peça.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pedaco {
    pub faces: Faces,
    pub vertices: Vec<bool>,
    /// Peso dito à mão para cada vértice, num grupo guardado. Vazio: sai da borda.
    pub pesos: Vec<f64>,
    /// As arestas escolhidas, num grupo de arestas.
    pub arestas: Vec<[u32; 2]>,
}

/// A área que é um pedaço do espaço, e não da superfície: uma bola ou uma caixa.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Volume {
    Bola(DVec3, f64),
    Caixa(DVec3, DVec3),
}

impl Volume {
    /// Quantos mm o ponto está para fora. Negativo por dentro.
    pub fn fora(&self, p: DVec3) -> f64 {
        match *self {
            Self::Bola(c, r) => p.distance(c) - r,
            Self::Caixa(a, b) => {
                let d = (a - p).max(p - b);
                d.max(DVec3::ZERO).length() + d.max_element().min(0.0)
            }
        }
    }

    /// Os cantos da caixa que pega tudo.
    pub fn caixa(&self) -> (DVec3, DVec3) {
        match *self {
            Self::Bola(c, r) => (c - DVec3::splat(r), c + DVec3::splat(r)),
            Self::Caixa(a, b) => (a, b),
        }
    }
}

/// A área em que a operação age. Sem área, é a figura inteira.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Onde {
    pecas: Option<BTreeMap<String, Pedaco>>,
    dita: bool,
    volume: Option<Volume>,
    /// As faces, por peça da cena, de outra área que a operação só olha.
    modelo: Option<Vec<Faces>>,
    /// O que está travado, para a operação que para na borda em vez de ser recusada.
    travas: Vec<Travada>,
}

/// O peso de cada vértice e as medidas da área, em coordenadas da cena.
#[derive(Clone, Debug, PartialEq)]
pub struct Pesos {
    /// Na ordem das peças pedidas. Lista vazia vale 1 para todos.
    pub por_peca: Vec<Vec<f64>>,
    /// Quem é da área, até a borda dela, que não se mexe.
    pub dentro: Vec<Vec<bool>>,
    /// O meio de onde a área se prende no resto, ou o meio dela se está solta.
    pub centro: DVec3,
    /// Para onde a área olha, em média.
    pub normal: DVec3,
    pub minimo: DVec3,
    pub maximo: DVec3,
    /// Em quantos mm a mudança vai de nada até inteira.
    pub queda_mm: f64,
    /// Quantos mm cada vértice está da borda, na ordem de `por_peca`. Vazio em quem tem
    /// peso dito à mão.
    distancias: Vec<Vec<f64>>,
    /// Da borda até o ponto mais fundo da área.
    fundo: f64,
    /// Do centro até o ponto mais longe da borda.
    raio_da_borda: f64,
}

impl Pesos {
    pub fn de(&self, k: usize, v: usize) -> f64 {
        self.por_peca[k].get(v).copied().unwrap_or(1.0)
    }

    /// A queda mais curta que ainda não abre degrau quando a área muda `quanto` por mm de
    /// distância do centro. Mudança pequena cabe perto da borda, e o resto muda inteiro.
    pub fn queda_para(&self, quanto: f64) -> f64 {
        // A queda suave tem inclinação de até 1,5.
        let precisa = 1.5 * quanto.abs() * self.raio_da_borda / ESTICA;
        precisa.clamp(self.fundo * QUEDA_MINIMA, self.fundo * QUEDA)
    }

    /// Os mesmos pesos com outra queda.
    pub fn com_queda(&mut self, mm: f64) {
        self.queda_mm = mm;
        let l = self.por_peca.iter_mut().zip(&self.distancias);
        for ((pesos, d), dentro) in l.zip(&self.dentro).filter(|x| !x.0.1.is_empty()) {
            *pesos = (d.iter().zip(dentro))
                .map(|(d, dentro)| peso(*d, *dentro, mm, Curva::Suave))
                .collect();
        }
    }
}

/// O desenho da queda, da borda (0) até o miolo (1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Curva {
    #[default]
    Suave,
    Esfera,
    Raiz,
    Inversa,
    Aguda,
    Linear,
    Constante,
}

impl Curva {
    pub fn em(self, d: f64) -> f64 {
        let d = d.clamp(0.0, 1.0);
        match self {
            Self::Suave => suave(d),
            Self::Esfera => (2.0 * d - d * d).max(0.0).sqrt(),
            Self::Raiz => d.sqrt(),
            Self::Inversa => d * (2.0 - d),
            Self::Aguda => d * d,
            Self::Linear => d,
            Self::Constante => f64::from(u8::from(d > 0.0)),
        }
    }
}

/// De 0 a 1 sem quina nas pontas.
pub fn suave(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// O peso de um vértice a `d` mm da borda. Sem borda ou sem queda, é tudo ou nada.
fn peso(d: f64, dentro: bool, queda_mm: f64, curva: Curva) -> f64 {
    if !dentro {
        0.0
    } else if d.is_infinite() || queda_mm <= 0.0 {
        f64::from(u8::from(d > 0.0))
    } else {
        curva.em(d / queda_mm)
    }
}

impl Onde {
    pub fn tudo() -> Self {
        Self::default()
    }

    /// `dita` quando a área veio por nome ou em palavras: aí ela diz onde agir. Uma
    /// esfera escrita em números na `zona` só limita.
    pub fn nova(pecas: BTreeMap<String, Pedaco>, dita: bool) -> Self {
        Self {
            pecas: Some(pecas),
            dita,
            ..Self::default()
        }
    }

    /// A mesma área, dizendo que pedaço do espaço ela é.
    pub fn com_volume(self, volume: Option<Volume>) -> Self {
        Self { volume, ..self }
    }

    /// O pedaço do espaço, quando a área veio como bola ou caixa.
    pub fn volume(&self) -> Option<Volume> {
        self.volume
    }

    /// A mesma área, com a outra que serve de modelo.
    pub fn com_modelo(self, modelo: Option<Vec<Faces>>) -> Self {
        Self { modelo, ..self }
    }

    pub fn modelo(&self) -> Option<&[Faces]> {
        self.modelo.as_deref()
    }

    /// A mesma área, com o que está travado na cena.
    pub fn com_travas(self, travas: Vec<Travada>) -> Self {
        Self { travas, ..self }
    }

    pub fn travas(&self) -> &[Travada] {
        &self.travas
    }

    pub fn e_tudo(&self) -> bool {
        self.pecas.is_none()
    }

    pub fn dita(&self) -> bool {
        self.dita
    }

    /// A área na peça `i`, ou `None` se ela não passa por ali.
    pub fn na(&self, cena: &Cena, i: usize) -> Option<Pedaco> {
        let (o, m) = (&cena.objetos[i], &cena.objetos[i].malha);
        match &self.pecas {
            None => Some(Pedaco {
                faces: vec![true; m.triangulos.len()],
                vertices: vec![true; m.posicoes.len()],
                ..Pedaco::default()
            }),
            Some(l) => l
                .get(&o.nome)
                .filter(|p| p.vertices.contains(&true))
                .cloned(),
        }
    }

    /// As peças de `alvo` por onde a área passa. Nenhuma é erro.
    pub fn pedacos(&self, cena: &Cena, alvo: &[usize]) -> Result<Vec<(usize, Pedaco)>, String> {
        let l = alvo.iter().filter_map(|&i| Some((i, self.na(cena, i)?)));
        let l: Vec<_> = l.collect();
        if l.is_empty() {
            return Err("a área não passa por nenhuma das peças pedidas".into());
        }
        Ok(l)
    }

    /// Quanto cada vértice acompanha. `queda` em mm troca a que sai da área.
    pub fn pesar(
        &self,
        cena: &Cena,
        alvo: &[usize],
        queda: Option<f64>,
        curva: Curva,
    ) -> Result<Pesos, String> {
        let malhas: Vec<_> = alvo.iter().map(|&i| cena.malha_no_lugar(i)).collect();
        let mut partes = Vec::new();
        for (&i, m) in alvo.iter().zip(&malhas) {
            partes.push(self.na(cena, i).map(|p| (Pele::nova(m), p)));
        }
        if partes.iter().all(Option::is_none) {
            return Err("a área não passa por nenhuma das peças pedidas".into());
        }
        let (mut min, mut max) = (DVec3::INFINITY, DVec3::NEG_INFINITY);
        let (mut meio, mut mm2, mut normal) = (DVec3::ZERO, 0.0, DVec3::ZERO);
        // Cada anel da borda: comprimento e meio dele vezes o comprimento.
        let mut aneis: Vec<(f64, DVec3)> = Vec::new();
        let mut distancias = Vec::new();
        for (parte, m) in partes.iter().zip(&malhas) {
            let Some((pele, p)) = parte else {
                distancias.push(vec![]);
                continue;
            };
            for (_, q) in p.vertices.iter().zip(&m.posicoes).filter(|x| *x.0) {
                let q = DVec3::from(q.map(f64::from));
                (min, max) = (min.min(q), max.max(q));
            }
            for f in (0..p.faces.len() as u32).filter(|&f| p.faces[f as usize]) {
                let n = pele.vetor(f);
                meio += pele.centro(f) * n.length();
                mm2 += n.length();
                normal += n;
            }
            aneis.extend(aneis_da_borda(pele, &p.faces));
            distancias.push(ate_a_borda(pele, p));
        }
        let fundo = distancias.iter().flatten().filter(|d| d.is_finite());
        let fundo = fundo.fold(0.0, |a: f64, &b| a.max(b));
        let queda_mm = queda.unwrap_or(fundo * QUEDA);
        let soma: f64 = aneis.iter().map(|a| a.0).sum();
        let maior = aneis.iter().max_by(|a, b| a.0.total_cmp(&b.0));
        let area = if mm2 > 0.0 {
            meio / mm2
        } else {
            (min + max) / 2.0
        };
        // Um anel só, como o punho: a parte cresce a partir dele. Vários, como numa
        // camisa: ela cresce a partir do próprio meio.
        let centro = maior
            .filter(|a| a.0 > soma / 2.0)
            .map_or(area, |a| a.1 / a.0);
        let mut raio_da_borda: f64 = 0.0;
        for ((parte, m), d) in partes.iter().zip(&malhas).zip(&mut distancias) {
            let Some((_, p)) = parte else { continue };
            for ((q, d), _) in m.posicoes.iter().zip(&*d).zip(&p.vertices).filter(|x| *x.1) {
                if *d == 0.0 {
                    let q = DVec3::from(q.map(f64::from));
                    raio_da_borda = raio_da_borda.max(q.distance(centro));
                }
            }
            if !p.pesos.is_empty() {
                d.clear();
            }
        }
        let pesar = |(parte, d): (&Option<(Pele, Pedaco)>, &Vec<f64>)| match parte {
            None => vec![],
            Some((_, p)) if !p.pesos.is_empty() => p.pesos.clone(),
            Some((_, p)) => (d.iter().zip(&p.vertices))
                .map(|(&d, &dentro)| peso(d, dentro, queda_mm, curva))
                .collect(),
        };
        let por_peca = partes.iter().zip(&distancias).zip(&malhas).map(|(x, m)| {
            let l = pesar(x);
            if l.is_empty() {
                vec![0.0; m.posicoes.len()]
            } else {
                l
            }
        });
        let dentro = partes
            .iter()
            .map(|p| p.as_ref().map(|p| p.1.vertices.clone()));
        Ok(Pesos {
            dentro: dentro.map(Option::unwrap_or_default).collect(),
            por_peca: por_peca.collect(),
            centro,
            normal: normal.normalize_or_zero(),
            minimo: min,
            maximo: max,
            queda_mm,
            distancias,
            fundo,
            raio_da_borda,
        })
    }
}

/// Quantos mm cada vértice da peça está da borda da área, andando por dentro dela.
/// Zero na borda e fora; infinito na área que não tem borda.
fn ate_a_borda(pele: &Pele, p: &Pedaco) -> Vec<f64> {
    let quantos = (0..p.faces.len() as u32).flat_map(|f| pele.vertices(f));
    let mut de_fora = vec![false; quantos.max().map_or(0, |v| v as usize + 1)];
    let fora = |f: &u32| !p.faces[*f as usize];
    for f in (0..p.faces.len() as u32).filter(fora) {
        pele.vertices(f)
            .iter()
            .for_each(|&v| de_fora[v as usize] = true);
    }
    let mut origens = Vec::new();
    for f in (0..p.faces.len() as u32).filter(|&f| p.faces[f as usize]) {
        let l = pele
            .vertices(f)
            .into_iter()
            .filter(|&v| de_fora[v as usize]);
        origens.extend(l.map(|v| (v, 0.0)));
    }
    let d = pele.andar(&origens, f64::INFINITY, &|f| p.faces[f as usize]);
    let mut l = vec![0.0; p.vertices.len()];
    for f in (0..p.faces.len()).filter(|&f| p.faces[f]) {
        for (v, s) in pele
            .do_arquivo(f as u32)
            .into_iter()
            .zip(pele.vertices(f as u32))
        {
            l[v as usize] = d[s as usize];
        }
    }
    l
}

/// Os anéis em que a área encosta no resto da peça.
fn aneis_da_borda(pele: &Pele, area: &[bool]) -> Vec<(f64, DVec3)> {
    let mut lados = Vec::new();
    for f in (0..area.len() as u32).filter(|&f| area[f as usize]) {
        lados.extend(pele.lados(f).filter(|l| !area[l.0 as usize]).map(|l| l.1));
    }
    let maior = lados.iter().flatten().max().map_or(0, |&v| v as usize + 1);
    let mut g = Grupos::novo(maior);
    lados.iter().for_each(|&[a, b]| g.unir(a, b));
    let mut soma: BTreeMap<u32, (f64, DVec3)> = BTreeMap::new();
    for [a, b] in lados {
        let (p, q) = (pele.ponto(a), pele.ponto(b));
        let mm = p.distance(q);
        let s = soma.entry(g.raiz(a)).or_default();
        *s = (s.0 + mm, s.1 + (p + q) / 2.0 * mm);
    }
    soma.into_values().filter(|a| a.0 > 0.0).collect()
}
