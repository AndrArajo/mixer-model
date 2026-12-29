//! O que ficou solto na figura: cascas pequenas e fragmentos.

use crate::operacoes::registro::operacao;
use crate::{
    Arvore, Cena,
    contrato::{Dado, Operacao},
    defeitos::Grupos,
    obra::Obra,
    onde::Onde,
};
use glam::DVec3;
use schemars::JsonSchema;
use serde::Deserialize;
use std::collections::{BTreeMap, HashSet};

/// As cascas soltas: duas faces que dividem um vértice são da mesma.
fn cascas(o: &Obra) -> Vec<Vec<u32>> {
    let mut g = Grupos::novo(o.p.len());
    for t in &o.t {
        g.unir(t[0], t[1]);
        g.unir(t[1], t[2]);
    }
    let mut l: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for (f, t) in o.t.iter().enumerate() {
        l.entry(g.raiz(t[0])).or_default().push(f as u32);
    }
    l.into_values().collect()
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ApagarCascasPequenas {
    /// Só cascas com até tantos triângulos.
    #[serde(default = "vinte")]
    #[schemars(range(min = 1, max = 100_000))]
    pub max_faces: u32,
    /// Só cascas com até tantos mm no maior lado.
    #[serde(default = "um")]
    #[schemars(range(min = 0.001, max = 50.0))]
    pub max_tamanho_mm: f64,
}

fn vinte() -> u32 {
    20
}

fn um() -> f64 {
    1.0
}

operacao! {
    ApagarCascasPequenas: "apagar_cascas_pequenas",
    "apaga pedacinhos soltos que cabem inteiros na área",
    ["sujeira", "farelo", "casca solta", "pedacinhos", "ilhas", "lixo"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 1000.0;

    fn folga(&self) -> f64 {
        self.max_tamanho_mm
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let mut n = 0;
        for (i, area) in onde.pedacos(cena, alvo)? {
            let mut o = Obra::abrir(cena, i);
            let l = cascas(&o);
            let mede = |l: &Vec<u32>| {
                let v = l.iter().flat_map(|&f| o.t[f as usize]);
                let vazia = (DVec3::INFINITY, DVec3::NEG_INFINITY);
                let (a, b) = v.fold(vazia, |s, v| {
                    (s.0.min(o.p[v as usize]), s.1.max(o.p[v as usize]))
                });
                (b - a).max_element()
            };
            let tamanho: Vec<f64> = l.iter().map(mede).collect();
            // A maior casca é a própria peça.
            let maior = (0..l.len()).max_by(|&a, &b| {
                let t = |k: usize| (l[k].len(), tamanho[k]);
                t(a).0.cmp(&t(b).0).then(t(a).1.total_cmp(&t(b).1))
            });
            let dentro = |f: &u32| o.t[*f as usize].iter().all(|&v| area.vertices[v as usize]);
            let saem: Vec<u32> = (l.iter().enumerate())
                .filter(|(k, l)| {
                    Some(*k) != maior
                        && l.len() <= self.max_faces as usize
                        && tamanho[*k] <= self.max_tamanho_mm
                        && l.iter().all(dentro)
                })
                .inspect(|_| n += 1)
                .flat_map(|(_, l)| l.clone())
                .collect();
            saem.into_iter().for_each(|f| o.matar(f));
            o.fechar(cena, i);
        }
        if n == 0 {
            return Err("não há casca solta desse tamanho inteira dentro da área".into());
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoverFragmentos {
    /// Pedaço com menos volume do que isto sai.
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 100_000.0))]
    pub volume_min_mm3: f64,
    /// Ou com menos do que tantos por cento do maior pedaço. Vale o maior dos dois.
    #[serde(default = "cinco")]
    #[schemars(range(min = 0.0, max = 90.0))]
    pub pct_min: f64,
    /// Deixar os pedaços que atravessam outro: ao imprimir, eles ficam presos.
    #[serde(default = "sim")]
    pub so_flutuantes: bool,
}

fn cinco() -> f64 {
    5.0
}

fn sim() -> bool {
    true
}

operacao! {
    RemoverFragmentos: "remover_fragmentos",
    "tira pedaços soltos pequenos, medidos pelo volume",
    ["fragmentos", "flutuando", "pedaços soltos", "ilhas"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 1000.0;

    fn folga(&self) -> f64 {
        500.0
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let mut n = 0;
        for (i, area) in onde.pedacos(cena, alvo)? {
            let mut o = Obra::abrir(cena, i);
            let l = cascas(&o);
            let volume = |l: &Vec<u32>| {
                let v = l.iter().map(|&f| {
                    let [a, b, c] = o.cantos(f);
                    a.dot(b.cross(c)) / 6.0
                });
                v.sum::<f64>().abs()
            };
            let volumes: Vec<f64> = l.iter().map(volume).collect();
            let maior = volumes.iter().copied().fold(0.0, f64::max);
            let minimo = self.volume_min_mm3.max(maior * self.pct_min / 100.0);
            let presas: HashSet<u32> = if self.so_flutuantes {
                let m = o.malha();
                crate::defeitos::cruzamentos(&Arvore::nova(&m)).into_iter().flatten().collect()
            } else {
                HashSet::new()
            };
            for (l, v) in l.iter().zip(volumes) {
                let dentro = l.iter().all(|&f| area.faces[f as usize]);
                if v < minimo && v < maior && dentro && !l.iter().any(|f| presas.contains(f)) {
                    l.iter().for_each(|&f| o.matar(f));
                    n += 1;
                }
            }
            o.fechar(cena, i);
        }
        if n == 0 {
            return Err("não há pedaço solto abaixo desse volume na área".into());
        }
        Ok(())
    }
}
