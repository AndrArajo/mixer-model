//! Comando `exportar`: a versão conferida vira arquivo de impressão.

use crate::{
    config::ativa,
    figura::analise_autorizada,
    opcoes::Opcoes,
    plugin::{autorizacao, pastas},
    saida::Falha,
    trabalho::{curto, olhar, separar, uso},
};
use motor::{
    cuidados::cuidados,
    exportar::{Entrega, FORMATOS, RECUSA, entregar},
    medida::sem_confirmar,
    plugin::{self, Plugin, Tipo},
    trabalho::Trabalho,
};
use std::fmt::Write as _;

/// Quem grava cada formato no lugar do motor: o plug-in pedido em `--com` ou, no formato que
/// o motor não tem, o primeiro que souber.
fn escritores(formatos: &[&str], com: &[&str], t: &Trabalho) -> Result<Vec<Plugin>, String> {
    let raizes = pastas(&t.config, crate::plugin::PLUGINS.as_ref());
    let mut l = Vec::new();
    for nome in com {
        let p = plugin::achar_em(&raizes, nome)?;
        if p.ficha.tipo != Tipo::Arquivo || p.ficha.grava.is_empty() {
            return Err(format!("{nome} não grava arquivo"));
        }
        l.push(p);
    }
    let sabe = |l: &[Plugin], f: &str| l.iter().any(|p| p.ficha.grava.iter().any(|g| g == f));
    for f in formatos {
        if FORMATOS.contains(f) || sabe(&l, f) {
            continue;
        }
        let todos = raizes.iter().flat_map(|r| plugin::listar(r));
        let mut todos = todos.filter_map(|x| x.1.ok());
        let p = todos.find(|p| p.ficha.grava.iter().any(|g| g == f));
        l.push(p.ok_or(format!(
            "não gravo {f}, e nenhum plug-in de arquivo grava. Formatos: {}",
            FORMATOS.join(", ")
        ))?);
    }
    Ok(l)
}

pub fn exportar(args: &[&str]) -> Result<String, Falha> {
    let o = Opcoes::ler(
        args,
        &["formatos", "forcar", "com", "autorizar"],
        &["config-atual", "separadas"],
    )?;
    let &[alvo] = &o.livres[..] else {
        return uso(
            "exportar NOME[/vNN] [--formatos stl,3mf,glb] [--separadas] [--com PLUGIN] [--config-atual] [--forcar \"motivo\"]",
        );
    };
    let (pasta, _) = separar(alvo);
    let (t, versao) = olhar(alvo)?;
    let formatos: Vec<&str> = o.valor("formatos").unwrap_or("stl").split(',').collect();
    let com: Vec<&str> = o.valor("com").iter().flat_map(|c| c.split(',')).collect();
    let escritores = escritores(&formatos, &com, &t)?;
    // Versão já feita sai com os números de quando foi feita, e não com os de hoje.
    let antiga = if o.tem("config-atual") {
        None
    } else {
        t.config_da(&versao)?
    };
    let mudou = match &antiga {
        Some(a) => a.digital(&t.ficha.perfil)? != t.config.digital(&t.ficha.perfil)?,
        None => false,
    };
    // O validador que passou a valer depois também olha a versão de antes.
    let config = match antiga {
        Some(a) => a.com_examinadores_de(&t.config)?,
        None => t.config.clone(),
    };
    let autorizado = autorizacao(o.valor("autorizar"))?;
    let perfil = t.ficha.perfil.clone();
    // Antes da análise, que demora: sem a medida confirmada não há o que fazer.
    let (mut impede, mut linhas) = (vec![], vec![]);
    if sem_confirmar(&t.medidas()?).is_empty() {
        let a = t.arquivo(&versao)?;
        let r = analise_autorizada(&a.to_string_lossy(), &perfil, &config, autorizado)?;
        let r = r.relatorio;
        let cena = t.cena(&versao)?;
        let deitada = cena.objetos.iter().any(|o| o.mesa.is_some());
        linhas = cuidados(&r, &config.perfil(&perfil)?, deitada);
        impede = r.impede;
    }
    let mut t = Trabalho::abrir_com(&pasta, &ativa()?)?;
    let e = Entrega {
        versao: &versao,
        formatos: &formatos,
        impede: &impede,
        forcar: o.valor("forcar"),
        config: &config,
        escritores: &escritores,
        autorizado,
        separadas: o.tem("separadas"),
        cuidados: if formatos.contains(&"3mf") {
            &linhas
        } else {
            &[]
        },
    };
    let feitos = entregar(&mut t, &e).map_err(|e| {
        if e.starts_with(RECUSA) {
            Falha::Nao(e)
        } else {
            Falha::Erro(e)
        }
    })?;
    const CABEM: usize = 4;
    let l: Vec<String> = feitos.iter().map(|a| a.display().to_string()).collect();
    let mut s = format!(
        "{versao} exportada e conferida: {}",
        l[..l.len().min(CABEM)].join(", ")
    );
    if l.len() > CABEM {
        let _ = write!(s, " e mais {}", l.len() - CABEM);
    }
    if mudou {
        s.push_str(
            "\nusei os números de quando ela foi feita; para usar os de hoje: --config-atual",
        );
    }
    if !impede.is_empty() {
        let _ = write!(
            s,
            "\nforçada, apesar de: {}",
            curto(&impede.join("; "), 300)
        );
    }
    Ok(s)
}
