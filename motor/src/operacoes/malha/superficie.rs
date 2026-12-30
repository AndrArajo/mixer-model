//! A pele da peça: suavizar, achatar, sombreado e aresta viva.

use crate::operacoes::{Parte, mover, registro::operacao, selecao::arestas_da_area};
use crate::{
    Cena, Sombra,
    contrato::{Dado, Operacao},
    obra::Obra,
    onde::Onde,
    poligono::plano_medio,
    zona::Zona,
};
use glam::DVec3;
use rayon::prelude::*;
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Suavizar {
    /// Quantas passadas.
    #[serde(default = "dez")]
    #[schemars(range(min = 1, max = 500))]
    pub iteracoes: u32,
    /// Quanto cada ponto anda até o meio dos vizinhos em cada passada.
    #[serde(default = "meio")]
    #[schemars(range(min = 0.01, max = 1.0))]
    pub fator: f64,
    /// Devolver o volume a cada passada, para a peça não encolher.
    #[serde(default = "sim")]
    pub taubin: bool,
    /// Só esta parte, com queda suave. Sem ela, a área do pedido ou a peça inteira.
    pub regiao: Option<Parte>,
}

fn dez() -> u32 {
    10
}

fn meio() -> f64 {
    0.5
}

fn sim() -> bool {
    true
}

/// A passada de volta é um pouco maior que a de ida: é o que segura o volume.
const VOLTA: f64 = 0.03;

