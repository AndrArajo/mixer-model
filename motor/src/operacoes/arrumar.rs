//! Arrumar a malha: juntar vértices, colapsar, dissolver, apagar, normais, sobras e
//! furos.

use super::{corte::virar, registro::operacao, selecao::vizinhas, volume::tampar};
use crate::{
    Arvore, Cena, SEM_ARESTA,
    contrato::{Dado, Operacao},
    defeitos::Grupos,
    grade::Grade,
    obra::{Obra, lados, par},
    onde::Onde,
};
use glam::DVec3;
use schemars::JsonSchema;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// Junta os vértices de `sel` a até `mm` um do outro. Fica sempre o primeiro. Devolve
/// quantos saíram.
fn unir(o: &mut Obra, sel: &[bool], mm: f64) -> usize {
    let quais: Vec<u32> = (0..sel.len() as u32).filter(|&v| sel[v as usize]).collect();
    let p: Vec<DVec3> = quais.iter().map(|&v| o.p[v as usize]).collect();
    let g = Grade::nova(&p, mm);
    let mut para: Vec<u32> = (0..o.p.len() as u32).collect();
    let mut dono = vec![false; quais.len()];
    let mut n = 0;
    for i in 0..quais.len() {
        let perto = g.perto(p[i], mm).filter(|&k| dono[k as usize]).min();
        match perto {
            Some(k) => {
                para[quais[i] as usize] = quais[k as usize];
                n += 1;
            }
            None => dono[i] = true,
        }
    }
    o.trocar(&para);
    sem_dobras(o, sel);
    n
}

