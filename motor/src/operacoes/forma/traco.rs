//! Esculpir com traços de pincel: a operação que leva o traço até a peça.

use crate::operacoes::registro::operacao;
use crate::{
    Cena,
    contrato::{Dado, Operacao, Uso},
    cruzar,
    escultura::{
        barro::Barro,
        borda::{Borda, Trava},
        caminho::Traco,
        pinceis::escolher,
        pincel::{Pincel, TETO_MM},
    },
    obra::Obra,
    onde::{Curva, Onde},
    regiao::Forma,
    zona::Zona,
};
use glam::DVec3;
use rayon::prelude::*;
use schemars::JsonSchema;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

/// Mais traços do que isto num pedido demora demais.
const TRACOS: usize = 500;
/// Se mais do que uma parte destas dos pontos precisa recuar por causa de faces que se
/// atravessam, o traço não cabe no lugar.
const RECUAM: usize = 20;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Tracar {
    /// Os traços, na ordem em que são feitos. Um traço sobe no máximo o pedido, mesmo voltando ao
    /// mesmo lugar: para somar, mande outro traço. Só nos tipos `pontos` e `aerografo`, com
    /// `acumular` no pincel, cada batida soma, até 10 mm por traço; mais do que isso é recusado.
    #[schemars(length(min = 1, max = 500))]
    pub tracos: Vec<Traco>,
    #[serde(skip)]
    #[schemars(skip)]
    prontos: Vec<Pronto>,
}

/// O pincel de um traço, até onde ele leva um ponto, em mm, e a caixa em que pode mexer.
#[derive(Debug)]
struct Pronto {
    pincel: Pincel,
    altura: f64,
    min: DVec3,
    max: DVec3,
}

impl Pronto {
    fn novo(t: &Traco, uso: &Uso) -> Result<Self, String> {
        let pincel = escolher(&t.pincel, &uso.pinceis)?;
        let jeito = pincel.abrir()?;
        let copias = match &t.simetria {
            None => vec![],
            Some(s) => s.copias()?,
        };
        let (mut min, mut max) = (DVec3::INFINITY, DVec3::NEG_INFINITY);
        let batidas = t.batidas(&pincel)?;
        let altura = t.altura(&pincel, &batidas);
        for b in batidas {
            // Encostar pode andar um raio, o tremor outro tanto, e daí se mexe até o alcance.
            let foge = b.foge.map_or(0.0, |f| f[0]);
            let encosta = pincel.raio_mm.max(b.raio) * if foge > 0.0 { 2.0 } else { 1.0 };
            let r = DVec3::splat(encosta + foge + jeito.queda.alcance(b.raio) + altura);
            let mut por = |p: DVec3| (min, max) = (min.min(p - r), max.max(p + r));
            por(b.em);
            copias.iter().for_each(|m| por(m.transform_point3(b.em)));
        }
        Ok(Self {
            pincel,
            altura,
            min,
            max,
        })
    }

    fn dentro(&self, p: DVec3) -> bool {
        p.cmpge(self.min).all() && p.cmple(self.max).all()
    }
}

