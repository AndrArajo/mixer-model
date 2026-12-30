//! Consertar onde a malha está quebrada: arestas ruins, furos difíceis, tampas ásperas e
//! faces que se atravessam.

use crate::operacoes::{
    alisar::Laplaciano,
    arrumar::{refinar, remendar, sem_repetir_aresta},
    entrada::{faces, uma},
    registro::operacao,
};
use crate::{
    Arvore, Cena, Malha,
    alisamento::{crescer, harmonico, passadas},
    arquivos::npz::Tabelas,
    contrato::{Dado, Operacao},
    cruzar::{pares, recuar},
    defeitos::{Grupos, cruzamentos},
    obra::{Obra, em_f32, lados, par},
    onde::Onde,
    pintura::{devolver, repintar},
    regiao::Forma,
    zona::Zona,
};
use glam::DVec3;
use schemars::JsonSchema;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    path::Path,
};

#[derive(Clone, Debug, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Bola {
    /// O meio da esfera, em mm.
    pub centro: [f64; 3],
    /// O raio dela, em mm.
    #[schemars(range(min = 0.01, max = 500.0))]
    pub raio: f64,
}

impl Bola {
    pub(in crate::operacoes) fn tem(&self, p: DVec3) -> bool {
        p.distance(self.centro.into()) <= self.raio
    }
}