/// Tira as folhas dobradas: devolve quantas faces saíram.
pub(super) fn sem_dobras(o: &mut Obra, sel: &[bool]) -> usize {
    let antes = o.mortas.iter().filter(|m| **m).count();
    // Duas faces iguais, uma em cima da outra, viram uma; viradas ao contrário, nenhuma.
    let mut vistas: BTreeMap<[u32; 3], u32> = BTreeMap::new();
    for f in 0..o.t.len() as u32 {
        if o.mortas[f as usize] {
            continue;
        }
        let mut t = o.t[f as usize];
        // Faces iguais longe da área já eram assim: não são deste pedido.
        if !t.iter().any(|&v| sel.get(v as usize) == Some(&true)) {
            continue;
        }
        t.sort_unstable();
        let Some(g) = vistas.insert(t, f) else {
            continue;
        };
        o.matar(f);
        if o.vetor(f).dot(o.vetor(g)) < 0.0 {
            o.matar(g);
            vistas.remove(&t);
        } else {
            vistas.insert(t, g);
        }
    }
    o.mortas.iter().filter(|m| **m).count() - antes
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UnirPorDistancia {
    /// Junta os vértices a até tantos mm um do outro.
    #[serde(default = "milesimo")]
    #[schemars(range(min = 0.00001, max = 5.0))]
    pub mm: f64,
}

fn milesimo() -> f64 {
    0.001
}

operacao! {
    UnirPorDistancia: "unir_por_distancia",
    "junta vértices que estão quase no mesmo lugar",
    ["unir vértices", "soldar", "mesclar", "duplicados", "costura"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 5.0;

    fn folga(&self) -> f64 {
        self.mm
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let mut n = 0;
        for (i, area) in onde.pedacos(cena, alvo)? {
            let mut o = Obra::abrir(cena, i);
            n += unir(&mut o, &area.vertices, self.mm);
            o.fechar(cena, i);
        }
        if n == 0 {
            return Err(format!("não há vértices a menos de {} mm um do outro", self.mm));
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Limpar {
    /// Junta os vértices a até tantos mm um do outro.
    #[serde(default = "cinco_milesimos")]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub mesclar_mm: f64,
    /// Tira vértices sem face.
    #[serde(default = "sim")]
    pub remover_soltos: bool,
    /// Vira para fora as faces que estão do avesso.
    #[serde(default)]
    pub recalcular_normais: bool,
    /// Desfaz triângulos sem área.
    #[serde(default = "sim")]
    pub dissolver_degenerados: bool,
}

fn cinco_milesimos() -> f64 {
    0.005
}

fn sim() -> bool {
    true
}

operacao! {
    Limpar: "limpar",
    "junta vértices repetidos, tira sobras soltas e desfaz triângulos sem área",
    ["limpar", "arrumar malha", "sujeira", "vértices soltos", "degenerados"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 1.0;

    fn folga(&self) -> f64 {
        self.mesclar_mm
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        for (i, area) in onde.pedacos(cena, alvo)? {
            let mut o = Obra::abrir(cena, i);
            if self.mesclar_mm > 0.0 {
                unir(&mut o, &area.vertices, self.mesclar_mm);
            }
            if self.remover_soltos {
                o.sem_soltos();
            }
            if self.dissolver_degenerados {
                sem_agulhas(&mut o, &area.vertices);
            }
            if self.recalcular_normais {
                if area.faces.contains(&false) {
                    return Err("recalcular_normais vale para a peça inteira: diga a zona tudo".into());
                }
                consertar_normais(&mut o);
            }
            o.fechar(cena, i);
        }
        Ok(())
    }
}

/// Triângulo sem área mas com três cantos: a aresta comprida dele vira, e ele some.
fn sem_agulhas(o: &mut Obra, vertices: &[bool]) {
    o.rodear();
    for f in 0..o.t.len() as u32 {
        let t = o.t[f as usize];
        if o.mortas[f as usize] || !t.iter().all(|&v| vertices.get(v as usize) == Some(&true)) {
            continue;
        }
        let l = |k: usize| o.p[t[k] as usize].distance(o.p[t[(k + 1) % 3] as usize]);
        let k = (0..3).max_by(|&a, &b| l(a).total_cmp(&l(b))).unwrap_or(0);
        if o.vetor(f).length() > l(k) * 1e-6 {
            continue;
        }
        // Quem não dá para virar fica: uma face sem área é melhor que um furo.
        let _ = virar_agulha(o, f, t[k], t[(k + 1) % 3]);
    }
}

fn virar_agulha(o: &mut Obra, f: u32, a: u32, b: u32) -> Result<(), String> {
    let c = o.t[f as usize]
        .into_iter()
        .find(|&v| v != a && v != b)
        .ok_or("")?;
    let l: Vec<u32> = o
        .em_volta(a)
        .into_iter()
        .filter(|&g| o.t[g as usize].contains(&b))
        .collect();
    let g = *l.iter().find(|&&g| g != f).ok_or("")?;
    if l.len() != 2 {
        return Err(String::new());
    }
    // O vizinho ganha o vértice que estava em cima da aresta dele.
    let t = o.t[g as usize];
    let k = (0..3)
        .find(|&k| par(t[k], t[(k + 1) % 3]) == par(a, b))
        .ok_or("")?;
    let (p, q, r) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
    if o.em_volta(c).iter().any(|&h| o.t[h as usize].contains(&r)) {
        return virar(o, a, b);
    }
    o.por([p, c, r], Some(g));
    o.por([c, q, r], Some(g));
    o.matar(f);
    o.matar(g);
    Ok(())
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Colapsar {}

operacao! {
    Colapsar: "colapsar",
    "encolhe cada pedaço escolhido, arestas ou faces, até virar um ponto só",
    ["colapsar", "juntar num ponto", "fechar aresta"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 20.0;

    fn folga(&self) -> f64 {
        20.0
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        if onde.e_tudo() {
            return Err("diga o que colapsar: uma área pequena ou um grupo de arestas".into());
        }
        for (i, area) in onde.pedacos(cena, alvo)? {
            let mut o = Obra::abrir(cena, i);
            let da_area = |f: usize| area.faces[f].then(|| lados(&o.t[f]));
            let l: Vec<[u32; 2]> = if area.arestas.is_empty() {
                (0..o.t.len()).filter_map(da_area).flatten().collect()
            } else {
                area.arestas.clone()
            };
            let mut g = Grupos::novo(o.p.len());
            l.iter().for_each(|&[a, b]| g.unir(a, b));
            let para: Vec<u32> = (0..o.p.len() as u32).map(|v| g.raiz(v)).collect();
            let mut soma: BTreeMap<u32, (DVec3, f64)> = BTreeMap::new();
            for v in l.iter().flatten().collect::<BTreeSet<_>>() {
                let s = soma.entry(para[*v as usize]).or_default();
                *s = (s.0 + o.p[*v as usize], s.1 + 1.0);
            }
            o.trocar(&para);
            for (v, (p, n)) in &soma {
                o.p[*v as usize] = *p / *n;
            }
            sem_repetidas(&mut o, &soma.into_keys().collect());
            o.fechar(cena, i);
        }
        Ok(())
    }
}

/// Faces com os mesmos três cantos, uma virada para a outra, somem as duas. Só vale para
/// as que tocam em `mexidos`: longe dali elas já eram assim.
fn sem_repetidas(o: &mut Obra, mexidos: &BTreeSet<u32>) {
    let mut vistas: BTreeMap<[u32; 3], u32> = BTreeMap::new();
    for f in 0..o.t.len() as u32 {
        let mut t = o.t[f as usize];
        t.sort_unstable();
        if o.mortas[f as usize] || !t.iter().any(|v| mexidos.contains(v)) {
            continue;
        }
        if let Some(g) = vistas.remove(&t) {
            o.matar(f);
            o.matar(g);
        } else {
            vistas.insert(t, f);
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Dissolver {
    /// Tira os vértices em que a superfície dobra menos do que tantos graus.
    #[serde(default = "cinco")]
    #[schemars(range(min = 0.01, max = 60.0))]
    pub angulo_graus: f64,
}

fn cinco() -> f64 {
    5.0
}

operacao! {
    Dissolver: "dissolver",
    "tira vértices que não fazem falta para a forma, sem abrir furo",
    ["dissolver", "simplificar plano", "menos triângulos", "limpar plano"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 5.0;

    fn folga(&self) -> f64 {
        5.0
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let mut n = 0;
        for (i, area) in onde.pedacos(cena, alvo)? {
            let mut o = Obra::abrir(cena, i);
            n += dissolver(&mut o, &area.vertices, self.angulo_graus);
            o.fechar(cena, i);
        }
        if n == 0 {
            return Err(format!(
                "não há vértice sobrando com menos de {} graus de dobra",
                self.angulo_graus
            ));
        }
        Ok(())
    }
}

/// Leva cada vértice à toa até um vizinho, enquanto a superfície não mudar mais do que
/// o ângulo. Devolve quantos saíram.
fn dissolver(o: &mut Obra, vertices: &[bool], graus: f64) -> usize {
    o.rodear();
    // As faces de agora são comparadas com as que havia, e não com a última troca.
    let mut era: Vec<DVec3> = (0..o.t.len() as u32).map(|f| o.normal(f)).collect();
    let limite = graus.to_radians().cos();
    let mut quantos = 0;
    loop {
        let mut n = 0;
        for v in (0..vertices.len() as u32).filter(|&v| vertices[v as usize]) {
            let faces = o.em_volta(v);
            let mut anel: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
            for &f in &faces {
                for w in o.t[f as usize].into_iter().filter(|&w| w != v) {
                    anel.entry(w).or_default().push(f);
                }
            }
            // Vértice de borda ou de aresta com três faces fica.
            if faces.is_empty() || anel.values().any(|l| l.len() != 2) || anel.len() != faces.len()
            {
                continue;
            }
            let quinas: Vec<u32> = anel
                .iter()
                .filter(|(_, l)| o.normal(l[0]).dot(o.normal(l[1])) < limite)
                .map(|x| *x.0)
                .collect();
            let para: Vec<u32> = match quinas[..] {
                [] => anel.keys().copied().collect(),
                [a, b] => {
                    let r = |x: u32| (o.p[x as usize] - o.p[v as usize]).normalize_or_zero();
                    if r(a).dot(r(b)) > -limite {
                        continue;
                    }
                    vec![a, b]
                }
                _ => continue,
            };
            let serve = |u: &u32| -> Option<(f64, u32)> {
                let (mut pior, mut torto) = (1.0_f64, 0.0_f64);
                // Só os dois vizinhos em comum podem ligar v e u: outro faria a malha dobrar.
                let volta: HashSet<u32> = o
                    .em_volta(*u)
                    .iter()
                    .flat_map(|&f| o.t[f as usize])
                    .collect();
                if anel.keys().filter(|w| volta.contains(w) && *w != u).count() != 2 {
                    return None;
                }
                for &f in faces.iter().filter(|&&f| !o.t[f as usize].contains(u)) {
                    let t = o.t[f as usize].map(|w| o.p[if w == v { *u } else { w } as usize]);
                    let n = (t[1] - t[0]).cross(t[2] - t[0]);
                    let maior = (0..3).map(|k| t[k].distance_squared(t[(k + 1) % 3]));
                    let maior = maior.fold(0.0, f64::max);
                    if n.length() < maior * 1e-6 {
                        return None;
                    }
                    pior = pior.min(n.normalize().dot(era[f as usize]));
                    torto = torto.max(maior / n.length());
                }
                (pior >= limite).then_some((torto, *u))
            };
            let melhor = para.iter().filter_map(serve);
            let Some((_, u)) = melhor.min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))) else {
                continue;
            };
            for f in faces {
                let t = o.t[f as usize];
                if !t.contains(&u) {
                    let nova = o.por(t.map(|w| if w == v { u } else { w }), Some(f));
                    era.resize(nova as usize, DVec3::ZERO);
                    era.push(era[f as usize]);
                }
                o.matar(f);
            }
            n += 1;
        }
        quantos += n;
        if n == 0 {
            return quantos;
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Apagar {
    /// `faces`: só as da área. `vertices`: também toda face que encosta nela.
    #[serde(default)]
    pub o_que: OQue,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OQue {
    #[default]
    Faces,
    Vertices,
}

operacao! {
    Apagar: "apagar",
    "apaga a área e deixa a malha aberta ali",
    ["apagar", "deletar", "tirar área", "remover faces", "abrir furo"],
    altera [Dado::Forma, Dado::Triangulos, Dado::Abertura], exige [], ate 1000.0;

    fn folga(&self) -> f64 {
        1000.0
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        if onde.e_tudo() {
            return Err("diga a área a apagar. Para tirar a peça inteira, use apagar_peca".into());
        }
        let mut n = 0;
        for (i, area) in onde.pedacos(cena, alvo)? {
            let mut o = Obra::abrir(cena, i);
            for f in 0..o.t.len() {
                let encosta = || o.t[f].iter().any(|&v| area.vertices[v as usize]);
                if area.faces[f] || (self.o_que == OQue::Vertices && encosta()) {
                    o.mortas[f] = true;
                    n += 1;
                }
            }
            if o.mortas.iter().all(|m| *m) {
                return Err("isso apagaria a peça inteira: use apagar_peca".into());
            }
            o.fechar(cena, i);
        }
        if n == 0 {
            return Err("a área não tem nenhuma face inteira: use o_que: vertices".into());
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Normais {
    /// `consertar` põe todas para fora; `inverter` vira as da área.
    #[serde(default)]
    pub acao: AcaoNasNormais,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AcaoNasNormais {
    #[default]
    Consertar,
    Inverter,
}

operacao! {
    Normais: "normais",
    "conserta ou inverte para onde as faces olham",
    ["normais", "do avesso", "virar faces", "faces invertidas", "face preta"],
    altera [Dado::Triangulos], exige [], ate 0.01;

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let mut n = 0;
        for (i, area) in onde.pedacos(cena, alvo)? {
            let mut o = Obra::abrir(cena, i);
            if self.acao == AcaoNasNormais::Consertar {
                if area.faces.contains(&false) {
                    return Err("consertar vale para a peça inteira: diga a zona tudo".into());
                }
                n += consertar_normais(&mut o);
            } else {
                for f in (0..o.t.len()).filter(|&f| area.faces[f]) {
                    virar_face(&mut o, f);
                    n += 1;
                }
            }
            o.fechar(cena, i);
        }
        if n == 0 {
            return Err("todas as faces já olham para fora".into());
        }
        Ok(())
    }
}

fn virar_face(o: &mut Obra, f: usize) {
    o.t[f].swap(1, 2);
    if let Some(uv) = o.uv.get_mut(f) {
        uv.swap(1, 2);
    }
}

/// Deixa cada casca com um lado só e virada para fora; a que está dentro de outra é um
/// vão, e olha para dentro. Devolve quantas faces virou.
fn consertar_normais(o: &mut Obra) -> usize {
    let viz = o.vizinhanca();
    let mut casca = vec![u32::MAX; o.t.len()];
    let mut virada = vec![false; o.t.len()];
    let mut cascas: Vec<Vec<u32>> = Vec::new();
    for inicio in 0..o.t.len() as u32 {
        if o.mortas[inicio as usize] || casca[inicio as usize] != u32::MAX {
            continue;
        }
        let n = cascas.len() as u32;
        casca[inicio as usize] = n;
        let mut l = vec![inicio];
        let mut i = 0;
        while let Some(&f) = l.get(i) {
            i += 1;
            for (k, a) in viz.arestas_da_face(f).into_iter().enumerate() {
                if a == SEM_ARESTA || viz.faces_da_aresta(a).len() != 2 {
                    continue;
                }
                let t = o.t[f as usize];
                let (p, q) = (t[k], t[(k + 1) % 3]);
                for &g in viz.faces_da_aresta(a).iter().filter(|&&g| g != f) {
                    if casca[g as usize] != u32::MAX {
                        continue;
                    }
                    let u = o.t[g as usize];
                    let mesmo = (0..3).any(|k| u[k] == p && u[(k + 1) % 3] == q);
                    virada[g as usize] = virada[f as usize] != mesmo;
                    casca[g as usize] = n;
                    l.push(g);
                }
            }
        }
        cascas.push(l);
    }
    let m = o.malha();
    let arvore = Arvore::nova(&m);
    for (n, l) in cascas.iter().enumerate() {
        let sinal = |f: u32| if virada[f as usize] { -1.0 } else { 1.0 };
        let fechada = l.iter().all(|&f| vizinhas(&viz, f).count() >= 3);
        let certa = if fechada {
            let volume = l.iter().map(|&f| {
                let [a, b, c] = o.cantos(f);
                a.dot(b.cross(c)) * sinal(f)
            });
            let volume: f64 = volume.sum();
            let p = o.p[o.t[l[0] as usize][0] as usize];
            // Dentro de quantas outras cascas ela está, não importa como elas olham.
            let em_volta = (0..cascas.len()).filter(|&c| c != n);
            let em_volta = em_volta
                .filter(|&c| arvore.voltas_de(p, |f| casca[f as usize] == c as u32) % 2 != 0);
            (volume > 0.0) == (em_volta.count() % 2 == 0)
        } else {
            // Superfície aberta não tem dentro: vale o lado para onde a maior parte olha.
            l.iter()
                .map(|&f| o.vetor(f).length() * sinal(f))
                .sum::<f64>()
                >= 0.0
        };
        if !certa {
            l.iter()
                .for_each(|&f| virada[f as usize] = !virada[f as usize]);
        }
    }
    let l: Vec<usize> = (0..virada.len()).filter(|&f| virada[f]).collect();
    l.iter().for_each(|&f| virar_face(o, f));
    l.len()
}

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

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PreencherBuracos {
    /// Só furos com até tantos mm de contorno.
    #[schemars(range(min = 0.01, max = 5000.0))]
    pub max_perimetro_mm: f64,
    /// Quantas vezes alisar a tampa. Com 0 ela fica reta.
    #[serde(default = "tres")]
    #[schemars(range(min = 0, max = 50))]
    pub suavizar_iter: u32,
}

fn tres() -> u32 {
    3
}

operacao! {
    PreencherBuracos: "preencher_buracos",
    "fecha os furos da área com uma tampa que segue a superfície em volta",
    ["buraco", "furo", "tampar", "fechar malha", "aberta"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 200.0;

    fn folga(&self) -> f64 {
        self.max_perimetro_mm.min(200.0)
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let (mut fez, mut grandes) = (0, 0);
        for (i, area) in onde.pedacos(cena, alvo)? {
            let mut o = Obra::abrir(cena, i);
            for l in o.furos() {
                if !l.iter().all(|&v| area.vertices[v as usize]) {
                    continue;
                }
                let volta = l.iter().zip(l.iter().cycle().skip(1));
                let mm: f64 = volta.map(|(&a, &b)| o.p[a as usize].distance(o.p[b as usize])).sum();
                if mm > self.max_perimetro_mm {
                    grandes += 1;
                    continue;
                }
                remendar(&mut o, &l, mm / l.len() as f64, self.suavizar_iter);
                fez += 1;
            }
            o.fechar(cena, i);
        }
        if fez == 0 {
            return Err(format!(
                "não há furo com até {} mm de contorno na área; maiores, há {grandes}",
                self.max_perimetro_mm
            ));
        }
        Ok(())
    }
}

/// Fecha um furo com triângulos do tamanho dos de em volta e alisa o remendo.
pub(super) fn remendar(o: &mut Obra, l: &[u32], passo: f64, suavizar: u32) {
    let velhas = o.t.len();
    if tampar(o, l).is_err() {
        // Borda torta demais para uma tampa plana: um leque a partir do meio dela.
        let n = l.len() as f64;
        let peso: Vec<(u32, f64)> = l.iter().map(|&v| (v, 1.0 / n)).collect();
        let meio = l.iter().map(|&v| o.p[v as usize]).sum::<DVec3>() / n;
        let c = o.novo(meio, &peso);
        let modelo =
            (0..velhas as u32).find(|&f| !o.mortas[f as usize] && o.t[f as usize].contains(&l[0]));
        for k in 0..l.len() {
            o.por([l[k], l[(k + 1) % l.len()], c], modelo);
        }
    }
    let borda: HashSet<[u32; 2]> = (0..l.len())
        .map(|k| par(l[k], l[(k + 1) % l.len()]))
        .collect();
    let mut novas: Vec<u32> = (velhas as u32..o.t.len() as u32).collect();
    sem_repetir_aresta(o, &mut novas, &borda);
    if suavizar == 0 {
        return;
    }
    let fixos: HashSet<u32> = l.iter().copied().collect();
    refinar(o, &mut novas, &borda, passo * 1.5, 12);
    let mut em_volta: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    for [a, b] in novas.iter().flat_map(|&f| lados(&o.t[f as usize])) {
        em_volta.entry(a).or_default().insert(b);
        em_volta.entry(b).or_default().insert(a);
    }
    for _ in 0..suavizar * 5 {
        let l = em_volta.iter().filter(|x| !fixos.contains(x.0));
        let l: Vec<(u32, DVec3)> = l
            .map(|(&v, l)| {
                let soma: DVec3 = l.iter().map(|&w| o.p[w as usize]).sum();
                (v, soma / l.len() as f64)
            })
            .collect();
        l.into_iter().for_each(|(v, p)| o.p[v as usize] = p);
    }
}

/// A tampa pode ligar dois vértices que a peça já liga por fora dela. Um vértice no meio
/// separa as duas arestas, que senão teriam quatro faces.
pub(super) fn sem_repetir_aresta(o: &mut Obra, novas: &mut Vec<u32>, borda: &HashSet<[u32; 2]>) {
    let l = novas.iter().flat_map(|&f| lados(&o.t[f as usize]));
    let minhas: HashSet<[u32; 2]> = l.filter(|e| !borda.contains(e)).collect();
    let deles: HashSet<u32> = novas.iter().copied().collect();
    let l = (0..o.t.len() as u32).filter(|f| !o.mortas[*f as usize] && !deles.contains(f));
    let l = l.flat_map(|f| lados(&o.t[f as usize]));
    let repetidas: BTreeSet<[u32; 2]> = l.filter(|e| minhas.contains(e)).collect();
    if repetidas.is_empty() {
        return;
    }
    let meios = repetidas
        .into_iter()
        .map(|e| (e, o.entre(e[0], e[1], 0.5)))
        .collect();
    let fim = o.t.len() as u32;
    partir_estas(o, novas, &meios);
    novas.retain(|&f| !o.mortas[f as usize]);
    novas.extend(fim..o.t.len() as u32);
}

/// Corta ao meio as arestas de dentro do remendo maiores que `mm`, trocando as diagonais
/// compridas a cada volta, para ele não ficar em agulhas.
pub(super) fn refinar(
    o: &mut Obra,
    novas: &mut Vec<u32>,
    borda: &HashSet<[u32; 2]>,
    maior: f64,
    voltas: u32,
) {
    for _ in 0..voltas {
        let mut meios = BTreeMap::new();
        for &f in novas.iter() {
            for e in lados(&o.t[f as usize]) {
                let mm = o.p[e[0] as usize].distance(o.p[e[1] as usize]);
                if mm > maior && !borda.contains(&e) && !meios.contains_key(&e) {
                    let v = o.entre(e[0], e[1], 0.5);
                    meios.insert(e, v);
                }
            }
        }
        if meios.is_empty() {
            break;
        }
        let fim = o.t.len() as u32;
        partir_estas(o, novas, &meios);
        novas.retain(|&f| !o.mortas[f as usize]);
        novas.extend(fim..o.t.len() as u32);
        equilibrar(o, novas, borda);
    }
}

/// Como [`Obra::partir`], só nas faces dadas.
fn partir_estas(o: &mut Obra, faces: &[u32], meios: &BTreeMap<[u32; 2], u32>) {
    let guardadas = std::mem::replace(&mut o.mortas, vec![true; o.t.len()]);
    faces
        .iter()
        .for_each(|&f| o.mortas[f as usize] = guardadas[f as usize]);
    o.partir(meios);
    let feitas: HashSet<u32> = faces.iter().copied().collect();
    for (f, m) in guardadas.into_iter().enumerate() {
        if !feitas.contains(&(f as u32)) {
            o.mortas[f] = m;
        }
    }
}

fn equilibrar(o: &mut Obra, novas: &mut [u32], borda: &HashSet<[u32; 2]>) {
    for _ in 0..4 {
        let mut dono: BTreeMap<[u32; 2], Vec<usize>> = BTreeMap::new();
        for (k, &f) in novas.iter().enumerate() {
            lados(&o.t[f as usize])
                .iter()
                .for_each(|e| dono.entry(*e).or_default().push(k));
        }
        let ligados: HashSet<[u32; 2]> = dono.keys().copied().collect();
        let mut mexidas = HashSet::new();
        for (e, l) in dono {
            let &[i, j] = &l[..] else { continue };
            if borda.contains(&e) || mexidas.contains(&i) || mexidas.contains(&j) {
                continue;
            }
            let (f, g) = (novas[i] as usize, novas[j] as usize);
            let outro = |f: usize| o.t[f].into_iter().find(|v| !e.contains(v)).unwrap_or(e[0]);
            let (c, d) = (outro(f), outro(g));
            let mm = |a: u32, b: u32| o.p[a as usize].distance(o.p[b as usize]);
            if mm(c, d) >= mm(e[0], e[1]) || ligados.contains(&par(c, d)) {
                continue;
            }
            let t = o.t[f];
            let k = (0..3).find(|&k| t[k] == c).unwrap_or(0);
            let (a, b) = (t[(k + 1) % 3], t[(k + 2) % 3]);
            let n = o.vetor(f as u32) + o.vetor(g as u32);
            let olha = |t: [u32; 3]| {
                let [x, y, z] = t.map(|v| o.p[v as usize]);
                (y - x).cross(z - x).dot(n) > 0.0
            };
            if olha([a, d, c]) && olha([d, b, c]) {
                (o.t[f], o.t[g]) = ([a, d, c], [d, b, c]);
                mexidas.extend([i, j]);
            }
        }
        if mexidas.is_empty() {
            return;
        }
    }
}
