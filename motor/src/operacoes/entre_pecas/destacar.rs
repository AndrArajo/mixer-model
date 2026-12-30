//! Tirar uma área da figura e fazer dela outra peça, com tampa dos dois lados. O corte passa só
//! na emenda da área: um braço que cruze o mesmo plano fica inteiro.

use crate::operacoes::{
    Plano,
    corte::{NELE, lado, partir_no_plano, tampar_plano},
    entrada::uma,
    registro::operacao,
    solidos::com_nome,
    trocas::outra_peca,
};
use crate::{
    Cena,
    contrato::{Dado, Operacao},
    cortador::cortadores,
    corte::{Corte, achar, borda, no_escrito},
    defeitos::Grupos,
    obra::{Obra, lacos, par},
    onde::Onde,
    pele::{Faces, Pele},
    poligono::eixos,
    solidos::{Conta, combinar},
};
use glam::DVec3;
use rayon::prelude::*;
use schemars::JsonSchema;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// As duas peças de um corte plano.
pub(crate) struct Destacada {
    pub nova: Obra,
    pub resto: Obra,
    /// Os triângulos que fecham o corte na peça nova.
    pub tampa: Vec<[DVec3; 3]>,
}

/// Corta a área `area` de `o` pelo plano de `c`, com `folga` mm entre as duas peças.
pub(crate) fn destacar(o: &Obra, area: &Faces, c: &Corte, folga: f64) -> Result<Destacada, String> {
    let (nova, tampa) = um_lado(o, area, c, folga / 2.0, 1.0)?;
    let (resto, _) = um_lado(o, area, c, -folga / 2.0, -1.0)?;
    Ok(Destacada { nova, resto, tampa })
}

/// Um trecho em que a superfície cruza o plano: as faces e os riscos que ela deixa nele.
#[derive(Default)]
struct Trecho {
    faces: Vec<u32>,
    /// Arestas que já estavam em cima do plano, e não precisam ser partidas.
    prontas: Vec<[u32; 2]>,
    riscos: Vec<[DVec3; 2]>,
}

/// Se a face fica do lado da área. A que está deitada no plano fica com quem ela já era.
fn do_lado(o: &Obra, d: &[f64], area: &Faces, f: u32) -> bool {
    match lado(o, d, f as usize) {
        0.0 => area.get(f as usize).is_some_and(|a| *a),
        l => l > 0.0,
    }
}

/// Os trechos em que a superfície cruza o plano, cada um ligado por dentro.
fn trechos(o: &Obra, d: &[f64], area: &Faces) -> Vec<Trecho> {
    let cruza = |f: &u32| {
        let l = o.t[*f as usize].map(|v| d[v as usize]);
        l.iter().any(|x| *x < 0.0) && l.iter().any(|x| *x > 0.0)
    };
    let faces: Vec<u32> = (0..o.t.len() as u32)
        .filter(|f| !o.mortas[*f as usize])
        .filter(cruza)
        .collect();
    let viz = o.vizinhanca();
    let prontas: Vec<[u32; 2]> = (viz.arestas().iter().enumerate())
        .filter(|a| a.1.vertices.iter().all(|&v| d[v as usize] == 0.0))
        .filter(|a| {
            let l = viz.faces_da_aresta(a.0 as u32).iter();
            let mut l = l.map(|&f| do_lado(o, d, area, f));
            let um = l.next();
            l.any(|x| Some(x) != um)
        })
        .map(|a| par(a.1.vertices[0], a.1.vertices[1]))
        .collect();
    let mut g = Grupos::novo(faces.len() + prontas.len());
    let mut visto: HashMap<[u32; 2], u32> = HashMap::new();
    let mut riscos = Vec::with_capacity(faces.len());
    for (k, &f) in faces.iter().enumerate() {
        let t = o.t[f as usize];
        let mut pontos = Vec::new();
        for i in 0..3 {
            let (a, b) = (t[i], t[(i + 1) % 3]);
            let (x, y) = (d[a as usize], d[b as usize]);
            let chave = if x * y < 0.0 {
                pontos.push(o.p[a as usize].lerp(o.p[b as usize], x / (x - y)));
                par(a, b)
            } else if x == 0.0 {
                pontos.push(o.p[a as usize]);
                [a, a]
            } else {
                continue;
            };
            g.unir(k as u32, *visto.entry(chave).or_insert(k as u32));
        }
        riscos.push([pontos[0], pontos[pontos.len() - 1]]);
    }
    let mut l: BTreeMap<u32, Trecho> = BTreeMap::new();
    for (k, a) in (faces.len() as u32..).zip(&prontas) {
        for v in a {
            g.unir(k, *visto.entry([*v, *v]).or_insert(k));
        }
    }
    for (k, a) in (faces.len() as u32..).zip(&prontas) {
        let t = l.entry(g.raiz(k)).or_default();
        t.prontas.push(*a);
        t.riscos.push(a.map(|v| o.p[v as usize]));
    }
    for (k, (&f, r)) in faces.iter().zip(riscos).enumerate() {
        let t = l.entry(g.raiz(k as u32)).or_default();
        t.faces.push(f);
        t.riscos.push(r);
    }
    l.into_values().collect()
}

