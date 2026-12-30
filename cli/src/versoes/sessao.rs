//! Comandos que mantêm a figura na memória: `sessao`, com vários pedidos seguidos, e `ensaiar`,
//! que compara opções sem criar versão.

use crate::{
    figura::Figura,
    linha,
    olhar::lado,
    opcoes::Opcoes,
    pedir,
    plugin::autorizacao,
    trabalho::{abrir, alturas, avisar, curto, json_de, mudou, resposta, uso},
};
use motor::{Cena, plano::Plano, sessao::Sessao, trabalho::gravar_json};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, Write},
    path::Path,
};

/// Troca um valor do plano pelo caminho `escalar.fator` ou `escalar.regiao.raio`.
fn trocar(plano: &Value, caminho: &str, novo: &str) -> Result<Value, String> {
    let erro = || format!("--variar: não achei {caminho} no plano");
    let mut p = match plano {
        Value::Object(o) if o.contains_key("op") => json!({ "operacoes": [plano] }),
        _ => plano.clone(),
    };
    let (op, resto) = caminho.split_once('.').ok_or_else(erro)?;
    let l = p.get_mut("operacoes").and_then(Value::as_array_mut);
    let mut no = l.and_then(|l| l.iter_mut().find(|o| o["op"] == op));
    for k in resto.split('.') {
        no = no.and_then(|n| n.get_mut(k));
    }
    let valor = serde_json::from_str(novo).unwrap_or_else(|_| json!(novo));
    *no.ok_or_else(erro)? = valor;
    Ok(p)
}

pub fn ensaiar(args: &[&str]) -> Result<String, String> {
    const CABEM: usize = 6;
    let o = Opcoes::ler(
        args,
        &["variar", "mais", "imagem", "autorizar"],
        &["sem-sombra"],
    )?;
    let &[alvo, plano] = &o.livres[..] else {
        return uso(
            "ensaiar NOME PLANO.json [--variar op.campo=v1,v2]... [--mais P2.json,P3.json] [--imagem ARQ.png] [--sem-sombra] [--autorizar fora,dinheiro]",
        );
    };
    let mut opcoes = vec![(String::new(), json_de(plano)?)];
    for v in o.valores("variar") {
        let (caminho, valores) = v.split_once('=').ok_or("--variar é op.campo=v1,v2")?;
        let mut l = Vec::new();
        for (nome, p) in &opcoes {
            for x in valores.split(',') {
                let nome = format!("{nome} {caminho}={x}");
                l.push((nome.trim().to_owned(), trocar(p, caminho, x)?));
            }
        }
        opcoes = l;
    }
    for a in o.valores("mais").iter().flat_map(|m| m.split(',')) {
        opcoes.push((a.into(), json_de(a)?));
    }
    if opcoes.len() > CABEM {
        return Err(format!(
            "são {} opções; cabem {CABEM} por vez",
            opcoes.len()
        ));
    }
    let mut s = Sessao::abrir(abrir(alvo)?)?;
    s.autorizado = autorizacao(o.valor("autorizar"))?;
    let planos = opcoes
        .iter()
        .map(|o| Plano::ler_com(&o.1, &s.trabalho.config))
        .collect::<Result<Vec<_>, _>>()?;
    let feitos = s.ensaiar(&planos)?;
    let raiz = s.trabalho.pasta.join("ensaios");
    let numero = fs::read_dir(&raiz).map_or(0, Iterator::count) + 1;
    let pasta = raiz.join(format!("{numero:03}"));
    fs::create_dir_all(&pasta).map_err(|e| format!("{}: {e}", pasta.display()))?;
    let mut l = Vec::new();
    let mut cenas = vec![("antes".to_owned(), s.cena().clone())];
    for (i, ((nome, _), (plano, r))) in opcoes.iter().zip(planos.iter().zip(feitos)).enumerate() {
        let letra = char::from(b'A' + i as u8);
        let guardado = plano.guardado(&s.registro);
        gravar_json(&pasta.join(format!("{letra}.json")), &guardado)?;
        let fim = match r {
            Err(e) => format!("não começou: {}", curto(&e, 160)),
            Ok(r) if !r.motivos.is_empty() => {
                format!("recusada: {}", curto(&r.motivos.join("; "), 200))
            }
            Ok(r) => {
                let t = r.medidas.last().map(|m| mudou(&m.1)).unwrap_or_default();
                cenas.extend(r.cena.map(|c| (letra.to_string(), c)));
                format!("aceita: {t}")
            }
        };
        l.push(format!("{letra} {nome}: {fim}"));
    }
    if let Some(destino) = o.valor("imagem") {
        let j = lado::Jeito {
            sem_sombra: o.tem("sem-sombra"),
            ajudar: false,
        };
        lado::lado_a_lado(cenas, Path::new(destino), j)?;
        l.push(format!("imagem {destino}"));
    }
    let atual = &s.trabalho.estado.atual;
    l.push(format!(
        "nenhuma versão criada, segue a {atual}. Para usar: corrigir NOME {}/A.json",
        pasta.display()
    ));
    Ok(l.join("\n"))
}

