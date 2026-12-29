//! Superfícies que se tocam na mesma aresta. A malha está certa, mas o STL não guarda quem é
//! vizinho de quem: o fatiador junta as duas e vê uma aresta com quatro faces.

use crate::operacoes::{arrumar::sem_dobras, registro::operacao};
use crate::{
    Cena,
    contrato::{Dado, Operacao},
    grade::Grade,
    obra::{Obra, lados, par},
    onde::Onde,
};
use glam::DVec3;
use schemars::JsonSchema;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Desencostar {
    /// Quanto cada superfície recua onde elas se tocam.
    #[serde(default = "dois_milesimos")]
    #[schemars(range(min = 0.0005, max = 0.05))]
    pub mm: f64,
}

fn dois_milesimos() -> f64 {
    0.002
}

operacao! {
    Desencostar: "desencostar",
    "afasta um nada as superfícies que se tocam na mesma aresta, para o STL sair fechado",
    ["encostadas", "superfícies encostadas", "aresta com quatro faces", "stl aberto", "fatiador reclama"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 0.5;

    fn folga(&self) -> f64 {
        self.mm * 4.0
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let mut n = 0;
        for (i, area) in onde.pedacos(cena, alvo)? {
            let mut o = Obra::abrir(cena, i);
            let feitos = sem_dobras(&mut o, &area.vertices)
                + encolher(&mut o, &area.vertices, self.mm / 4.0)
                + afastar(&mut o, &area.vertices, self.mm)?;
            if feitos > 0 {
                o.fechar(cena, i);
            }
            n += feitos;
        }
        if n == 0 {
            return Err("nenhuma superfície encosta em outra nesta área".into());
        }
        Ok(())
    }
}

/// Aresta sem tamanho vira um ponto só: no STL, as duas faces dela já não teriam área.
fn encolher(o: &mut Obra, sel: &[bool], perto: f64) -> usize {
    let mut n = 0;
    loop {
        o.rodear();
        let mut para: Vec<u32> = (0..o.p.len() as u32).collect();
        // Num mesmo passo, ninguém mexe no vizinho de quem já mexeu.
        let mut usado: BTreeSet<u32> = BTreeSet::new();
        for f in 0..o.t.len() {
            if o.mortas[f] {
                continue;
            }
            for [a, b] in lados(&o.t[f]) {
                let dentro = a < b && sel[a as usize] && sel[b as usize];
                if !dentro || o.p[a as usize].distance(o.p[b as usize]) >= perto {
                    continue;
                }
                let volta = |v: u32| -> BTreeSet<u32> {
                    let l = o.em_volta(v).into_iter();
                    l.flat_map(|f| o.t[f as usize])
                        .filter(|x| *x != v)
                        .collect()
                };
                let (de_a, de_b) = (volta(a), volta(b));
                let livre = de_a.iter().chain(&de_b).all(|v| !usado.contains(v));
                // Com mais de dois vizinhos em comum, juntar faria uma aresta de quatro faces.
                if livre && de_a.intersection(&de_b).count() == 2 {
                    usado.extend(de_a.iter().chain(&de_b));
                    para[b as usize] = a;
                }
            }
        }
        let k = (0..).zip(&para).filter(|(i, p)| i != *p).count();
        if k == 0 {
            return n;
        }
        o.trocar(&para);
        n += k;
    }
}

/// Os vértices das arestas que, com os pontos juntos, teriam mais de duas faces, e quem divide
/// o lugar com cada um.
fn encostados(o: &Obra, sel: &[bool], perto: f64) -> BTreeMap<u32, Vec<u32>> {
    let g = Grade::nova(&o.p, perto);
    let mut usado = vec![false; o.p.len()];
    let vivas = || (0..o.t.len()).filter(|&f| !o.mortas[f]);
    vivas().for_each(|f| o.t[f].iter().for_each(|&v| usado[v as usize] = true));
    let mut juntos: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for v in (0..o.p.len() as u32).filter(|&v| usado[v as usize]) {
        let l = g.perto(o.p[v as usize], perto);
        let mut l: Vec<u32> = l.filter(|&w| usado[w as usize]).collect();
        if l.len() > 1 {
            l.sort_unstable();
            juntos.insert(v, l);
        }
    }
    // Cada lugar vale pelo menor número dele. Um dos cantos pode ser o mesmo nas duas.
    let lugar = |v: u32| juntos.get(&v).map_or(v, |l| l[0]);
    let mut arestas: BTreeMap<[u32; 2], Vec<[u32; 2]>> = BTreeMap::new();
    for f in vivas() {
        for [a, b] in lados(&o.t[f]) {
            if juntos.contains_key(&a) || juntos.contains_key(&b) {
                let l = arestas.entry(par(lugar(a), lugar(b))).or_default();
                l.push([a, b]);
            }
        }
    }
    let ruins = arestas.into_values().filter(|l| l.len() > 2);
    let ruins: BTreeSet<u32> = ruins.flatten().flatten().collect();
    juntos.retain(|v, _| ruins.contains(v) && sel.get(*v as usize) == Some(&true));
    juntos
}

/// Cada superfície se afasta da outra, e entre elas fica um vão.
fn afastar(o: &mut Obra, sel: &[bool], mm: f64) -> Result<usize, String> {
    let quais = encostados(o, sel, mm / 4.0);
    if quais.is_empty() {
        return Ok(0);
    }
    // O meio das faces em volta de um vértice diz de que lado a superfície dele está.
    let meio = |v: u32| {
        let l = o.em_volta(v);
        let s: DVec3 = l.iter().flat_map(|&f| o.cantos(f)).sum();
        s / (l.len() as f64 * 3.0)
    };
    let toca = |f: u32| o.t[f as usize].iter().any(|v| quais.contains_key(v));
    let normais = o.normais(&toca);
    let anda = |(&v, l): (&u32, &Vec<u32>)| {
        let outros = l.iter().filter(|w| **w != v);
        let s: DVec3 = outros.map(|&w| meio(w) - meio(v)).sum();
        let n = normais[v as usize];
        (v, o.p[v as usize], if n.dot(s) < 0.0 { n } else { -n })
    };
    let anda: Vec<(u32, DVec3, DVec3)> = quais.iter().map(anda).collect();
    // Numa dobra muito fechada o recuo de um pode cair em cima do outro: mais um pouco separa.
    for vezes in [1.0, 2.0, 4.0] {
        for &(v, p, n) in &anda {
            o.p[v as usize] = p + n * mm * vezes;
        }
        o.mexida();
        if encostados(o, sel, mm / 4.0).is_empty() {
            return Ok(quais.len());
        }
    }
    let [x, y, z] = anda[0].1.to_array();
    Err(format!(
        "as superfícies continuam encostadas perto de {x:.1},{y:.1},{z:.1}. Aumente mm, ou use \
         reparar_furos"
    ))
}
