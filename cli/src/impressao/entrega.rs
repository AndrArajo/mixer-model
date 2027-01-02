//! Comando `exportar`: a versão conferida vira arquivo de impressão.

use crate::{
    arquivo,
    config::{ativa, com_rosca, config_de, perfil_de, trabalho_de},
    figura::{
        abrir_no_lado, analise_autorizada, examinar, lado_de, paredes_de_antes, resolver_paredes,
    },
    opcoes::Opcoes,
    plugin::{autorizacao, pastas},
    saida::Falha,
    trabalho::{curto, olhar, separar, uso},
};
use motor::{
    aceitos::{de_parede, repartir, resolver_parede},
    analise::{NAO_MEDIU, Relatorio},
    camadas::Config,
    cuidados::cuidados,
    exportar::{Entrega, FORMATOS, Gravar, Nomes, RECUSA, entregar, gravar_pecas, travar},
    impressao::Perfil,
    imprimir::diagnosticar,
    medida::sem_confirmar,
    plugin::{self, Autorizacao, Plugin, Tipo},
    problemas::Lista,
    trabalho::Trabalho,
};
use std::{fmt::Write as _, path::Path};

/// Quem grava cada formato no lugar do motor: o plug-in pedido em `--com` ou, no formato que
/// o motor não tem, o primeiro que souber.
fn escritores(formatos: &[&str], com: &[&str], c: &Config) -> Result<Vec<Plugin>, String> {
    let raizes = pastas(c, crate::plugin::PLUGINS.as_ref());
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
        &[
            "formatos",
            "forcar",
            "com",
            "autorizar",
            "ate",
            "perfil",
            "lado",
            "saida",
        ],
        &["config-atual", "separadas", "rosca"],
    )?;
    let &[alvo] = &o.livres[..] else {
        return uso(
            "exportar NOME[/vNN] [--formatos stl,3mf,glb] [--separadas] [--com PLUGIN] [--config-atual] [--ate TRIÂNGULOS] [--forcar \"motivo\"]\n   ou, de um arquivo só, sem trabalho:  exportar ARQUIVO --saida PASTA [--perfil P] [--lado X,Y,Z] [--rosca] [--formatos stl,3mf] [--forcar \"motivo\"]",
        );
    };
    if Path::new(alvo).is_file() {
        return do_arquivo(alvo, &o);
    }
    for so_arquivo in ["perfil", "lado", "saida"] {
        if o.valor(so_arquivo).is_some() {
            return Err(Falha::Erro(format!(
                "--{so_arquivo} é para exportar de um arquivo, e {alvo} não é um. No trabalho, o \
                 perfil é o dele, e o lado se guarda com a operação mesa"
            )));
        }
    }
    if o.tem("rosca") {
        return Err(Falha::Erro("--rosca é para exportar de um arquivo".into()));
    }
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

/// De um arquivo direto para a impressão: a mesma conferência e a mesma gravação de um
/// trabalho, sem criar nada além do que se pediu.
fn do_arquivo(alvo: &str, o: &Opcoes) -> Result<String, Falha> {
    let erro = |t: String| Err(Falha::Erro(t));
    if trabalho_de(alvo).is_some() {
        return erro(format!(
            "{alvo} é de um trabalho: exporte pelo nome, NOME/vNN"
        ));
    }
    let Some(pasta) = o.valor("saida").map(Path::new) else {
        return erro("diga em --saida a pasta onde gravar".into());
    };
    if o.valor("ate").is_some() || o.tem("config-atual") {
        return erro("--ate e --config-atual só valem para um trabalho".into());
    }
    let formatos = o.valor("formatos").unwrap_or("stl");
    let formatos: Vec<&str> = formatos.split(',').collect();
    let com: Vec<&str> = o.valor("com").iter().flat_map(|c| c.split(',')).collect();
    let nome = Path::new(alvo).file_stem().unwrap_or_default();
    let nome = nome.to_string_lossy();
    let entrada = Path::new(alvo).canonicalize().ok();
    for f in &formatos {
        let sai = pasta.join(format!("{nome}.{f}"));
        if sai.canonicalize().is_ok_and(|s| Some(s) == entrada) {
            return erro(format!("{}: gravaria por cima da entrada", sai.display()));
        }
    }
    let config = config_de(alvo)?;
    let perfil = perfil_de(alvo, o.valor("perfil"), &config);
    let config = com_rosca(config, &perfil, o.tem("rosca"))?;
    let limites = config.perfil(&perfil)?;
    let lado = lado_de(alvo, o.numeros("lado")?)?;
    let autorizado = autorizacao(o.valor("autorizar"))?;
    let escritores = escritores(&formatos, &com, &config)?;
    // Medida de encaixe sem confirmação trava aqui como trava num trabalho.
    let f = abrir_no_lado(alvo, lado)?;
    let cena = &f.cena;
    let faltam = cena.medidas_sem_confirmar(&Default::default());
    if !faltam.is_empty() {
        let l = faltam.join("; ");
        return Err(Falha::Nao(format!(
            "{RECUSA}: medida de encaixe sem confirmação na fórmula: {l}"
        )));
    }
    let r = examinar(&f, &perfil, &config, autorizado, pasta)?.0;
    let forcar = o.valor("forcar");
    travar(&r.impede, forcar).map_err(Falha::Nao)?;
    let deitada = cena.objetos.iter().any(|o| o.mesa.is_some());
    let cuidados = if formatos.contains(&"3mf") {
        cuidados(&r, &limites, deitada)
    } else {
        vec![]
    };
    let g = Gravar {
        formatos: &formatos,
        perfil: &limites,
        escritores: &escritores,
        autorizado,
        cuidados: &cuidados,
        separadas: o.tem("separadas"),
        nomes: Nomes::SoSeVarias,
        rascunho: pasta,
    };
    let feitos = gravar_pecas(cena, pasta, &nome, &g).map_err(recusa_ou_erro)?;
    let l: Vec<String> = feitos.iter().map(|a| a.display().to_string()).collect();
    let mut s = format!(
        "{alvo} exportado e conferido: {}",
        curto(&l.join(", "), 600)
    );
    if !r.impede.is_empty() {
        let _ = write!(
            s,
            "\nforçada, apesar de: {}",
            curto(&r.impede.join("; "), 300)
        );
    }
    Ok(s)
}

