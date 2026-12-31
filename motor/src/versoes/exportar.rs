//! Entrega: grava os arquivos de impressão, com cada peça deitada na mesa dela, e confere o
//! que foi gravado.

use crate::{
    Cena, Malha,
    arquivos::{self, tmf::Extras},
    camada::{apoio_errado, deitar},
    camadas::Config,
    medida::sem_confirmar,
    perfil::Perfil,
    plano::Plano,
    plugin::{Autorizacao, Plugin},
    sessao::Sessao,
    trabalho::{Evento, Trabalho},
};
use serde_json::json;
use std::path::{Path, PathBuf};

/// O que o próprio motor sabe gravar.
pub const FORMATOS: [&str; 6] = ["stl", "3mf", "obj", "ply", "glb", "mixer"];

pub struct Entrega<'a> {
    pub versao: &'a str,
    pub formatos: &'a [&'a str],
    /// O que a análise achou que impede a impressão.
    pub impede: &'a [String],
    /// O motivo de quem mandou exportar mesmo assim.
    pub forcar: Option<&'a str>,
    /// Os números que valem nesta entrega.
    pub config: &'a Config,
    /// Quem grava no lugar do motor, pelo formato.
    pub escritores: &'a [Plugin],
    pub autorizado: Autorizacao,
    /// Linhas que vão ao lado do arquivo, para quem fatia.
    pub cuidados: &'a [String],
    /// Cada peça por si, na mesa, mesmo que nenhuma tenha o lado dela guardado.
    pub separadas: bool,
    /// Quantos triângulos cabem na entrega: passando, sai uma cópia mais leve.
    pub ate: Option<usize>,
}

/// Como as peças viram arquivo, sem depender de trabalho.
pub struct Gravar<'a> {
    pub formatos: &'a [&'a str],
    pub perfil: &'a Perfil,
    pub escritores: &'a [Plugin],
    pub autorizado: Autorizacao,
    pub cuidados: &'a [String],
    pub separadas: bool,
    pub nomes: Nomes,
    /// Onde os plug-ins de arquivo trabalham.
    pub rascunho: &'a Path,
}

/// Como se chama o arquivo de uma peça que sai sozinha.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nomes {
    /// Sempre com o nome da peça no fim.
    ComPeca,
    /// Só quando há mais de uma: a única fica com o nome da entrega.
    SoSeVarias,
}

/// Grava a versão em `saida/` com a configuração do trabalho. Ver [`entregar`].
pub fn exportar(
    t: &mut Trabalho,
    versao: &str,
    formatos: &[&str],
    impede: &[String],
    forcar: Option<&str>,
) -> Result<Vec<PathBuf>, String> {
    let config = t.config.clone();
    let e = Entrega {
        versao,
        formatos,
        impede,
        forcar,
        config: &config,
        escritores: &[],
        autorizado: Autorizacao::default(),
        cuidados: &[],
        separadas: false,
        ate: None,
    };
    entregar(t, &e)
}

/// Assim começa a recusa de quem não passou na conferência. O resto é erro.
pub const RECUSA: &str = "não exportei";

