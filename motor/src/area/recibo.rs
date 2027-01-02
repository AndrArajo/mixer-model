//! O recibo de uma área: o que ela pegou, em palavras e em números, e se é isso
//! que se esperava. Com a expectativa errada, a operação nem começa.

use crate::{
    area::{
        busca::{Busca, medidas},
        frase::{No, limpo, mm},
        lado::Lado,
        terreno::{Area, misturar},
    },
    regiao::Tamanho,
};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fmt};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recibo {
    pub entendi: String,
    /// O que ela pegou e quanto isso é dela, em %, do maior para o menor.
    pub partes: Vec<(String, f64)>,
    pub lado: Lado,
    pub tamanho: Tamanho,
    /// Pedaços separados, sem contar farelo, e quanto o maior é da área, em %.
    pub pedacos: usize,
    pub maior_pedaco_pct: f64,
    /// Quem encosta nela, e por quantos mm.
    pub vizinhas: Vec<(String, f64)>,
    pub alertas: Vec<String>,
}

/// Pedaço com menos do que isto da área é farelo.
const FARELO: f64 = 0.01;

impl Recibo {
    pub fn novo(b: &Busca, no: &No, area: &Area) -> Result<Self, String> {
        let t = b.t;
        let tamanho = t.medir(area).ok_or("a área está vazia")?;
        let total = tamanho.area_mm2.max(1e-12);
        let mut nomes = Vec::new();
        ditos(no, &mut nomes);
        // Uma parte é chamada pelo nome que o pedido usou, quando ela é dele.
        let chamar = |peca: usize, f: usize| -> String {
            let Some((m, a)) = b.mapa else {
                return t.cena.objetos[peca].nome.clone();
            };
            let c = a.rotulos[peca][f];
            let dito = nomes.iter().find(|n| m.do_nome(n).contains(&c));
            dito.map_or_else(|| m.chamar(c), |n| (*n).to_owned())
        };
        let mut apelidos: BTreeMap<(usize, u32), String> = BTreeMap::new();
        let mut partes: BTreeMap<String, f64> = BTreeMap::new();
        let mut vizinhas: BTreeMap<String, f64> = BTreeMap::new();
        let mut pedacos = Vec::new();
        for (i, (p, a)) in t.peles.iter().zip(area).enumerate() {
            let mut nome = |f: usize| {
                let c = b.mapa.map_or(0, |m| m.1.rotulos[i][f]);
                apelidos
                    .entry((i, c))
                    .or_insert_with(|| chamar(i, f))
                    .clone()
            };
            for f in (0..a.len()).filter(|&f| a[f]) {
                *partes.entry(nome(f)).or_default() += p.area(f as u32);
                for (g, lado) in p.vizinhas(f as u32).filter(|g| !a[g.0 as usize]) {
                    *vizinhas.entry(nome(g as usize)).or_default() += lado;
                }
            }
            pedacos.extend(p.pedacos(a).1);
        }
        let em_ordem = |m: BTreeMap<String, f64>| {
            let mut l: Vec<(String, f64)> = m.into_iter().collect();
            l.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
            l
        };
        let mut partes = em_ordem(partes);
        partes.iter_mut().for_each(|p| p.1 *= 100.0 / total);
        let maior = pedacos.iter().copied().fold(0.0, f64::max);
        let mut r = Self {
            entendi: no.to_string(),
            lado: t.lado(area),
            pedacos: pedacos
                .iter()
                .filter(|p| **p >= total * FARELO)
                .count()
                .max(1),
            maior_pedaco_pct: 100.0 * maior / total,
            vizinhas: em_ordem(vizinhas),
            partes,
            tamanho,
            alertas: vec![],
        };
        r.alertar(b, no, area, &nomes);
        Ok(r)
    }

    fn alertar(&mut self, b: &Busca, no: &No, area: &Area, ditos: &[&str]) {
        /// Menos do que isto, em %, é sobra de borda.
        const SOBRA: f64 = 3.0;
        let boas = || self.partes.iter().filter(|p| p.1 >= SOBRA);
        let outras: Vec<&str> = boas()
            .map(|p| p.0.as_str())
            .filter(|n| !ditos.contains(n))
            .collect();
        let mut l = Vec::new();
        if b.mapa.is_some() && boas().count() > 1 && !outras.is_empty() && !matches!(no, No::Tudo) {
            l.push(format!("pegou {} partes", boas().count()));
        }
        let pct = atravessou(b, area);
        if pct > 5.0 {
            l.push(format!(
                "atravessou a parede: {pct:.0}% dela tem o outro lado junto"
            ));
        }
        let figura = b.t.medir(&b.t.tudo()).map_or(0.0, |t| t.area_mm2);
        if self.tamanho.area_mm2 > figura * 0.9 && !matches!(no, No::Tudo) {
            l.push("é quase a figura inteira".into());
        }
        if let Some((m, a)) = b.mapa {
            l.extend(m.mudou_no(b.t, a, area, no));
        }
        self.alertas = l;
    }
}

