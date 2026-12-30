//! Criar volume a partir da superfície: extrudar, inserir, chanfrar, dar espessura,
//! ligar bordas, preencher e envoltória.

use crate::operacoes::{
    Direcao, Orientacao, Quem,
    apoio::Rumo,
    registro::operacao,
    selecao::{arestas_da_area, planas, sem_viradas},
};
use crate::{
    Cena, Objeto,
    contrato::{Dado, Operacao},
    obra::{Lado, Obra, lacos, par},
    onde::Onde,
    zona::Zona,
};
use glam::{DMat3, DVec3};
use schemars::JsonSchema;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Extrudar {
    /// Quantos mm para fora. Negativo afunda.
    #[schemars(range(min = -500.0, max = 500.0))]
    pub mm: f64,
    /// `junto`: a área anda inteira numa direção. `normal`: cada ponto para onde olha.
    /// `cada_face`: cada face plana sobe sozinha.
    #[serde(default)]
    pub modo: ModoDeExtrudar,
    /// Só no modo `junto`: `x`, `y`, `z`, `normal` ou três números. Sem dizer, a normal.
    pub direcao: Option<Direcao>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ModoDeExtrudar {
    #[default]
    Junto,
    Normal,
    CadaFace,
}

const DIGA: &str = "diga a área: nome, descrição ou um grupo guardado";

/// Solta a área do resto, deixando cada lado da borda com o vértice velho e o novo:
/// `(face, velho de, velho até, novo de, novo até)`.
type Solto = (u32, u32, u32, u32, u32);

fn soltar(o: &mut Obra, sel: &[bool], borda: &[Lado]) -> Vec<Solto> {
    let cortes: BTreeSet<_> = borda.iter().map(|l| par(l.de, l.ate)).collect();
    o.descosturar(&cortes, Some(sel));
    let l = borda.iter().map(|l| {
        let t = o.t[l.face as usize];
        (l.face, l.de, l.ate, t[l.k], t[(l.k + 1) % 3])
    });
    l.collect()
}

fn parede(o: &mut Obra, (f, a, b, a2, b2): Solto) {
    o.por([a, b, b2], Some(f));
    o.por([a, b2, a2], Some(f));
}

operacao! {
    Extrudar: "extrudar",
    "puxa a área para fora e cria as paredes em volta dela",
    ["extrudar", "puxar face", "levantar", "relevo", "afundar", "engrossar parte"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 500.0;

    fn folga(&self) -> f64 {
        self.mm.abs() * 2.0 + 0.01
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        if self.mm == 0.0 {
            return Err("mm precisa ser diferente de zero".into());
        }
        if self.direcao.is_some() && self.modo != ModoDeExtrudar::Junto {
            return Err("direcao só vale no modo junto".into());
        }
        if onde.e_tudo() && cena.objetos.len() > 1 && alvo.len() == cena.objetos.len() {
            return Err(DIGA.into());
        }
        for (i, area) in onde.pedacos(cena, alvo)? {
            let mut o = Obra::abrir(cena, i);
            let sel = &area.faces;
            let borda = o.borda(sel);
            if borda.is_empty() && self.modo != ModoDeExtrudar::CadaFace {
                return Err("a área é uma casca fechada inteira: não tem borda de onde puxar".into());
            }
            let faces: Vec<u32> = (0..sel.len() as u32).filter(|&f| sel[f as usize]).collect();
            let passos: Vec<DVec3>;
            if self.modo == ModoDeExtrudar::CadaFace {
                let grupo = planas(&o, sel);
                let borda = o.borda_dos(&|f| sel.get(f as usize).filter(|s| **s).map(|_| grupo[f as usize]));
                let mut normais: HashMap<u32, DVec3> = HashMap::new();
                for &f in &faces {
                    *normais.entry(grupo[f as usize]).or_default() += o.vetor(f);
                }
                normais.values_mut().for_each(|n| *n = n.normalize_or_zero());
                let fundo = fundos(&o, sel, &borda, &faces);
                let soltos = soltar(&mut o, sel, &borda);
                soltos.into_iter().for_each(|s| parede(&mut o, s));
                tampar_fundos(&mut o, fundo, &borda);
                let mut l = vec![DVec3::ZERO; o.p.len()];
                for &f in &faces {
                    let n = normais[&grupo[f as usize]];
                    o.t[f as usize].iter().for_each(|&v| l[v as usize] = n * self.mm);
                }
                passos = l;
            } else {
                let fundo = fundos(&o, sel, &borda, &faces);
                let soltos = soltar(&mut o, sel, &borda);
                soltos.into_iter().for_each(|s| parede(&mut o, s));
                tampar_fundos(&mut o, fundo, &borda);
                let mut anda = vec![false; o.p.len()];
                for &f in &faces {
                    o.t[f as usize].iter().for_each(|&v| anda[v as usize] = true);
                }
                if self.modo == ModoDeExtrudar::Normal {
                    let n = o.normais(&|f| sel.get(f as usize) == Some(&true));
                    passos = n.into_iter().map(|n| n * self.mm).collect();
                } else {
                    let d = match &self.direcao {
                        None | Some(Direcao::Nome(Rumo::Normal)) => {
                            let n: DVec3 = faces.iter().map(|&f| o.vetor(f)).sum();
                            n.try_normalize().ok_or("a área olha para todos os lados: diga a direcao")?
                        }
                        Some(d) => {
                            let q = Quem::todos();
                            let base = Orientacao::Global.base(&q, cena, &[i])?;
                            d.achar(base, &q, cena, &[i])?
                        }
                    };
                    let anda = anda.iter().map(|&a| if a { d * self.mm } else { DVec3::ZERO });
                    passos = anda.collect();
                }
            }
            for (p, d) in o.p.iter_mut().zip(passos) {
                *p += d;
            }
            o.fechar(cena, i);
        }
        Ok(())
    }
}

/// Põe as faces de baixo, viradas para o outro lado. Na borda elas dividem o vértice com
/// a parede; no meio, têm o delas.
fn tampar_fundos(o: &mut Obra, l: Vec<(u32, [u32; 3])>, borda: &[Lado]) {
    let mut meu: HashMap<u32, u32> = borda
        .iter()
        .flat_map(|l| [(l.de, l.de), (l.ate, l.ate)])
        .collect();
    for (f, t) in l {
        let [a, b, c] = t.map(|v| *meu.entry(v).or_insert_with(|| o.copia(v)));
        o.por([a, c, b], Some(f));
    }
}

/// Superfície solta, sem vizinho nenhum em volta, ganha o fundo que falta: extrudar uma
/// chapa dá uma caixa, e não uma caixa sem fundo. Onde as faces sobem separadas e dividem
/// um lado, as paredes já fecham umas com as outras.
fn fundos(o: &Obra, sel: &[bool], borda: &[Lado], faces: &[u32]) -> Vec<(u32, [u32; 3])> {
    let viz = o.vizinhanca();
    let mut pedaco = vec![u32::MAX; sel.len()];
    let mut preso = Vec::new();
    for &f in faces {
        if pedaco[f as usize] != u32::MAX {
            continue;
        }
        let n = preso.len() as u32;
        preso.push(false);
        let mut pilha = vec![f];
        pedaco[f as usize] = n;
        while let Some(f) = pilha.pop() {
            for g in viz.faces_vizinhas(f) {
                if !sel[g as usize] {
                    preso[n as usize] = true;
                } else if pedaco[g as usize] == u32::MAX {
                    pedaco[g as usize] = n;
                    pilha.push(g);
                }
            }
        }
    }
    let mut com_borda: BTreeSet<u32> = borda.iter().map(|l| pedaco[l.face as usize]).collect();
    for l in borda {
        let a = viz.arestas_da_face(l.face)[l.k];
        if viz.faces_da_aresta(a).len() > 1 {
            com_borda.remove(&pedaco[l.face as usize]);
        }
    }
    let vale = |f: &&u32| {
        let n = pedaco[**f as usize];
        !preso[n as usize] && com_borda.contains(&n)
    };
    let l = faces.iter().filter(vale);
    l.map(|&f| (f, o.t[f as usize])).collect()
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InserirFace {
    /// Largura da moldura que fica em volta, em mm.
    #[schemars(range(min = 0.001, max = 200.0))]
    pub mm: f64,
    /// Quanto o miolo sobe, em mm. Negativo afunda.
    #[serde(default)]
    #[schemars(range(min = -200.0, max = 200.0))]
    pub altura_mm: f64,
    /// Uma moldura para cada face plana, e não uma em volta da área toda.
    #[serde(default)]
    pub cada_face: bool,
}

operacao! {
    InserirFace: "inserir_face",
    "faz uma face menor dentro da área, com uma moldura em volta",
    ["inserir face", "moldura", "recuar borda", "rebaixo", "inset"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 200.0;

    fn folga(&self) -> f64 {
        self.altura_mm.abs() * 2.0 + 0.01
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        if onde.e_tudo() && !self.cada_face {
            return Err(DIGA.into());
        }
        for (i, area) in onde.pedacos(cena, alvo)? {
            let mut o = Obra::abrir(cena, i);
            let sel = &area.faces;
            let borda = if self.cada_face {
                let grupo = planas(&o, sel);
                o.borda_dos(&|f| sel.get(f as usize).filter(|s| **s).map(|_| grupo[f as usize]))
            } else {
                o.borda(sel)
            };
            if borda.is_empty() {
                return Err("a área é uma casca fechada inteira: não tem borda para recuar".into());
            }
            let faces: Vec<u32> = (0..sel.len() as u32).filter(|&f| sel[f as usize]).collect();
            let antes: Vec<DVec3> = faces.iter().map(|&f| o.normal(f)).collect();
            // Para dentro da área, no plano da face de cada lado.
            let dentro = borda.iter().map(|l| {
                let lado = o.p[l.ate as usize] - o.p[l.de as usize];
                o.normal(l.face).cross(lado).normalize_or_zero()
            });
            let dentro: Vec<DVec3> = dentro.collect();
            let olham: Vec<DVec3> = borda.iter().map(|l| o.normal(l.face)).collect();
            let soltos = soltar(&mut o, sel, &borda);
            let moldura = o.t.len();
            soltos.iter().for_each(|&s| parede(&mut o, s));
            let mut lados: BTreeMap<u32, Vec<DVec3>> = BTreeMap::new();
            for (&(.., a, b), d) in soltos.iter().zip(dentro) {
                lados.entry(a).or_default().push(d);
                lados.entry(b).or_default().push(d);
            }
            let sobe = o.normais(&|f| sel.get(f as usize) == Some(&true));
            for (v, l) in lados {
                o.p[v as usize] += encontro(&l, self.mm)
                    .ok_or("a borda da área volta sobre si mesma: não dá para recuar")?;
            }
            // Quem virou do avesso passou do meio da área. A moldura tem duas faces por lado.
            let virou = |(f, n): (u32, DVec3)| o.normal(f).dot(n) < 0.5;
            let na_moldura = (moldura as u32..).zip(olham.iter().flat_map(|n| [*n, *n]));
            if faces.iter().copied().zip(antes).any(virou) || na_moldura.into_iter().any(virou) {
                return Err(format!(
                    "{} mm é mais do que cabe nesta área: as bordas se cruzariam",
                    self.mm
                ));
            }
            let miolo: BTreeSet<u32> = faces.iter().flat_map(|&f| o.t[f as usize]).collect();
            for v in miolo {
                o.p[v as usize] += sobe[v as usize] * self.altura_mm;
            }
            o.fechar(cena, i);
        }
        Ok(())
    }
}

/// O passo que se afasta `mm` de todos os lados ao mesmo tempo. `None` quando dois lados
/// são opostos.
fn encontro(d: &[DVec3], mm: f64) -> Option<DVec3> {
    let mut m = DMat3::ZERO;
    let mut b = DVec3::ZERO;
    for d in d {
        m += DMat3::from_cols(*d * d.x, *d * d.y, *d * d.z);
        b += *d * mm;
    }
    // O menor passo que serve: um tantinho em todos os eixos evita a divisão por zero.
    let folga = DMat3::from_diagonal(DVec3::splat(1e-10));
    let p = (m + folga).inverse() * b;
    (p.is_finite()
        && p.length() < mm.abs() * 20.0
        && d.iter()
            .all(|d| (d.dot(p) - mm).abs() < mm.abs() * 0.3 + 1e-9))
    .then_some(p)
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Chanfrar {
    /// Quantos mm o corte entra em cada face.
    #[schemars(range(min = 0.001, max = 100.0))]
    pub mm: f64,
    /// Sem um grupo de arestas, corta as que fazem mais do que tantos graus.
    #[serde(default = "trinta")]
    #[schemars(range(min = 1.0, max = 179.0))]
    pub angulo_graus: f64,
}

fn trinta() -> f64 {
    30.0
}

operacao! {
    Chanfrar: "chanfrar",
    "corta as quinas em bisel",
    ["chanfrar", "chanfro", "quina", "bisel", "quebrar canto", "arredondar canto"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 100.0;

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let mut fez = 0;
        for (i, area) in onde.pedacos(cena, alvo)? {
            let mut o = Obra::abrir(cena, i);
            let arestas = arestas_da_area(&o, &area, self.angulo_graus);
            if arestas.is_empty() {
                continue;
            }
            fez += arestas.len();
            chanfrar(&mut o, &arestas, self.mm)?;
            o.fechar(cena, i);
        }
        if fez == 0 {
            return Err(format!(
                "não há aresta com mais de {} graus na área",
                self.angulo_graus
            ));
        }
        Ok(())
    }
}

const TORTA: &str = "há aresta aberta, com três faces ou com faces viradas na área: use limpar, \
                     preencher ou normais antes de chanfrar";

/// A volta de faces em torno de `v`, começando na face que tem a aresta `v`-`para` do
/// lado esquerdo.
fn volta(o: &Obra, faces: &[u32], v: u32, para: u32) -> Option<Vec<(u32, u32, u32)>> {
    // Cada face em torno de v vira (face, vértice seguinte, vértice anterior).
    let l = faces.iter().map(|&f| {
        let t = o.t[f as usize];
        let k = t.iter().position(|&x| x == v).unwrap_or(0);
        (f, t[(k + 1) % 3], t[(k + 2) % 3])
    });
    let segue: BTreeMap<u32, (u32, u32, u32)> = l.map(|x| (x.1, x)).collect();
    let mut saida = vec![*segue.get(&para)?];
    while saida.len() < segue.len() {
        saida.push(*segue.get(&saida[saida.len() - 1].2)?);
    }
    (saida[saida.len() - 1].2 == para).then_some(saida)
}

fn chanfrar(o: &mut Obra, arestas: &BTreeSet<[u32; 2]>, mm: f64) -> Result<(), String> {
    let viz = o.vizinhanca();
    let velhas = o.t.len();
    let normais: Vec<DVec3> = (0..velhas as u32).map(|f| o.normal(f)).collect();
    // Vértice novo de cada canto de face em volta dos vértices que têm chanfro.
    let mut canto: HashMap<(u32, u32), u32> = HashMap::new();
    let mut pontas: Vec<[u32; 3]> = Vec::new();
    let vertices: BTreeSet<u32> = arestas.iter().flatten().copied().collect();
    for &v in &vertices {
        let para = arestas
            .iter()
            .find(|e| e.contains(&v))
            .map_or(0, |e| e[0] + e[1] - v);
        let roda = volta(o, viz.faces_do_vertice(v), v, para).ok_or(TORTA)?;
        let marcada = |x: u32| arestas.contains(&par(v, x));
        let aqui = o.p[v as usize];
        let rumo = |x: u32| (o.p[x as usize] - aqui).normalize_or_zero();
        // Para dentro da face, a partir da aresta que sai de v para x.
        let entra = |f: u32, x: u32, esquerda: bool| {
            let d = normais[f as usize].cross(rumo(x));
            if esquerda { d } else { -d }
        };
        // Cada fatia vai de uma aresta marcada até a próxima.
        let mut fatias: Vec<Vec<(u32, u32, u32)>> = Vec::new();
        for x in &roda {
            if marcada(x.1) || fatias.is_empty() {
                fatias.push(vec![]);
            }
            fatias.last_mut().expect("acabou de entrar").push(*x);
        }
        if let [so] = &fatias[..] {
            // Ponta do chanfro: o vértice vira dois, um em cada quina vizinha.
            let quina = |x: &(u32, u32, u32), y: &(u32, u32, u32)| {
                normais[x.0 as usize].dot(normais[y.0 as usize]) < 0.9998
            };
            let quinas: Vec<usize> = (1..so.len())
                .filter(|&k| quina(&so[k - 1], &so[k]))
                .collect();
            let (e, d) = (
                entra(so[0].0, para, true),
                entra(so[so.len() - 1].0, para, false),
            );
            let na = |k: usize, d: DVec3| {
                let r = rumo(so[k].1);
                let s = r.dot(d);
                if s > 0.05 { r * (mm / s) } else { d * mm }
            };
            let (k, a, b) = match quinas[..] {
                [p, .., u] => (p, na(p, e), na(u, d)),
                _ => (so.len().div_ceil(2), e * mm, d * mm),
            };
            let a = o.novo(aqui + a, &[(v, 1.0)]);
            let b = o.novo(aqui + b, &[(v, 1.0)]);
            for (j, x) in so.iter().enumerate() {
                canto.insert((x.0, v), if j < k { a } else { b });
            }
            if k < so.len() {
                pontas.push([b, a, so[k].1]);
            }
            continue;
        }
        let mut passos = Vec::new();
        for l in &fatias {
            let (p, u) = (l[0], l[l.len() - 1]);
            let d = [entra(p.0, p.1, true), entra(u.0, u.2, false)];
            let passo = encontro(&d, mm)
                .ok_or("há quina fechada demais para este chanfro: diminua mm ou a área")?;
            passos.push(passo);
        }
        for (l, passo) in fatias.iter().zip(passos) {
            let n = o.novo(aqui + passo, &[(v, 1.0)]);
            l.iter().for_each(|x| {
                canto.insert((x.0, v), n);
            });
        }
    }
    // Os quadros das arestas e, onde três ou mais se encontram, a tampinha.
    let mut novas = Vec::new();
    let mut segue: BTreeMap<u32, Vec<[u32; 2]>> = BTreeMap::new();
    for &[a, b] in arestas {
        let vira = |f: &&u32| {
            let t = o.t[**f as usize];
            (0..3).any(|k| t[k] == a && t[(k + 1) % 3] == b)
        };
        let l = viz
            .faces_do_vertice(a)
            .iter()
            .filter(|f| o.t[**f as usize].contains(&b));
        let (de, ate): (Vec<&u32>, Vec<&u32>) = l.partition(vira);
        let (&[&f], &[&g]) = (&de[..], &ate[..]) else {
            return Err(TORTA.into());
        };
        let [af, bf, ag, bg] = [(f, a), (f, b), (g, a), (g, b)].map(|c| canto[&c]);
        // Quando os dois cantos de um lado se cruzam, o chanfro passou do meio da face.
        let p = |v: u32| o.p[v as usize];
        let anda = p(b) - p(a);
        if (p(bf) - p(af)).dot(anda) <= 0.0 || (p(bg) - p(ag)).dot(anda) <= 0.0 {
            return Err(format!(
                "um chanfro de {mm} mm não cabe nesta aresta: diminua mm"
            ));
        }
        novas.push((f, vec![af, ag, bg, bf]));
        segue.entry(a).or_default().push([ag, af]);
        segue.entry(b).or_default().push([bf, bg]);
    }
    for (&v, l) in &segue {
        for l in lacos(l.iter().copied()) {
            novas.push((viz.faces_do_vertice(v)[0], l));
        }
    }
    let mexidas: BTreeSet<u32> = vertices
        .iter()
        .flat_map(|&v| viz.faces_do_vertice(v))
        .copied()
        .collect();
    let falta = "o chanfro não fecha em algum canto: diminua mm ou a área";
    for (f, l) in novas {
        // Num canto reto, os pontos do quadro podem cair em linha: aí não há o que tampar.
        if l.len() == 4 {
            o.por([l[0], l[1], l[2]], Some(f));
            o.por([l[0], l[2], l[3]], Some(f));
        } else {
            o.poligono(&l, &[], Some(f)).ok_or(falta)?;
        }
    }
    for t in pontas {
        o.por(t, Some(mexidas.first().copied().unwrap_or(0)));
    }
    for &f in &mexidas {
        let t = o.t[f as usize].map(|v| canto.get(&(f, v)).copied().unwrap_or(v));
        let nova = o.por(t, Some(f));
        o.matar(f);
        sem_viradas(o, &[nova], &[normais[f as usize]], mm)?;
    }
    Ok(())
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DarEspessura {
    /// Espessura da parede, em mm.
    #[schemars(range(min = 0.05, max = 100.0))]
    pub mm: f64,
    /// Para que lado da superfície a parede cresce.
    #[serde(default)]
    pub para: ParaOnde,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ParaOnde {
    #[default]
    Dentro,
    Fora,
    Meio,
}

operacao! {
    DarEspessura: "dar_espessura",
    "faz da superfície uma parede com a espessura pedida",
    ["espessura", "parede", "casca", "engrossar chapa", "solidificar", "ocar"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 100.0;

    fn folga(&self) -> f64 {
        self.mm * 3.0
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        for (i, area) in onde.pedacos(cena, alvo)? {
            if area.faces.contains(&false) {
                return Err("dar_espessura vale para a peça inteira: separe a área antes".into());
            }
            let mut o = Obra::abrir(cena, i);
            let borda = o.borda(&area.faces);
            let nt = o.t.len() as u32;
            // As direções diferentes das faces em volta de cada vértice.
            let mut em_volta: Vec<Vec<DVec3>> = vec![vec![]; o.p.len()];
            for f in 0..nt {
                let n = o.normal(f);
                for v in o.t[f as usize] {
                    let l = &mut em_volta[v as usize];
                    if n != DVec3::ZERO && !l.iter().any(|m| m.dot(n) > 0.9999) {
                        l.push(n);
                    }
                }
            }
            let (fora, dentro) = match self.para {
                ParaOnde::Dentro => (0.0, self.mm),
                ParaOnde::Fora => (self.mm, 0.0),
                ParaOnde::Meio => (self.mm / 2.0, self.mm / 2.0),
            };
            let normais = o.normais(&|_| true);
            let nv = o.p.len();
            let passo = |v: usize| {
                let n = normais[v];
                let l = &em_volta[v];
                // Longe o bastante de cada face, sem disparar numa quina muito fina.
                encontro(l, 1.0).filter(|p| p.length() < 4.0).unwrap_or(n)
            };
            let passos: Vec<DVec3> = (0..nv).map(passo).collect();
            let copias: Vec<u32> = (0..nv as u32).map(|v| o.copia(v)).collect();
            for f in 0..nt {
                let [a, b, c] = o.t[f as usize];
                o.por([a, c, b].map(|v| copias[v as usize]), Some(f));
            }
            for l in borda {
                let [a2, b2] = [l.de, l.ate].map(|v| copias[v as usize]);
                parede(&mut o, (l.face, l.ate, l.de, b2, a2));
            }
            for (v, d) in passos.into_iter().enumerate() {
                o.p[v] += d * fora;
                o.p[copias[v] as usize] -= d * dentro;
            }
            o.fechar(cena, i);
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LigarBordas {}

operacao! {
    LigarBordas: "ligar_bordas",
    "liga duas bordas abertas com uma faixa de triângulos",
    ["ligar bordas", "ponte", "emendar", "unir furos", "conectar"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 500.0;

    fn folga(&self) -> f64 {
        500.0
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        for (i, area) in onde.pedacos(cena, alvo)? {
            let mut o = Obra::abrir(cena, i);
            let l: Vec<_> = o.furos().into_iter().filter(|l| l.iter().any(|&v| area.vertices[v as usize])).collect();
            let [a, b] = &l[..] else {
                return Err(format!(
                    "ligar_bordas precisa de duas bordas abertas na área, e há {}",
                    l.len()
                ));
            };
            ziper(&mut o, a, b);
            o.fechar(cena, i);
        }
        Ok(())
    }
}

/// Fecha o vão entre dois laços que andam no sentido que falta tampar.
pub(in crate::operacoes) fn ziper(o: &mut Obra, a: &[u32], b: &[u32]) {
    let p = |v: u32| o.p[v as usize];
    // Os dois lados andam juntos: o segundo vai ao contrário.
    let b: Vec<u32> = b.iter().rev().copied().collect();
    let (n, m) = (a.len(), b.len());
    // O começo que deixa a soma das pontes mais curta.
    let soma = |g: usize| -> f64 {
        let l = (0..n).map(|i| p(a[i]).distance_squared(p(b[(g + i * m / n) % m])));
        l.sum()
    };
    let g = (0..m)
        .min_by(|&x, &y| soma(x).total_cmp(&soma(y)))
        .unwrap_or(0);
    let (mut i, mut j) = (0, 0);
    let mut faces = Vec::new();
    while i < n || j < m {
        let (ai, an) = (a[i % n], a[(i + 1) % n]);
        let (bj, bn) = (b[(g + j) % m], b[(g + j + 1) % m]);
        let anda_a = if i == n {
            false
        } else if j == m {
            true
        } else {
            p(an).distance(p(bj)) <= p(ai).distance(p(bn))
        };
        if anda_a {
            faces.push([ai, an, bj]);
            i += 1;
        } else {
            faces.push([ai, bn, bj]);
            j += 1;
        }
    }
    let modelo =
        (0..o.t.len() as u32).find(|&f| !o.mortas[f as usize] && o.t[f as usize].contains(&a[0]));
    for t in faces {
        o.por(t, modelo);
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Preencher {}

operacao! {
    Preencher: "preencher",
    "tampa as bordas abertas da área com triângulos, sem criar vértices",
    ["preencher", "tampar", "fechar face", "tampa"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 500.0;

    fn folga(&self) -> f64 {
        500.0
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let mut fez = 0;
        for (i, area) in onde.pedacos(cena, alvo)? {
            let mut o = Obra::abrir(cena, i);
            for l in o.furos() {
                if l.iter().all(|&v| area.vertices[v as usize]) {
                    tampar(&mut o, &l)?;
                    fez += 1;
                }
            }
            o.fechar(cena, i);
        }
        if fez == 0 {
            return Err("não há borda aberta inteira dentro da área".into());
        }
        Ok(())
    }
}

/// Tampa um laço com triângulos, com a pintura de quem está em volta.
pub(in crate::operacoes) fn tampar(o: &mut Obra, l: &[u32]) -> Result<(), String> {
    let modelo =
        (0..o.t.len() as u32).find(|&f| !o.mortas[f as usize] && o.t[f as usize].contains(&l[0]));
    o.poligono(l, &[], modelo).ok_or_else(|| {
        let p = o.p[l[0] as usize];
        format!(
            "a borda perto de {:.1},{:.1},{:.1} é torta demais para uma tampa: use \
             preencher_buracos",
            p.x, p.y, p.z
        )
    })
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Envoltoria {
    /// Nome da peça nova. Sem ele, "Envoltória".
    pub nome: Option<String>,
    /// Trocar a peça por ela, em vez de criar outra.
    #[serde(default)]
    pub no_lugar: bool,
}

operacao! {
    Envoltoria: "envoltoria",
    "faz a menor forma sem reentrâncias que cobre a peça ou a área",
    ["envoltória", "casco convexo", "embrulhar", "cobrir"],
    altera [Dado::Pecas, Dado::Forma, Dado::Triangulos, Dado::Cor], exige [], ate 1000.0;

    const JA_DIZ_ONDE: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn folga(&self) -> f64 {
        1000.0
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let l = onde.pedacos(cena, alvo)?;
        if self.no_lugar && (l.len() > 1 || l[0].1.faces.contains(&false)) {
            return Err("no_lugar troca uma peça inteira: diga em objeto qual, sem área".into());
        }
        let mut pontos = Vec::new();
        for (i, area) in &l {
            let o = Obra::abrir(cena, *i);
            pontos.extend(o.p.iter().zip(&area.vertices).filter(|x| *x.1).map(|x| *x.0));
        }
        let mut malha = envolver(&pontos)?;
        if self.no_lugar {
            let i = l[0].0;
            malha.material = vec![0; malha.triangulos.len()];
            if let Some(&m) = cena.objetos[i].malha.material.first() {
                malha.material.fill(m);
            } else {
                malha.material.clear();
            }
            let mut o = Obra::de(&malha);
            o.mexida();
            o.fechar(cena, i);
            return Ok(());
        }
        if let Some(m) = cena.neutro() {
            malha.material = vec![m; malha.triangulos.len()];
        }
        let nome = cena.nome_livre(self.nome.as_deref().unwrap_or("Envoltória"));
        cena.objetos.push(Objeto::novo(nome, malha));
        Ok(())
    }
}

/// O casco convexo dos pontos.
fn envolver(pontos: &[DVec3]) -> Result<crate::Malha, String> {
    let l: Vec<_> = pontos
        .iter()
        .map(|p| p.as_vec3().to_array().into())
        .collect();
    let (p, t) = parry3d::transformation::try_convex_hull(&l)
        .map_err(|_| "os pontos estão todos no mesmo plano: não há volume para cobrir")?;
    let m = crate::Malha {
        posicoes: p.iter().map(|p| [p.x, p.y, p.z]).collect(),
        triangulos: t,
        ..crate::Malha::default()
    };
    if m.medir().volume <= 1e-9 {
        return Err("os pontos estão todos no mesmo plano: não há volume para cobrir".into());
    }
    Ok(m)
}