/// Grava a versão em `saida/`, um arquivo por formato, só com as peças visíveis. Se alguma
/// peça tem o lado da mesa guardado, cada uma sai deitada; formato de uma malha só vira um
/// arquivo por peça, e o 3MF leva todas, lado a lado.
///
/// Medida de encaixe sem confirmação bloqueia sempre. O que `impede` a impressão
/// também, a não ser que `forcar` traga o motivo.
pub fn entregar(t: &mut Trabalho, e: &Entrega) -> Result<Vec<PathBuf>, String> {
    let versao = e.versao;
    let faltam = sem_confirmar(&t.medidas()?);
    if !faltam.is_empty() {
        return Err(format!(
            "{RECUSA}: medida de encaixe sem confirmação: {}. \
             Meça e confirme com `medida NOME confirmar`",
            faltam.join("; ")
        ));
    }
    if let Some(motivo) = t.descarte(versao) {
        return Err(format!("{RECUSA}: a {versao} foi descartada ({motivo})"));
    }
    travar(e.impede, e.forcar)?;
    let perfil = e.config.perfil(&t.ficha.perfil)?;
    let cena = t.cena(versao)?;
    let faltam = cena.medidas_sem_confirmar(&t.medidas()?);
    if !faltam.is_empty() {
        return Err(format!(
            "{RECUSA}: medida de encaixe sem confirmação na fórmula: {}. \
             Meça e confirme com `trocar peca=PEÇA confirmar=MEDIDA`",
            faltam.join("; ")
        ));
    }
    let cena = cena.no_lugar();
    if cena.objetos.is_empty() {
        return Err("nenhuma peça visível para exportar".into());
    }
    let cena = match e.ate {
        Some(ate) if cena.triangulos() > ate => leve(t, &cena, ate)?,
        _ => cena,
    };
    let altura = {
        let m = cena.objetos.iter().map(|o| o.malha.medir());
        let vazia = (f64::INFINITY, f64::NEG_INFINITY);
        let (a, b) = m.fold(vazia, |s, m| (s.0.min(m.minimo[2]), s.1.max(m.maximo[2])));
        (b - a).round()
    };
    let raiz = format!("{}_{versao}_{altura}mm", t.ficha.nome);
    let g = Gravar {
        formatos: e.formatos,
        perfil: &perfil,
        escritores: e.escritores,
        autorizado: e.autorizado,
        cuidados: e.cuidados,
        separadas: e.separadas,
        nomes: Nomes::ComPeca,
        rascunho: &t.pasta,
    };
    let feitos = gravar_pecas(&cena, &t.pasta.join("saida"), &raiz, &g)?;
    let nome = |a: &PathBuf| a.file_name().unwrap_or_default().to_string_lossy().into();
    let config = Some(t.guardar_config(e.config)?);
    t.anotar(Evento::Exportacao {
        versao: versao.into(),
        arquivos: feitos.iter().map(nome).collect(),
        forcada: e.forcar.filter(|_| !e.impede.is_empty()).map(str::to_owned),
        config,
    })?;
    Ok(feitos)
}

/// Para tudo quando algo impede a impressão e ninguém disse por que exportar assim mesmo.
pub fn travar(impede: &[String], forcar: Option<&str>) -> Result<(), String> {
    const CABEM: usize = 4;
    if impede.is_empty() || forcar.is_some_and(|m| !m.trim().is_empty()) {
        return Ok(());
    }
    let resto = impede.len().saturating_sub(CABEM);
    let resto = (resto > 0).then(|| format!("e mais {resto}"));
    let l: Vec<String> = impede.iter().take(CABEM).cloned().chain(resto).collect();
    Err(format!(
        "{RECUSA}: {}. Para exportar assim mesmo: --forcar \"motivo\"",
        l.join("; ")
    ))
}

/// Grava as peças de `cena`, que já estão no lugar, em `pasta`, com `raiz` no começo de cada
/// nome. Se alguma tem o lado da mesa guardado, cada uma sai deitada.
pub fn gravar_pecas(
    cena: &Cena,
    pasta: &Path,
    raiz: &str,
    g: &Gravar,
) -> Result<Vec<PathBuf>, String> {
    let perfil = g.perfil;
    // O fatiador abre cada peça como um objeto: o limite é de cada uma.
    let grande = |o: &&crate::Objeto| o.malha.triangulos.len() > perfil.triangulos_max;
    if let Some(o) = cena.objetos.iter().find(grande) {
        return Err(format!(
            "{RECUSA}: {} tem {} triângulos, e o perfil aceita até {}. Reduza com `decimar`",
            o.nome,
            o.malha.triangulos.len(),
            perfil.triangulos_max
        ));
    }
    let deitadas = g.separadas || cena.objetos.iter().any(|o| o.mesa.is_some());
    let mesas = if deitadas {
        na_mesa(cena, perfil)?
    } else {
        vec![]
    };
    std::fs::create_dir_all(pasta).map_err(|e| format!("{}: {e}", pasta.display()))?;
    let da_peca = |c: &Cena| match g.nomes {
        Nomes::SoSeVarias if mesas.len() == 1 => raiz.to_owned(),
        _ => format!("{raiz}_{}", simples(&c.objetos[0].nome)),
    };
    let mut feitos = Vec::new();
    for f in g.formatos {
        let lista: Vec<(String, Cena)> = match *f {
            _ if !deitadas => vec![(raiz.to_owned(), cena.clone())],
            "3mf" | "glb" | "obj" | "mixer" => vec![(raiz.to_owned(), lado_a_lado(&mesas, perfil))],
            _ => mesas.iter().map(|c| (da_peca(c), c.clone())).collect(),
        };
        for (nome, cena) in lista {
            let a = pasta.join(format!("{nome}.{f}"));
            um_arquivo(&cena, &a, f, g)?;
            feitos.push(a);
        }
    }
    if !g.cuidados.is_empty() {
        let a = pasta.join(format!("{raiz}_cuidados.txt"));
        let texto = g.cuidados.join("\n") + "\n";
        std::fs::write(&a, texto).map_err(|e| format!("{}: {e}", a.display()))?;
        feitos.push(a);
    }
    Ok(feitos)
}