/// Os trechos que são a emenda da área: os mais perto da borda dela, e os que ficam dentro
/// deles, como a parede de dentro de uma figura oca.
fn da_emenda(l: Vec<Trecho>, borda: &[(DVec3, f64)], n: DVec3) -> Vec<Trecho> {
    /// Trecho com menos do que esta parte da borda não é dela.
    const POUCO: f64 = 0.05;
    /// A não ser que a borda cubra esta parte da volta dele.
    const QUASE_A_VOLTA: f64 = 0.5;
    let pula = borda.len().div_ceil(2000);
    let perto = |p: DVec3| {
        let d = l.iter().enumerate().map(|(k, t)| {
            let d = t.riscos.iter().map(|r| r[0].distance_squared(p));
            (d.fold(f64::INFINITY, f64::min), k)
        });
        d.min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
    };
    let votos: Vec<(Option<usize>, f64)> = (borda.par_iter().step_by(pula))
        .map(|&(p, mm)| (perto(p), mm))
        .collect();
    let total: f64 = votos.iter().map(|v| v.1).sum();
    let soma: f64 = borda.iter().map(|b| b.1).sum();
    let tem = |k: usize| {
        let v = votos.iter().filter(|v| v.0 == Some(k)).map(|v| v.1);
        let parte = v.sum::<f64>() / total.max(1e-9);
        let volta: f64 = l[k].riscos.iter().map(|r| r[0].distance(r[1])).sum();
        // Um lugar pequeno em que a área se prende: a borda dá a volta nele toda.
        parte > POUCO || parte * soma > volta * QUASE_A_VOLTA
    };
    let mut quer: Vec<bool> = (0..l.len()).map(tem).collect();
    let [x, y] = eixos(n);
    let dentro = |p: DVec3, t: &Trecho| {
        let (px, py) = (p.dot(x), p.dot(y));
        let cruza = |r: &&[DVec3; 2]| {
            let [a, b] = r.map(|q| (q.dot(x), q.dot(y)));
            (a.1 > py) != (b.1 > py) && px < a.0 + (b.0 - a.0) * (py - a.1) / (b.1 - a.1)
        };
        t.riscos.iter().filter(cruza).count() % 2 == 1
    };
    let donos: Vec<usize> = (0..l.len()).filter(|&k| quer[k]).collect();
    for k in 0..l.len() {
        let p = l[k].riscos[0][0];
        quer[k] = quer[k] || donos.iter().any(|&i| dentro(p, &l[i]));
    }
    l.into_iter()
        .zip(quer)
        .filter(|x| x.1)
        .map(|x| x.0)
        .collect()
}

