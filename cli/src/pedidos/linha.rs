//! Comando `linha`: o pedido escrito curto, com a área, a condição e uma ação ou várias. Também
//! mostra a mesma coisa em JSON, e escreve a linha de um JSON que já existe.

use super::{
    ordens::{self, codigo},
    variar,
};
use crate::{
    config::ativa,
    olhar::lado,
    opcoes::Opcoes,
    pedir::{Partida, contado, cortes, recusado},
    plugin::autorizacao,
    saida::Falha,
    trabalho::{abrir, curto, json_de, uso},
};
use motor::{
    contrato::{Registro, Uso},
    linha::{Linha, Lista, Nomes, Ordem, Pergunta, Saber, corrigir, separar},
    problemas::Lista as Problemas,
    seguir::Seguida,
    sessao::Sessao,
    trabalho::Trabalho,
    zona::Zona,
};
use serde_json::{Value, json};
use std::path::PathBuf;

const USO: &str = "linha NOME 'em \"ÁREA\" [onde CONDIÇÃO] [(ESPERA)]: AÇÃO campo=valor; AÇÃO' \
                   [--simular] [--rotulo R] [--imagem ARQ.png] [--sem-sombra] [--autorizar fora,dinheiro]\n     \
                   mixer linha NOME 'mostrar COLUNAS de LISTA [onde CONDIÇÃO] [por COLUNA] [em ordem \
                   de COLUNA] [até N]'   só pergunta\n     \
                   mixer linha NOME 'ORDEM'         como conferir montagem, comparar v01 com v03, \
                   ver \"capa\" de frente\n     \
                   mixer linha NOME                 abre o terminal: uma linha depois da outra\n     \
                   mixer linha --treino [NOME|ARQUIVO] o terminal numa cópia, que some no fim\n     \
                   mixer linha NOME PEDIDO.json     o mesmo, a partir do JSON\n     \
                   mixer linha --json 'LINHA'       só mostra o JSON que ela vira\n     \
                   mixer linha --escrita PLANO.json só escreve a linha que diz o mesmo\n     \
                   a linha inteira vai entre aspas simples, e a área entre aspas duplas";

/// A pergunta, se a linha ou o JSON for uma.
pub(super) fn pergunta(texto: &str) -> Result<Option<Pergunta>, String> {
    let t = texto.trim();
    if Pergunta::e_uma(t) {
        return Pergunta::ler(t).map(Some);
    }
    if !e_json(t) {
        return Ok(None);
    }
    let v = json_de(t)?;
    let e = !v["mostrar"].is_null();
    e.then(|| Pergunta::de_json(&v)).transpose()
}

pub(super) fn e_json(t: &str) -> bool {
    t.starts_with(['{', '[']) || t.ends_with(".json") && !t.contains(char::is_whitespace)
}

/// Uma linha escrita ou o JSON dela, na linha de comando ou num arquivo.
pub(super) fn ler(texto: &str, registro: &Registro) -> Result<Linha, String> {
    let t = texto.trim();
    if e_json(t) {
        return Linha::de_json(&json_de(t)?);
    }
    Linha::ler(t, registro)
}

/// O mesmo erro, com a linha que se quis escrever, se ela for clara.
fn com_dica(erro: String, texto: &str, t: &Trabalho) -> String {
    let l = saber(t).ok();
    match l.and_then(|l| corrigir(texto, &Registro::de(&t.config), &l)) {
        Some(certa) => format!("{erro}\nquis dizer: {certa}"),
        None => erro,
    }
}

/// A linha e as ordens que vêm depois dela. O primeiro fica vazio quando só há ordens.
pub(super) fn repartir(texto: &str) -> Result<(String, Vec<Ordem>), String> {
    let t = texto.trim();
    if !e_json(t) {
        let (linha, ordens) = separar(t);
        let l = ordens.iter().map(|o| Ordem::ler(o));
        return Ok((linha, l.collect::<Result<_, _>>()?));
    }
    let mut v = json_de(t)?;
    if v.get("ordem").is_some() {
        return Ok((String::new(), vec![Ordem::de_json(&v)?]));
    }
    let Some(depois) = v.as_object_mut().and_then(|o| o.remove("depois")) else {
        return Ok((t.into(), vec![]));
    };
    let l = depois.as_array().ok_or("depois é uma lista de ordens")?;
    let ordens = l.iter().map(Ordem::de_json).collect::<Result<_, _>>()?;
    let sobra = v.as_object().is_some_and(|o| !o.is_empty());
    let linha = if sobra { v.to_string() } else { String::new() };
    Ok((linha, ordens))
}

