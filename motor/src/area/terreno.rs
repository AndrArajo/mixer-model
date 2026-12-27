//! A figura pronta para se achar área nela. O que custa caro (cor, árvore de busca,
//! cascas) só é calculado quando alguém pede.

use crate::{
    Arvore, Cena,
    area::{
        cor::oklab,
        lado::Lado,
        partes::{Retalho, Retalhos, Tinta},
        pele::{Faces, Pele},
    },
    defeitos::{Cascas, cruzamentos},
    desenho::caixa,
    impressao::Espessura,
    regiao::Tamanho,
    textura::{abrir_todas, cores_das_faces, tem_cor},
};
use glam::DVec3;
use rayon::prelude::*;
use std::{collections::HashSet, sync::OnceLock};

/// Uma área: as faces dela, por peça.
pub type Area = Vec<Faces>;

/// Ponto mais longe do que isto da superfície, em mm, não aponta para nada.
pub const LONGE: f64 = 2.0;

/// Onde um ponto cai na figura.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lugar {
    pub peca: usize,
    pub face: u32,
    pub distancia: f64,
    pub ponto: DVec3,
}

/// Defeito que se pode pedir como área.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Defeito {
    Furos,
    ArestasRuins,
    Cruzamentos,
    CascasSoltas,
}

/// Faces de cada pedaço ligado da peça, e quantos mm² ele tem.
type Pedacos = (Vec<u32>, Vec<f64>);

pub struct Terreno<'a> {
    pub cena: &'a Cena,
    pub peles: Vec<Pele<'a>>,
    /// X do plano que separa a direita da esquerda da figura.
    pub meio: f64,
    arvores: OnceLock<Vec<Arvore<'a>>>,
    cores: OnceLock<Result<Vec<Vec<DVec3>>, String>>,
    lisas: OnceLock<Vec<Vec<DVec3>>>,
    cascas: OnceLock<Vec<Pedacos>>,
}

impl<'a> Terreno<'a> {
    /// `cena` com as peças no lugar.
    pub fn novo(cena: &'a Cena) -> Self {
        let (a, b) = caixa(cena).unwrap_or_default();
        Self {
            peles: cena.malhas().map(Pele::nova).collect(),
            cena,
            meio: f64::midpoint(a.x, b.x),
            arvores: OnceLock::new(),
            cores: OnceLock::new(),
            lisas: OnceLock::new(),
            cascas: OnceLock::new(),
        }
    }

    pub fn arvores(&self) -> &[Arvore<'a>] {
        self.arvores
            .get_or_init(|| self.cena.malhas().map(Arvore::nova).collect())
    }

    /// Cor de cada face em Oklab. Vazia na peça sem cor.
    pub fn cores(&self) -> Result<&[Vec<DVec3>], String> {
        let abrir = || {
            let texturas = abrir_todas(self.cena)?;
            let cores = |i: usize| {
                if !tem_cor(self.cena, i) {
                    return vec![];
                }
                let l = cores_das_faces(self.cena, i, &texturas);
                l.into_par_iter().map(oklab).collect()
            };
            Ok((0..self.peles.len()).map(cores).collect())
        };
        match self.cores.get_or_init(abrir) {
            Ok(c) => Ok(c),
            Err(e) => Err(e.clone()),
        }
    }