/// Fica com um lado do corte: `sinal` 1 é a área, -1 é o resto. `desvio` anda com o plano para
/// dentro da área.
fn um_lado(
    o: &Obra,
    area: &Faces,
    c: &Corte,
    desvio: f64,
    sinal: f64,
) -> Result<(Obra, Vec<[DVec3; 3]>), String> {
    let mut o = o.clone();
    let antigas = o.t.len();
    let n = DVec3::from(c.normal);
    let ponto = DVec3::from(c.ponto) + n * desvio;
    let no_plano = |d: f64| if d.abs() < NELE { 0.0 } else { d };
    let mut d: Vec<f64> = (o.p.iter())
        .map(|p| no_plano((*p - ponto).dot(n)))
        .collect();
    let m = o.malha();
    let da_borda: Vec<(DVec3, f64)> = {
        // Quem está longe do plano é de outra emenda, que este corte não solta.
        let perto = |p: DVec3| (p - DVec3::from(c.ponto)).dot(n).abs() <= c.desvio_mm + NELE;
        let l = borda(&Pele::nova(&m), area).into_iter();
        l.filter(|x| perto(x.meio))
            .map(|x| (x.meio, x.mm))
            .collect()
    };
    let l = da_emenda(trechos(&o, &d, area), &da_borda, n);
    if l.is_empty() {
        return Err("o corte não passa pela emenda da área".into());
    }
    let mut sel = vec![false; antigas];
    for &f in l.iter().flat_map(|t| &t.faces) {
        sel[f as usize] = true;
    }
    // Um furo que já existia ali não ganha tampa.
    let vivas = |o: &Obra| -> Vec<bool> { o.mortas.iter().map(|m| !m).collect() };
    let velhos: BTreeSet<[u32; 2]> = (o.borda(&vivas(&o)).iter())
        .map(|l| par(l.de, l.ate))
        .collect();
    let prontas: BTreeSet<[u32; 2]> = l.iter().flat_map(|t| &t.prontas).copied().collect();
    let velhas = o.p.len() as u32;
    partir_no_plano(&mut o, &sel, &mut d);
    // No corte estão as arestas que ele criou e as que já estavam no lugar dele.
    let no_corte = |[a, b]: [u32; 2]| {
        let nele = d[a as usize] == 0.0 && d[b as usize] == 0.0;
        nele && (a.max(b) >= velhas || prontas.contains(&par(a, b)))
    };
    let fica = de_que_lado(&o, &d, area, &no_corte)?;
    let ficam: Vec<bool> = (0..o.t.len())
        .map(|f| !o.mortas[f] && fica[f] == (sinal > 0.0))
        .collect();
    let abre = o.borda(&ficam).into_iter();
    let abre: Vec<[u32; 2]> = abre
        .filter(|l| no_corte([l.de, l.ate]) && !velhos.contains(&par(l.de, l.ate)))
        .map(|l| [l.ate, l.de])
        .collect();
    for f in (0..o.t.len()).filter(|&f| !ficam[f]) {
        o.matar(f as u32);
    }
    let antes = o.t.len() as u32;
    tampar_plano(&mut o, lacos(abre.into_iter()), n * -sinal)?;
    let tampa = (antes..o.t.len() as u32).map(|f| o.cantos(f)).collect();
    Ok((o, tampa))
}

/// Depois do corte, se cada face é do lado da área. Quem encosta no corte diz o lado de tudo o
/// que está ligado nele; pedaço solto vai com quem tem mais dele.
fn de_que_lado(
    o: &Obra,
    d: &[f64],
    area: &Faces,
    e_corte: &dyn Fn([u32; 2]) -> bool,
) -> Result<Vec<bool>, String> {
    let viz = o.vizinhanca();
    let mut g = Grupos::novo(o.t.len());
    let mut no_corte: Vec<(u32, bool)> = Vec::new();
    for a in viz.arestas().iter().enumerate() {
        let faces = viz.faces_da_aresta(a.0 as u32);
        let lados: Vec<bool> = faces.iter().map(|&f| do_lado(o, d, area, f)).collect();
        if e_corte(a.1.vertices) && lados.contains(&true) && lados.contains(&false) {
            no_corte.extend(faces.iter().copied().zip(lados));
            continue;
        }
        faces.iter().skip(1).for_each(|&f| g.unir(faces[0], f));
    }
    let mut dono: BTreeMap<u32, bool> = BTreeMap::new();
    for (f, cima) in no_corte {
        if *dono.entry(g.raiz(f)).or_insert(cima) != cima {
            return Err("a área continua presa no resto por outro lugar, além deste corte".into());
        }
    }
    let mut votos: BTreeMap<u32, f64> = BTreeMap::new();
    for f in (0..area.len()).filter(|&f| !o.mortas[f]) {
        let mm2 = o.vetor(f as u32).length();
        *votos.entry(g.raiz(f as u32)).or_default() += if area[f] { mm2 } else { -mm2 };
    }
    let de = |f: u32| {
        let r = g.raiz(f);
        let voto = || votos.get(&r).is_some_and(|v| *v > 0.0);
        dono.get(&r).copied().unwrap_or_else(voto)
    };
    Ok((0..o.t.len() as u32).map(de).collect())
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Destacar {
    /// Nome da peça nova.
    pub nome: String,
    /// Vão entre as duas peças. Com 0, elas se encostam.
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 5.0))]
    pub folga_mm: f64,
    /// `plano` corta reto na emenda da área; `curvo` acompanha a borda dela.
    #[serde(default)]
    pub corte: Jeito,
    /// Até quantos mm da borda da área o corte pode ir. Se precisar de mais, nada é feito.
    #[serde(default = "trinta")]
    #[schemars(range(min = 0.1, max = 500.0))]
    pub raio_mm: f64,
    /// Só no corte plano: o ponto e a direção dele. Sem isto, o motor acha os dois pela borda.
    pub plano: Option<Plano>,
}