/// O JSON da linha, da pergunta ou das ordens.
pub(super) fn em_json(texto: &str, registro: &Registro) -> Result<String, String> {
    let (linha, ordens) = repartir(texto)?;
    let mut depois: Vec<Value> = ordens.iter().map(Ordem::em_json).collect();
    let opcoes = variar::opcoes(&linha, registro)?;
    let mut v = if linha.is_empty() {
        if depois.len() == 1 {
            return Ok(depois.remove(0).to_string());
        }
        json!({})
    } else if let Some(q) = pergunta(&linha)? {
        q.em_json()
    } else if opcoes.is_empty() {
        ler(&linha, registro)?.em_json()
    } else {
        let l = opcoes.iter().map(|o| o.1.em_json());
        json!({"opcoes": l.collect::<Vec<_>>()})
    };
    if !depois.is_empty() {
        v["depois"] = Value::Array(depois);
    }
    Ok(v.to_string())
}

/// A linha que diz o mesmo que um JSON.
fn escrita(texto: &str, registro: &Registro) -> Result<String, String> {
    let (linha, ordens) = repartir(texto)?;
    let mut l = Vec::new();
    if !linha.is_empty() {
        l.push(match pergunta(&linha)? {
            Some(q) => q.escrever(),
            None => ler(&linha, registro)?.escrever(registro),
        });
    }
    for o in &ordens {
        l.push(o.escrever()?);
    }
    Ok(l.join("; "))
}

/// Os nomes que esta figura e esta configuração têm, para completar e corrigir a linha.
pub(super) fn saber(t: &Trabalho) -> Result<Saber, String> {
    let uso = Uso::novo(&t.config, &t.ficha.perfil)?;
    let guia = t.guia()?;
    let mut areas: Vec<String> = guia.regioes.into_keys().collect();
    areas.extend(guia.mapa.into_iter().flat_map(|m| m.nomes.into_keys()));
    areas.extend(t.buscas()?.into_keys());
    Ok(Saber {
        areas,
        pecas: vec![],
        perfis: t.config.perfis(),
        nomes: Nomes::novos(&uso, &t.medidas()?)
            .lista()
            .map(str::to_owned)
            .collect(),
        versoes: t.versoes().map(|v| v.versao.clone()).collect(),
        encaixes: uso.encaixes.tipos.keys().cloned().collect(),
        problemas: Problemas::ler(&t.pasta)?
            .itens
            .into_iter()
            .map(|p| p.codigo)
            .collect(),
    })
}

/// O que se leu antes da recusa ajuda a entender o porquê dela.
fn com_notas(r: &Seguida, recusa: String) -> String {
    const CABEM: usize = 2;
    let mut l = vec![recusa];
    l.extend(
        r.notas
            .iter()
            .take(CABEM)
            .map(|n| format!("li antes: {}", curto(n, 200))),
    );
    l.join("\n")
}

/// O que cada passo deu, em até 9 linhas.
pub(super) fn seguida(r: &Seguida, nome: &str) -> Vec<String> {
    const CABEM: usize = 9;
    let mut l: Vec<String> = r.notas.iter().map(|n| curto(n, 300)).collect();
    if let [a] = &r.passos[..] {
        if !a.cortes.is_empty() || a.passos.is_empty() && a.conserto.is_none() {
            l.push(cortes(a, nome));
            return l;
        }
        l.extend(contado(a, nome));
    } else {
        for (i, a) in r.passos.iter().enumerate() {
            let t = contado(a, nome).join(" · ");
            l.push(curto(&format!("{} {}: {t}", i + 1, a.nome), 260));
        }
    }
    if !r.riscos.is_empty() {
        l.push(format!("risco: {}", curto(&r.riscos.join("; "), 300)));
    }
    if l.len() > CABEM {
        let sobra = l.len() - CABEM + 1;
        l.truncate(CABEM - 1);
        l.push(format!("e mais {sobra} linha(s)"));
    }
    l
}

