//! Comando `figura`: compara a figura com o arquivo dela, `figura.txt`, e, quando se pede, faz
//! o que falta dentro dos limites dele.

use super::pedir::{Partida, recusado};
use crate::{
    entrega::{Quer, entregue, preparar},
    opcoes::Opcoes,
    pecas::montagem,
    plugin::autorizacao,
    saida::Falha,
    trabalho::{abrir, curto, olhar, uso},
};
use motor::{
    cumprir::{Cumprida, Feita, travar},
    data::agora,
    falta::{Item, com_as_medidas},
    figura::{ARQUIVO, Figura},
    linha::Nomes,
    medida::{Medida, sem_confirmar},
    plugin::Autorizacao,
    sessao::Sessao,
    trabalho::{Evento, Trabalho},
};
use std::fs;

const USO: &str = "figura NOME [--completo]             o que falta para ficar como o arquivo manda\n     \
                   mixer figura NOME --novo              começa um figura.txt\n     \
                   mixer figura NOME --fazer [--de-novo] [--rotulo R]   faz só o que falta";

/// O começo de um arquivo, para quem nunca fez um.
fn modelo(altura: f64) -> String {
    format!(
        "# Como esta figura precisa ficar. Uma coisa por linha; `#` comenta.\n\
         # `mixer figura NOME` diz o que falta, e com --fazer o motor faz só isso.\n\n\
         medidas:\n  \
           parede_min = 0.8 mm, estimada\n\n\
         regras:\n  \
           furos = 0\n  \
           parede >= parede_min em tudo, >= 1.2 desejável\n  \
           # não mexer em \"rosto\"\n  \
           # \"olho direito\" igual a \"olho esquerdo\"\n  \
           # folga entre \"cabelo\" e \"óculos\" >= 0.5\n  \
           # altura >= 20 em \"base\": escalar fator=1.1\n\n\
         limites:\n  \
           mover até 2 mm\n  \
           volume até 5%\n  \
           tentativas 10\n  \
           perguntar separar, encaixar\n\n\
         entrega:\n  \
           altura {altura:.1} mm\n  \
           conferir problemas\n"
    )
}

/// O arquivo da figura, ou como fazer um.
pub(super) fn do_trabalho(t: &Trabalho) -> Result<Figura, String> {
    t.figura()?.ok_or_else(|| {
        format!(
            "não há {ARQUIVO} em {}: `mixer figura {} --novo` começa um",
            t.pasta.display(),
            t.ficha.nome
        )
    })
}

/// A partida e os nomes, com o perfil e as medidas que o arquivo diz.
fn com_ela(p: Partida, f: &Figura, t: &Trabalho) -> Result<(Partida, Nomes), String> {
    let p = p.com_figura(f)?;
    let nomes = com_as_medidas(f, &p.nomes(&t.medidas()?)?)?;
    Ok((p, nomes))
}

/// O que `conferir`, na entrega, manda olhar. Vazio: passou tudo.
fn conferir(f: &Figura, p: &Partida, s: &Sessao) -> Result<Vec<String>, String> {
    let mut l = Vec::new();
    for c in &f.entrega.conferir {
        match c.as_str() {
            "problemas" => {
                let n = p.problemas(s)?.contar().0;
                if n > 0 {
                    l.push(format!(
                        "{n} problema(s) impedem de imprimir: `mixer problemas`"
                    ));
                }
            }
            "medidas" => {
                let medidas = s.trabalho.medidas()?;
                let mut m = sem_confirmar(&medidas);
                m.extend(s.cena().medidas_sem_confirmar(&medidas));
                if !m.is_empty() {
                    l.push(format!("medida de encaixe sem confirmar: {}", m.join(", ")));
                }
            }
            _ => {
                let quantas = s.cena().objetos.iter().filter(|o| !o.soltas).count();
                let a = s.trabalho.pasta.join(s.arquivo()).display().to_string();
                match (quantas > 1).then(|| montagem(&[&a])) {
                    Some(Err(Falha::Nao(t))) => l.push(format!("montagem: {}", curto(&t, 200))),
                    Some(Err(Falha::Erro(e))) => return Err(e),
                    _ => {}
                }
            }
        }
    }
    Ok(l)
}