fn recusa_ou_erro(e: String) -> Falha {
    if e.starts_with(RECUSA) {
        Falha::Nao(e)
    } else {
        Falha::Erro(e)
    }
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

/// O que ainda trava a entrega e o que já foi aceito.
#[derive(Default)]
struct Travas {
    impede: Vec<String>,
    aceitos: Vec<String>,
    /// A parede fina aceita, com a peça e o motivo, para quem imprime saber.
    paredes: Vec<String>,
}

/// Sem os problemas já aceitos, por `aceitar` ou por `aceitando parede`.
fn travas(r: &Relatorio, t: &Trabalho, versao: &str, perfil: &Perfil) -> Result<Travas, String> {
    let nome = &t.ficha.perfil;
    let achados = diagnosticar(r, perfil, usize::MAX);
    let l = Lista::ler(&t.pasta)?.seguinte(versao, nome, achados);
    if t.paredes_a_resolver(versao)?.iter().any(|v| v == versao) {
        // Os códigos que o aceite usa têm de continuar os mesmos.
        l.gravar(&t.pasta)?;
        resolver_parede(&t.pasta, &l, r)?;
    }
    let forcada = t.versao(versao)?.forcada.as_deref();
    let aceitos = t.aceitos_em(versao)?;
    let (abertos, valem, voltaram) = repartir(&l, &aceitos);
    let valem: Vec<_> = (valem.iter())
        .filter(|a| a.problema.achado.impede)
        .collect();
    let mut s = Travas::default();
    for a in &valem {
        let (p, motivo) = (&a.problema, &a.motivo);
        s.aceitos.push(format!("{} ({motivo})", p.codigo));
        let diz = format!("Parede fina de propósito em {}: {motivo}.", p.achado.peca);
        if de_parede(r, &p.achado) && !s.paredes.contains(&diz) {
            s.paredes.push(diz);
        }
    }
    let ficam: Vec<_> = abertos.iter().filter(|p| p.achado.impede).collect();
    if aceitos.is_empty() {
        s.impede.clone_from(&r.impede);
    } else {
        s.impede.extend(voltaram);
        let ficam = ficam.iter();
        s.impede
            .extend(ficam.map(|p| format!("{} {}", p.codigo, p.achado.em_texto())));
        // Regra que não se conseguiu medir não vira problema com código, e ninguém a aceita.
        let sem_medir = r.problemas.iter();
        let sem_medir = sem_medir.filter(|a| a.impede && a.regra == NAO_MEDIU);
        s.impede.extend(sem_medir.map(|a| a.problema.clone()));
    }
    if let Some(motivo) = forcada {
        let diz = format!("a {versao} foi feita aceitando uma recusa: {motivo}");
        if ficam.iter().any(|p| de_parede(r, &p.achado)) {
            s.impede.push(diz);
        } else if s.paredes.is_empty() {
            s.aceitos.push(format!("parede ({motivo})"));
            s.paredes
                .push(format!("Parede fina de propósito: {motivo}."));
        }
    }
    Ok(s)
}

pub fn preparar(t: &Trabalho, versao: &str, q: &Quer) -> Result<Preparo, String> {
    let escritores = escritores(&q.formatos, &q.com, &t.config)?;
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
    let de_antes = paredes_de_antes(t, versao)?;
    resolver_paredes(&t.pasta, &de_antes, nome, &p.config, q.autorizado)?;
    let a = t.arquivo(versao)?;
    let r = analise_autorizada(&a.to_string_lossy(), nome, &p.config, q.autorizado)?.relatorio;
    let deitada = t.cena(versao)?.objetos.iter().any(|o| o.mesa.is_some());
    if q.formatos.contains(&"3mf") {
        p.cuidados = cuidados(&r, &perfil, deitada);
    }
    let s = travas(&r, t, versao, &perfil)?;
    (p.impede, p.aceitos) = (s.impede, s.aceitos);
    if q.formatos.contains(&"3mf") {
        p.cuidados.extend(s.paredes);
    }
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
    let feitos = entregar(t, &e).map_err(recusa_ou_erro)?;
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
