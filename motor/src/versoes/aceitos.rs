//! O problema que a pessoa olhou e aceitou, com o motivo. Continua aceito nas versões
//! seguintes, até piorar ou mudar de lugar: aí o motor volta a perguntar.
//!
//! O `aceitando parede` também vira aceite. Quem o escreve não espera uma análise inteira: a
//! versão guarda só em que peças ele mexeu, e a primeira análise dela acha os problemas.

use crate::{
    Cena, Malha,
    analise::Relatorio,
    data::agora,
    imprimir::Achado,
    problemas::{Lista, Problema, mesmo, piorou},
    trabalho::{Trabalho, gravar_json, ler_json},
};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

const ARQUIVO: &str = "aceitos.json";
/// O `aceitando parede` das versões que ainda não foram analisadas.
const A_RESOLVER: &str = "paredes_aceitas.json";
/// Até quanto uma distância muda, em mm, numa peça que só foi levada de lugar.
const SO_LEVADA: f64 = 1e-3;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Aceito {
    /// Como ele era quando foi aceito.
    pub problema: Problema,
    pub motivo: String,
    pub versao: String,
    pub em: String,
    /// Veio do `aceitando parede`: só vale na versão dele e nas que saem dela.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub da_versao: bool,
    /// O aceite que este cobriu, e que continua valendo nas outras versões.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub antes: Option<Box<Aceito>>,
}

/// As peças em que uma versão mexeu aceitando parede fina, e o porquê.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParedeAceita {
    pub pecas: Vec<String>,
    pub motivo: String,
}

/// Pelo código do problema.
pub type Aceitos = BTreeMap<String, Aceito>;

/// Quantos pontos a mais, em parte dos de antes, já é um problema maior.
const CRESCEU: f64 = 1.25;

impl Aceito {
    /// Por que o aceite não vale mais para o problema de agora.
    pub fn mudou(&self, agora: &Problema) -> Option<&'static str> {
        let (era, e) = (&self.problema.achado, &agora.achado);
        if mesmo(era, e).is_none() {
            return Some("mudou de lugar");
        }
        let pontos = era.pontos.zip(e.pontos);
        let cresceu = pontos.is_some_and(|(a, b)| b as f64 > a as f64 * CRESCEU);
        (piorou(era, e) || cresceu || e.impede && !era.impede).then_some("piorou")
    }
}

impl Trabalho {
    pub fn aceitos(&self) -> Result<Aceitos, String> {
        ler_json(&self.pasta.join(ARQUIVO))
    }

    /// Os que valem para esta versão. O de `aceitando parede` não passa para outro ramo.
    pub fn aceitos_em(&self, versao: &str) -> Result<Aceitos, String> {
        let linhagem = self.linhagem(versao);
        let vale = |a: Aceito| {
            let mut a = Some(a);
            while let Some(x) = a.take_if(|x| x.da_versao && !linhagem.contains(&&*x.versao)) {
                a = x.antes.map(|x| *x);
            }
            a
        };
        let l = self.aceitos()?.into_iter();
        Ok(l.filter_map(|(c, a)| Some((c, vale(a)?))).collect())
    }

    /// A versão e as de que ela veio, da mais nova para a mais velha.
    fn linhagem(&self, versao: &str) -> Vec<&str> {
        let mut l: Vec<&str> = Vec::new();
        let mut v = self.versao(versao).ok();
        while let Some(x) = v.filter(|x| !l.contains(&&*x.versao)) {
            l.push(&x.versao);
            v = x.base.as_deref().and_then(|b| self.versao(b).ok());
        }
        l
    }

    /// Guarda o `aceitando parede` de uma versão nova, para a primeira análise dela resolver.
    pub fn anotar_parede(&self, versao: &str, p: ParedeAceita) -> Result<(), String> {
        let mut l = a_resolver(&self.pasta)?;
        l.insert(versao.into(), p);
        gravar_json(&self.pasta.join(A_RESOLVER), &l)
    }

    /// As versões de que esta veio, e ela, que esperam uma análise: a mais velha primeiro.
    pub fn paredes_a_resolver(&self, versao: &str) -> Result<Vec<String>, String> {
        let espera = a_resolver(&self.pasta)?;
        let l = self.linhagem(versao).into_iter().rev();
        let l = l.filter(|v| espera.contains_key(*v));
        Ok(l.map(str::to_owned).collect())
    }

    /// Aceita estes problemas da lista. Código que não está nela é erro, e nada é guardado.
    pub fn aceitar_problemas(
        &self,
        lista: &Lista,
        quais: &[String],
        motivo: &str,
    ) -> Result<Vec<String>, String> {
        if motivo.trim().is_empty() {
            return Err("falta o motivo: aceitar P3 porque \"...\"".into());
        }
        let mut todos = self.aceitos()?;
        let mut feitos = Vec::new();
        for c in quais {
            let p = lista.achar(c)?;
            feitos.push(p.codigo.clone());
            todos.insert(
                p.codigo.clone(),
                Aceito {
                    problema: p.clone(),
                    motivo: motivo.trim().into(),
                    versao: lista.versao.clone(),
                    em: agora(),
                    da_versao: false,
                    antes: None,
                },
            );
        }
        gravar_json(&self.pasta.join(ARQUIVO), &todos)?;
        Ok(feitos)
    }

