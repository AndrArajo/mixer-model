//! Zona livre: um espaço em que nada entra, ou uma distância que nada passa, como "o cabelo
//! fica a 0,5 mm do óculos". Vale para toda operação.

use crate::{Arvore, Cena, Malha, guia::Guia, obra::Obra, regiao::Forma, zona::Zona};
use glam::DVec3;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

/// O que não pode ser invadido.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Livre {
    /// Uma área da figura, ou uma forma no espaço.
    pub de: Zona,
    /// Quanto nada chega perto da área. Numa forma, 0 é só o que está dentro dela.
    #[serde(default)]
    pub distancia_mm: f64,
    /// Só vale para estas peças. Vazio: todas.
    #[serde(default)]
    pub pecas: Vec<String>,
    #[serde(default)]
    pub motivo: String,
}

/// Diferença menor do que isto é arredondamento, em mm.
const NADA: f64 = 0.005;

impl Livre {
    pub fn verificar(&self) -> Result<(), String> {
        if !(0.0..=100.0).contains(&self.distancia_mm) {
            return Err("distancia_mm precisa ser de 0 a 100".into());
        }
        if self.distancia_mm == 0.0
            && !matches!(
                self.de,
                Zona::Forma(Forma::Caixa { .. } | Forma::Esfera { .. })
            )
        {
            return Err(
                "para uma área da figura, diga distancia_mm; só uma caixa ou uma \
                        esfera serve sem ela"
                    .into(),
            );
        }
        Ok(())
    }
}

/// Pontos novos ou que andaram: cada vértice e o meio de cada face que não havia antes.
fn novos(antes: &Malha, depois: &Malha) -> Vec<DVec3> {
    if antes.posicoes == depois.posicoes && antes.triangulos == depois.triangulos {
        return vec![];
    }
    let chave = |m: &Malha, t: &[u32; 3]| {
        let mut c = t.map(|v| m.posicoes[v as usize].map(|x| (x + 0.0).to_bits()));
        c.sort_unstable();
        c
    };
    let havia: std::collections::HashSet<_> =
        antes.triangulos.iter().map(|t| chave(antes, t)).collect();
    let mut l = Vec::new();
    for t in depois
        .triangulos
        .iter()
        .filter(|t| !havia.contains(&chave(depois, t)))
    {
        let c = t.map(|v| DVec3::from(depois.posicoes[v as usize].map(f64::from)));
        l.extend(c);
        l.push((c[0] + c[1] + c[2]) / 3.0);
        l.extend((0..3).map(|k| c[k].midpoint(c[(k + 1) % 3])));
    }
    l
}

/// O que a mudança invadiu. As duas cenas vêm de [`Cena::toda_no_lugar`]. O que já estava
/// perto demais pode ficar como está, e não pode chegar mais perto.
pub fn invadiu(
    antes: &Cena,
    depois: &Cena,
    livres: &std::collections::BTreeMap<String, Livre>,
    guia: &Guia,
) -> Result<Vec<String>, String> {
    let mut motivos = Vec::new();
    for (nome, l) in livres {
        let vale = |peca: &str| {
            l.pecas.is_empty()
                || l.pecas
                    .iter()
                    .any(|p| depois.peca(p).is_ok_and(|i| depois.objetos[i].nome == peca))
        };
        let mudaram: Vec<(usize, Vec<DVec3>)> = (0..depois.objetos.len())
            .filter(|&i| vale(&depois.objetos[i].nome))
            .map(|i| {
                let o = &depois.objetos[i];
                let era = antes.objetos.iter().find(|a| a.nome == o.nome);
                (
                    i,
                    novos(era.map_or(&Malha::default(), |a| &a.malha), &o.malha),
                )
            })
            .filter(|x| !x.1.is_empty())
            .collect();
        if mudaram.is_empty() {
            continue;
        }
        let pior = match &l.de {
            Zona::Forma(f @ (Forma::Caixa { .. } | Forma::Esfera { .. })) => {
                no_espaco(f, l.distancia_mm, antes, &mudaram)
            }
            _ => perto_da_area(l, [antes, depois], &mudaram, guia)
                .map_err(|e| format!("zona livre {nome}: {e}"))?,
        };
        if let Some((i, p, falta)) = pior {
            let motivo = if l.motivo.is_empty() {
                String::new()
            } else {
                format!(" ({})", l.motivo)
            };
            motivos.push(format!(
                "{} invadiu a zona livre {nome}{motivo}: {falta:.2} mm a mais do que pode, em \
                 {:.1},{:.1},{:.1}",
                depois.objetos[i].nome, p.x, p.y, p.z
            ));
        }
    }
    Ok(motivos)
}

