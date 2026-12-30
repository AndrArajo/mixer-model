//! Comando `exportar`: a versão conferida vira arquivo de impressão.

use crate::{
    arquivo,
    config::ativa,
    figura::analise_autorizada,
    opcoes::Opcoes,
    plugin::{autorizacao, pastas},
    saida::Falha,
    trabalho::{curto, olhar, separar, uso},
};
use motor::{
    aceitos::repartir,
    analise::Relatorio,
    camadas::Config,
    cuidados::cuidados,
    exportar::{Entrega, FORMATOS, RECUSA, entregar},
    impressao::Perfil,
    imprimir::diagnosticar,
    medida::sem_confirmar,
    plugin::{self, Autorizacao, Plugin, Tipo},
    problemas::Lista,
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
        &["formatos", "forcar", "com", "autorizar", "ate"],
        &["config-atual", "separadas"],
    )?;
    let &[alvo] = &o.livres[..] else {
        return uso(
            "exportar NOME[/vNN] [--formatos stl,3mf,glb] [--separadas] [--com PLUGIN] [--config-atual] [--ate TRIÂNGULOS] [--forcar \"motivo\"]",
        );
    };
    let (pasta, _) = separar(alvo);
    let (t, versao) = olhar(alvo)?;
    // Sem dizer aqui, vale a entrega do arquivo da figura.
    let e = t.figura()?.map(|f| f.entrega).unwrap_or_default();
    let formatos = e.arquivos.join(",");
    let formatos = o.valor("formatos").unwrap_or(&formatos);
    let formatos = if formatos.is_empty() { "stl" } else { formatos };
    let q = Quer {
        formatos: formatos.split(',').collect(),
        com: o.valor("com").iter().flat_map(|c| c.split(',')).collect(),
        forcar: o.valor("forcar"),
        config_atual: o.tem("config-atual"),
        separadas: o.tem("separadas") || e.separadas == Some(true),
        ate: o.numero("ate")?.or(e.triangulos),
        autorizado: autorizacao(o.valor("autorizar"))?,
    };
    let pronto = preparar(&t, &versao, &q)?;
    entregue(
        &mut Trabalho::abrir_com(&pasta, &ativa()?)?,
        &versao,
        &q,
        &pronto,
    )
}

/// O que se pediu da entrega.
#[derive(Default)]
pub struct Quer<'a> {
    pub formatos: Vec<&'a str>,
    pub com: Vec<&'a str>,
    pub forcar: Option<&'a str>,
    pub config_atual: bool,
    pub separadas: bool,
    /// Quantos triângulos cabem em cada arquivo.
    pub ate: Option<usize>,
    pub autorizado: Autorizacao,
}

/// O que a análise da versão diz, antes de gravar qualquer arquivo.
pub struct Preparo {
    config: Config,
    escritores: Vec<Plugin>,
    impede: Vec<String>,
    cuidados: Vec<String>,
    /// O que foi aceito antes, e por isso não trava.
    aceitos: Vec<String>,
    mudou: bool,
}

/// O que ainda trava a entrega, sem os problemas já aceitos.
fn travas(
    r: &Relatorio,
    t: &Trabalho,
    versao: &str,
    perfil: &Perfil,
) -> Result<(Vec<String>, Vec<String>), String> {
    let aceitos = t.aceitos()?;
    if aceitos.is_empty() || r.impede.is_empty() {
        return Ok((r.impede.clone(), vec![]));
    }
    let achados = diagnosticar(r, perfil, usize::MAX);
    let l = Lista::ler(&t.pasta)?.seguinte(versao, &t.ficha.perfil, achados);
    let (abertos, valem, voltaram) = repartir(&l, &aceitos);
    let ficam = abertos.iter().filter(|p| p.achado.impede);
    let ficam = ficam.map(|p| format!("{} {}", p.codigo, p.achado.em_texto()));
    let valem = valem.iter().filter(|a| a.problema.achado.impede);
    let valem = valem.map(|a| format!("{} ({})", a.problema.codigo, a.motivo));
    Ok((voltaram.into_iter().chain(ficam).collect(), valem.collect()))
}

pub fn preparar(t: &Trabalho, versao: &str, q: &Quer) -> Result<Preparo, String> {
    let escritores = escritores(&q.formatos, &q.com, t)?;
    // Versão já feita sai com os números de quando foi feita, e não com os de hoje.
    let antiga = if q.config_atual {
        None
    } else {
        t.config_da(versao)?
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
    let mut p = Preparo {
        config,
        escritores,
        impede: vec![],
        cuidados: vec![],
        aceitos: vec![],
        mudou,
    };
    // Antes da análise, que demora: sem a medida confirmada não há o que fazer.
    if !sem_confirmar(&t.medidas()?).is_empty() {
        return Ok(p);
    }
    let nome = &t.ficha.perfil;
    let perfil = p.config.perfil(nome)?;
    let a = t.arquivo(versao)?;
    let r = analise_autorizada(&a.to_string_lossy(), nome, &p.config, q.autorizado)?.relatorio;
    let deitada = t.cena(versao)?.objetos.iter().any(|o| o.mesa.is_some());
    if q.formatos.contains(&"3mf") {
        p.cuidados = cuidados(&r, &perfil, deitada);
    }
    (p.impede, p.aceitos) = travas(&r, t, versao, &perfil)?;
    // O arquivo da figura que valia quando ela foi feita, ou o de hoje.
    let hoje = t.figura()?;
    let dela = if q.config_atual {
        None
    } else {
        t.figura_da(versao)?
    };
    if let (Some(d), Some(h)) = (&dela, &hoje) {
        p.mudou |= *d != h.sem_origem();
    }
    if let Some(f) = dela.or(hoje) {
        p.impede
            .extend(arquivo::impede(t, versao, &f, q.autorizado)?);
    }
    if let Some(motivo) = &t.versao(versao)?.forcada {
        p.impede.push(format!(
            "a {versao} foi feita aceitando uma recusa: {motivo}"
        ));
    }
    Ok(p)
}

/// Grava os arquivos e diz o que saiu.
pub fn entregue(t: &mut Trabalho, versao: &str, q: &Quer, p: &Preparo) -> Result<String, Falha> {
    let e = Entrega {
        versao,
        formatos: &q.formatos,
        impede: &p.impede,
        forcar: q.forcar,
        config: &p.config,
        escritores: &p.escritores,
        autorizado: q.autorizado,
        separadas: q.separadas,
        ate: q.ate,
        cuidados: &p.cuidados,
    };
    let feitos = entregar(t, &e).map_err(|e| {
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
    if !p.aceitos.is_empty() {
        let _ = write!(s, "\naceito antes: {}", curto(&p.aceitos.join("; "), 300));
    }
    if p.mudou {
        s.push_str(
            "\nusei os números de quando ela foi feita; para usar os de hoje: --config-atual",
        );
    }
    if !p.impede.is_empty() {
        let _ = write!(
            s,
            "\nforçada, apesar de: {}",
            curto(&p.impede.join("; "), 300)
        );
    }
    Ok(s)
}