/// Quem perguntou de uma área só ganha o código curto dela.
pub(super) fn da_pergunta(s: &Sessao, q: &Pergunta) -> Result<Option<String>, String> {
    match &q.lista {
        Lista::Area(t) => codigo(s, &Zona::Area(t.clone())),
        _ => Ok(None),
    }
}

/// Só mostrou onde dá para cortar: não há nada a gravar.
fn so_mostrou(r: &Seguida) -> bool {
    let feito = r
        .passos
        .iter()
        .any(|a| !a.passos.is_empty() || a.conserto.is_some());
    !feito
}

/// Segue a linha na sessão e diz o que deu, sem gravar. `Err` também é resposta.
pub fn na_sessao(s: &mut Sessao, texto: &str) -> Result<String, String> {
    let (linha, ordens) = repartir(texto)?;
    if !ordens.is_empty() {
        let mut sai = Vec::new();
        if !linha.is_empty() {
            sai.push(na_sessao(s, &linha)?);
        }
        for o in &ordens {
            sai.push(match o.campos.get("opcao").and_then(Value::as_u64) {
                Some(n) => na_sessao(s, &variar::escolhida(s, n as usize)?)?,
                None => ordens::fazer(o, s).map_err(|e| match e {
                    Falha::Nao(t) | Falha::Erro(t) => t,
                })?,
            });
        }
        return Ok(sai.join("\n"));
    }
    let l = variar::opcoes(texto, &s.registro)?;
    if !l.is_empty() {
        return Ok(variar::ensaiar(s, l, None)?.texto);
    }
    if let Some(q) = pergunta(texto)? {
        let versao = s.trabalho.estado.atual.clone();
        return Partida::de(&s.trabalho, &versao, None, s.autorizado)?.mostrar(s, &q);
    }
    let l = ler(texto, &s.registro)?;
    if l.imagem {
        return Err("na sessão a linha não faz imagem: use o render, ou `linha` fora dela".into());
    }
    let versao = s.trabalho.estado.atual.clone();
    let p = Partida::de(&s.trabalho, &versao, l.perfil.as_deref(), s.autorizado)?;
    let r = p.seguir(s, &l, false)?;
    if let Some(e) = &r.recusa {
        return Err(com_notas(&r, recusado(e, &s.lugar())));
    }
    let mut t = seguida(&r, &s.trabalho.ficha.nome);
    t.push(s.lugar());
    Ok(t.join("\n"))
}

pub fn linha(args: &[&str]) -> Result<String, Falha> {
    let o = Opcoes::ler(
        args,
        &["rotulo", "autorizar", "imagem"],
        &["simular", "json", "escrita", "sem-sombra"],
    )?;
    if o.tem("json") || o.tem("escrita") {
        let [texto] = o.livres[..] else {
            return uso(USO);
        };
        let registro = Registro::de(&ativa()?);
        return Ok(if o.tem("json") {
            em_json(texto, &registro)?
        } else {
            escrita(texto, &registro)?
        });
    }
    let (alvo, texto) = match o.livres[..] {
        [alvo, texto] => (alvo, texto),
        [_, _, _, ..] => {
            return Err(Falha::Erro(
                "a linha inteira vai entre aspas simples: linha NOME 'em \"capa\": alisar'".into(),
            ));
        }
        _ => return uso(USO),
    };
    let t = abrir(alvo)?;
    let quem = autorizacao(o.valor("autorizar"))?;
    let (linha, ordens) = repartir(texto).map_err(|e| com_dica(e, texto, &t))?;
    // Linha errada é recusada antes de abrir a figura, que pode ser pesada.
    let vai = Vai::ler(&linha, &t).map_err(|e| com_dica(e, &linha, &t))?;
    let so_olha = o.tem("simular") || matches!(&vai, Vai::Fazer(l) if l.simular);
    if so_olha && !ordens.is_empty() {
        return Err(Falha::Erro(
            "simular não muda a figura: as ordens depois dela não teriam o que ver".into(),
        ));
    }
    let mut s = Sessao::abrir(t)?;
    s.autorizado = quem;
    let mut sai = Vec::new();
    match vai {
        Vai::Nada => {}
        Vai::Perguntar(q) => {
            if o.valor("imagem").or(o.valor("rotulo")).is_some() {
                return Err(Falha::Erro(
                    "`mostrar` só responde: não faz imagem nem versão".into(),
                ));
            }
            let versao = s.trabalho.estado.atual.clone();
            sai.push(Partida::de(&s.trabalho, &versao, None, quem)?.mostrar(&s, &q)?);
            sai.extend(da_pergunta(&s, &q)?);
        }
        Vai::Ensaiar(l) => {
            let destino = o.valor("imagem").map(PathBuf::from);
            sai.push(variar::ensaiar(&mut s, l, destino)?.texto);
        }
        Vai::Fazer(l) => sai.push(uma(&mut s, alvo, *l, &o)?),
    }
    for ordem in &ordens {
        // `escolher 2` é a linha que o ensaio guardou.
        let r = match ordem.campos.get("opcao").and_then(Value::as_u64) {
            Some(n) => variar::escolhida(&s, n as usize)
                .and_then(|t| ler(&t, &s.registro))
                .map_err(Falha::Erro)
                .and_then(|l| uma(&mut s, alvo, l, &o)),
            None => ordens::fazer(ordem, &mut s),
        };
        match r {
            Ok(t) => sai.push(t),
            Err(e) if sai.is_empty() => return Err(e),
            // O que veio antes já está feito e gravado: quem pediu precisa saber.
            Err(Falha::Nao(e)) => return Err(Falha::Nao(format!("{}\n{e}", sai.join("\n")))),
            Err(Falha::Erro(e)) => return Err(Falha::Erro(format!("{}\n{e}", sai.join("\n")))),
        }
    }
    Ok(sai.join("\n"))
}