operacao! {
    Suavizar: "suavizar",
    "alisa a superfície sem encolher a peça",
    ["suavizar", "alisar", "liso", "serrilhado", "áspero", "tirar ruído"],
    altera [Dado::Forma], exige [], ate 50.0;

    fn zona(&self) -> Option<Zona> {
        self.regiao.as_ref().and_then(Parte::zona)
    }

    fn folga(&self) -> f64 {
        5.0
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let quem = Parte::quem(self.regiao.as_ref(), cena, alvo, onde)?;
        for (k, &i) in alvo.iter().enumerate() {
            let mut o = Obra::abrir(cena, i);
            let viz = o.vizinhanca();
            let mut fixo = vec![false; o.p.len()];
            for (a, e) in viz.arestas().iter().enumerate() {
                if viz.faces_da_aresta(a as u32).len() != 2 {
                    e.vertices.iter().for_each(|&v| fixo[v as usize] = true);
                }
            }
            let peso: Vec<f64> = (0..o.p.len())
                .map(|v| if fixo[v] { 0.0 } else { quem.de(k, v, o.p[v]) })
                .collect();
            let moveis: Vec<u32> =
                (0..o.p.len() as u32).filter(|&v| peso[v as usize] > 0.0).collect();
            // Os vizinhos de todos numa lista só: a conta passa por ela muitas vezes.
            let mut inicio = vec![0];
            let mut vizinhos = Vec::new();
            for &v in &moveis {
                let mut l: Vec<u32> = (viz.faces_do_vertice(v).iter())
                    .flat_map(|&f| o.t[f as usize])
                    .filter(|&w| w != v)
                    .collect();
                l.sort_unstable();
                l.dedup();
                vizinhos.extend(l);
                inicio.push(vizinhos.len());
            }
            let volta = -(self.fator + VOLTA);
            let passadas = (0..self.iteracoes)
                .flat_map(|_| [Some(self.fator), self.taubin.then_some(volta)])
                .flatten();
            for fator in passadas {
                let novos: Vec<DVec3> = moveis
                    .par_iter()
                    .enumerate()
                    .map(|(n, &v)| {
                        let l = &vizinhos[inicio[n]..inicio[n + 1]];
                        let p = o.p[v as usize];
                        if l.is_empty() {
                            return p;
                        }
                        let soma: DVec3 = l.iter().map(|&w| o.p[w as usize]).sum();
                        p + (soma / l.len() as f64 - p) * fator * peso[v as usize]
                    })
                    .collect();
                moveis.iter().zip(novos).for_each(|(&v, p)| o.p[v as usize] = p);
            }
            o.fechar(cena, i);
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Achatar {
    /// Um ponto do plano. Sem ele, o plano que passa mais perto da área.
    pub ponto: Option<[f64; 3]>,
    /// Para onde o plano olha. Sem ela, a do plano que passa mais perto da área.
    pub normal: Option<[f64; 3]>,
    /// 1 encosta no plano; 0,5 vai até a metade do caminho.
    #[serde(default = "inteira")]
    #[schemars(range(min = 0.01, max = 1.0))]
    pub intensidade: f64,
    /// Só esta parte, com queda suave. Sem ela, a área do pedido ou a peça inteira.
    pub regiao: Option<Parte>,
}

fn inteira() -> f64 {
    1.0
}

operacao! {
    Achatar: "achatar",
    "deixa a área plana",
    ["achatar", "aplainar", "plano", "reto", "base reta", "calombo"],
    altera [Dado::Forma], exige [], ate 100.0;

    fn zona(&self) -> Option<Zona> {
        self.regiao.as_ref().and_then(Parte::zona)
    }

    fn folga(&self) -> f64 {
        20.0
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let quem = Parte::quem(self.regiao.as_ref(), cena, alvo, onde)?;
        if quem.e_todos() && self.normal.is_none() {
            return Err("diga a área a achatar, ou a normal do plano".into());
        }
        let l: Vec<_> = quem.pontos(cena, alvo).into_iter().filter(|x| x.1 > 0.0).collect();
        let (c, n) = match self.normal {
            Some(n) => {
                let n = DVec3::from(n).try_normalize().ok_or("a normal não pode ser 0,0,0")?;
                let peso: f64 = l.iter().map(|x| x.1).sum();
                let meio = l.iter().map(|x| x.0 * x.1).sum::<DVec3>() / peso.max(1e-12);
                (meio, n)
            }
            None => plano_medio(&l).ok_or("a área é pequena demais para tirar um plano dela")?,
        };
        let c = self.ponto.map_or(c, DVec3::from);
        mover(cena, alvo, &quem, |p, peso| p - n * (p - c).dot(n) * peso * self.intensidade);
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Sombrear {
    /// `liso`, `facetado`, ou `angulo`: liso, com quina acima de `graus`.
    pub como: Como,
    /// Só com `angulo`.
    #[serde(default = "trinta")]
    #[schemars(range(min = 0.0, max = 180.0))]
    pub graus: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Como {
    Liso,
    Facetado,
    Angulo,
}

fn trinta() -> f64 {
    30.0
}

operacao! {
    Sombrear: "sombrear",
    "desenha a peça lisa ou facetada, sem mudar a forma",
    ["sombreado", "liso", "facetado", "aparência", "quina no desenho"],
    altera [Dado::Arranjo], exige [], ate 0.01;

    const JA_DIZ_ONDE: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        for &i in alvo {
            cena.objetos[i].sombra = Some(match self.como {
                Como::Liso => Sombra::Liso,
                Como::Facetado => Sombra::Facetado,
                Como::Angulo => Sombra::Angulo(self.graus),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArestaViva {
    /// `false` desmarca.
    #[serde(default = "sim")]
    pub marcar: bool,
    /// Sem um grupo de arestas, marca as que fazem mais do que tantos graus.
    #[serde(default = "trinta")]
    #[schemars(range(min = 0.0, max = 179.0))]
    pub angulo_graus: f64,
}

operacao! {
    ArestaViva: "aresta_viva",
    "marca as arestas que aparecem como quina no desenho",
    ["aresta viva", "quina", "marcar aresta", "canto vivo"],
    altera [Dado::Arranjo], exige [], ate 0.01;

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let mut fez = 0;
        for (i, area) in onde.pedacos(cena, alvo)? {
            let o = Obra::abrir(cena, i);
            let mut vivas = o.vivas.clone();
            for e in arestas_da_area(&o, &area, self.angulo_graus) {
                fez += usize::from(if self.marcar { vivas.insert(e) } else { vivas.remove(&e) });
            }
            cena.objetos[i].arestas_vivas = vivas.into_iter().collect();
        }
        if fez == 0 {
            return Err("não há aresta para marcar ou desmarcar na área".into());
        }
        Ok(())
    }
}