fn trinta() -> f64 {
    30.0
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Jeito {
    #[default]
    Plano,
    Curvo,
}

operacao! {
    Destacar: "destacar",
    "tira uma área da figura e faz dela outra peça, com tampa no corte dos dois lados",
    ["destacar", "separar", "cortar cabeça", "tirar braço", "peça à parte", "tampa"],
    altera [Dado::Pecas, Dado::Forma, Dado::Triangulos, Dado::Corte],
    exige [crate::contrato::Exigencia::ZonaLocal], ate 500.0;

    fn folga(&self) -> f64 {
        self.raio_mm
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let l: Vec<(usize, Faces)> = (onde.pedacos(cena, alvo)?.into_iter())
            .map(|(i, p)| (i, p.faces))
            .filter(|x| x.1.contains(&true))
            .collect();
        let i = uma(&l.iter().map(|x| x.0).collect::<Vec<_>>())?;
        let area = &l[0].1;
        if !area.contains(&false) {
            return Err(format!("a área é a peça {} inteira", cena.objetos[i].nome));
        }
        let m = cena.objetos[i].malha.clone();
        let o = Obra::abrir(cena, i);
        let (nova, resto) = match self.corte {
            Jeito::Plano => {
                let c = match &self.plano {
                    Some(p) => {
                        let (c, n) = p.abrir()?;
                        no_escrito(&m, area, Some(c), Some(n))?
                    }
                    None => achar(&m, area)?,
                };
                if c.raio_mm > self.raio_mm {
                    return Err(format!(
                        "o corte vai até {:.1} mm do meio dele, e raio_mm é {}",
                        c.raio_mm, self.raio_mm
                    ));
                }
                let d = destacar(&o, area, &c, self.folga_mm)?;
                (d.nova, d.resto)
            }
            Jeito::Curvo if self.plano.is_some() => {
                return Err("o corte curvo segue a borda da área: tire o plano".into());
            }
            Jeito::Curvo => self.curvo(cena, i, &o, area)?,
        };
        let k = outra_peca(cena, i, &self.nome)?;
        nova.fechar(cena, k);
        resto.fechar(cena, i);
        Ok(())
    }
}

impl Destacar {
    /// O corte que passa no meio do caminho entre a área e o resto.
    fn curvo(&self, cena: &Cena, i: usize, o: &Obra, area: &Faces) -> Result<(Obra, Obra), String> {
        let m = &cena.objetos[i].malha;
        let t = m.medir();
        let maior = DVec3::from(t.maximo) - DVec3::from(t.minimo);
        // Fino para a peça pequena, e sem fazer a figura inteira esperar minutos.
        let passo = (maior.max_element() / 150.0).clamp(0.3, 1.0);
        let c = cortadores(m, Some(area), None, self.folga_mm, passo)?;
        let solido = |nome: &str| -> Result<Obra, String> {
            let s = c.sem.iter().find(|s| s.0 == nome);
            Ok(Obra::de(&s.ok_or("falta um dos cortadores")?.1))
        };
        let nova = combinar(o, &solido("A_base")?, Conta::Intersectar);
        let resto = combinar(o, &solido("A_resto")?, Conta::Subtrair);
        let l = (
            com_nome(cena, i, nova)?.obra,
            com_nome(cena, i, resto)?.obra,
        );
        let vazia = |o: &Obra| o.mortas.iter().all(|m| *m);
        if vazia(&l.0) || vazia(&l.1) {
            return Err("uma das duas peças ficaria vazia".into());
        }
        Ok(l)
    }
}
