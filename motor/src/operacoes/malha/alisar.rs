//! Alisar com o sistema de equações: vinco, faixa áspera e a emenda de um tubo no corpo.

use crate::operacoes::{
    furos::{assentar, de_leve, dez, dois},
    registro::operacao,
};
use crate::{
    Cena,
    alisamento::{Peso, crescer, presos},
    contrato::{Dado, Exigencia, Operacao},
    cruzar::{recuar, recuar_menos},
    obra::Obra,
    onde::{Onde, suave},
    regiao::Forma,
    zona::Zona,
};
use glam::DVec3;
use rayon::prelude::*;
use schemars::JsonSchema;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

/// Quanto pesa cada vizinho.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Laplaciano {
    /// Todos iguais: aguenta triângulo ruim.
    #[default]
    Uniforme,
    /// Pelos ângulos: não depende de como a malha foi cortada.
    Cot,
}

impl Laplaciano {
    pub(in crate::operacoes) fn peso(self) -> Peso {
        match self {
            Self::Uniforme => Peso::Igual,
            Self::Cot => Peso::Angulo,
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FairingLocal {
    /// `fair` refaz a faixa pela curva de quem está em volta, `taubin` só tira o ruído e
    /// `limpar` refaz só onde a dobra passa de `aspereza_graus`.
    #[serde(default)]
    pub metodo: Metodo,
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
    /// Voltas de vértices em volta da área que se ajeitam cada vez menos.
    #[serde(default)]
    #[schemars(range(min = 0, max = 10))]
    pub aneis: u32,
    /// Passadas do `taubin`.
    #[serde(default = "dez")]
    #[schemars(range(min = 1, max = 200))]
    pub taubin: u32,
    /// Dobra acima disto é refeita no método `limpar`.
    #[serde(default = "trinta")]
    #[schemars(range(min = 1.0, max = 179.0))]
    pub aspereza_graus: f64,
    /// Faixa mais larga do que isto perderia a forma, e é recusada.
    #[serde(default = "quatro_mm")]
    #[schemars(range(min = 0.1, max = 100.0))]
    pub largura_max_mm: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Metodo {
    #[default]
    Fair,
    Taubin,
    Limpar,
}

fn trinta() -> f64 {
    30.0
}

fn quatro_mm() -> f64 {
    4.0
}

operacao! {
    FairingLocal: "fairing_local",
    "alisa um vinco ou uma faixa áspera seguindo a curva de quem está em volta",
    ["vinco", "alisar vinco", "marca", "emenda aparece", "faixa áspera", "fairing"],
    altera [Dado::Forma], exige [Exigencia::ZonaLocal], ate 10.0;

    fn folga(&self) -> f64 {
        self.largura_max_mm
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let mut mexeu = false;
        for (i, p) in onde.pedacos(cena, alvo)? {
            let mut o = Obra::abrir(cena, i);
            let viz = o.vizinhanca();
            let presos = presos(&viz, o.p.len());
            // Quem tem face fora da área é a borda dela, e segura o resto.
            let livre = |v: &u32| {
                let l = viz.faces_do_vertice(*v);
                !presos[*v as usize] && !l.is_empty() && l.iter().all(|&f| p.faces[f as usize])
            };
            let mut livres: BTreeSet<u32> = (0..o.p.len() as u32).filter(livre).collect();
            if self.metodo == Metodo::Limpar {
                let asperos = asperos(&o, self.aspereza_graus);
                let l: BTreeSet<u32> = livres.intersection(&asperos).copied().collect();
                livres = crescer(&o, &viz, &l, 1).intersection(&livres).copied().collect();
            }
            if livres.is_empty() {
                continue;
            }
            let nome = &cena.objetos[i].nome;
            let borda: BTreeSet<u32> = &crescer(&o, &viz, &livres, 1) - &livres;
            if borda.is_empty() {
                return Err(format!(
                    "{nome}: a área é uma casca inteira, sem borda que segure a forma. Use suavizar"
                ));
            }
            let largura = largura(&o, &livres, &borda);
            if largura > self.largura_max_mm {
                return Err(format!(
                    "{nome}: a faixa tem {largura:.1} mm de largura, e acima de {} ela perderia a \
                     forma. Diminua a área ou aumente largura_max_mm",
                    self.largura_max_mm
                ));
            }
            if self.metodo == Metodo::Taubin {
                let pesos = livres.iter().map(|&v| (v, 1.0)).collect();
                let antes = o.p.clone();
                crate::alisamento::passadas(&mut o, &viz, &pesos, self.taubin, 0.5, true);
                recuar(&mut o, &antes);
            } else {
                let conta = (self.ordem, self.laplaciano, self.reg);
                assentar(&mut o, &livres, self.aneis, conta, 0)?;
            }
            mexeu = true;
            o.fechar(cena, i);
        }
        if mexeu {
            Ok(())
        } else if self.metodo == Metodo::Limpar {
            Err(format!("nenhuma dobra acima de {} graus nesta área", self.aspereza_graus))
        } else {
            Err("a área é estreita demais: nenhum vértice fica inteiro dentro dela".into())
        }
    }
}

/// O dobro da distância do vértice mais fundo até a borda.
fn largura(o: &Obra, livres: &BTreeSet<u32>, borda: &BTreeSet<u32>) -> f64 {
    let borda: Vec<DVec3> = borda.iter().map(|&v| o.p[v as usize]).collect();
    let l = livres.par_iter().map(|&v| {
        let p = o.p[v as usize];
        borda
            .iter()
            .map(|q| p.distance_squared(*q))
            .fold(f64::MAX, f64::min)
    });
    2.0 * l.reduce(|| 0.0, f64::max).sqrt()
}

/// Os vértices das arestas em que a superfície dobra mais do que `graus`.
fn asperos(o: &Obra, graus: f64) -> BTreeSet<u32> {
    let viz = o.vizinhanca();
    let limite = graus.to_radians().cos();
    let dobra = |i: u32| {
        let l = viz.faces_da_aresta(i);
        l.len() == 2 && o.normal(l[0]).dot(o.normal(l[1])) < limite
    };
    let l = (0..).zip(viz.arestas()).filter(|x| dobra(x.0));
    l.flat_map(|x| x.1.vertices).collect()
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EmendaTuboSmin {
    /// Uma ponta da linha do meio do tubo.
    pub p0: [f64; 3],
    /// A outra ponta.
    pub p1: [f64; 3],
    /// Meia largura do tubo.
    #[serde(default = "meio")]
    #[schemars(range(min = 0.05, max = 100.0))]
    pub rx: f64,
    /// Meia altura do tubo.
    #[serde(default = "meio")]
    #[schemars(range(min = 0.05, max = 100.0))]
    pub ry: f64,
    /// Em quantos mm em volta do tubo o corpo sobe até ele.
    #[serde(default = "tres_decimos")]
    #[schemars(range(min = 0.01, max = 20.0))]
    pub k: f64,
    /// Ninguém sobe mais do que isto.
    #[serde(default = "um")]
    #[schemars(range(min = 0.01, max = 20.0))]
    pub max_mm: f64,
    /// Para a emenda sumir aos poucos: `{"eixo": "z", "de": 10, "ate": 12}`.
    pub rampa: Option<Rampa>,
    /// Passadas que alisam o quanto cada um sobe.
    #[serde(default = "tres")]
    #[schemars(range(min = 0, max = 50))]
    pub liso: u32,
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Rampa {
    /// Em que eixo a subida cresce.
    pub eixo: crate::operacoes::Eixo,
    /// Aqui não sobe nada.
    pub de: f64,
    /// Daqui em diante sobe por inteiro.
    pub ate: f64,
}

fn meio() -> f64 {
    0.5
}

fn um() -> f64 {
    1.0
}

fn tres() -> u32 {
    3
}

fn tres_decimos() -> f64 {
    0.3
}

operacao! {
    EmendaTuboSmin: "emenda_tubo_smin",
    "faz o corpo subir até um tubo encostado nele, com a curva de uma solda",
    ["emenda", "solda", "tubo", "fio", "canto vivo", "encher o canto"],
    altera [Dado::Forma], exige [], ate 20.0;

    const JA_DIZ_ONDE: bool = true;

    fn zona(&self) -> Option<Zona> {
        let (a, b) = (DVec3::from(self.p0), DVec3::from(self.p1));
        let r = DVec3::splat(self.rx.max(self.ry) + self.k + self.max_mm);
        Some(Zona::Forma(Forma::Caixa {
            min: (a.min(b) - r).to_array(),
            max: (a.max(b) + r).to_array(),
        }))
    }

    fn folga(&self) -> f64 {
        self.max_mm
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let (a, b) = (DVec3::from(self.p0), DVec3::from(self.p1));
        let eixo = (b - a).try_normalize().ok_or("p0 e p1 são o mesmo ponto")?;
        if self.rampa.is_some_and(|r| r.de == r.ate) {
            return Err("a rampa precisa de de e ate diferentes".into());
        }
        // A largura do tubo fica deitada, e a altura, em pé.
        let x = eixo.cross(DVec3::Z).try_normalize().unwrap_or(DVec3::X);
        let y = x.cross(eixo);
        let comprimento = a.distance(b);
        let tubo = |p: DVec3| {
            let q = p - a;
            let s = q.dot(eixo);
            let fora = s - s.clamp(0.0, comprimento);
            let r = (q.dot(x) / self.rx).hypot(q.dot(y) / self.ry);
            ((r - 1.0) * (self.rx * self.ry).sqrt()).max(fora.abs())
        };
        // A parede do próprio tubo, se ele já está na peça: ela fica parada, e o corpo entra
        // nela de propósito, que é a solda.
        let perto = self.rx.max(self.ry) * 0.05;
        let parede = |p: DVec3, n: DVec3| {
            let fora = (p - a).reject_from_normalized(eixo).normalize_or_zero();
            // De lado ela olha para fora do tubo; nas pontas, para o comprimento dele.
            let olha = n.dot(fora) > 0.3 || n.dot(eixo).abs() > 0.9;
            tubo(p).abs() < perto && olha
        };
        let mut subiu = 0;
        for (i, area) in onde.pedacos(cena, alvo)? {
            let mut o = Obra::abrir(cena, i);
            let viz = o.vizinhanca();
            let presos = presos(&viz, o.p.len());
            let n = o.normais(&|_| true);
            let quanto = |v: usize| -> Option<(u32, f64)> {
                let p = o.p[v];
                if !area.vertices[v] || presos[v] || n[v] == DVec3::ZERO || tubo(p) >= self.k {
                    return None;
                }
                let f = |t: f64| smin(t, tubo(p + n[v] * t), self.k);
                if parede(p, n[v]) {
                    return None;
                }
                // Quem está fundo no tubo já some dentro dele.
                if f(self.max_mm) < 0.0 {
                    return None;
                }
                let (mut de, mut ate) = (0.0, self.max_mm);
                for _ in 0..40 {
                    let meio = (de + ate) / 2.0;
                    if f(meio) < 0.0 { de = meio } else { ate = meio }
                }
                let r = self.rampa.map_or(1.0, |r| {
                    let c = p[r.eixo as usize];
                    suave((c - r.de) / (r.ate - r.de))
                });
                (ate * r > 1e-6).then_some((v as u32, ate * r))
            };
            let mut l: BTreeMap<u32, f64> = (0..o.p.len()).into_par_iter().filter_map(quanto).collect();
            if l.is_empty() {
                continue;
            }
            subiu += l.len();
            let quem: Vec<u32> = l.keys().copied().collect();
            let volta = crate::alisamento::vizinhos(&o, &viz, &quem);
            for _ in 0..self.liso {
                let novo: Vec<f64> = (quem.iter().zip(&volta))
                    .map(|(v, w)| {
                        let soma: f64 = w.iter().map(|w| l.get(w).copied().unwrap_or(0.0)).sum();
                        (l[v] + soma / w.len().max(1) as f64) / 2.0
                    })
                    .collect();
                quem.iter().zip(novo).for_each(|(&v, t)| {
                    l.insert(v, t);
                });
            }
            let antes = o.p.clone();
            for (v, t) in l {
                o.p[v as usize] += n[v as usize] * t;
            }
            let no_tubo = |o: &Obra, f: u32| {
                let n = o.vetor(f).normalize_or_zero();
                o.cantos(f).iter().all(|p| parede(*p, n))
            };
            recuar_menos(&mut o, &antes, &no_tubo);
            o.fechar(cena, i);
        }
        if subiu == 0 {
            return Err(format!(
                "nenhum ponto da superfície está a até {} mm deste tubo: confira p0, p1 e k",
                self.k
            ));
        }
        Ok(())
    }
}

/// O menor dos dois, com a passagem arredondada em `k` mm.
fn smin(a: f64, b: f64, k: f64) -> f64 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k / 4.0
}
