//! Onde vale a pena cortar a figura para imprimir: cada parte do mapa que tem motivo para ser
//! outra peça, com o contato, a espessura e se a emenda aparece. Só mostra; não corta nada.

use super::corte::{Corte, Face, achar_em};
use crate::{
    Cena,
    area::{mapa::Mapa, terreno::Terreno},
    cor,
    obra::Obra,
    operacoes::destacar,
    pele::{Faces, Pele},
    perfil::Perfil,
};
use glam::DVec3;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Um corte que vale a pena, e por quê.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Proposta {
    /// A área, do jeito que o pedido `separar` entende.
    pub area: String,
    pub peca: String,
    pub motivos: Vec<String>,
    pub contato_mm2: f64,
    pub espessura_mm: f64,
    /// Quanto da emenda se vê de frente, de 0 a 1.
    pub aparece: f64,
}

impl Proposta {
    pub fn em_texto(&self) -> String {
        let aparece = match self.aparece {
            a if a < ESCONDIDA => "emenda escondida".into(),
            a => format!("emenda {:.0}% à vista", a * 100.0),
        };
        format!(
            "\"{}\" de {}: {} · contato {:.0} mm², espessura {:.1} mm, {aparece}",
            self.area,
            self.peca,
            self.motivos.join(", "),
            self.contato_mm2,
            self.espessura_mm
        )
    }
}

/// Emenda com menos do que isto à vista conta como escondida.
const ESCONDIDA: f64 = 0.25;
/// Distância em Oklab a partir da qual é outra cor.
const OUTRA_COR: f64 = 0.12;
/// Parte da área de um lado que precisa ser do mesmo material.
const QUASE_TODA: f64 = 0.9;
/// Quantas partes sem nome entram, das maiores.
const SEM_NOME: usize = 12;

struct Candidata {
    area: String,
    peca: usize,
    faces: Faces,
    corte: Corte,
    motivos: Vec<String>,
}

/// Propõe até `cabem` cortes, os com mais motivos primeiro.
pub fn propor(
    posta: &Cena,
    mapa: &Mapa,
    perfil: &Perfil,
    cabem: usize,
) -> Result<Vec<Proposta>, String> {
    let t = Terreno::novo(posta);
    let achadas = mapa.achar(&t);
    let total = t.medir(&t.tudo()).ok_or("a figura está vazia")?.area_mm2;
    let mut nomes: Vec<(String, BTreeSet<u32>)> = (mapa.nomes.keys())
        .map(|n| (n.clone(), mapa.do_nome(n)))
        .collect();
    let mut soltas: Vec<_> = (mapa.partes.iter())
        .filter(|p| mapa.nome_de(*p.0).is_none() && p.1.area_mm2 > total * 0.02)
        .collect();
    soltas.sort_by(|a, b| b.1.area_mm2.total_cmp(&a.1.area_mm2).then(a.0.cmp(b.0)));
    let grupos = da_mesma_cor(mapa);
    let soltas = soltas.into_iter().take(SEM_NOME);
    nomes.extend(soltas.map(|(c, _)| (format!("parte {c}"), [*c].into())));
    nomes.extend(grupos);
    let mut l = Vec::new();
    for (area, codigos) in nomes {
        for (peca, rotulos) in achadas.rotulos.iter().enumerate() {
            let faces: Faces = rotulos.iter().map(|r| codigos.contains(r)).collect();
            if !faces.contains(&true) || !faces.contains(&false) {
                continue;
            }
            // Área que não se corta reto não é proposta: quem quiser pede o corte curvo.
            let Ok(corte) = achar_em(&t.peles[peca], &t.arvores()[peca], &faces) else {
                continue;
            };
            let motivos = motivos(&t, peca, &faces, &corte, perfil)?;
            if !motivos.is_empty() {
                l.push(Candidata {
                    area: area.clone(),
                    peca,
                    faces,
                    corte,
                    motivos,
                });
            }
        }
    }
    let nota = |c: &Candidata| c.motivos.len() as f64 + (1.0 - c.corte.aparece);
    l.sort_by(|a, b| nota(b).total_cmp(&nota(a)).then(a.area.cmp(&b.area)));
    let mut sai = Vec::new();
    for c in l {
        if sai.len() == cabem {
            break;
        }
        let malha = &posta.objetos[c.peca].malha;
        let Ok(feita) = destacar(&Obra::de(malha), &c.faces, &c.corte, 0.0) else {
            continue;
        };
        let n = DVec3::from(c.corte.normal);
        let face = Face::nova(&t.arvores()[c.peca], &feita.tampa, n);
        // Fina demais para colar: o corte só ia criar uma ponta que quebra. E o pedaço que sai
        // tem de ser uma peça, e não uma lasca da superfície.
        let mut nova = feita.nova;
        nova.compactar();
        let alto = nova.malha().medir().volume.abs() / face.area_mm2.max(1e-9);
        if face.espessura_mm() < perfil.parede_min_mm || alto < perfil.parede_recomendada_mm {
            continue;
        }
        sai.push(Proposta {
            area: c.area,
            peca: posta.objetos[c.peca].nome.clone(),
            motivos: c.motivos,
            contato_mm2: face.area_mm2,
            espessura_mm: face.espessura_mm(),
            aparece: c.corte.aparece,
        });
    }
    Ok(sai)
}