/// Os nomes que o pedido usou.
fn ditos<'a>(no: &'a No, l: &mut Vec<&'a str>) {
    match no {
        No::Nome(n) => l.push(n),
        No::Filtra(n, _) | No::TiraFiltro(n, _) | No::Ajusta(n, _) | No::Tira(n, _) => ditos(n, l),
        No::Soma(a, b) | No::Cruza(a, b) => {
            ditos(a, l);
            ditos(b, l);
        }
        _ => {}
    }
}

/// Quanto da área, em %, tem o outro lado de uma parede fina também nela, sem os
/// dois lados se ligarem: é sinal de que ela passou pelo ar, e não pela superfície.
fn atravessou(b: &Busca, area: &Area) -> f64 {
    const FINA: f64 = 4.0;
    const PROVAS: usize = 3000;
    let (mut passou, mut total) = (0.0, 0.0);
    for ((p, a), arvore) in b.t.peles.iter().zip(area).zip(b.t.arvores()) {
        let (de, tamanho) = p.pedacos(a);
        let faces: Vec<u32> = (0..a.len() as u32).filter(|&f| a[f as usize]).collect();
        for &f in faces.iter().step_by(faces.len().div_ceil(PROVAS).max(1)) {
            let mm = p.area(f);
            total += mm;
            if tamanho.len() < 2 {
                continue;
            }
            let n = p.normal(f);
            let outro = arvore.raio(p.centro(f) - n * 1e-3, -n, FINA);
            if outro.is_some_and(|o| {
                let o = o.face as usize;
                a[o] && de[o] != de[f as usize]
            }) {
                passou += mm;
            }
        }
    }
    if total > 0.0 {
        100.0 * passou / total
    } else {
        0.0
    }
}

impl fmt::Display for Recibo {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        const CABEM: usize = 5;
        let lista = |l: &[(String, f64)], u: &str| {
            let mais = l.len().saturating_sub(CABEM);
            let mut t: Vec<String> = l
                .iter()
                .take(CABEM)
                .map(|(n, x)| format!("{n} {x:.0}{u}"))
                .collect();
            if mais > 0 {
                t.push(format!("e mais {mais}"));
            }
            t.join(", ")
        };
        let t = &self.tamanho;
        writeln!(f, "entendi: {}", self.entendi)?;
        writeln!(f, "pega: {}", lista(&self.partes, "%"))?;
        writeln!(f, "lado: {}", self.lado.por_extenso())?;
        writeln!(
            f,
            "tamanho: {}, {} mm², altura de {} a {} mm",
            medidas(t),
            mm(t.area_mm2.round()),
            mm((t.minimo[2] * 10.0).round() / 10.0),
            mm((t.maximo[2] * 10.0).round() / 10.0)
        )?;
        write!(f, "pedaços: {}", self.pedacos)?;
        if self.pedacos > 1 {
            write!(f, ", o maior com {:.0}% dela", self.maior_pedaco_pct)?;
        }
        if !self.vizinhas.is_empty() {
            write!(f, "\nvizinhas: {}", lista(&self.vizinhas, " mm"))?;
        }
        for a in self.alertas.iter().take(4) {
            write!(f, "\nalerta: {a}")?;
        }
        Ok(())
    }
}

/// O que quem pede sabe da área antes de ver: "um pedaço, só a mão direita, até 15 mm".
#[derive(Clone, Debug, PartialEq)]
pub struct Expectativa(Vec<Espera>);

#[derive(Clone, Debug, PartialEq)]
enum Espera {
    Pedacos([usize; 2]),
    /// Lado maior da área, em mm.
    Tamanho([f64; 2]),
    Mm2([f64; 2]),
    /// Nada fora disto.
    So(String),
    /// Nada disto.
    Sem(String),
}

fn quantos(p: &str) -> Option<f64> {
    let nomes = ["zero", "um", "dois", "tres", "quatro", "cinco", "seis"];
    let feminino = ["", "uma", "duas"];
    let n = |l: &[&str]| l.iter().position(|n| *n == p).map(|n| n as f64);
    let n = n(&nomes).or_else(|| n(&feminino));
    n.or_else(|| p.replace(',', ".").parse().ok())
}

impl Expectativa {
    /// Parte que não se entende é erro: uma conferência que não confere engana.
    pub fn ler(texto: &str) -> Result<Self, String> {
        // A vírgula dos decimais não separa.
        let l: Result<Vec<Espera>, String> = texto
            .split(", ")
            .flat_map(|t| t.split(';'))
            .map(|t| t.trim().trim_end_matches([',', '.']))
            .filter(|t| !t.is_empty())
            .map(Self::uma)
            .collect();
        let l = l?;
        if l.is_empty() {
            return Err("a expectativa está vazia".into());
        }
        Ok(Self(l))
    }

