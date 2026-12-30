//! Faz o que falta para a figura ficar como o arquivo dela manda, e só isso. Uma ação de cada
//! vez, sempre dentro dos limites dele: a que passa do limite, que não melhora nada ou que
//! estraga outra regra é desfeita, e a resposta diz qual foi.

use super::{
    falta::{Item, Olhar, comparar, curto},
    pedir::Atendente,
    trabalho::Trabalho,
};
use crate::{
    Cena,
    conferencia::{Origem, Trava},
    contrato::Uso,
    data::agora,
    figura::{Figura, Forca, Limites, Pede},
    frase::limpo,
    guia::Guia,
    linha::{Area, Linha, Nomes, Sinal},
    sessao::Sessao,
    verbos::Recusa,
    zona::Zona,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, time::Instant};

/// Quantas ações se tentam quando o arquivo não diz.
const TENTATIVAS: usize = 20;
/// Só conta como melhora o que tira pelo menos esta parte do que falta.
const MELHORA: f64 = 0.05;

/// O que o motor fez, ou por que não fez.
#[derive(Clone, Debug, Default)]
pub struct Cumprida {
    /// Cada regra, no começo e no fim.
    pub antes: Vec<Item>,
    pub depois: Vec<Item>,
    /// As linhas que ficaram, na ordem.
    pub feitas: Vec<String>,
    /// As que voltaram, com o motivo.
    pub voltaram: Vec<String>,
    /// Duas regras que não cabem juntas, ou algo que só quem pede decide.
    pub pergunta: Option<Recusa>,
    /// O limite que fez o motor parar antes do fim.
    pub parou: Option<String>,
    /// Este arquivo já foi cumprido nesta versão: não há o que tentar de novo.
    pub ja_foi: bool,
}

impl Cumprida {
    /// As obrigatórias que ainda não passam.
    pub fn faltam(&self) -> impl Iterator<Item = &Item> {
        self.depois.iter().filter(|i| i.obrigatoria && !i.passa)
    }
}

/// Para o motor não tentar de novo, na mesma figura, o que já tentou.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feita {
    pub versao: String,
    pub texto: String,
}

impl Feita {
    const ARQUIVO: &'static str = "figura_feita.json";

    pub fn ler(t: &Trabalho) -> Result<Self, String> {
        super::trabalho::ler_json(&t.pasta.join(Self::ARQUIVO))
    }

    pub fn gravar(&self, t: &Trabalho) -> Result<(), String> {
        super::trabalho::gravar_json(&t.pasta.join(Self::ARQUIVO), self)
    }
}

/// Duas regras obrigatórias que não podem valer juntas, sem precisar olhar a figura.
pub fn conflito(f: &Figura, nomes: &Nomes) -> Option<Recusa> {
    for (i, r) in f.regras.iter().enumerate() {
        if let Pede::Medida {
            campo,
            lugar,
            exige,
        } = &r.pede
        {
            let l = exige.iter().filter(|e| e.forca == Forca::Obrigatoria);
            let (mut de, mut ate) = (f64::NEG_INFINITY, f64::INFINITY);
            for e in l {
                let Ok(n) = e.valor.valor(&|n| nomes.valor(n)) else {
                    continue;
                };
                match e.sinal {
                    Sinal::Maior | Sinal::MaiorIgual => de = de.max(n),
                    Sinal::Menor | Sinal::MenorIgual => ate = ate.min(n),
                    _ => (de, ate) = (de.max(n), ate.min(n)),
                }
            }
            if de > ate {
                return Some(Recusa {
                    motivo: format!(
                        "`{}` não tem como passar: pede pelo menos {} e no máximo {}",
                        r.pede.escrever(),
                        curto(de),
                        curto(ate)
                    ),
                    saidas: vec![format!("mudar um dos dois valores de {}", campo.nome)],
                });
            }
            // A mesma área com `não mexer`, e uma ação escrita para mudá-la.
            let Area::Zona(Zona::Area(a)) = &lugar.area else {
                continue;
            };
            let presa = |x: &&crate::figura::Regra| match &x.pede {
                Pede::NaoMexer(b) => limpo(a) == limpo(b),
                _ => false,
            };
            if r.faz.is_some()
                && let Some(x) = f.regras.iter().find(presa)
            {
                return Some(nao_cabem(&r.pede.escrever(), &x.pede.escrever()));
            }
        }
        if let Pede::Igual { areas, .. } = &r.pede {
            let volta = |x: &crate::figura::Regra| match &x.pede {
                Pede::NaoMexer(b) => limpo(b) == limpo(&areas[0]),
                _ => false,
            };
            if let Some(x) = f.regras[..i]
                .iter()
                .chain(&f.regras[i + 1..])
                .find(|x| volta(x))
            {
                let mut r = nao_cabem(&r.pede.escrever(), &x.pede.escrever());
                r.saidas.insert(
                    0,
                    format!(
                        "trocar o lado que muda: \"{}\" igual a \"{}\"",
                        areas[1], areas[0]
                    ),
                );
                return Some(r);
            }
        }
    }
    None
}