/// As regras que não passam, as obrigatórias antes, e quantas passam.
fn contar(l: &[Item], conferencias: &[String]) -> (String, bool) {
    const CABEM: usize = 12;
    let mut faltam: Vec<&Item> = l.iter().filter(|i| !i.passa).collect();
    faltam.sort_by_key(|i| !i.obrigatoria);
    let mut t: Vec<String> = faltam
        .iter()
        .take(CABEM)
        .map(|i| curto(&i.texto(), 300))
        .collect();
    if faltam.len() > CABEM {
        t.push(format!("e mais {}", faltam.len() - CABEM));
    }
    t.extend(conferencias.iter().map(|c| format!("falta: {c}")));
    let certo = conferencias.is_empty() && !faltam.iter().any(|i| i.obrigatoria);
    let passam = l.len() - faltam.len();
    t.push(match (certo, faltam.len()) {
        (true, 0) => format!("a figura está como o arquivo manda: {passam} regra(s) passam"),
        (true, n) => {
            format!("o obrigatório passa: {passam} regra(s) certas, {n} desejável(is) não")
        }
        _ => format!("{passam} de {} regra(s) passam", l.len()),
    });
    (t.join("\n"), certo)
}

/// O que o arquivo da figura exige e a versão não tem: isso trava a entrega.
pub fn impede(
    t: &Trabalho,
    versao: &str,
    f: &Figura,
    autorizado: Autorizacao,
) -> Result<Vec<String>, String> {
    let mut t = Trabalho::olhar_com(&t.pasta, &t.config)?;
    t.estado.atual = versao.into();
    t.estado.rascunho = None;
    let (p, nomes) = com_ela(Partida::de(&t, versao, None, autorizado)?, f, &t)?;
    let l = p.comparar(&Sessao::abrir(t)?, f, &nomes)?;
    let faltam = l.iter().filter(|i| i.obrigatoria && !i.passa);
    Ok(faltam
        .map(|i| format!("{ARQUIVO}: {}", i.texto()))
        .collect())
}

fn em_falha((texto, certo): (String, bool)) -> Result<String, Falha> {
    if certo {
        Ok(texto)
    } else {
        Err(Falha::Nao(texto))
    }
}

/// Mede e conta, sem mudar nada.
pub(super) fn comparar(s: &Sessao, p: Partida) -> Result<String, Falha> {
    let f = do_trabalho(&s.trabalho)?;
    let (p, nomes) = com_ela(p, &f, &s.trabalho)?;
    let l = p.comparar(s, &f, &nomes)?;
    let conferencias = conferir(&f, &p, s)?;
    let (mut t, certo) = contar(&l, &conferencias);
    if l.iter().any(|i| !i.passa && !i.linhas.is_empty()) {
        t += "\no motor tenta o que falta com --fazer (no terminal: `cumprir figura`)";
    }
    em_falha((t, certo))
}

/// As medidas do arquivo viram as do trabalho: é delas que a entrega e as linhas usam.
fn anotar(t: &Trabalho, f: &Figura, nomes: &Nomes) -> Result<(), String> {
    let tem = t.medidas()?;
    for (n, v) in &f.medidas {
        let nova = Medida {
            valor_mm: nomes.valor(n)?,
            fonte: v.fonte,
            confirmada: v.confirmada,
            encaixe: v.encaixe,
            nota: v.nota.clone(),
            em: agora(),
        };
        let igual = |m: &Medida| {
            Medida {
                em: nova.em.clone(),
                ..m.clone()
            } == nova
        };
        if !tem.get(n).is_some_and(igual) {
            t.anotar_medida(n, nova)?;
        }
    }
    Ok(())
}

/// O que ficou, o que voltou e o que falta.
fn contado(c: &Cumprida, ficou: &str, conferencias: &[String]) -> (String, bool) {
    const CABEM: usize = 6;
    let mut t = Vec::new();
    if let Some(r) = &c.pergunta {
        t.push(recusado(r, ficou).replacen("não fiz", "preciso de você", 1));
    }
    let lista = |nome: &str, l: &[String]| {
        let mut t: Vec<String> = l
            .iter()
            .take(CABEM)
            .map(|x| format!("{nome}: {}", curto(x, 260)))
            .collect();
        if l.len() > CABEM {
            t.push(format!("{nome}: e mais {}", l.len() - CABEM));
        }
        t
    };
    t.extend(lista("fiz", &c.feitas));
    t.extend(lista("não ficou", &c.voltaram));
    t.extend(c.parou.clone());
    let (falta, certo) = contar(&c.depois, conferencias);
    t.push(falta);
    (t.join("\n"), certo && c.pergunta.is_none())
}

