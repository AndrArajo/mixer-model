//! O pedaço que ficou ao lado da área e parece dela: sem nome, da mesma cor ou quase todo
//! cercado por ela. O motor só avisa; quem pediu decide.

use super::{
    amostras::Achadas,
    cor::oklab,
    mapa::Mapa,
    terreno::{Area, Terreno},
};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub struct Esquecida {
    pub parte: u32,
    pub area_mm2: f64,
    pub centro: [f64; 3],
    pub mesma_cor: bool,
}

/// A parte cercada nesta medida pela área é dela, mesmo sem cor para dizer.
const CERCADA: f64 = 0.6;
/// Com a mesma cor, basta encostar nesta medida da volta.
const ENCOSTADA: f64 = 0.25;
/// A diferença de cor que mal se vê.
const MESMA_COR: f64 = 0.04;
/// Menor do que isto da área é farelo; maior, é outra coisa.
const DO_TAMANHO: [f64; 2] = [0.002, 0.3];

/// A maior parte esquecida ao lado de `area`, se há uma.
pub fn esquecida(t: &Terreno, m: &Mapa, a: &Achadas, area: &Area) -> Option<Esquecida> {
    // Quanto da volta de cada parte encosta na área, e quanto dela já está dentro.
    let mut encosta: BTreeMap<u32, f64> = BTreeMap::new();
    let mut dentro: BTreeMap<u32, f64> = BTreeMap::new();
    let mut cores: BTreeMap<u32, u32> = BTreeMap::new();
    let mut toda = 0.0;
    for (i, pele) in t.peles.iter().enumerate() {
        for f in (0..pele.faces() as u32).filter(|&f| area[i][f as usize]) {
            let c = a.rotulos[i][f as usize];
            *dentro.entry(c).or_default() += pele.area(f);
            toda += pele.area(f);
            for (g, [p, q]) in pele.lados(f).filter(|l| !area[i][l.0 as usize]) {
                let de_fora = a.rotulos[i][g as usize];
                *encosta.entry(de_fora).or_default() += pele.ponto(p).distance(pele.ponto(q));
                cores.insert(de_fora, c);
            }
        }
    }
    let cor = |c: u32| {
        let c = m.partes.get(&c)?.cor?;
        Some(oklab(c.map(|c| f32::from(c) / 255.0)))
    };
    let serve = |(&c, &mm): (&u32, &f64)| {
        let p = m.partes.get(&c)?;
        let volta = p.vizinhas.values().sum::<f64>().max(mm);
        let quanto = p.area_mm2 / toda;
        let ja_dentro = dentro.get(&c).is_some_and(|d| *d > p.area_mm2 / 2.0);
        if m.nome_de(c).is_some() || ja_dentro || !(DO_TAMANHO[0]..DO_TAMANHO[1]).contains(&quanto)
        {
            return None;
        }
        let iguais = cor(c).zip(cor(cores[&c]));
        let mesma_cor = iguais.is_some_and(|(a, b)| a.distance(b) < MESMA_COR);
        let parte = mm / volta.max(1e-9);
        (parte > CERCADA || mesma_cor && parte > ENCOSTADA).then_some(Esquecida {
            parte: c,
            area_mm2: p.area_mm2,
            centro: p.centro,
            mesma_cor,
        })
    };
    let l = encosta.iter().filter_map(serve);
    l.max_by(|a, b| a.area_mm2.total_cmp(&b.area_mm2))
}