operacao! {
    Tracar: "traco",
    "esculpe com traços de pincel: sobe ou desce a superfície por onde o pincel passa",
    ["traço", "pincel", "relevo", "vinco à mão", "riscar"],
    altera [Dado::Forma], exige [], ate TETO_MM;

    const JA_DIZ_ONDE: bool = true;
    const PARA_NA_TRAVA: bool = true;

    fn configurar(&mut self, uso: &Uso) -> Result<(), String> {
        let n = self.tracos.len();
        if !(1..=TRACOS).contains(&n) {
            return Err(format!("são {n} traços, e vai de 1 a {TRACOS}"));
        }
        let prontos = self.tracos.iter().zip(1..).map(|(t, k)| {
            Pronto::novo(t, uso).map_err(|e| no_traco(k, n, &e))
        });
        self.prontos = prontos.collect::<Result<_, _>>()?;
        Ok(())
    }

    fn zona(&self) -> Option<Zona> {
        let l = self.prontos.iter();
        let vazia = (DVec3::INFINITY, DVec3::NEG_INFINITY);
        let (a, b) = l.fold(vazia, |m, p| (m.0.min(p.min), m.1.max(p.max)));
        Some(Zona::Forma(Forma::Caixa { min: a.to_array(), max: b.to_array() }))
    }

    fn folga(&self) -> f64 {
        self.prontos.iter().map(|p| p.altura).sum::<f64>() + 0.01
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        self.aplicar_avisando(cena, alvo, onde).map(|_| ())
    }

    fn aplicar_avisando(
        &self,
        cena: &mut Cena,
        alvo: &[usize],
        onde: &Onde,
    ) -> Result<Vec<String>, String> {
        // Quem cada trava segurou, em qualquer dos traços: a peça e o vértice.
        let mut presos = vec![BTreeSet::new(); onde.travas().len()];
        let mut abertas: BTreeMap<usize, Barro> = BTreeMap::new();
        for ((t, p), k) in self.tracos.iter().zip(&self.prontos).zip(1..) {
            let erro = |e: String| no_traco(k, self.tracos.len(), &e);
            let em = DVec3::from(t.pontos[0].medido().em);
            let i = self.peca(cena, alvo, onde, &mut abertas, (em, p)).map_err(erro)?;
            if let Some(b) = abertas.get_mut(&i) {
                b.tracar(&p.pincel, t).map_err(erro)?;
                for (todos, l) in presos.iter_mut().zip(b.presos()) {
                    todos.extend(l.iter().map(|&v| (i, v)));
                }
            }
        }
        let mut parados = vec![0; presos.len()];
        for (i, b) in abertas.into_iter().filter(|x| x.1.mudou()) {
            let antes = Obra::abrir(cena, i).p;
            let era = cena.objetos[i].malha.posicoes.clone();
            b.fechar(cena);
            desatravessar(cena, i, &antes)?;
            let ficou = &cena.objetos[i].malha.posicoes;
            for (n, l) in parados.iter_mut().zip(&presos) {
                let daqui = l.iter().filter(|x| x.0 == i).map(|x| x.1 as usize);
                *n += daqui.filter(|&v| ficou[v] == era[v]).count();
            }
        }
        let l = onde.travas().iter().zip(presos.iter().zip(parados));
        let l = l.filter(|x| !x.1.0.is_empty());
        Ok(l.map(|(t, (l, parados))| diz_presos(&t.nome, l.len(), parados)).collect())
    }
}

impl Tracar {
    /// A peça em que o traço começa. Duas ao alcance do pincel é dúvida, e o motor não escolhe.
    fn peca(
        &self,
        cena: &Cena,
        alvo: &[usize],
        onde: &Onde,
        abertas: &mut BTreeMap<usize, Barro>,
        (em, p): (DVec3, &Pronto),
    ) -> Result<usize, String> {
        let raio = p.pincel.raio_mm;
        let mut l = Vec::new();
        for &i in alvo {
            if alvo.len() > 1 && !perto_da_caixa(cena, i, em, raio) {
                continue;
            }
            let b = match abertas.entry(i) {
                std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::btree_map::Entry::Vacant(e) => {
                    let mut b = Barro::abrir(cena, i, self.livre(cena, i, onde)?)?;
                    b.proteger(self.borda(cena, i, onde));
                    e.insert(b)
                }
            };
            if alvo.len() == 1 || b.mais_perto(em, raio).is_some() {
                l.push(i);
            }
        }
        match l[..] {
            [i] => Ok(i),
            [] => Err(format!(
                "nenhuma peça tem superfície a até {raio} mm de ({:.2}, {:.2}, {:.2})",
                em.x, em.y, em.z
            )),
            _ => {
                let nomes: Vec<&str> = l.iter().map(|&i| cena.objetos[i].nome.as_str()).collect();
                Err(format!(
                    "o traço começa perto de mais de uma peça: {}. Diga qual em objeto",
                    nomes.join(", ")
                ))
            }
        }
    }