/// Faz o que falta. A versão só nasce se algo mudou, e o arquivo só sai se passou tudo.
pub(super) fn cumprir(
    s: &mut Sessao,
    p: Partida,
    (de_novo, rotulo): (bool, Option<&str>),
) -> Result<String, Falha> {
    if !s.passos().is_empty() {
        return Err(Falha::Nao(
            "há passos sem gravar: `gravar` ou `desfazer` antes".into(),
        ));
    }
    let f = do_trabalho(&s.trabalho)?;
    let texto = f.sem_origem().escrever(false);
    let (p, nomes) = com_ela(p, &f, &s.trabalho)?;
    let feita = Feita::ler(&s.trabalho)?;
    let c = if !de_novo && feita.versao == s.trabalho.estado.atual && feita.texto == texto {
        let l = p.comparar(s, &f, &nomes)?;
        Cumprida {
            antes: l.clone(),
            depois: l,
            ja_foi: true,
            ..Cumprida::default()
        }
    } else {
        anotar(&s.trabalho, &f, &nomes)?;
        travar(&mut s.trabalho, &f)?;
        p.cumprir(s, &f, &nomes)?
    };
    let conferencias = conferir(&f, &p, s)?;
    let mut t = Vec::new();
    if c.ja_foi {
        t.push("nada a fazer: já tentei tudo o que este arquivo pede, nesta versão".to_owned());
    } else if !c.feitas.is_empty() {
        t.push(p.gravar(s, Some(rotulo.unwrap_or("como o arquivo manda")), None)?);
    }
    let versao = s.trabalho.estado.atual.clone();
    if c.pergunta.is_none() && !c.ja_foi {
        let feita = Feita {
            versao: versao.clone(),
            texto,
        };
        feita.gravar(&s.trabalho)?;
    }
    let (diz, certo) = contado(&c, &s.lugar(), &conferencias);
    t.push(diz);
    let entregue_antes = s
        .trabalho
        .historico
        .iter()
        .any(|l| matches!(&l.evento, Evento::Exportacao { versao: v, .. } if *v == versao));
    if certo && !f.entrega.arquivos.is_empty() && !entregue_antes {
        let q = da_entrega(&f, s);
        let pronto = preparar(&s.trabalho, &versao, &q)?;
        t.push(entregue(&mut s.trabalho, &versao, &q, &pronto)?);
    }
    em_falha((t.join("\n"), certo))
}

/// O que a entrega do arquivo pede ao `exportar`.
fn da_entrega<'a>(f: &'a Figura, s: &Sessao) -> Quer<'a> {
    Quer {
        formatos: f.entrega.arquivos.iter().map(String::as_str).collect(),
        separadas: f.entrega.separadas.unwrap_or(false),
        ate: f.entrega.triangulos,
        // Acabou de ser conferida com o arquivo e os números de hoje.
        config_atual: true,
        autorizado: s.autorizado,
        ..Quer::default()
    }
}

pub fn figura(args: &[&str]) -> Result<String, Falha> {
    let o = Opcoes::ler(
        args,
        &["rotulo", "autorizar"],
        &["completo", "novo", "fazer", "de-novo"],
    )?;
    let &[alvo] = &o.livres[..] else {
        return uso(USO);
    };
    let autorizado = autorizacao(o.valor("autorizar"))?;
    if o.tem("novo") {
        let (t, versao) = olhar(alvo)?;
        let a = t.pasta.join(ARQUIVO);
        if a.exists() {
            return Err(format!("{} já existe", a.display()).into());
        }
        let c = t.cena(&versao)?.toda_no_lugar();
        let l = c.malhas().map(|m| m.medir());
        let (de, ate) = l.fold((f64::INFINITY, f64::NEG_INFINITY), |x, m| {
            (x.0.min(m.minimo[2]), x.1.max(m.maximo[2]))
        });
        fs::write(&a, modelo(ate - de)).map_err(|e| format!("{}: {e}", a.display()))?;
        return Ok(format!("{} pronto para você mudar", a.display()));
    }
    if o.tem("completo") {
        return Ok(do_trabalho(&olhar(alvo)?.0)?
            .escrever(true)
            .trim_end()
            .into());
    }
    if !o.tem("fazer") {
        let (mut t, versao) = olhar(alvo)?;
        let p = Partida::de(&t, &versao, None, autorizado)?;
        // Só na memória: ninguém sai da versão em que está.
        t.estado.atual = versao;
        t.estado.rascunho = None;
        let mut s = Sessao::abrir(t)?;
        s.autorizado = autorizado;
        return comparar(&s, p);
    }
    let t = abrir(alvo)?;
    let versao = t.estado.atual.clone();
    let p = Partida::de(&t, &versao, None, autorizado)?;
    let mut s = Sessao::abrir(t)?;
    s.autorizado = autorizado;
    cumprir(&mut s, p, (o.tem("de-novo"), o.valor("rotulo")))
}