/// A pergunta de quando uma regra atrapalha a outra.
fn nao_cabem(a: &str, b: &str) -> Recusa {
    Recusa {
        motivo: format!("duas regras obrigatórias não cabem juntas: `{a}` e `{b}`"),
        saidas: vec![
            format!("deixar a primeira desejável: `{a} desejável`"),
            format!("tirar a segunda, ou diminuir a área dela: `{b}`"),
            "escrever a ação certa depois de `:` na regra".into(),
        ],
    }
}

/// Quanto a figura já mudou desde o começo.
struct Conta {
    volume: f64,
    triangulos: usize,
    andou: f64,
}

fn medidas(c: &Cena) -> (f64, usize) {
    let c = c.toda_no_lugar();
    let volume = c.malhas().map(|m| m.medir().volume).sum();
    (volume, c.malhas().map(|m| m.triangulos.len()).sum())
}

impl Conta {
    /// O limite que ela passa, se passa.
    fn passou(&self, comeco: (f64, usize), l: &Limites) -> Option<String> {
        let pct = |a: f64, b: f64| {
            if b == 0.0 {
                0.0
            } else {
                (a - b).abs() / b * 100.0
            }
        };
        let volume = pct(self.volume, comeco.0);
        let triangulos = pct(self.triangulos as f64, comeco.1 as f64);
        let casos = [
            (self.andou, l.mover_mm, "mover", " mm"),
            (volume, l.volume_pct, "volume", "%"),
            (triangulos, l.triangulos_pct, "triângulos", "%"),
        ];
        casos.into_iter().find_map(|(tem, ate, nome, u)| {
            let ate = ate.filter(|a| tem > a + 1e-6)?;
            Some(format!(
                "passaria do limite `{nome} até {ate}{u}`: seriam {}{u}",
                curto(tem)
            ))
        })
    }
}

