//! Comandos `problemas` e `consertar`: a lista do que está errado, com um código para cada
//! coisa, e o conserto que mede de novo e repete.

use crate::{
    opcoes::Opcoes,
    pedir::{Partida, conserto, imagem},
    plugin::autorizacao,
    saida::Falha,
    trabalho::{abrir, curto, olhar, uso},
};
use motor::{consertar::Conserto, problemas::Problema, sessao::Sessao, trabalho::gravar_json};
use std::path::Path;

/// Quantos problemas cabem na resposta padrão.
const CABEM: usize = 5;

/// `P7 impede · Figura: parede de 0.80 mm, mínimo 1.2 em 1.0,2.0,3.0 (...) → engrossar`
pub fn linha(p: &Problema) -> String {
    let a = &p.achado;
    let forca = if a.impede { "impede" } else { "avisa" };
    curto(&format!("{} {forca} · {}", p.codigo, a.em_texto()), 220)
}

/// Tudo o que se sabe de um problema.
fn inteiro(p: &Problema, nome: &str) -> String {
    let a = &p.achado;
    let mut l = vec![linha(p)];
    if let (Some(v), Some(m)) = (a.valor, a.limite) {
        let u = &a.unidade;
        l.push(format!(
            "medida: {v:.2} {u}, limite {m} {u} (regra {})",
            a.regra
        ));
    }
    if let (Some([x, y, z]), Some(r)) = (a.centro, a.raio_mm) {
        l.push(format!(
            "área: {{\"centro\": [{x:.2}, {y:.2}, {z:.2}], \"raio\": {r}}}"
        ));
    }
    if !a.causa.is_empty() {
        l.push(format!("causa provável: {}", a.causa));
    }
    if !a.de.is_empty() {
        l.push(format!("quem achou: {}", a.de));
    }
    l.push(decisao(p, nome));
    l.join("\n")
}

/// O próximo passo de quem lê, para um problema que ficou.
fn decisao(p: &Problema, nome: &str) -> String {
    let a = &p.achado;
    let c = &p.codigo;
    match (&a.conserto, a.seguro) {
        (Some(_), true) => format!("o motor conserta sozinho: consertar {nome} {c}"),
        (Some(_), false) => format!(
            "muda o que se vê, então você decide: consertar {nome} {c} ({})",
            a.como
        ),
        (None, _) => format!("só você resolve: {}", a.como),
    }
}

/// O texto e se a figura passa. Perguntar de um problema só não julga a figura.
pub fn problemas(args: &[&str]) -> Result<(String, bool), Falha> {
    let o = Opcoes::ler(args, &["perfil", "json", "autorizar"], &["tudo"])?;
    let (alvo, codigo) = match o.livres[..] {
        [a] => (a, None),
        [a, c] => (a, Some(c)),
        _ => return uso("problemas NOME[/vNN] [P7] [--perfil P] [--tudo] [--json ARQ.json]"),
    };
    let (t, versao) = olhar(alvo)?;
    let autorizado = autorizacao(o.valor("autorizar"))?;
    let (_, l) = Partida::de(&t, &versao, o.valor("perfil"), autorizado)?.lista()?;
    if let Some(a) = o.valor("json") {
        gravar_json(Path::new(a), &l)?;
    }
    if let Some(c) = codigo {
        return Ok((inteiro(l.achar(c)?, alvo), true));
    }
    if l.itens.is_empty() {
        let t = format!("{versao}: nenhum problema com o perfil {}", l.perfil);
        return Ok((t, true));
    }
    let (impedem, avisam) = l.contar();
    let seguros = l.itens.iter().filter(|p| p.achado.seguro).count();
    let mut s = vec![format!(
        "{versao}: {impedem} impede(m) a impressão e {avisam} avisa(m) (perfil {})",
        l.perfil
    )];
    let cabem = if o.tem("tudo") { usize::MAX } else { CABEM };
    s.extend(l.itens.iter().take(cabem).map(linha));
    if l.itens.len() > cabem {
        s.push(format!("e mais {} (--tudo)", l.itens.len() - cabem));
    }
    s.push(format!(
        "{seguros} o motor conserta sozinho: consertar {alvo} seguros · um só: problemas {alvo} {}",
        l.itens[0].codigo
    ));
    Ok((s.join("\n"), impedem == 0))
}