type Pior = Option<(usize, DVec3, f64)>;

fn maior(l: impl Iterator<Item = (usize, DVec3, f64)>) -> Pior {
    l.filter(|x| x.2 > NADA).max_by(|a, b| a.2.total_cmp(&b.2))
}

/// Quanto cada ponto novo entra na forma, fora o que a peça já ocupava dela.
fn no_espaco(f: &Forma, folga: f64, antes: &Cena, mudaram: &[(usize, Vec<DVec3>)]) -> Pior {
    let dentro = |p: DVec3| match f {
        Forma::Caixa { min, max } => {
            let (a, b) = (DVec3::from(*min), DVec3::from(*max));
            let d = (a - p).max(p - b);
            folga - d.max(DVec3::ZERO).length() - d.max_element().min(0.0)
        }
        Forma::Esfera { centro, raio } => raio + folga - p.distance(DVec3::from(*centro)),
        _ => f64::NEG_INFINITY,
    };
    let era: Vec<Arvore> = antes
        .objetos
        .iter()
        .map(|o| Arvore::nova(&o.malha))
        .collect();
    // Material que já estava ali não invade nada.
    let havia = |p: DVec3| {
        era.iter()
            .any(|a| a.dentro(p) || a.mais_perto(p, NADA).is_some())
    };
    maior(mudaram.iter().flat_map(|(i, l)| {
        let l = l.iter().map(|p| (*i, *p, dentro(*p)));
        l.filter(|x| x.2 > NADA && !havia(x.1)).collect::<Vec<_>>()
    }))
}

/// A área pedida numa cena, sozinha, e o resto da figura sem ela.
fn partir(l: &Livre, cena: &Cena, guia: &Guia) -> Result<[Malha; 2], String> {
    let (mut area, mut resto) = (Vec::new(), Vec::new());
    for (o, faces) in cena.objetos.iter().zip(guia.faces(&l.de, cena)?) {
        let so = |quer: bool| {
            let mut o = Obra::de(&o.malha);
            o.mortas = faces.iter().map(|&f| f != quer).collect();
            o.compactar();
            o.malha()
        };
        area.push(so(true));
        resto.push(so(false));
    }
    let area = crate::formas::juntar(&area);
    if area.triangulos.is_empty() {
        return Err("a área está vazia".into());
    }
    Ok([area, crate::formas::juntar(&resto)])
}

/// Quanto cada ponto novo passou da distância até a área, fora a própria área. Quem já
/// estava perto demais e não chegou mais perto fica.
fn perto_da_area(
    l: &Livre,
    [antes, depois]: [&Cena; 2],
    mudaram: &[(usize, Vec<DVec3>)],
    guia: &Guia,
) -> Result<Pior, String> {
    let d = l.distancia_mm;
    let [area, _] = partir(l, depois, guia)?;
    let [era_area, era_resto] = partir(l, antes, guia)?;
    let area = Arvore::nova(&area);
    let (era_area, era_resto) = (Arvore::nova(&era_area), Arvore::nova(&era_resto));
    let falta = |a: &Arvore, p: DVec3| {
        let perto = a.mais_perto(p, d)?;
        (perto.distancia > NADA).then_some(d - perto.distancia)
    };
    let mut pior: Pior = None;
    for (i, novos_dela) in mudaram {
        // O que já estava ali e só foi cortado em mais faces não chegou perto de nada.
        let agora = novos_dela.par_iter().filter_map(|&p| {
            let f = falta(&area, p)?;
            era_resto
                .mais_perto(p, NADA)
                .is_none()
                .then_some((*i, p, f))
        });
        let agora = maior(agora.collect::<Vec<_>>().into_iter());
        let o = &depois.objetos[*i];
        let era = antes.objetos.iter().find(|a| a.nome == o.nome);
        let saiu = era.map_or(vec![], |a| novos(&o.malha, &a.malha));
        let antes_dela = saiu.par_iter().filter_map(|&p| falta(&era_area, p));
        let antes_dela = antes_dela.reduce(|| 0.0, f64::max);
        if let Some(x) = agora
            && x.2 > antes_dela + NADA
            && pior.is_none_or(|p| x.2 > p.2)
        {
            pior = Some(x);
        }
    }
    Ok(pior)
}
