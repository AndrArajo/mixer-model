//! Busca com nome: `chamar "pontas finas" = partes onde parede < 0.8`. O que se guarda é a
//! pergunta, e não a resposta: a conta é refeita em cada figura em que o nome é usado.

use crate::{
    Cena,
    escolher::escolher,
    frase::limpo,
    guia::Guia,
    linha::{self, CAMPOS, Condicao, Lugar, Nomes, da_condicao},
    trabalho::{Trabalho, gravar_json, ler_json},
    verbos::Recusa,
    zona::Zona,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const ARQUIVO: &str = "buscas.json";

/// O que um nome quer dizer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Busca {
    /// As partes que passam nesta condição.
    Partes(String),
    /// Uma área em palavras.
    Area(String),
}

pub type Buscas = BTreeMap<String, Busca>;

/// Os pedaços de uma área em palavras: o que é nome vem com `true`, e o que junta, com `false`.
fn pedacos(t: &str) -> Vec<(&str, bool)> {
    let mut l = Vec::new();
    let mut de = 0;
    let mut cortar = |a: usize, b: usize| {
        l.push((&t[de..a], true));
        l.push((&t[a..b], false));
        de = b;
    };
    let branco = |i: usize, c: Option<char>| i == 0 || c.is_none_or(char::is_whitespace);
    for (i, c) in t.char_indices() {
        let fim = i + c.len_utf8();
        let (antes, depois) = (t[..i].chars().next_back(), t[fim..].chars().next());
        let sozinho = branco(i, antes) && depois.is_none_or(char::is_whitespace);
        if "+&,()".contains(c) || "-eE".contains(c) && sozinho {
            cortar(i, fim);
        }
    }
    l.push((&t[de..], true));
    l
}

/// Troca em `texto` cada nome de `valem` pelo que ele quer dizer, entre parênteses.
pub fn trocar(texto: &str, valem: &BTreeMap<String, String>) -> Option<String> {
    let mut mudou = false;
    let mut t = String::new();
    for (p, nome) in pedacos(texto) {
        let quer = limpo(p);
        let achada = valem.iter().find(|(n, _)| nome && limpo(n) == quer);
        match achada {
            Some((_, v)) => {
                mudou = true;
                let antes = &p[..p.len() - p.trim_start().len()];
                let depois = &p[p.trim_end().len()..];
                t += &format!("{antes}({v}){depois}");
            }
            None => t += p,
        }
    }
    mudou.then_some(t)
}

/// As buscas que este texto de área usa.
fn usadas<'a>(texto: &str, todas: &'a Buscas) -> Vec<&'a str> {
    let ditos: Vec<String> = pedacos(texto)
        .into_iter()
        .filter(|p| p.1)
        .map(|p| limpo(p.0))
        .collect();
    let l = todas.keys().filter(|n| ditos.contains(&limpo(n)));
    l.map(String::as_str).collect()
}

/// Os textos de área que a própria busca usa.
fn textos(b: &Busca) -> Vec<String> {
    match b {
        Busca::Area(a) => vec![a.clone()],
        Busca::Partes(c) => match Condicao::ler_com(c, &CAMPOS) {
            Ok(c) => da_condicao(&c),
            Err(_) => vec![],
        },
    }
}

/// O que cada busca usada nestes textos pega na figura `posta`. As de dentro vêm primeiro.
pub fn resolver(
    ditos: &[String],
    todas: &Buscas,
    posta: &Cena,
    guia: &mut Guia,
    nomes: &Nomes,
) -> Result<Vec<String>, Recusa> {
    let mut notas = Vec::new();
    for t in ditos {
        for n in usadas(t, todas) {
            if guia.buscas.contains_key(n) {
                continue;
            }
            let b = &todas[n];
            notas.extend(resolver(&textos(b), todas, posta, guia, nomes)?);
            let vale = match b {
                Busca::Area(a) => trocar(a, &guia.buscas).unwrap_or_else(|| a.clone()),
                Busca::Partes(c) => {
                    let c = Condicao::ler_com(c, &CAMPOS)?;
                    let l = Lugar {
                        area: linha::Area::Partes,
                        onde: None,
                        espera: None,
                    };
                    let e = escolher(&l, &c, posta, guia, nomes).map_err(|mut e| {
                        e.motivo = format!("a busca \"{n}\": {}", e.motivo);
                        e
                    })?;
                    notas.push(format!("\"{n}\" agora é {}", e.nota));
                    match e.zona {
                        Zona::Area(a) => a,
                        _ => return Err(format!("a busca \"{n}\" não deu uma área").into()),
                    }
                }
            };
            guia.buscas.insert(n.to_owned(), vale);
        }
    }
    Ok(notas)
}