const AJUDA_DA_SESSAO: &str = "\
pedir VERBO \"ÁREA\" campo=valor [--simular]
linha em \"ÁREA\" onde CONDIÇÃO: AÇÃO campo=valor; AÇÃO
linha mostrar COLUNAS de LISTA onde CONDIÇÃO
corrigir PLANO.json|JSON   aplica e confere     desfazer · refazer
gravar [rótulo]            cria a versão        onde · info · sair";

/// A figura fica na memória e os comandos vêm um por linha.
pub fn sessao(args: &[&str], entrada: impl BufRead, mut saida: impl Write) -> Result<(), String> {
    let o = Opcoes::ler(args, &["autorizar"], &[])?;
    let &[alvo] = &o.livres[..] else {
        return uso(
            "sessao NOME [--autorizar fora,dinheiro]   (depois, um comando por linha; `ajuda` mostra quais)",
        );
    };
    let t = abrir(alvo)?;
    let havia = t.estado.rascunho.is_some();
    avisar(&t);
    let mut s = Sessao::continuar(t)?;
    s.autorizado = autorizacao(o.valor("autorizar"))?;
    let mut diz = |t: String| {
        let r = writeln!(saida, "{t}").and_then(|()| saida.flush());
        r.map_err(|e| e.to_string())
    };
    let recuperei = if havia { "recuperei o rascunho: " } else { "" };
    diz(format!("{recuperei}{}", s.lugar()))?;
    for linha in entrada.lines() {
        let linha = linha.map_err(|e| e.to_string())?;
        let (comando, resto) = linha.trim().split_once(' ').unwrap_or((linha.trim(), ""));
        let resto = resto.trim();
        let r = match comando {
            "" => continue,
            "sair" => break,
            "ajuda" => Ok(AJUDA_DA_SESSAO.into()),
            "onde" => Ok(s.lugar()),
            "info" => Ok(info(s.cena())),
            "corrigir" => json_de(resto)
                .and_then(|v| Plano::ler_com(&v, &s.trabalho.config))
                .and_then(|p| s.corrigir(&p))
                .map(|r| {
                    let t = resposta(&r, &s.lugar());
                    if r.motivos.is_empty() {
                        format!("{t}\n{}", s.lugar())
                    } else {
                        t
                    }
                }),
            "pedir" => {
                let l = pedir::palavras(resto);
                pedir::na_sessao(&mut s, &l.iter().map(String::as_str).collect::<Vec<_>>())
            }
            "linha" => linha::na_sessao(&mut s, resto),
            "desfazer" => s.desfazer(),
            "refazer" => s.refazer(),
            "gravar" => s.gravar(Some(resto).filter(|r| !r.is_empty())),
            _ => Err(format!("não conheço {comando}\n{AJUDA_DA_SESSAO}")),
        };
        diz(r.unwrap_or_else(|e| format!("erro: {e}")))?;
    }
    if !s.passos().is_empty() {
        diz(format!("fica o rascunho: {}", s.lugar()))?;
    }
    Ok(())
}

pub(crate) fn info(cena: &Cena) -> String {
    let f = Figura {
        arquivo: String::new(),
        cena: cena.clone().no_lugar(),
    };
    let (a, b) = alturas(&f.cena);
    let (n, t) = (f.cena.objetos.len(), f.cena.triangulos());
    format!("{n} peça(s), {t} triângulos, de Z = {a:.1} a {b:.1} mm")
}