/// Se a linha só mexe dentro das áreas em que o motor pode mexer.
fn cabe(l: &Linha, so_em: &[String], s: &Sessao, guia: &Guia) -> Result<bool, String> {
    if so_em.is_empty() {
        return Ok(true);
    }
    let posta = s.cena().toda_no_lugar();
    let pode = guia.faces(&Zona::Area(so_em.join(" + ")), &posta)?;
    for p in &l.passos {
        let Some(Area::Zona(z)) = p.lugar.as_ref().map(|l| &l.area) else {
            return Ok(false);
        };
        let quer = guia.faces(z, &posta)?;
        let mut l = quer.iter().flatten().zip(pode.iter().flatten());
        if l.any(|(q, p)| *q && !p) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Põe a trava de cada `não mexer` que ainda não tem uma. Devolve os nomes das novas.
pub fn travar(t: &mut Trabalho, f: &Figura) -> Result<Vec<String>, String> {
    let tem: BTreeSet<String> = t.travas()?.keys().map(|k| limpo(k)).collect();
    let versao = t.estado.atual.clone();
    let (cena, guia) = (t.cena(&versao)?, t.guia()?);
    let mut novas = Vec::new();
    for r in &f.regras {
        let Pede::NaoMexer(a) = &r.pede else { continue };
        if tem.contains(&limpo(a)) {
            continue;
        }
        let area = guia
            .trocar(&Zona::Area(a.clone()), &cena)?
            .area(&guia.regioes)?;
        let trava = Trava {
            area: area.ok_or("`não mexer` pede uma área, e não a figura inteira")?,
            por: Origem::Aprovada,
            motivo: "o arquivo da figura diz para não mexer".into(),
            versao: versao.clone(),
            em: agora(),
        };
        t.travar(a, trava)?;
        novas.push(a.clone());
    }
    Ok(novas)
}

impl Atendente<'_> {
    /// Mede cada regra na figura da sessão.
    pub fn comparar(&self, s: &Sessao, f: &Figura, nomes: &Nomes) -> Result<Vec<Item>, String> {
        let config = &s.trabalho.config;
        let perfil = f
            .entrega
            .perfil
            .as_deref()
            .unwrap_or(&s.trabalho.ficha.perfil);
        let uso = Uso::novo(config, perfil)?;
        let posta = s.cena().toda_no_lugar();
        let guia = s.trabalho.guia()?;
        let f = f.com_a_entrega();
        Ok(comparar(
            &f,
            &Olhar {
                posta: &posta,
                guia: &guia,
                perfil: &uso.perfil,
                nomes,
            },
        ))
    }

    /// Faz o que falta e deixa os passos na sessão, sem gravar versão.
    pub fn cumprir(&self, s: &mut Sessao, f: &Figura, nomes: &Nomes) -> Result<Cumprida, String> {
        let mut r = Cumprida {
            antes: self.comparar(s, f, nomes)?,
            ..Cumprida::default()
        };
        r.depois.clone_from(&r.antes);
        r.pergunta = conflito(f, nomes);
        if r.pergunta.is_some() {
            return Ok(r);
        }
        let lim = &f.limites;
        let (comeco, relogio) = (medidas(s.cena()), Instant::now());
        let (mut tentadas, mut quantas, mut andou) = (BTreeSet::new(), 0, 0.0);
        loop {
            // As obrigatórias primeiro, na ordem do arquivo.
            let mut faltam: Vec<&Item> = r.depois.iter().filter(|i| !i.passa).collect();
            faltam.sort_by_key(|i| !i.obrigatoria);
            let proxima = faltam.iter().find_map(|i| {
                let l = i.linhas.iter().find(|l| !tentadas.contains(*l))?;
                Some(((*i).clone(), l.clone()))
            });
            let Some((item, escrita)) = proxima else {
                return Ok(r);
            };
            tentadas.insert(escrita.clone());
            if quantas >= lim.tentativas.unwrap_or(TENTATIVAS) {
                r.parou = Some(format!("parei depois de {quantas} tentativas"));
                return Ok(r);
            }
            if lim
                .segundos
                .is_some_and(|t| relogio.elapsed().as_secs_f64() > t)
            {
                r.parou = Some("parei porque o tempo acabou".into());
                return Ok(r);
            }
            quantas += 1;
            let volta = |motivo: &str| format!("{escrita}: {motivo}");
            let mut linha = match Linha::ler(&escrita, &s.registro) {
                Ok(l) => l,
                Err(e) => {
                    r.voltaram.push(volta(&e));
                    continue;
                }
            };
            for (o_que, porque) in &lim.aceitar {
                linha.aceitar(o_que, porque);
            }
            if let Some(p) = linha
                .passos
                .iter()
                .find(|p| lim.perguntar.iter().any(|n| limpo(n) == limpo(&p.nome)))
            {
                r.pergunta = Some(Recusa {
                    motivo: format!("para `{}`, falta fazer `{escrita}`", item.pede),
                    saidas: vec![
                        format!("se é isso mesmo, escreva a linha no terminal: {escrita}"),
                        format!("ou tire {} de `perguntar`, nos limites", p.nome),
                    ],
                });
                return Ok(r);
            }
            match cabe(&linha, &lim.so_em, s, &s.trabalho.guia()?) {
                Ok(true) => {}
                Ok(false) => {
                    r.voltaram.push(volta("mexeria fora de `só em`"));
                    continue;
                }
                Err(e) => return Err(e),
            }
            let marca = s.marcar();
            let feita = match self.seguir(s, &linha, nomes) {
                Ok(x) => x,
                Err(e) => {
                    r.voltaram.push(volta(&e));
                    continue;
                }
            };
            if let Some(x) = &feita.recusa {
                r.voltaram.push(volta(&x.motivo));
                continue;
            }
            let passo = feita
                .passos
                .iter()
                .flat_map(|a| &a.passos)
                .flat_map(|p| &p.medidas);
            let passo = passo.map(|m| m.1.mudanca.maior_mm).fold(0.0, f64::max);
            let (volume, triangulos) = medidas(s.cena());
            let conta = Conta {
                volume,
                triangulos,
                andou: andou + passo,
            };
            if let Some(motivo) = conta.passou(comeco, lim) {
                s.voltar_a(marca)?;
                r.voltaram.push(volta(&motivo));
                continue;
            }
            let novo = self.comparar(s, f, nomes)?;
            let de_agora = |i: &Item| novo.iter().find(|n| n.pede == i.pede && n.regra == i.regra);
            let quebrou = r
                .depois
                .iter()
                .find(|i| i.obrigatoria && i.passa && de_agora(i).is_some_and(|n| !n.passa));
            if let Some(q) = quebrou {
                let motivo = format!("faria `{}` deixar de passar", q.pede);
                let pergunta = item.obrigatoria.then(|| nao_cabem(&item.pede, &q.pede));
                s.voltar_a(marca)?;
                r.voltaram.push(volta(&motivo));
                r.pergunta = r.pergunta.or(pergunta);
                continue;
            }
            let agora = de_agora(&item).map_or(f64::INFINITY, |n| n.falta);
            if agora > item.falta * (1.0 - MELHORA) {
                s.voltar_a(marca)?;
                r.voltaram.push(volta("não melhorou nada"));
                continue;
            }
            andou += passo;
            r.feitas.push(escrita);
            r.depois = novo;
            // Passou por outro caminho: a pergunta de antes deixou de valer.
            if r.faltam().next().is_none() {
                r.pergunta = None;
            }
        }
    }
}