/// A caixa que pega todas as esferas, ou a própria esfera se for uma só.
pub(in crate::operacoes) fn zona_das(l: &[Bola], folga: f64) -> Option<Zona> {
    match l {
        [] => None,
        [b] => Some(Zona::Forma(Forma::Esfera {
            centro: b.centro,
            raio: b.raio + folga,
        })),
        _ => {
            let canto = |sinal: f64, f: fn(f64, f64) -> f64, vazio: f64| {
                [0, 1, 2].map(|k| {
                    let l = l.iter().map(|b| b.centro[k] + sinal * (b.raio + folga));
                    l.fold(vazio, f)
                })
            };
            Some(Zona::Forma(Forma::Caixa {
                min: canto(-1.0, f64::min, f64::INFINITY),
                max: canto(1.0, f64::max, f64::NEG_INFINITY),
            }))
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RepararFuros {
    /// Quantas voltas de triângulos saem em volta de cada aresta ruim antes de tampar.
    #[serde(default = "um")]
    #[schemars(range(min = 1, max = 10))]
    pub aneis: u32,
    /// Só nestas esferas. Sem elas, na área do pedido.
    #[serde(default)]
    #[schemars(length(max = 1000))]
    pub zonas: Vec<Bola>,
    /// Furo com mais do que isto em volta não é tampado: pode ser uma abertura de verdade.
    #[serde(default = "sessenta")]
    #[schemars(range(min = 0.01, max = 5000.0))]
    pub max_perimetro_mm: f64,
}

fn um() -> u32 {
    1
}

fn sessenta() -> f64 {
    60.0
}

operacao! {
    RepararFuros: "reparar_furos",
    "refaz a malha onde ela está quebrada: furo, aresta com três faces e face virada",
    ["reparar", "consertar", "furo", "aresta ruim", "não fecha", "malha quebrada"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 20.0;

    fn zona(&self) -> Option<Zona> {
        zona_das(&self.zonas, 0.0)
    }

    fn folga(&self) -> f64 {
        2.0
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let mut havia = 0;
        for (i, p) in onde.pedacos(cena, alvo)? {
            let mut o = Obra::abrir(cena, i);
            let velhos = p.vertices.len();
            let dentro = |o: &Obra, v: u32| {
                let na_area = p.vertices.get(v as usize).copied().unwrap_or(true);
                let na_zona = self.zonas.is_empty() || self.zonas.iter().any(|z| z.tem(o.p[v as usize]));
                (v as usize >= velhos || na_area) && na_zona
            };
            let nome = &cena.objetos[i].nome;
            havia += self.reparar(&mut o, &dentro).map_err(|e| format!("{nome}: {e}"))?;
            o.fechar(cena, i);
        }
        if havia == 0 && !self.zonas.is_empty() {
            return Err("não há furo nem aresta ruim nestas zonas".into());
        }
        Ok(())
    }
}

/// Faces soltas com menos do que isto, sobradas do que saiu, vão junto.
const SOBRA: usize = 12;

impl RepararFuros {
    /// Devolve quantas arestas ruins havia.
    fn reparar(&self, o: &mut Obra, dentro: &dyn Fn(&Obra, u32) -> bool) -> Result<usize, String> {
        let achar = |o: &Obra| -> Vec<[u32; 2]> {
            let mut l = o.arestas_ruins();
            l.retain(|e| e.iter().all(|&v| dentro(o, v)));
            l
        };
        let antes = o.clone();
        let mut ruins = achar(o);
        let havia = ruins.len();
        // Se o remendo não coube, a volta seguinte tira um anel a mais em volta dele.
        const VOLTAS: u32 = 8;
        for volta in 0..=VOLTAS {
            if ruins.is_empty() {
                // Fechou. Se a tampa entrou na superfície do lado, ela é refeita mais larga.
                let l = atravessam(&antes, o);
                if l.is_empty() {
                    devolver(o, &antes);
                    return Ok(havia);
                }
                if volta == VOLTAS {
                    sem_atravessar(&antes, o, "a tampa")?;
                }
                ruins = l.iter().flat_map(|&f| lados(&o.t[f as usize])).collect();
            }
            if volta == VOLTAS {
                break;
            }
            self.grandes(o, &ruins)?;
            let viz = o.vizinhanca();
            let mut sai: BTreeSet<u32> = ruins.iter().flatten().copied().collect();
            sai = crescer(o, &viz, &sai, self.aneis - 1 + volta / 2);
            let tiradas: BTreeSet<u32> = sai
                .iter()
                .flat_map(|&v| viz.faces_do_vertice(v))
                .copied()
                .collect();
            if tiradas.len() == o.mortas.iter().filter(|m| !**m).count() {
                return Err(
                    "a peça inteira está quebrada: não sobra onde prender o remendo".into(),
                );
            }
            tiradas.iter().for_each(|&f| o.matar(f));
            sem_sobras(o, &tiradas);
            let tocados: HashSet<u32> = tiradas.iter().flat_map(|&f| o.t[f as usize]).collect();
            for l in o.furos() {
                if l.iter().any(|v| tocados.contains(v)) {
                    remendar(o, &l, tamanho(o, &l), 1);
                }
            }
            ruins = achar(o);
        }
        Err(format!(
            "sobraram {} arestas ruins de {havia}: aumente aneis ou use remendar_local em cada lugar",
            ruins.len()
        ))
    }

    /// Recusa a abertura grande demais para ser defeito.
    fn grandes(&self, o: &Obra, ruins: &[[u32; 2]]) -> Result<(), String> {
        let ruins: HashSet<[u32; 2]> = ruins.iter().copied().collect();
        for l in o.furos() {
            let n = l.len();
            let e = |k: usize| par(l[k], l[(k + 1) % n]);
            let mm: f64 = (0..n)
                .map(|k| o.p[l[k] as usize].distance(o.p[l[(k + 1) % n] as usize]))
                .sum();
            if mm > self.max_perimetro_mm && (0..n).any(|k| ruins.contains(&e(k))) {
                let p = o.p[l[0] as usize];
                return Err(format!(
                    "há uma abertura de {mm:.0} mm em volta, perto de {:.1}, {:.1}, {:.1}, e o \
                     limite é {} mm. Se ela é defeito, aumente max_perimetro_mm",
                    p.x, p.y, p.z, self.max_perimetro_mm
                ));
            }
        }
        Ok(())
    }
}

/// O lado médio dos triângulos na borda do furo.
fn tamanho(o: &Obra, l: &[u32]) -> f64 {
    let n = l.len();
    let mm = (0..n).map(|k| o.p[l[k] as usize].distance(o.p[l[(k + 1) % n] as usize]));
    mm.sum::<f64>() / n as f64
}

/// Tira os pedacinhos que ficaram soltos no meio do que saiu.
fn sem_sobras(o: &mut Obra, tiradas: &BTreeSet<u32>) {
    let mexidos: HashSet<u32> = tiradas.iter().flat_map(|&f| o.t[f as usize]).collect();
    // Pedaço é o que se liga por aresta: por um vértice só, ele balança.
    let mut g = Grupos::novo(o.t.len());
    let mut dono: HashMap<[u32; 2], u32> = HashMap::new();
    let vivas: Vec<u32> = (0..o.t.len() as u32)
        .filter(|&f| !o.mortas[f as usize])
        .collect();
    for &f in &vivas {
        for e in lados(&o.t[f as usize]) {
            if let Some(h) = dono.insert(e, f) {
                g.unir(f, h);
            }
        }
    }
    let mut l: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    vivas
        .iter()
        .for_each(|&f| l.entry(g.raiz(f)).or_default().push(f));
    for l in l.into_values().filter(|l| l.len() < SOBRA) {
        let toca = |f: &u32| o.t[*f as usize].iter().any(|v| mexidos.contains(v));
        if l.iter().any(toca) {
            l.iter().for_each(|&f| o.matar(f));
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RefinarTampa {
    /// `.npz` com `tri_v`: os três cantos de cada face da tampa. Sem ele, vale a área.
    pub arquivo: Option<String>,
    /// Lado dos triângulos da tampa nova.
    #[serde(default = "dois_decimos")]
    #[schemars(range(min = 0.02, max = 10.0))]
    pub aresta_mm: f64,
    /// Quantas vezes, no máximo, um triângulo é partido ao meio.
    #[serde(default = "oito")]
    #[schemars(range(min = 1, max = 12))]
    pub niveis_max: u32,
    /// Voltas de vértices em volta da tampa que se ajeitam junto.
    #[serde(default = "dois")]
    #[schemars(range(min = 0, max = 10))]
    pub aneis: u32,
    /// 1 estica, 2 segue a inclinação de quem está em volta, 3 segue a curva.
    #[serde(default = "dois")]
    #[schemars(range(min = 1, max = 3))]
    pub ordem: u32,
    /// Como os vizinhos pesam: todos igual ou pela forma dos triângulos.
    #[serde(default)]
    pub laplaciano: Laplaciano,
    /// Quanto cada vértice é puxado para onde estava. Pouco já segura muito.
    #[serde(default = "de_leve")]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub reg: f64,
    /// Passadas de alisamento no fim.
    #[serde(default = "dez")]
    #[schemars(range(min = 0, max = 200))]
    pub taubin: u32,
    /// Até quantos mm um canto do arquivo pode estar do vértice da peça.
    #[serde(default = "dois_milesimos")]
    #[schemars(range(min = 0.00001, max = 0.1))]
    pub tol_mm: f64,
}

pub(in crate::operacoes) fn dois_decimos() -> f64 {
    0.2
}

fn oito() -> u32 {
    8
}

pub(in crate::operacoes) fn dois() -> u32 {
    2
}

pub(in crate::operacoes) fn de_leve() -> f64 {
    1e-9
}

pub(in crate::operacoes) fn dez() -> u32 {
    10
}

fn dois_milesimos() -> f64 {
    0.002
}

/// Alisa os vértices `miolo` por inteiro e os `aneis` em volta deles cada vez menos.
pub(in crate::operacoes) fn assentar(
    o: &mut Obra,
    miolo: &BTreeSet<u32>,
    aneis: u32,
    (ordem, peso, reg): (u32, Laplaciano, f64),
    taubin: u32,
) -> Result<(), String> {
    let viz = o.vizinhanca();
    let presos = crate::alisamento::presos(&viz, o.p.len());
    let mut pesos: BTreeMap<u32, f64> = BTreeMap::new();
    let mut livres = miolo.clone();
    pesos.extend(livres.iter().map(|&v| (v, 1.0)));
    for k in 1..=aneis {
        livres = crescer(o, &viz, &livres, 1);
        let w = 1.0 - f64::from(k) / f64::from(aneis + 1);
        livres.iter().for_each(|&v| {
            pesos.entry(v).or_insert(w);
        });
    }
    livres.retain(|&v| !presos[v as usize]);
    let antes = o.p.clone();
    harmonico(o, &viz, &livres, ordem, peso.peso(), reg)?;
    for &v in &livres {
        let v = v as usize;
        o.p[v] = antes[v].lerp(o.p[v], pesos[&(v as u32)]);
    }
    passadas(o, &viz, &pesos, taubin, 0.5, true);
    recuar(o, &antes);
    Ok(())
}

/// As faces novas que atravessam alguma outra, se são mais do que as que já atravessavam no
/// que saiu.
fn atravessam(antes: &Obra, o: &Obra) -> Vec<u32> {
    let n = antes.t.len();
    let saiu = (0..n)
        .filter(|&f| o.mortas[f] && !antes.mortas[f])
        .map(|f| f as u32);
    let nasceu = (n..o.t.len()).filter(|&f| !o.mortas[f]).map(|f| f as u32);
    let l = pares(o, &nasceu.collect());
    if l.len() <= pares(antes, &saiu.collect()).len() {
        return vec![];
    }
    let l: BTreeSet<u32> = l
        .into_iter()
        .flatten()
        .filter(|&f| f as usize >= n)
        .collect();
    l.into_iter().collect()
}

fn sem_atravessar(antes: &Obra, o: &Obra, que: &str) -> Result<(), String> {
    match atravessam(antes, o).len() {
        0 => Ok(()),
        n => Err(format!(
            "{que} atravessaria a superfície em volta, com {n} faces. Mude o centro ou o raio, \
             ou use limpar_intersecoes antes"
        )),
    }
}

operacao! {
    RefinarTampa: "refinar_tampa",
    "troca uma tampa de triângulos grandes por uma fina que segue a curva de quem está em volta",
    ["tampa", "tampa lisa", "refinar", "remendo aparece", "facetado"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 20.0;

    fn folga(&self) -> f64 {
        5.0
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let i = uma(alvo)?;
        let mut o = Obra::abrir(cena, i);
        let mut tampa: Vec<u32> = match &self.arquivo {
            Some(a) => achar_faces(&o, Path::new(a), self.tol_mm)?,
            None if onde.dita() => {
                let p = onde.pedacos(cena, alvo)?.remove(0).1;
                (0..o.t.len() as u32).filter(|&f| p.faces[f as usize]).collect()
            }
            None => return Err("diga as faces da tampa: arquivo, ou uma área com nome".into()),
        };
        let mut sel = vec![false; o.t.len()];
        tampa.iter().for_each(|&f| sel[f as usize] = true);
        let borda: HashSet<[u32; 2]> = o.borda(&sel).iter().map(|l| par(l.de, l.ate)).collect();
        if borda.is_empty() {
            return Err("isto é uma casca inteira, e não uma tampa: não há onde prender".into());
        }
        let velhos = o.p.len() as u32;
        let da_borda: HashSet<u32> = borda.iter().flatten().copied().collect();
        refinar(&mut o, &mut tampa, &borda, self.aresta_mm * 1.5, self.niveis_max);
        let miolo = tampa.iter().flat_map(|&f| o.t[f as usize]);
        let miolo: BTreeSet<u32> = miolo.filter(|v| *v >= velhos || !da_borda.contains(v)).collect();
        if miolo.is_empty() {
            return Err(format!("a tampa já tem lados de até {} mm: diminua aresta_mm", self.aresta_mm));
        }
        assentar(&mut o, &miolo, self.aneis, (self.ordem, self.laplaciano, self.reg), self.taubin)?;
        o.fechar(cena, i);
        Ok(())
    }
}

/// As faces da peça com os mesmos cantos das do arquivo.
fn achar_faces(o: &Obra, arquivo: &Path, tol: f64) -> Result<Vec<u32>, String> {
    let t = Tabelas::ler(arquivo)?;
    let l = t.uma(&["tri_v"])?;
    if l.numeros.is_empty() || !l.numeros.len().is_multiple_of(9) {
        return Err("tri_v precisa ter três cantos por face".into());
    }
    let m = o.malha();
    let a = Arvore::nova(&m);
    let quer = l.numeros.as_chunks::<3>().0.as_chunks::<3>().0;
    let mut faces = BTreeSet::new();
    let mut faltam = 0;
    for t in quer {
        let c = t.map(DVec3::from);
        let folga = DVec3::splat(tol);
        let (min, max) = (
            c[0].min(c[1]).min(c[2]) - folga,
            c[0].max(c[1]).max(c[2]) + folga,
        );
        let igual = |f: &u32| {
            let d = o.cantos(*f);
            !o.mortas[*f as usize] && c.iter().all(|p| d.iter().any(|q| p.distance(*q) <= tol))
        };
        match a.na_caixa(min, max).find(igual) {
            Some(f) => {
                faces.insert(f);
            }
            None => faltam += 1,
        }
    }
    if faltam > 0 {
        return Err(format!(
            "{faltam} de {} faces do arquivo não estão nesta malha: ele é de outra versão",
            quer.len()
        ));
    }
    Ok(faces.into_iter().collect())
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CosturarNpz {
    /// `.npz` com `f` (faces novas: número do vértice que já existe, ou -1, -2... para o
    /// primeiro, o segundo... de `v_novos`), `v_novos` e, se for o caso, `apagar_faces_v`
    /// (os três vértices de cada face que sai).
    pub arquivo: String,
}

operacao! {
    CosturarNpz: "costurar_npz",
    "prende na peça uma tampa calculada fora, vértice com vértice, sem deixar borda",
    ["costurar", "tampa", "npz", "remendo calculado"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 50.0;

    fn folga(&self) -> f64 {
        50.0
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let i = uma(alvo)?;
        let t = Tabelas::ler(Path::new(&self.arquivo))?;
        let antes = Obra::abrir(cena, i);
        let mut o = antes.clone();
        let velhos = o.p.len();
        if t.tem("apagar_faces_v") {
            let quais: HashSet<[u32; 3]> = (faces(&t, &["apagar_faces_v"], velhos)?.into_iter())
                .map(|mut t| { t.sort_unstable(); t })
                .collect();
            let igual = |f: &u32| {
                let mut t = o.t[*f as usize];
                t.sort_unstable();
                quais.contains(&t)
            };
            let l: Vec<u32> = (0..o.t.len() as u32).filter(igual).collect();
            if l.len() < quais.len() {
                return Err(format!(
                    "{} de {} faces a apagar não existem: o arquivo é de outra versão",
                    quais.len() - l.len(), quais.len()
                ));
            }
            l.into_iter().for_each(|f| o.matar(f));
        }
        let novos = if t.tem("v_novos") { t.pontos(&["v_novos"])? } else { vec![] };
        let f = t.uma(&["f"])?;
        if f.forma.last() != Some(&3) || f.numeros.is_empty() {
            return Err("f precisa ter triângulos, três por linha".into());
        }
        let n = novos.len();
        let mut feitos: Vec<u32> = Vec::with_capacity(n);
        novos.iter().for_each(|&p| feitos.push(o.novo(p, &[])));
        let qual = |x: f64| -> Result<u32, String> {
            let k = if x >= 0.0 { x } else { -x - 1.0 };
            let ate = if x >= 0.0 { velhos } else { n };
            if k.fract() != 0.0 || k >= ate as f64 {
                return Err(format!("f usa o vértice {x}, que não existe"));
            }
            Ok(if x >= 0.0 { k as u32 } else { feitos[k as usize] })
        };
        let mut postas = Vec::new();
        for t in f.numeros.as_chunks::<3>().0 {
            let t = [qual(t[0])?, qual(t[1])?, qual(t[2])?];
            postas.push(o.por(t, None));
        }
        repintar(&mut o, &antes, &feitos, &postas);
        let ja: HashSet<[u32; 2]> = antes.arestas_ruins().into_iter().collect();
        let da_tampa: HashSet<[u32; 2]> = postas.iter().flat_map(|&f| lados(&o.t[f as usize])).collect();
        let l = o.arestas_ruins().into_iter();
        let ficou = l.filter(|e| da_tampa.contains(e) || !ja.contains(e)).count();
        if ficou > 0 {
            return Err(format!(
                "a costura deixaria {ficou} arestas ruins: a tampa não casa com a borda"
            ));
        }
        o.fechar(cena, i);
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemendarLocal {
    /// O meio da parte estragada, em mm.
    pub centro: [f64; 3],
    /// Só sai a face que está inteira dentro deste raio.
    #[serde(default = "seis_decimos")]
    #[schemars(range(min = 0.05, max = 50.0))]
    pub raio_mm: f64,
    /// 1 estica, 2 segue a inclinação de quem está em volta, 3 segue a curva.
    #[serde(default = "dois")]
    #[schemars(range(min = 1, max = 3))]
    pub k_fair: u32,
    /// Lado dos triângulos novos, em vezes o dos que estão na borda.
    #[serde(default = "um_e_tres")]
    #[schemars(range(min = 0.3, max = 10.0))]
    pub refinar: f64,
    /// Voltas de vértices em volta do remendo que se ajeitam junto.
    #[serde(default = "um")]
    #[schemars(range(min = 0, max = 10))]
    pub aneis: u32,
    /// Pedaço solto dentro da esfera, até tantos triângulos, sai junto.
    #[serde(default = "dois_mil")]
    #[schemars(range(min = 0, max = 1_000_000))]
    pub ilha_max: u32,
}

fn seis_decimos() -> f64 {
    0.6
}

fn um_e_tres() -> f64 {
    1.3
}

fn dois_mil() -> u32 {
    2000
}

operacao! {
    RemendarLocal: "remendar_local",
    "tira a superfície estragada dentro de uma esfera e põe no lugar um remendo liso",
    ["remendar", "remendo", "consertar aqui", "estragado", "rombo"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 20.0;

    const JA_DIZ_ONDE: bool = true;

    fn zona(&self) -> Option<Zona> {
        zona_das(&[Bola { centro: self.centro, raio: self.raio_mm }], self.raio_mm * 0.5)
    }

    fn folga(&self) -> f64 {
        self.raio_mm
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let bola = Bola { centro: self.centro, raio: self.raio_mm };
        let toca = |i: &usize| {
            let o = Obra::abrir(cena, *i);
            (0..o.t.len() as u32).any(|f| o.cantos(f).iter().all(|p| bola.tem(*p)))
        };
        let l: Vec<usize> = alvo.iter().copied().filter(toca).collect();
        let &[i] = &l[..] else {
            return Err(if l.is_empty() {
                "nenhum triângulo cabe nesta esfera: confira o centro ou aumente raio_mm".into()
            } else {
                "a esfera pega mais de uma peça: diga qual em objeto".to_owned()
            });
        };
        let mut o = Obra::abrir(cena, i);
        let antes = o.clone();
        let vivas = o.t.len();
        let sai: BTreeSet<u32> = (0..o.t.len() as u32)
            .filter(|&f| o.cantos(f).iter().all(|p| bola.tem(*p)))
            .collect();
        if sai.len() == vivas {
            return Err("a esfera pega a peça inteira: não sobra onde prender o remendo".into());
        }
        let eram: HashSet<[u32; 2]> = o.arestas_ruins().into_iter().collect();
        sai.iter().for_each(|&f| o.matar(f));
        self.ilhas(&mut o, &bola);
        sem_sobras(&mut o, &sai);
        let tocados: HashSet<u32> = sai.iter().flat_map(|&f| o.t[f as usize]).collect();
        let mut miolo = BTreeSet::new();
        for l in o.furos() {
            if !l.iter().any(|v| tocados.contains(v)) {
                continue;
            }
            let (v, f) = (o.p.len() as u32, o.t.len() as u32);
            let lado = tamanho(&o, &l) * self.refinar;
            remendar(&mut o, &l, lado, 0);
            let mut novas: Vec<u32> = (f..o.t.len() as u32).filter(|&f| !o.mortas[f as usize]).collect();
            let borda: HashSet<[u32; 2]> = (0..l.len()).map(|k| par(l[k], l[(k + 1) % l.len()])).collect();
            refinar(&mut o, &mut novas, &borda, lado * 1.5, 12);
            sem_repetir_aresta(&mut o, &mut novas, &borda);
            miolo.extend(v..o.p.len() as u32);
        }
        let sobrou = o.arestas_ruins().into_iter().filter(|e| !eram.contains(e)).count();
        if sobrou > 0 {
            return Err(format!(
                "o remendo deixaria {sobrou} arestas ruins: mude o centro ou o raio, para a borda \
                 ficar em malha boa"
            ));
        }
        assentar(&mut o, &miolo, self.aneis, (self.k_fair, Laplaciano::Uniforme, 0.0), 0)?;
        sem_atravessar(&antes, &o, "o remendo")?;
        devolver(&mut o, &antes);
        o.fechar(cena, i);
        Ok(())
    }
}

impl RemendarLocal {
    /// Tira os pedaços soltos que estão inteiros na esfera.
    fn ilhas(&self, o: &mut Obra, bola: &Bola) {
        let mut g = Grupos::novo(o.p.len());
        let vivas: Vec<u32> = (0..o.t.len() as u32)
            .filter(|&f| !o.mortas[f as usize])
            .collect();
        for &f in &vivas {
            let t = o.t[f as usize];
            g.unir(t[0], t[1]);
            g.unir(t[1], t[2]);
        }
        let mut l: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        vivas
            .iter()
            .for_each(|&f| l.entry(g.raiz(o.t[f as usize][0])).or_default().push(f));
        for l in l
            .into_values()
            .filter(|l| l.len() <= self.ilha_max as usize)
        {
            if l.iter().all(|&f| o.cantos(f).iter().all(|p| bola.tem(*p))) {
                l.iter().for_each(|&f| o.matar(f));
            }
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LimparIntersecoes {
    /// O meio do lugar onde as faces se cruzam, em mm.
    pub centro: [f64; 3],
    /// Até onde, em volta dele, a malha pode andar.
    #[serde(default = "dez_mm")]
    #[schemars(range(min = 0.1, max = 100.0))]
    pub raio_mm: f64,
    /// Quantas vezes tenta desfazer, antes de recusar.
    #[serde(default = "vinte")]
    #[schemars(range(min = 1, max = 200))]
    pub rodadas: u32,
    /// Voltas de vértices em volta das faces que se cruzam que também se ajeitam.
    #[serde(default = "tres")]
    #[schemars(range(min = 0, max = 10))]
    pub aneis: u32,
    /// Passadas de alisamento em cada rodada.
    #[serde(default = "quatro")]
    #[schemars(range(min = 1, max = 50))]
    pub passos: u32,
}

fn dez_mm() -> f64 {
    10.0
}

fn vinte() -> u32 {
    20
}

fn tres() -> u32 {
    3
}

fn quatro() -> u32 {
    4
}

/// Os vértices das faces que se cruzam dentro da esfera, e quantos cruzamentos há.
pub(in crate::operacoes) fn cruzados(o: &Obra, bola: &Bola) -> (BTreeSet<u32>, usize) {
    // Só as faces de perto, com os vértices de sempre: procurar na figura toda demora.
    let longe = |p: DVec3| p.distance(bola.centro.into()) > bola.raio * 1.5;
    let l = o.t.iter().zip(&o.mortas).filter(|x| !x.1).map(|x| *x.0);
    let m = Malha {
        posicoes: o.p.iter().map(|p| em_f32(*p)).collect(),
        triangulos: l
            .filter(|t| t.iter().any(|&v| !longe(o.p[v as usize])))
            .collect(),
        ..Malha::default()
    };
    if m.triangulos.is_empty() {
        return (BTreeSet::new(), 0);
    }
    let mut l = cruzamentos(&Arvore::nova(&m));
    let perto = |f: &u32| {
        m.triangulos[*f as usize]
            .iter()
            .any(|&v| bola.tem(o.p[v as usize]))
    };
    l.retain(|x| x.iter().any(perto));
    (
        l.iter()
            .flatten()
            .flat_map(|&f| m.triangulos[f as usize])
            .collect(),
        l.len(),
    )
}

operacao! {
    LimparIntersecoes: "limpar_intersecoes",
    "desfaz dobras: alisa só as faces que se atravessam, até nenhuma se cruzar",
    ["interseção", "faces se cruzam", "dobra", "atravessa", "desdobrar"],
    altera [Dado::Forma], exige [], ate 10.0;

    const JA_DIZ_ONDE: bool = true;

    fn zona(&self) -> Option<Zona> {
        zona_das(&[Bola { centro: self.centro, raio: self.raio_mm }], 1.0)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let bola = Bola { centro: self.centro, raio: self.raio_mm };
        let (mut havia, mut sobrou) = (0, 0);
        for &i in alvo {
            let mut o = Obra::abrir(cena, i);
            let (mut quem, mut n) = cruzados(&o, &bola);
            if n == 0 {
                continue;
            }
            havia += n;
            let viz = o.vizinhanca();
            let mut todos = BTreeSet::new();
            for _ in 0..self.rodadas {
                // Quem já se cruzou continua na conta: senão a dobra volta para outro lado.
                todos.append(&mut quem);
                let l = crescer(&o, &viz, &todos, self.aneis);
                let pesos = l.into_iter().filter(|&v| bola.tem(o.p[v as usize])).map(|v| (v, 1.0)).collect();
                passadas(&mut o, &viz, &pesos, self.passos, 0.5, false);
                (quem, n) = cruzados(&o, &bola);
                if n == 0 {
                    break;
                }
            }
            sobrou += n;
            o.fechar(cena, i);
        }
        if havia == 0 {
            return Err("nenhuma face se cruza nesta esfera".into());
        }
        if sobrou > 0 {
            return Err(format!(
                "ainda há {sobrou} cruzamentos de {havia}: são duas superfícies que se atravessam, \
                 e não uma dobra. Use remendar_local ou remesh_voxel"
            ));
        }
        Ok(())
    }
}