    /// A que distância das travas está cada vértice que os traços podem alcançar.
    fn borda(&self, cena: &Cena, i: usize, onde: &Onde) -> Borda {
        if onde.travas().is_empty() {
            return Borda::default();
        }
        let (nome, posta) = (&cena.objetos[i].nome, cena.malha_no_lugar(i));
        let perto: Vec<bool> = (posta.posicoes.par_iter())
            .map(|p| {
                let p = DVec3::from(p.map(f64::from));
                self.prontos.iter().any(|x| x.dentro(p))
            })
            .collect();
        // Até onde a trava muda alguma coisa: um raio para o traço sumir, ou o dobro do que
        // todos os traços juntos levam um ponto, para ele não entrar nela.
        let raio = self.prontos.iter().map(|p| p.pincel.raio_mm);
        let ate = raio.fold(2.0 * Operacao::folga(self), f64::max);
        let travas = onde.travas().iter().map(|t| Trava {
            nome: t.nome.clone(),
            por: t.por.clone(),
            mm: t.distancias(nome, &posta, &perto, ate),
        });
        Borda::nova(travas.collect(), &cena.objetos[i].malha.posicoes)
    }

    /// Quanto cada vértice pode andar pela área do pedido. Vazio quando ela cobre os traços.
    fn livre(&self, cena: &Cena, i: usize, onde: &Onde) -> Result<Vec<f32>, String> {
        let m = cena.matriz(i);
        let posicoes = &cena.objetos[i].malha.posicoes;
        let Some(area) = onde.na(cena, i) else {
            return Err(format!("a área não passa por {}", cena.objetos[i].nome));
        };
        let solta = area.pesos.is_empty()
            && posicoes.iter().zip(&area.vertices).all(|(p, dentro)| {
                let p = m.transform_point3(DVec3::from(p.map(f64::from)));
                *dentro || !self.prontos.iter().any(|x| x.dentro(p))
            });
        if solta {
            return Ok(vec![]);
        }
        // O traço some aos poucos até a borda, em até um raio.
        let raio = self.prontos.iter().map(|p| p.pincel.raio_mm);
        let raio = raio.fold(0.0, f64::max);
        let pesos = onde.pesar(cena, &[i], Some(raio), Curva::Suave)?;
        #[allow(clippy::cast_possible_truncation)]
        let l = (0..posicoes.len()).map(|v| pesos.de(0, v) as f32);
        Ok(l.collect())
    }
}

/// Quantos pontos a trava segurou, e quantos deles não saíram do lugar.
fn diz_presos(nome: &str, n: usize, parados: usize) -> String {
    let diz = if n == 1 {
        format!("1 ponto ficou preso pela área travada {nome}")
    } else {
        format!("{n} pontos ficaram presos pela área travada {nome}")
    };
    if parados == n {
        diz
    } else {
        format!(
            "{diz} ({parados} não andaram, {} andaram menos)",
            n - parados
        )
    }
}

fn no_traco(k: usize, n: usize, e: &str) -> String {
    if n == 1 {
        e.to_owned()
    } else {
        format!("traço {k} de {n}: {e}")
    }
}

fn perto_da_caixa(cena: &Cena, i: usize, p: DVec3, raio: f64) -> bool {
    let d = cena.malha_no_lugar(i).medir();
    let (a, b) = (DVec3::from(d.minimo), DVec3::from(d.maximo));
    p.distance(p.clamp(a, b)) <= raio
}

/// Traz de volta quem passou a atravessar outra parte da peça.
fn desatravessar(cena: &mut Cena, i: usize, antes: &[DVec3]) -> Result<(), String> {
    let mut o = Obra::abrir(cena, i);
    let feita = o.p.clone();
    cruzar::recuar(&mut o, antes);
    let conta = |l: &[DVec3]| feita.iter().zip(l).filter(|x| x.0 != x.1).count();
    let (recuaram, andaram) = (conta(&o.p), conta(antes));
    if recuaram == 0 {
        return Ok(());
    }
    if recuaram * RECUAM > andaram {
        return Err(format!(
            "o traço faria a superfície atravessar outra parte de {}: {recuaram} de {andaram} \
             pontos. Diminua a altura ou o raio",
            cena.objetos[i].nome
        ));
    }
    o.fechar(cena, i);
    Ok(())
}