/// As áreas em palavras de um lugar.
pub(super) fn do_lugar(l: &Lugar) -> Vec<String> {
    let mut t = match &l.area {
        linha::Area::Zona(Zona::Area(a) | Zona::Nome(a)) => vec![a.clone()],
        _ => vec![],
    };
    t.extend(l.onde.iter().flat_map(da_condicao));
    t
}

impl Trabalho {
    /// O guia que também conhece as buscas usadas nestes textos, com o que cada uma pega na
    /// figura `posta`. O erro de dentro é a recusa.
    pub fn guia_com(
        &self,
        ditos: &[String],
        posta: &Cena,
        nomes: &Nomes,
    ) -> Result<Result<(Guia, Vec<String>), Recusa>, String> {
        let mut guia = self.guia()?;
        let todas = self.buscas()?;
        if todas.is_empty() {
            return Ok(Ok((guia, vec![])));
        }
        let notas = resolver(ditos, &todas, posta, &mut guia, nomes);
        Ok(notas.map(|n| (guia, n)))
    }

    pub fn buscas(&self) -> Result<Buscas, String> {
        ler_json(&self.pasta.join(ARQUIVO))
    }

    /// Guarda uma busca. Nome que já é de uma área ou que depende dele mesmo é recusado.
    pub fn chamar(&self, nome: &str, b: Busca) -> Result<(), String> {
        let nome = nome.trim();
        if pedacos(nome).len() > 1 || nome.is_empty() {
            return Err(format!(
                "\"{nome}\" não serve de nome: não pode ter vírgula, `e`, `+`, `-` nem parênteses"
            ));
        }
        let quer = limpo(nome);
        let guia = self.guia()?;
        let do_mapa = guia.mapa.iter().flat_map(|m| m.nomes.keys());
        let igual = |n: &&String| {
            limpo(n) == quer || n.rsplit(" > ").next().is_some_and(|u| limpo(u) == quer)
        };
        if let Some(n) = guia.regioes.keys().chain(do_mapa).find(igual) {
            return Err(format!("\"{n}\" já é o nome de uma área: dê outro à busca"));
        }
        if ["tudo", "partes"].contains(&quer.as_str()) || quer.starts_with("parte ") {
            return Err(format!(
                "\"{nome}\" já quer dizer outra coisa: dê outro nome à busca"
            ));
        }
        let mut todas = self.buscas()?;
        todas.retain(|n, _| limpo(n) != quer);
        todas.insert(nome.into(), b);
        // Segue quem usa quem: voltar ao começo é depender dela mesma.
        let mut falta = textos(&todas[nome]);
        let mut vistas = Vec::new();
        while let Some(t) = falta.pop() {
            for n in usadas(&t, &todas) {
                if limpo(n) == quer {
                    return Err(format!("\"{nome}\" depende dela mesma"));
                }
                if !vistas.contains(&n) {
                    vistas.push(n);
                    falta.extend(textos(&todas[n]));
                }
            }
        }
        gravar_json(&self.pasta.join(ARQUIVO), &todas)
    }

    /// Tira uma busca, se nenhuma outra depende dela.
    pub fn esquecer_busca(&self, nome: &str) -> Result<(), String> {
        let mut todas = self.buscas()?;
        let quer = limpo(nome);
        let antes = todas.len();
        let usa = |(n, b): (&String, &Busca)| {
            let l = textos(b);
            let usa = l
                .iter()
                .any(|t| usadas(t, &todas).iter().any(|u| limpo(u) == quer));
            (usa && limpo(n) != quer).then(|| n.clone())
        };
        if let Some(n) = todas.iter().find_map(usa) {
            return Err(format!("a busca \"{n}\" usa \"{nome}\": esqueça ela antes"));
        }
        todas.retain(|n, _| limpo(n) != quer);
        if todas.len() == antes {
            let l: Vec<&str> = todas.keys().map(String::as_str).collect();
            return Err(match l.is_empty() {
                true => "não há nenhuma busca com nome".into(),
                false => format!("não há busca \"{nome}\". Existem: {}", l.join(", ")),
            });
        }
        gravar_json(&self.pasta.join(ARQUIVO), &todas)
    }
}