/// O que uma linha sem ordens pede.
enum Vai {
    Nada,
    Perguntar(Box<Pergunta>),
    Ensaiar(Vec<(String, Linha)>),
    Fazer(Box<Linha>),
}

impl Vai {
    fn ler(texto: &str, t: &Trabalho) -> Result<Self, String> {
        if texto.is_empty() {
            return Ok(Self::Nada);
        }
        if let Some(q) = pergunta(texto)? {
            return Ok(Self::Perguntar(Box::new(q)));
        }
        let r = Registro::de(&t.config);
        let l = variar::opcoes(texto, &r)?;
        if l.is_empty() {
            return Ok(Self::Fazer(Box::new(ler(texto, &r)?)));
        }
        Ok(Self::Ensaiar(l))
    }
}

/// Segue a linha na figura e grava a versão, com a imagem se foi pedida.
fn uma(s: &mut Sessao, alvo: &str, mut l: Linha, o: &Opcoes) -> Result<String, Falha> {
    l.imagem |= o.valor("imagem").is_some();
    let versao = s.trabalho.estado.atual.clone();
    let p = Partida::de(&s.trabalho, &versao, l.perfil.as_deref(), s.autorizado)?;
    let simular = o.tem("simular") || l.simular;
    let r = p.seguir(s, &l, simular)?;
    if let Some(e) = &r.recusa {
        return Err(Falha::Nao(com_notas(&r, recusado(e, &versao))));
    }
    let mut t = seguida(&r, alvo);
    if so_mostrou(&r) {
        return Ok(t.join("\n"));
    }
    if let Some(f) = &r.de_fora {
        t.push(format!(
            "{}. Para incluir: {}",
            f.diz,
            f.linhas.join(" ou ")
        ));
    }
    let mudou = r.passos.iter().any(|a| !a.passos.is_empty());
    t.push(if !mudou {
        format!("nada mudou, segue a {versao}")
    } else if simular {
        format!("só simulei: nenhuma versão criada, segue a {versao}")
    } else {
        let medida = r.passos.last().and_then(|a| a.medida.as_ref());
        p.gravar(s, o.valor("rotulo"), medida)?
    });
    if let Some(cenas) = r.cenas.filter(|_| mudou) {
        let atual = &s.trabalho.estado.atual;
        let nome = if simular {
            format!("{atual}_simulada")
        } else {
            atual.clone()
        };
        let padrao = || s.trabalho.pasta.join(format!("linha_{nome}.png"));
        let destino = o.valor("imagem").map_or_else(padrao, PathBuf::from);
        let sem_sombra = l.sem_sombra || o.tem("sem-sombra");
        t.push(lado::antes_e_depois(cenas, &destino, sem_sombra)?);
    }
    Ok(t.join("\n"))
}
