//! Cortar e dividir: plano, faca por linha, subdividir, virar aresta, ligar vértices,
//! rasgar e simetrizar.

use crate::operacoes::{Direcao, Orientacao, Plano, Quem, registro::operacao};
use crate::{
    Arvore, Cena,
    contrato::{Dado, Operacao},
    obra::{Obra, baricentro, lacos, lados, par},
    onde::Onde,
    poligono::{eixos, normal_do_laco},
    solidos,
};
use glam::DVec3;
use schemars::JsonSchema;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

/// Vértice a menos disto do corte, em mm, já está nele.
pub(in crate::operacoes) const NELE: f64 = 1e-5;

/// Parte as faces de `sel` onde `d` troca de sinal. No fim, `d` é zero em cima do corte.
pub(in crate::operacoes) fn partir_no_plano(o: &mut Obra, sel: &[bool], d: &mut Vec<f64>) {
    d.iter_mut()
        .filter(|d| d.abs() < NELE)
        .for_each(|d| *d = 0.0);
    let mut novos = BTreeMap::new();
    let faces = o.t.iter().zip(sel).filter(|x| *x.1);
    let arestas: BTreeSet<[u32; 2]> = faces.flat_map(|(t, _)| lados(t)).collect();
    for [a, b] in arestas {
        let (x, y) = (d[a as usize], d[b as usize]);
        if x * y < 0.0 {
            novos.insert([a, b], o.entre(a, b, x / (x - y)));
            d.push(0.0);
        }
    }
    o.partir(&novos);
}

/// De que lado do corte a face está.
pub(in crate::operacoes) fn lado(o: &Obra, d: &[f64], f: usize) -> f64 {
    let l = o.t[f].map(|v| d[v as usize]);
    l.into_iter()
        .fold(0.0, |m: f64, x| if x.abs() > m.abs() { x } else { m })
}