/// A mesma figura com menos triângulos. Passa pela conferência de qualquer pedido, e a versão
/// não muda.
fn leve(t: &Trabalho, cena: &Cena, ate: usize) -> Result<Cena, String> {
    let plano = Plano::ler(&json!({
        "zona": "tudo",
        "operacoes": [{"op": "decimar", "razao": ate as f64 / cena.triangulos() as f64}],
    }))?;
    let r = Sessao::provar(t, cena, &plano)?;
    let motivos = r.motivos.join("; ");
    r.cena.ok_or_else(|| {
        format!(
            "{RECUSA}: a cópia de {ate} triângulos não passou na conferência: {motivos}. \
             Peça mais triângulos"
        )
    })
}

fn um_arquivo(cena: &Cena, a: &Path, formato: &str, g: &Gravar) -> Result<(), String> {
    let quem = g
        .escritores
        .iter()
        .find(|p| p.ficha.grava.iter().any(|f| f == formato));
    if let Some(p) = quem {
        let pasta = pasta_nova(&g.rascunho.join("pedidos"), &p.ficha.nome)?;
        return p.gravar_com(cena, a, &pasta, g.autorizado, &json!(g.perfil));
    }
    if formato == "3mf" {
        let x = Extras::do_perfil(g.perfil, g.cuidados);
        // O 3MF não se lê de volta; os outros são reabertos e comparados.
        return arquivos::gravar_3mf(cena, a, &x);
    }
    arquivos::gravar(cena, a)?;
    let lida = arquivos::ler(a, None)?.cena;
    if cantos(&lida).ne(cantos(cena)) {
        return Err(format!("{}: gravou diferente da figura", a.display()));
    }
    Ok(())
}

fn pasta_nova(raiz: &Path, nome: &str) -> Result<PathBuf, String> {
    (1..10_000)
        .map(|n| raiz.join(format!("{nome}_exportar_{n:03}")))
        .find(|p| !p.exists())
        .ok_or_else(|| format!("{}: pastas demais", raiz.display()))
}

/// Nome de peça que serve de nome de arquivo.
fn simples(nome: &str) -> String {
    let nome = nome.strip_prefix("Figura.").unwrap_or(nome);
    let troca = |c: char| {
        if c.is_alphanumeric() || "-_".contains(c) {
            c
        } else {
            '_'
        }
    };
    nome.chars().map(troca).collect()
}

/// Cada peça sozinha, deitada em Z = 0. O lado guardado que não serve de apoio é recusado.
fn na_mesa(cena: &Cena, perfil: &Perfil) -> Result<Vec<Cena>, String> {
    let l = cena.objetos.iter().map(|o| {
        let mut so = Cena {
            objetos: vec![o.clone()],
            materiais: cena.materiais.clone(),
            imagens: cena.imagens.clone(),
        };
        let m = deitar(&o.malha, o.mesa.as_ref());
        if o.mesa.is_some()
            && let Some(e) = apoio_errado(&m, perfil, o.soltas)
        {
            return Err(format!(
                "{RECUSA}: {}: {e}. Escolha o lado de novo com a operação mesa",
                o.nome
            ));
        }
        so.objetos[0].malha = m;
        so.objetos[0].mesa = None;
        Ok(so)
    });
    l.collect()
}

/// Todas numa mesa só, em fila, sem uma encostar na outra.
fn lado_a_lado(mesas: &[Cena], perfil: &Perfil) -> Cena {
    let mut fim = Cena {
        objetos: vec![],
        materiais: mesas[0].materiais.clone(),
        imagens: mesas[0].imagens.clone(),
    };
    let mut x = 0.0;
    for o in mesas.iter().flat_map(|c| &c.objetos) {
        let m: Malha = o.malha.clone();
        let d = m.medir();
        let anda = [x - d.minimo[0], -(d.minimo[1] + d.maximo[1]) / 2.0, 0.0];
        x += d.maximo[0] - d.minimo[0] + perfil.entre_pecas_mm;
        let mut o = o.clone();
        for p in &mut o.malha.posicoes {
            (0..3).for_each(|i| p[i] = (f64::from(p[i]) + anda[i]) as f32);
        }
        fim.objetos.push(o);
    }
    fim
}

fn cantos(cena: &Cena) -> impl Iterator<Item = [[f64; 3]; 3]> + '_ {
    cena.malhas()
        .flat_map(|m| (0..m.triangulos.len()).map(|t| m.cantos(t)))
}