    pub fn deixar_de_aceitar(&self, quais: &[String]) -> Result<(), String> {
        let mut todos = self.aceitos()?;
        for c in quais {
            if todos.remove(&c.trim().to_uppercase()).is_none() {
                let l: Vec<&str> = todos.keys().map(String::as_str).collect();
                return Err(match l.is_empty() {
                    true => format!("{c} não está aceito: não há nenhum aceito"),
                    false => format!("{c} não está aceito. Aceitos: {}", l.join(", ")),
                });
            }
        }
        gravar_json(&self.pasta.join(ARQUIVO), &todos)
    }
}

fn a_resolver(pasta: &Path) -> Result<BTreeMap<String, ParedeAceita>, String> {
    ler_json(&pasta.join(A_RESOLVER))
}

/// Se o problema é de parede, pela medida da regra dele.
pub fn de_parede(r: &Relatorio, a: &Achado) -> bool {
    let regra = r.regras.get(&a.regra);
    regra.is_some_and(|x| x.medida.starts_with("parede"))
}

/// Aceita os problemas de parede que o `aceitando parede` da versão da lista deixou nas peças
/// dele. Só acontece uma vez: quem deixar de aceitar um deles não o vê voltar.
pub fn resolver_parede(pasta: &Path, lista: &Lista, r: &Relatorio) -> Result<(), String> {
    let mut espera = a_resolver(pasta)?;
    let Some(p) = espera.remove(&lista.versao) else {
        return Ok(());
    };
    let onde = pasta.join(ARQUIVO);
    let mut todos: Aceitos = ler_json(&onde)?;
    let dela = |x: &&Problema| p.pecas.contains(&x.achado.peca) && de_parede(r, &x.achado);
    for x in lista.itens.iter().filter(dela) {
        let antes = todos.remove(&x.codigo).map(Box::new);
        let novo = Aceito {
            problema: x.clone(),
            motivo: p.motivo.clone(),
            versao: lista.versao.clone(),
            em: agora(),
            da_versao: true,
            antes,
        };
        todos.insert(x.codigo.clone(), novo);
    }
    gravar_json(&onde, &todos)?;
    gravar_json(&pasta.join(A_RESOLVER), &espera)
}

/// As peças de `depois` que são novas ou mudaram de forma. A que só foi levada de lugar não
/// conta, nem o objeto real. As duas cenas têm as peças no lugar.
pub(super) fn mexidas(antes: &Cena, depois: &Cena) -> Vec<String> {
    let igual = |o: &crate::Objeto| {
        let a = antes.objetos.iter().find(|a| a.nome == o.nome);
        a.is_some_and(|a| so_levada(&a.malha, &o.malha))
    };
    let l = depois.objetos.iter().filter(|o| !o.e_real() && !igual(o));
    l.map(|o| o.nome.clone()).collect()
}

/// Mesma peça, em outro lugar ou virada: a distância até os pontos extremos não muda.
fn so_levada(a: &Malha, b: &Malha) -> bool {
    if a.triangulos != b.triangulos || a.posicoes.len() != b.posicoes.len() {
        return false;
    }
    if a.posicoes == b.posicoes {
        return true;
    }
    let ponto = |m: &Malha, i: usize| DVec3::from(m.posicoes[i].map(f64::from));
    let extremos = (0..3).flat_map(|e| {
        let ordem = move |x: &usize, y: &usize| a.posicoes[*x][e].total_cmp(&a.posicoes[*y][e]);
        let todos = 0..a.posicoes.len();
        [todos.clone().min_by(ordem), todos.max_by(ordem)]
    });
    let extremos: Vec<usize> = extremos.flatten().collect();
    (0..a.posicoes.len()).all(|i| {
        extremos.iter().all(|&e| {
            let longe = |m| ponto(m, i).distance(ponto(m, e));
            (longe(a) - longe(b)).abs() <= SO_LEVADA
        })
    })
}

/// O que ainda pede uma decisão, o que já está aceito, e o que voltou a perguntar, com o porquê.
pub fn repartir<'a>(
    lista: &'a Lista,
    aceitos: &'a Aceitos,
) -> (Vec<&'a Problema>, Vec<&'a Aceito>, Vec<String>) {
    let (mut abertos, mut valem, mut voltaram) = (vec![], vec![], vec![]);
    for p in &lista.itens {
        match aceitos.get(&p.codigo) {
            None => abertos.push(p),
            Some(a) => match a.mudou(p) {
                None => valem.push(a),
                Some(porque) => {
                    abertos.push(p);
                    voltaram.push(format!(
                        "{} tinha sido aceito na {} (\"{}\"), e {porque}",
                        p.codigo, a.versao, a.motivo
                    ));
                }
            },
        }
    }
    (abertos, valem, voltaram)
}