pub fn consertar(args: &[&str]) -> Result<String, Falha> {
    let o = Opcoes::ler(
        args,
        &["rotulo", "autorizar", "imagem"],
        &["simular", "sem-sombra"],
    )?;
    let [alvo, quais @ ..] = &o.livres[..] else {
        return uso(USO);
    };
    if quais.iter().all(|q| q.starts_with("com=")) {
        return uso(USO);
    }
    let t = abrir(alvo)?;
    let versao = t.estado.atual.clone();
    let p = Partida::de(&t, &versao, None, autorizacao(o.valor("autorizar"))?)?;
    let mut s = Sessao::abrir(t)?;
    s.autorizado = autorizacao(o.valor("autorizar"))?;
    let simular = o.tem("simular");
    let mut a = p.atender_como(&mut s, &conserto(quais), &o)?;
    let cenas = a.cenas.take();
    let Some(c) = &a.conserto else {
        return Err(Falha::Nao(a.recusa.map_or_else(String::new, |r| r.motivo)));
    };
    let nada = c.passos.is_empty();
    let mut l = contar(c, alvo);
    if nada {
        l.push(format!("nada mudou, segue a {versao}"));
    } else if simular {
        l.push(format!(
            "só simulei: nenhuma versão criada, segue a {versao}"
        ));
    } else {
        let codigos: Vec<&str> = c.feitos.iter().map(|p| p.codigo.as_str()).collect();
        let rotulo = curto(&format!("consertar {}", codigos.join(" ")), 60);
        let rotulo = o.valor("rotulo").unwrap_or(&rotulo);
        l.push(p.gravar(&mut s, Some(rotulo), a.medida.as_ref())?);
    }
    if !nada {
        l.extend(imagem(cenas, &o)?);
    }
    let texto = l.join("\n");
    // Pedido por código que não deu é recusa, como nas operações.
    if nada && !c.recusados.is_empty() {
        Err(Falha::Nao(texto))
    } else {
        Ok(texto)
    }
}

const USO: &str = "consertar NOME P1 P3 | seguros [com=PLUGIN] [--simular] [--rotulo R] \
                   [--imagem ARQ.png] [--sem-sombra]";

/// Até 9 linhas: o que saiu, o que não deu e o que sobra, com o caminho.
pub fn contar(c: &Conserto, nome: &str) -> Vec<String> {
    const DE_CADA: usize = 2;
    const LINHAS: usize = 9;
    let codigos = |l: &[Problema]| {
        let l: Vec<&str> = l.iter().map(|p| p.codigo.as_str()).collect();
        curto(&l.join(", "), 80)
    };
    let mut l = Vec::new();
    if !c.feitos.is_empty() {
        l.push(format!(
            "{} consertado(s): {} (medi de novo {} vez(es))",
            c.feitos.len(),
            codigos(&c.feitos),
            c.medidas
        ));
    }
    if !c.parte.is_empty() {
        l.push(format!("diminuíram, mas continuam: {}", codigos(&c.parte)));
    }
    for (p, e) in c.recusados.iter().take(DE_CADA) {
        l.push(format!("não deu {}: {}", p.codigo, curto(e, 220)));
    }
    if c.recusados.len() > DE_CADA {
        l.push(format!(
            "e mais {} que não deram",
            c.recusados.len() - DE_CADA
        ));
    }
    if !c.novos.is_empty() {
        l.push(format!("no lugar, só avisa: {}", linha(&c.novos[0])));
    }
    if !c.faltou_tentar.is_empty() {
        l.push(format!(
            "parei no limite de medições, faltou tentar: {}. Peça de novo",
            codigos(&c.faltou_tentar)
        ));
    }
    let (impedem, avisam) = c.lista.contar();
    if impedem + avisam == 0 {
        l.push("não sobrou problema nenhum".into());
        return l;
    }
    l.push(format!("sobra: {impedem} impede(m) e {avisam} avisa(m)"));
    let tentado = |p: &&Problema| !c.recusados.iter().any(|r| r.0.codigo == p.codigo);
    let cabem = DE_CADA.min(LINHAS.saturating_sub(l.len()));
    for p in c.lista.itens.iter().filter(tentado).take(cabem) {
        l.push(format!("{} · {}", curto(&linha(p), 130), decisao(p, nome)));
    }
    l
}