/// As partes sem nome que se encostam e têm a mesma cor, juntas: a cabeça que o mapa dividiu
/// em rosto e nuca vira uma peça só.
fn da_mesma_cor(mapa: &Mapa) -> Vec<(String, BTreeSet<u32>)> {
    /// Mais partes do que isto não cabe num pedido que alguém leia.
    const CABEM: usize = 8;
    let cor = |c: &u32| {
        let p = mapa.partes.get(c).filter(|_| mapa.nome_de(*c).is_none())?;
        Some(cor::oklab(p.cor?.map(|c| f32::from(c) / 255.0)))
    };
    let mut faltam: BTreeSet<u32> = mapa.partes.keys().copied().collect();
    let mut l = Vec::new();
    while let Some(primeira) = faltam.pop_first() {
        let Some(da_primeira) = cor(&primeira) else {
            continue;
        };
        let (mut grupo, mut fila) = (BTreeSet::from([primeira]), vec![primeira]);
        while let Some(c) = fila.pop() {
            for v in mapa.partes[&c].vizinhas.keys() {
                let igual = cor(v).is_some_and(|x| x.distance(da_primeira) < OUTRA_COR / 2.0);
                if igual && faltam.remove(v) {
                    grupo.insert(*v);
                    fila.push(*v);
                }
            }
        }
        if (2..=CABEM).contains(&grupo.len()) {
            let nomes: Vec<String> = grupo.iter().map(|c| format!("parte {c}")).collect();
            l.push((nomes.join(" + "), grupo));
        }
    }
    l
}

fn motivos(
    t: &Terreno,
    i: usize,
    area: &Faces,
    c: &Corte,
    perfil: &Perfil,
) -> Result<Vec<String>, String> {
    let (pele, m) = (&t.peles[i], &t.cena.objetos[i].malha);
    let mut l = Vec::new();
    if let Some(m) = material(pele, &m.material, area) {
        l.push(m);
    }
    let cores = &t.cores()?[i];
    if !cores.is_empty() {
        let media = |quer: bool| {
            let f = (0..area.len()).filter(|&f| area[f] == quer);
            let (s, mm2) = f.fold((DVec3::ZERO, 0.0), |(s, a), f| {
                let mm2 = pele.area(f as u32);
                (s + cores[f] * mm2, a + mm2)
            });
            s / mm2.max(1e-9)
        };
        let (a, b) = (media(true), media(false));
        if a.distance(b) > OUTRA_COR {
            l.push(format!("cor própria ({})", cor::nome(a)));
        }
    }
    if let Some([x, y, z]) = perfil.mesa_mm {
        let cabe = |quer: Option<bool>| {
            let vale = |f: &usize| quer.is_none_or(|q| area[*f] == q);
            let pontos = (0..area.len()).filter(vale).flat_map(|f| m.cantos(f));
            let [a, b] = pontos.fold([DVec3::INFINITY, DVec3::NEG_INFINITY], |[a, b], p| {
                let p = DVec3::from(p);
                [a.min(p), b.max(p)]
            });
            let t = b - a;
            // Pode girar em volta de Z, e não tombar.
            let deitada = (t.x <= x && t.y <= y) || (t.y <= x && t.x <= y);
            deitada && t.z <= z
        };
        if !cabe(None) && cabe(Some(true)) {
            l.push(format!(
                "a peça inteira não cabe na mesa de {x} × {y} × {z} mm"
            ));
        }
    }
    let (antes, depois) = balanco(pele, area, c, perfil);
    if antes - depois > perfil.area_contato_min_mm2 && depois < antes * 0.7 {
        l.push(format!(
            "deitada no corte, tira {:.0} mm² de balanço",
            antes - depois
        ));
    }
    if c.aparece < ESCONDIDA && !l.is_empty() {
        l.push("corte escondido".into());
    }
    Ok(l)
}

/// O material da área, se ela é quase toda de um que quase não há no resto.
fn material(pele: &Pele, material: &[u16], area: &Faces) -> Option<String> {
    if material.is_empty() {
        return None;
    }
    let mut mm2 = BTreeMap::<u16, [f64; 2]>::new();
    for (f, m) in material.iter().enumerate() {
        mm2.entry(*m).or_default()[usize::from(!area[f])] += pele.area(f as u32);
    }
    let total: f64 = mm2.values().map(|v| v[0]).sum();
    let (m, [dela, fora]) = mm2.into_iter().max_by(|a, b| a.1[0].total_cmp(&b.1[0]))?;
    let so_dela = dela > total * QUASE_TODA && fora < dela * (1.0 - QUASE_TODA);
    so_dela.then(|| format!("material próprio ({m})"))
}

/// A área em balanço do pedaço, como está e deitado na face do corte.
fn balanco(pele: &Pele, area: &Faces, c: &Corte, perfil: &Perfil) -> (f64, f64) {
    let limite = -perfil.overhang_graus.to_radians().cos();
    let (p, n) = (DVec3::from(c.ponto), DVec3::from(c.normal));
    let (mut antes, mut depois) = (0.0, 0.0);
    for f in (0..area.len() as u32).filter(|&f| area[f as usize]) {
        let (nf, mm2, q) = (pele.normal(f), pele.area(f), pele.centro(f));
        if nf.z < limite && q.z > perfil.base_tolerancia_mm {
            antes += mm2;
        }
        if nf.dot(n) < limite && (q - p).dot(n) > perfil.base_tolerancia_mm {
            depois += mm2;
        }
    }
    (antes, depois)
}