    fn uma(dita: &str) -> Result<Espera, String> {
        let limpa = limpo(dita);
        for (inicio, so) in [
            ("so ", true),
            ("somente ", true),
            ("apenas ", true),
            ("sem ", false),
        ] {
            if let Some(r) = limpa.strip_prefix(inicio) {
                let r = &dita[dita.len() - resto(dita, r)..];
                return Ok(if so {
                    Espera::So(r.into())
                } else {
                    Espera::Sem(r.into())
                });
            }
        }
        let mut l: Vec<&str> = limpa.split_whitespace().collect();
        // "até" e "pelo menos" dizem de que lado do número a conta passa.
        let (mut ate, mut desde) = (false, false);
        while let Some(&p) = l.first() {
            match p {
                "ate" | "maximo" => ate = true,
                "pelo" | "minimo" => desde = true,
                "menos" | "no" | "de" => {}
                _ => break,
            }
            l.remove(0);
        }
        let erro = || {
            format!(
                "não entendi \"{dita}\" na expectativa. Use \"um pedaço\", \"só a mão direita\", \"sem a gola\", \"até 15 mm\" ou \"pelo menos 40 mm²\""
            )
        };
        let [n, ref resto @ ..] = l[..] else {
            return Err(erro());
        };
        // "15mm" é o mesmo que "15 mm".
        let junto = n.trim_end_matches(char::is_alphabetic);
        let (n, unidade) = match resto {
            [] if quantos(junto).is_some() => (junto, &n[junto.len()..]),
            [u] => (n, *u),
            _ => return Err(erro()),
        };
        let n = quantos(n).ok_or_else(erro)?;
        let faixa = |folga: f64| match (ate, desde) {
            (true, false) => [0.0, n],
            (false, true) => [n, f64::INFINITY],
            // Sem dizer o lado, o número vale com uma folga.
            _ => [n * (1.0 - folga), n * (1.0 + folga)],
        };
        Ok(match unidade {
            "pedaco" | "pedacos" => {
                let [a, b] = faixa(0.0);
                Espera::Pedacos([a as usize, b.min(1e9) as usize])
            }
            "mm" => Espera::Tamanho(faixa(0.1)),
            "mm²" | "mm2" => Espera::Mm2(faixa(0.1)),
            _ => return Err(erro()),
        })
    }

    /// Tudo que não bate. Vazio quando a área é a esperada.
    pub fn conferir(&self, b: &Busca, area: &Area, r: &Recibo) -> Result<Vec<String>, String> {
        /// Quanto pode passar da borda, em %.
        const FOLGA: f64 = 2.0;
        let mut l = Vec::new();
        for e in &self.0 {
            match e {
                Espera::Pedacos([a, c]) => {
                    if !(*a..=*c).contains(&r.pedacos) {
                        l.push(format!(
                            "são {} pedaços, e não {}",
                            r.pedacos,
                            entre(*a as f64, *c as f64)
                        ));
                    }
                }
                Espera::Tamanho([a, c]) => {
                    let (min, max) = (DVec3::from(r.tamanho.minimo), DVec3::from(r.tamanho.maximo));
                    let lado = (max - min).max_element();
                    if !(*a..=*c).contains(&lado) {
                        l.push(format!("tem {lado:.1} mm, e não {} mm", entre(*a, *c)));
                    }
                }
                Espera::Mm2([a, c]) => {
                    let mm2 = r.tamanho.area_mm2;
                    if !(*a..=*c).contains(&mm2) {
                        l.push(format!("tem {mm2:.0} mm², e não {} mm²", entre(*a, *c)));
                    }
                }
                Espera::So(x) | Espera::Sem(x) => {
                    let so = matches!(e, Espera::So(_));
                    let (outra, _) = b.pedir(x).map_err(|e| format!("na expectativa: {e}"))?;
                    let errada = misturar(area, &outra, |a, o| a && o != so);
                    let mm2 = b.t.medir(&errada).map_or(0.0, |t| t.area_mm2);
                    let pct = 100.0 * mm2 / r.tamanho.area_mm2.max(1e-12);
                    if pct > FOLGA {
                        let que = if so { "está fora de" } else { "é de" };
                        l.push(format!("{pct:.0}% da área {que} \"{x}\""));
                    }
                }
            }
        }
        Ok(l)
    }
}

/// Quantos bytes do texto original o fim já limpo ocupa.
fn resto(dita: &str, limpa: &str) -> usize {
    let letras = limpa.chars().count();
    dita.chars().rev().take(letras).map(char::len_utf8).sum()
}

fn entre(a: f64, b: f64) -> String {
    if a > 0.0 && b.is_finite() && a < b {
        format!("de {} a {}", mm(a), mm(b))
    } else if b.is_finite() && a < b {
        format!("até {}", mm(b))
    } else if a < b {
        format!("pelo menos {}", mm(a))
    } else {
        mm(a)
    }
}