/// Tampa laços no mesmo plano, separando quem é contorno e quem é furo.
pub(in crate::operacoes) fn tampar_plano(
    o: &mut Obra,
    l: Vec<Vec<u32>>,
    n: DVec3,
) -> Result<(), String> {
    let [x, y] = eixos(n);
    let plano = |o: &Obra, v: u32| [o.p[v as usize].dot(x), o.p[v as usize].dot(y)];
    let area = |o: &Obra, l: &[u32]| {
        let p: Vec<DVec3> = l.iter().map(|&v| o.p[v as usize]).collect();
        normal_do_laco(&p).dot(n)
    };
    let (fora, furos): (Vec<_>, Vec<_>) = l.into_iter().partition(|l| area(o, l) > 0.0);
    let dentro = |o: &Obra, v: u32, l: &[u32]| {
        let [px, py] = plano(o, v);
        let l: Vec<_> = l.iter().map(|&v| plano(o, v)).collect();
        let cruza = |(a, b): (&[f64; 2], &[f64; 2])| {
            (a[1] > py) != (b[1] > py) && px < a[0] + (b[0] - a[0]) * (py - a[1]) / (b[1] - a[1])
        };
        l.iter()
            .zip(l.iter().cycle().skip(1))
            .filter(|x| cruza(*x))
            .count()
            % 2
            == 1
    };
    let mut dono: Vec<Vec<Vec<u32>>> = vec![vec![]; fora.len()];
    for f in furos {
        let l = (0..fora.len()).filter(|&i| dentro(o, f[0], &fora[i]));
        let menor = l.min_by(|&a, &b| area(o, &fora[a]).total_cmp(&area(o, &fora[b])));
        dono[menor.ok_or("o corte deixou um contorno aberto: arrume a malha antes")?].push(f);
    }
    for (l, furos) in fora.iter().zip(dono) {
        let modelo = (0..o.t.len() as u32)
            .find(|&f| !o.mortas[f as usize] && o.t[f as usize].contains(&l[0]));
        o.poligono(l, &furos, modelo)
            .ok_or("o contorno do corte se cruza: não dá para tampar")?;
    }
    Ok(())
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CortarPlano {
    /// Por onde passa e para onde olha: `{ponto: [x,y,z], normal: [x,y,z]}`.
    pub plano: Plano,
    /// `cima` tira o lado para onde a normal aponta; `baixo`, o outro. Sem dizer, só
    /// marca a linha do corte na malha.
    #[serde(default)]
    pub tirar: Tirar,
    /// Fechar o corte com uma tampa plana.
    #[serde(default = "sim")]
    pub tampar: bool,
}

fn sim() -> bool {
    true
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Tirar {
    #[default]
    Nada,
    Cima,
    Baixo,
}

const NAO_PASSA: &str = "o plano não passa pela área: não há o que cortar";

/// Até onde a área vai de cada lado do plano, em mm. O de baixo é negativo.
fn dos_dois_lados(o: &Obra, sel: &[bool], (c, n): (DVec3, DVec3)) -> [f64; 2] {
    (o.t.iter().zip(sel).filter(|x| *x.1))
        .flat_map(|x| x.0.map(|v| (o.p[v as usize] - c).dot(n)))
        .fold([0.0; 2], |s, d| [s[0].min(d), s[1].max(d)])
}

/// Corta por um plano e tira um lado, com ou sem tampa.
fn por_plano(
    o: &mut Obra,
    sel: &[bool],
    (c, n): (DVec3, DVec3),
    tirar: Tirar,
    tampar: bool,
) -> Result<Vec<f64>, String> {
    let mut d: Vec<f64> = o.p.iter().map(|p| (*p - c).dot(n)).collect();
    let [menor, maior] = dos_dois_lados(o, sel, (c, n));
    if menor > -NELE || maior < NELE {
        return Err(NAO_PASSA.into());
    }
    partir_no_plano(o, sel, &mut d);
    let sinal = match tirar {
        Tirar::Nada => return Ok(d),
        Tirar::Cima => 1.0,
        Tirar::Baixo => -1.0,
    };
    let saem: Vec<bool> = (0..o.t.len())
        .map(|f| lado(o, &d, f) * sinal > 0.0)
        .collect();
    let ficam: Vec<bool> = (0..o.t.len()).map(|f| !o.mortas[f] && !saem[f]).collect();
    let no_corte = |v: u32| d[v as usize] == 0.0;
    let abre = o
        .borda(&ficam)
        .into_iter()
        .filter(|l| no_corte(l.de) && no_corte(l.ate));
    // Só o que o corte abriu: um furo que já existia ali não ganha tampa.
    let velhos: BTreeSet<[u32; 2]> = {
        let vivas: Vec<bool> = o.mortas.iter().map(|m| !m).collect();
        o.borda(&vivas).iter().map(|l| par(l.de, l.ate)).collect()
    };
    let abre: Vec<_> = abre
        .filter(|l| !velhos.contains(&par(l.de, l.ate)))
        .map(|l| [l.ate, l.de])
        .collect();
    (0..saem.len())
        .filter(|&f| saem[f])
        .for_each(|f| o.matar(f as u32));
    if tampar {
        tampar_plano(o, lacos(abre.into_iter()), n * sinal)?;
    }
    Ok(d)
}

operacao! {
    CortarPlano: "cortar_plano",
    "corta a peça por um plano, e tira um lado se for pedido",
    ["cortar", "fatiar", "partir ao meio", "corte reto", "serrar", "aparar"],
    altera [Dado::Forma, Dado::Triangulos, Dado::Abertura], exige [], ate 1000.0;

    fn folga(&self) -> f64 {
        1000.0
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let plano = self.plano.abrir()?;
        let mut cortou = false;
        for (i, area) in onde.pedacos(cena, alvo)? {
            if self.tirar != Tirar::Nada && area.faces.contains(&false) {
                return Err("tirar um lado vale para a peça inteira. Numa área, corte sem tirar \
                            e depois use apagar ou separar".into());
            }
            let mut o = Obra::abrir(cena, i);
            let [menor, maior] = dos_dois_lados(&o, &area.faces, plano);
            let (so_cima, so_baixo) = (menor > -NELE, maior < NELE);
            let sai = match self.tirar {
                Tirar::Nada => false,
                Tirar::Cima => so_cima,
                Tirar::Baixo => so_baixo,
            };
            if sai {
                return Err(format!(
                    "a peça {} está toda do lado que sai: use apagar_peca, ou diga em objeto \
                     quais cortar",
                    cena.objetos[i].nome
                ));
            }
            // A peça que o plano não toca fica como está.
            if so_cima || so_baixo {
                continue;
            }
            let antes = (self.tampar && self.tirar != Tirar::Nada).then(|| o.clone());
            let feito = por_plano(&mut o, &area.faces, plano, self.tirar, self.tampar);
            if let Err(e) = feito {
                // Superfície que se atravessa deixa um contorno que se cruza: aí quem tampa
                // é a conta de sólidos, que fecha cada pedaço por si.
                let (c, n) = plano;
                let lado = if self.tirar == Tirar::Cima { -n } else { n };
                let r = antes.map(|a| solidos::cortar(&a, c, lado));
                o = match r {
                    Some(Ok(f)) => f.obra,
                    _ => return Err(e),
                };
            }
            o.fechar(cena, i);
            cortou = true;
        }
        cortou.then_some(()).ok_or_else(|| NAO_PASSA.into())
    }
}

/// Põe um vértice na superfície, no ponto dela mais perto de `p`.
fn fincar(o: &mut Obra, p: DVec3, sel: &[bool]) -> Result<u32, String> {
    const LONGE: f64 = 2.0;
    let mut m = o.malha();
    for (f, t) in m.triangulos.iter_mut().enumerate() {
        // Face nova saiu de uma face da área: as de fora são só as velhas.
        if sel.get(f) == Some(&false) {
            *t = [0; 3];
        }
    }
    let a = Arvore::nova(&m);
    let perto = a.mais_perto(p, LONGE).ok_or_else(|| {
        format!(
            "o ponto {:.2},{:.2},{:.2} não está em cima da área",
            p.x, p.y, p.z
        )
    })?;
    let (f, q) = (perto.face, perto.ponto);
    let t = o.t[f as usize];
    if let Some(&v) = t.iter().find(|&&v| o.p[v as usize].distance(q) < 1e-3) {
        return Ok(v);
    }
    let na = |k: usize| {
        let (a, b) = (o.p[t[k] as usize], o.p[t[(k + 1) % 3] as usize]);
        crate::operacoes::apoio::na_reta(q, a, b).distance(q) < 1e-3
    };
    if let Some(k) = (0..3).find(|&k| na(k)) {
        let (a, b) = (t[k], t[(k + 1) % 3]);
        let (pa, pb) = (o.p[a as usize], o.p[b as usize]);
        let x = o.entre(a, b, q.distance(pa) / pa.distance(pb));
        o.partir_uma(a, b, x);
        return Ok(x);
    }
    let w = baricentro(q, o.cantos(f));
    let x = o.novo(q, &[(t[0], w[0]), (t[1], w[1]), (t[2], w[2])]);
    for k in 0..3 {
        o.por([t[k], t[(k + 1) % 3], x], Some(f));
    }
    o.matar(f);
    Ok(x)
}

/// Por onde a linha sai de uma face: por um vértice, ou pelo meio de um lado.
type Saida = Result<u32, (u32, u32, f64)>;

/// Corta a superfície em linha reta de um vértice a outro, olhando na direção `d`.
fn riscar(o: &mut Obra, de: u32, ate: u32, d: DVec3) -> Result<(), String> {
    let (p, q) = (o.p[de as usize], o.p[ate as usize]);
    let sai = || {
        format!(
            "a linha sai da superfície entre {:.1},{:.1},{:.1} e {:.1},{:.1},{:.1}",
            p.x, p.y, p.z, q.x, q.y, q.z
        )
    };
    let n = (q - p).cross(d).try_normalize().ok_or_else(sai)?;
    let anda = d.cross(n).normalize() * (q - p).dot(d.cross(n)).signum();
    let fora = |o: &Obra, v: u32| (o.p[v as usize] - p).dot(n);
    let adiante = |x: DVec3| (x - p).dot(anda);
    let fim = adiante(q);
    let mut aqui = de;
    for _ in 0..o.p.len() + 1000 {
        if aqui == ate {
            return Ok(());
        }
        let ja = adiante(o.p[aqui as usize]);
        // Por onde a reta sai de cada face em volta: por um vértice ou pelo meio do lado.
        let mut melhor: Option<(f64, Saida)> = None;
        for f in o.em_volta(aqui) {
            let t = o.t[f as usize];
            let k = t.iter().position(|&v| v == aqui).unwrap_or(0);
            let (a, b) = (t[(k + 1) % 3], t[(k + 2) % 3]);
            let (x, y) = (fora(o, a), fora(o, b));
            let mut l = vec![];
            for (v, s) in [(a, x), (b, y)] {
                if v == ate || s.abs() < 1e-6 {
                    l.push((o.p[v as usize], Ok(v)));
                }
            }
            if l.is_empty() && x * y < 0.0 {
                let t = x / (x - y);
                l.push((o.p[a as usize].lerp(o.p[b as usize], t), Err((a, b, t))));
            }
            for (r, passo) in l {
                let vai = adiante(r) - ja;
                // A face que olha para quem corta ganha da que está do outro lado.
                let frente = -o.normal(f).dot(d);
                if vai > 1e-9
                    && adiante(r) <= fim + 1e-6
                    && melhor.as_ref().is_none_or(|m| frente > m.0)
                {
                    melhor = Some((frente, passo));
                }
            }
        }
        aqui = match melhor.ok_or_else(sai)?.1 {
            Ok(v) => v,
            Err((a, b, t)) => {
                let x = o.entre(a, b, t);
                o.partir_uma(a, b, x);
                x
            }
        };
    }
    Err(sai())
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CortarLinha {
    /// Os pontos da linha, em cima da superfície.
    #[schemars(length(min = 2, max = 10000))]
    pub linha: Vec<[f64; 3]>,
    /// De onde se olha para cortar: `x`, `y`, `z` ou três números, para dentro da peça.
    /// Sem dizer, de frente para a superfície.
    pub direcao: Option<Direcao>,
    /// A linha volta ao começo.
    #[serde(default)]
    pub volta: bool,
}

operacao! {
    CortarLinha: "cortar_linha",
    "risca a malha com a faca, seguindo uma linha, sem mudar a forma",
    ["faca", "riscar", "linha de corte", "recortar", "contornar"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 0.01;

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let (i, area) = uma_peca(cena, alvo, onde)?;
        let dada = match &self.direcao {
            Some(d) => {
                let q = Quem::todos();
                let base = Orientacao::Global.base(&q, cena, &[i])?;
                Some(d.achar(base, &q, cena, &[i])?)
            }
            None => None,
        };
        let mut o = Obra::abrir(cena, i);
        o.rodear();
        let normais = o.normais(&|_| true);
        let mut l = Vec::new();
        for p in &self.linha {
            let v = fincar(&mut o, DVec3::from(*p), &area.faces)?;
            if l.last() != Some(&v) {
                l.push(v);
            }
        }
        if self.volta && l.last() != l.first() {
            l.push(l[0]);
        }
        if l.len() < 2 {
            return Err("os pontos da linha caem todos no mesmo lugar".into());
        }
        for w in l.windows(2) {
            // Vértice novo não tem normal guardada: vale a das faces em volta dele agora.
            let olha = |v: u32| {
                let da_face = || o.em_volta(v).iter().map(|&f| o.vetor(f)).sum::<DVec3>();
                normais.get(v as usize).copied().unwrap_or_else(da_face).normalize_or_zero()
            };
            let d = dada.unwrap_or(-(olha(w[0]) + olha(w[1])));
            riscar(&mut o, w[0], w[1], d)?;
        }
        o.fechar(cena, i);
        Ok(())
    }
}

fn uma_peca(
    cena: &Cena,
    alvo: &[usize],
    onde: &Onde,
) -> Result<(usize, crate::onde::Pedaco), String> {
    let mut l = onde.pedacos(cena, alvo)?;
    if l.len() > 1 {
        return Err("isto vale para uma peça de cada vez: diga qual em objeto".into());
    }
    Ok(l.remove(0))
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LigarVertices {
    /// Onde está o primeiro vértice.
    pub de: [f64; 3],
    /// Onde está o segundo.
    pub ate: [f64; 3],
}

operacao! {
    LigarVertices: "ligar_vertices",
    "cria uma aresta reta entre dois vértices, cortando as faces no caminho",
    ["ligar vértices", "aresta nova", "dividir face"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 0.01;

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let (i, area) = uma_peca(cena, alvo, onde)?;
        let mut o = Obra::abrir(cena, i);
        let achar = |p: [f64; 3]| -> Result<u32, String> {
            let q = DVec3::from(p);
            let l = (0..o.p.len()).filter(|&v| area.vertices[v] && o.p[v].distance(q) <= 0.1);
            let l = l.min_by(|&a, &b| o.p[a].distance(q).total_cmp(&o.p[b].distance(q)));
            l.map(|v| v as u32).ok_or(format!(
                "não há vértice da área a até 0,1 mm de {:.2},{:.2},{:.2}",
                p[0], p[1], p[2]
            ))
        };
        let (a, b) = (achar(self.de)?, achar(self.ate)?);
        if a == b {
            return Err("os dois pontos são o mesmo vértice".into());
        }
        if o.t.iter().any(|t| lados(t).contains(&par(a, b))) {
            return Err("já existe uma aresta entre esses dois vértices".into());
        }
        let n = o.normais(&|_| true);
        o.rodear();
        riscar(&mut o, a, b, -(n[a as usize] + n[b as usize]))?;
        o.fechar(cena, i);
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Subdividir {
    /// Cada vez corta cada triângulo em quatro.
    #[serde(default = "uma")]
    #[schemars(range(min = 1, max = 5))]
    pub vezes: u32,
}

fn uma() -> u32 {
    1
}

/// Triângulos que ainda cabem na memória e na impressora.
const CABEM: usize = 8_000_000;

operacao! {
    Subdividir: "subdividir",
    "corta cada triângulo da área em quatro, sem mudar a forma",
    ["subdividir", "mais detalhe", "refinar", "mais triângulos"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 0.01;

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let l = onde.pedacos(cena, alvo)?;
        let faces: usize = l.iter().map(|x| x.1.faces.iter().filter(|f| **f).count()).sum();
        let seriam = faces.saturating_mul(4_usize.pow(self.vezes));
        if seriam > CABEM {
            return Err(format!("daria {seriam} triângulos; o limite é {CABEM}: escolha uma área"));
        }
        for (i, area) in l {
            let mut o = Obra::abrir(cena, i);
            let mut sel = area.faces;
            for _ in 0..self.vezes {
                let da_area = o.t.iter().zip(&sel).filter(|x| *x.1);
                let arestas: BTreeSet<_> = da_area.flat_map(|(t, _)| lados(t)).collect();
                let novos = arestas.into_iter().map(|[a, b]| ([a, b], o.entre(a, b, 0.5)));
                let novos: BTreeMap<_, _> = novos.collect();
                let feitas = o.partir(&novos);
                sel.resize(o.t.len(), false);
                for (nova, velha) in feitas {
                    sel[nova as usize] = sel[velha as usize];
                }
                (0..sel.len()).filter(|&f| o.mortas[f]).for_each(|f| sel[f] = false);
            }
            o.fechar(cena, i);
        }
        Ok(())
    }
}

const GRUPO: &str = "diga quais arestas: guarde um grupo com `mixer selecionar --modo aresta` e use \
                     o nome dele na área";

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VirarAresta {}

operacao! {
    VirarAresta: "virar_aresta",
    "troca a diagonal: os dois triângulos passam a dividir a outra aresta",
    ["virar aresta", "trocar diagonal", "girar aresta"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 5.0;

    fn folga(&self) -> f64 {
        5.0
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        for (i, area) in onde.pedacos(cena, alvo)? {
            if area.arestas.is_empty() {
                return Err(GRUPO.into());
            }
            let mut o = Obra::abrir(cena, i);
            o.rodear();
            for &[a, b] in &area.arestas {
                virar(&mut o, a, b)?;
            }
            o.fechar(cena, i);
        }
        Ok(())
    }
}

/// Troca a aresta `a`-`b` pela que liga os outros dois cantos dos triângulos dela.
pub(in crate::operacoes) fn virar(o: &mut Obra, a: u32, b: u32) -> Result<(), String> {
    let l: Vec<u32> = o
        .em_volta(a)
        .into_iter()
        .filter(|&f| o.t[f as usize].contains(&b))
        .collect();
    let &[f, g] = &l[..] else {
        return Err("há aresta que não está entre dois triângulos: não dá para virar".into());
    };
    let outro = |f: u32| {
        o.t[f as usize]
            .into_iter()
            .find(|&v| v != a && v != b)
            .unwrap_or(a)
    };
    let vira =
        |f: u32| (0..3).any(|k| o.t[f as usize][k] == a && o.t[f as usize][(k + 1) % 3] == b);
    let (f, g) = if vira(f) { (f, g) } else { (g, f) };
    let (c, d) = (outro(f), outro(g));
    if o.em_volta(c).iter().any(|&h| o.t[h as usize].contains(&d)) {
        return Err("os outros dois cantos já estão ligados: virar repetiria a aresta".into());
    }
    let n = o.vetor(f) + o.vetor(g);
    let p = |v: u32| o.p[v as usize];
    let novas = [[a, d, c], [d, b, c]];
    let certo = |t: &[u32; 3]| (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0])).dot(n) > 1e-12;
    if !novas.iter().all(certo) {
        return Err("os dois triângulos formam um bico: virar a aresta dobraria a malha".into());
    }
    for t in novas {
        let k = o.por(t, Some(f)) as usize;
        if !o.uv.is_empty() {
            o.uv[k] = t.map(|v| o.uv_no(v, f).or_else(|| o.uv_no(v, g)).unwrap_or_default());
        }
    }
    o.matar(f);
    o.matar(g);
    Ok(())
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Rasgar {}

operacao! {
    Rasgar: "rasgar",
    "abre a malha nas arestas escolhidas: os dois lados deixam de estar ligados",
    ["rasgar", "abrir", "descosturar", "soltar aresta"],
    altera [Dado::Triangulos, Dado::Abertura], exige [], ate 0.01;

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        for (i, area) in onde.pedacos(cena, alvo)? {
            if area.arestas.is_empty() {
                return Err(GRUPO.into());
            }
            let mut o = Obra::abrir(cena, i);
            let antes = o.p.len();
            o.descosturar(&area.arestas.iter().copied().collect(), None);
            if o.p.len() == antes {
                return Err("essas arestas não abrem nada: escolha um caminho de duas ou mais, ou \
                            que chegue na borda".into());
            }
            o.fechar(cena, i);
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Simetrizar {
    /// O espelho é o plano X = tantos mm.
    #[schemars(range(min = -1000.0, max = 1000.0))]
    pub plano_x: Option<f64>,
    /// Um espelho em qualquer direção: `ponto` e `normal`.
    pub plano: Option<Plano>,
    /// O lado que fica e é copiado para o outro.
    pub fica: LadoQueFica,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LadoQueFica {
    /// O lado do -X, ou o contrário da normal.
    Direita,
    /// O lado do +X, ou para onde a normal aponta.
    Esquerda,
}

operacao! {
    Simetrizar: "simetrizar",
    "deixa a peça simétrica: um lado some e vira a cópia espelhada do outro",
    ["simetrizar", "simetria", "igualar lados", "metade igual"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 1000.0;

    fn copias(&self) -> Vec<glam::DAffine3> {
        let p = Plano::um_so(self.plano_x, self.plano.as_ref());
        p.map(Plano::espelho).into_iter().collect()
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let plano = Plano::um_so(self.plano_x, self.plano.as_ref())?;
        for (i, area) in onde.pedacos(cena, alvo)? {
            if area.faces.contains(&false) {
                return Err("simetrizar vale para a peça inteira. Numa área, use espelhar_regiao".into());
            }
            let mut o = Obra::abrir(cena, i);
            let tirar = match self.fica {
                LadoQueFica::Direita => Tirar::Cima,
                LadoQueFica::Esquerda => Tirar::Baixo,
            };
            let d = por_plano(&mut o, &area.faces, plano, tirar, false)?;
            espelhar_e_colar(&mut o, plano, &d);
            o.fechar(cena, i);
        }
        Ok(())
    }
}

/// Copia as faces vivas para o outro lado. Quem está no plano é dos dois lados.
pub(in crate::operacoes) fn espelhar_e_colar(o: &mut Obra, plano: (DVec3, DVec3), d: &[f64]) {
    let faces: Vec<u32> = (0..o.t.len() as u32)
        .filter(|&f| !o.mortas[f as usize])
        .collect();
    let mut par: BTreeMap<u32, u32> = BTreeMap::new();
    for &f in &faces {
        for v in o.t[f as usize] {
            if par.contains_key(&v) {
                continue;
            }
            let novo = if d[v as usize] == 0.0 {
                // Já está no plano a menos de um triz: fica bem em cima dele.
                o.p[v as usize] = o.p[v as usize].midpoint(Plano::refletir(plano, o.p[v as usize]));
                v
            } else {
                o.copia(v)
            };
            par.insert(v, novo);
        }
    }
    for f in faces {
        let [a, b, c] = o.t[f as usize];
        // O lugar ainda é o de antes: a pintura sai igual à do outro lado.
        o.por([a, c, b].map(|v| par[&v]), Some(f));
    }
    for (v, n) in par {
        if v != n {
            o.p[n as usize] = Plano::refletir(plano, o.p[n as usize]);
        }
    }
}