    pub fn tinta(&self, peca: usize) -> Result<Tinta<'_>, String> {
        Ok(Tinta {
            cores: &self.cores()?[peca],
            materiais: &self.cena.objetos[peca].malha.material,
        })
    }

    /// Tamanho de um retalho da divisão em partes, em mm.
    pub fn retalho(&self) -> f64 {
        let (a, b) = caixa(self.cena).unwrap_or_default();
        ((b - a).length() / 110.0).clamp(0.05, 3.0)
    }

    /// Para onde a superfície olha em cada face, sem contar as dobras miúdas.
    pub fn lisas(&self) -> &[Vec<DVec3>] {
        self.lisas.get_or_init(|| {
            let lisa = |p: &Pele| {
                let tudo = vec![true; p.faces()];
                let r = Retalhos::novos(p, &tudo, Tinta::default(), self.retalho() * 1.5);
                // Metade do lugar, metade da volta: a dobra miúda não engana, e a beirada
                // de um vão continua olhando para onde olha.
                let olha = |(n, r): (DVec3, &Retalho)| (n + r.normal).normalize_or_zero();
                let n: Vec<DVec3> = r
                    .normais_lisas(6)
                    .into_iter()
                    .zip(&r.lista)
                    .map(olha)
                    .collect();
                r.da_face.iter().map(|&i| n[i as usize]).collect()
            };
            self.peles.iter().map(lisa).collect()
        })
    }

    pub fn cascas(&self) -> &[Pedacos] {
        self.cascas
            .get_or_init(|| self.peles.iter().map(Pele::cascas).collect())
    }

    pub fn nada(&self) -> Area {
        self.peles.iter().map(|p| vec![false; p.faces()]).collect()
    }

    pub fn tudo(&self) -> Area {
        self.peles.iter().map(|p| vec![true; p.faces()]).collect()
    }

    /// As faces que passam na prova, dada a peça e a face.
    pub fn onde(&self, vale: impl Fn(usize, u32) -> bool + Sync) -> Area {
        let l = self.peles.iter().enumerate();
        l.map(|(i, p)| {
            (0..p.faces() as u32)
                .into_par_iter()
                .map(|f| vale(i, f))
                .collect()
        })
        .collect()
    }

    /// A superfície mais perto de `p`, se houver alguma a até `alcance` mm.
    pub fn perto(&self, p: DVec3, alcance: f64) -> Option<Lugar> {
        let l = self.arvores().iter().enumerate();
        l.filter_map(|(peca, a)| {
            let b = a.mais_perto(p, alcance)?;
            Some(Lugar {
                peca,
                face: b.face,
                distancia: b.distancia,
                ponto: b.ponto,
            })
        })
        .min_by(|a, b| a.distancia.total_cmp(&b.distancia))
    }

    /// Como [`Terreno::perto`], mas ponto solto no ar é erro.
    pub fn lugar(&self, p: DVec3) -> Result<Lugar, String> {
        self.perto(p, LONGE).ok_or_else(|| {
            let longe = self.perto(p, f64::from(f32::MAX));
            let quanto = longe.map_or(f64::INFINITY, |l| l.distancia);
            format!(
                "o ponto {} está a {quanto:.1} mm da superfície: não aponta para nada",
                xyz(p)
            )
        })
    }

    /// Parede em cada face da área, em mm. Infinita onde não há outro lado.
    pub fn paredes(&self, area: &Area) -> Vec<Vec<f64>> {
        let l = self.arvores().iter().zip(area).enumerate();
        l.map(|(i, (a, area))| {
            if !area.contains(&true) {
                return vec![f64::INFINITY; area.len()];
            }
            let cascas = Cascas::nova(a);
            let e = Espessura::nova(a, &cascas);
            let p = &self.peles[i];
            let mede = |f: u32| {
                let n = p.normal(f);
                if !area[f as usize] || n == DVec3::ZERO {
                    return f64::INFINITY;
                }
                let mm = e.em(p.centro(f), n, cascas.da_face[f as usize]);
                mm.unwrap_or(f64::INFINITY)
            };
            (0..area.len() as u32).into_par_iter().map(mede).collect()
        })
        .collect()
    }

    pub fn defeito(&self, d: Defeito) -> Area {
        match d {
            Defeito::Furos => self.onde(|i, f| self.peles[i].na_borda(f)),
            Defeito::ArestasRuins => self.onde(|i, f| self.peles[i].em_aresta_ruim(f)),
            Defeito::Cruzamentos => {
                let l = self.arvores().iter().map(cruzamentos);
                let l: Vec<HashSet<u32>> = l.map(|l| l.into_iter().flatten().collect()).collect();
                self.onde(|i, f| l[i].contains(&f))
            }
            Defeito::CascasSoltas => {
                let maior = |(_, mm): &Pedacos| {
                    (0..mm.len()).fold(0, |m, i| if mm[i] > mm[m] { i } else { m }) as u32
                };
                let maiores: Vec<u32> = self.cascas().iter().map(maior).collect();
                self.onde(|i, f| self.cascas()[i].0[f as usize] != maiores[i])
            }
        }
    }

    /// Tamanho da área, ou `None` se ela está vazia.
    pub fn medir(&self, area: &Area) -> Option<Tamanho> {
        let (mut mm2, mut soma, mut n) = (0.0, DVec3::ZERO, 0);
        let (mut min, mut max) = (DVec3::INFINITY, DVec3::NEG_INFINITY);
        for (p, area) in self.peles.iter().zip(area) {
            let mut vistos = HashSet::new();
            for f in (0..area.len() as u32).filter(|&f| area[f as usize]) {
                let a = p.area(f);
                mm2 += a;
                soma += p.centro(f) * a;
                for (v, c) in p.vertices(f).into_iter().zip(p.cantos(f)) {
                    vistos.insert(v);
                    min = min.min(c);
                    max = max.max(c);
                }
            }
            n += vistos.len();
        }
        (n > 0).then(|| Tamanho {
            vertices: n,
            area_mm2: mm2,
            centro: if mm2 > 0.0 {
                (soma / mm2).to_array()
            } else {
                ((min + max) / 2.0).to_array()
            },
            minimo: min.to_array(),
            maximo: max.to_array(),
        })
    }

    /// O lado da figura em que a área está, se quase toda ela está num só.
    pub fn lado(&self, area: &Area) -> Lado {
        let mut mm = [0.0; 2];
        for (p, area) in self.peles.iter().zip(area) {
            for f in (0..area.len() as u32).filter(|&f| area[f as usize]) {
                mm[usize::from(p.centro(f).x > self.meio)] += p.area(f);
            }
        }
        Lado::da_divisao(mm)
    }
}

pub(crate) fn xyz(p: DVec3) -> String {
    format!("{:.1}, {:.1}, {:.1}", p.x, p.y, p.z)
}

/// Junta, tira ou cruza duas áreas.
pub(crate) fn misturar(a: &Area, b: &Area, conta: impl Fn(bool, bool) -> bool) -> Area {
    let l = a.iter().zip(b);
    l.map(|(a, b)| a.iter().zip(b).map(|(&a, &b)| conta(a, b)).collect())
        .collect()
}
