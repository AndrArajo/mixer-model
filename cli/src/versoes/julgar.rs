//! Comandos que julgam uma versão: `comparar`, `validar`, `revisar` e `criterio`.

use crate::{
    combinado::proteger,
    config::{ativa, config_de, perfil_de},
    diario::anotar_no_diario,
    figura::analise_com,
    medir::poucos,
    olhar::lado,
    opcoes::Opcoes,
    saida::Falha,
    trabalho::{abrir, json_de, mudou, olhar, separar, uso, zona},
};
use motor::{
    Cena, arquivos,
    conferencia::{Conferencia, Origem, Regras, conferir},
    contrato::Dado,
    guia::Guia,
    plano::Plano,
    revisao::{Modo, Regra},
    trabalho::Trabalho,
    zona::{MARGEM, Zona},
};
use serde_json::json;
use std::{collections::BTreeMap, path::Path};

/// Compara duas figuras inteiras com as regras de sempre, sem trava.
fn contra(
    antes: &Cena,
    depois: &Cena,
    zona: &Zona,
    guia: &Guia,
    parede_min_mm: f64,
) -> Result<Conferencia, String> {
    let (a, b) = (antes.toda_no_lugar(), depois.toda_no_lugar());
    let regras = Regras {
        zona: &(guia.seguir(zona, &[], &a)?.zona).achar(&a, &guia.regioes, MARGEM)?,
        travas: &BTreeMap::new(),
        altera: &[Dado::Forma, Dado::Triangulos, Dado::Cor, Dado::Pecas],
        mudanca_max_mm: f64::INFINITY,
        parede_min_mm: Some(parede_min_mm),
    };
    Ok(conferir(&a, &b, &regras))
}

/// A zona do plano que fez a versão, quando foi um só.
fn zona_da_versao(t: &Trabalho, versao: &str) -> Result<Option<Zona>, String> {
    let &[n] = &t.versao(versao)?.tentativas[..] else {
        return Ok(None);
    };
    let pedido = t.tentativas().find(|x| x.numero == n).map(|x| &x.pedido);
    let zona = pedido.and_then(|p| p.get("zona")).map(Zona::ler);
    let do_plano = || {
        let ops = Plano::ler_com(pedido?, &t.config).ok()?.operacoes;
        let [op] = &ops[..] else { return None };
        let r = motor::contrato::Registro::default();
        let c = r.chamar(&op.op, &op.parametros).ok()?;
        op.zona.clone().or_else(|| c.zona())
    };
    Ok(zona.transpose()?.or_else(do_plano))
}

/// Um arquivo qualquer ou `NOME/vNN`.
fn figura(alvo: &str) -> Result<Cena, String> {
    let a = Path::new(alvo);
    if a.exists() && !a.join("trabalho.json").exists() {
        return Ok(arquivos::ler(a, None)?.cena);
    }
    let (t, v) = olhar(alvo)?;
    t.cena_ou_vazia(&v)
}

fn julgamento(c: &Conferencia) -> String {
    let mut s = mudou(c);
    if !c.avisos.is_empty() {
        s = format!("{s}\naviso: {}", c.avisos.join("; "));
    }
    if c.passou() {
        format!("{s}\nveredito: ok")
    } else {
        format!("{s}\nveredito: {}", poucos(&c.motivos))
    }
}

pub fn comparar(args: &[&str]) -> Result<String, String> {
    let o = Opcoes::ler(
        args,
        &["zona", "regiao", "area", "imagem", "perfil"],
        &["detalhe", "sem-sombra"],
    )?;
    let perfil = o.valor("perfil");
    let (antes, depois, z, guia, perfil) = match o.livres[..] {
        // Uma versão só: contra a base dela, com a zona do plano.
        [alvo] => {
            let (t, v) = olhar(alvo)?;
            let base = t.versao(&v)?.base.clone();
            let base = base.ok_or(format!("a {v} é a primeira: não há com o que comparar"))?;
            let z = zona(&o)?.or(zona_da_versao(&t, &v)?);
            let perfil = t.config.perfil(perfil.unwrap_or(&t.ficha.perfil))?;
            (t.cena_ou_vazia(&base)?, t.cena(&v)?, z, t.guia()?, perfil)
        }
        [a, b] => {
            let guia = Trabalho::olhar_com(&separar(a).0, &ativa()?)
                .map_or(Ok(Guia::default()), |t| t.guia())?;
            let config = config_de(a)?;
            let perfil = config.perfil(&perfil_de(a, perfil, &config))?;
            (figura(a)?, figura(b)?, zona(&o)?, guia, perfil)
        }
        _ => {
            return uso(
                "comparar NOME/vNN | A B [--zona JSON] [--imagem ARQ.png] [--sem-sombra] [--detalhe]",
            );
        }
    };
    let c = contra(
        &antes,
        &depois,
        &z.unwrap_or(Zona::Tudo),
        &guia,
        perfil.parede_min_mm,
    )?;
    let mut s = julgamento(&c);
    if let Some(destino) = o.valor("imagem") {
        let l = vec![("antes".into(), antes), ("depois".into(), depois)];
        let j = lado::Jeito {
            sem_sombra: o.tem("sem-sombra"),
            ajudar: false,
        };
        lado::lado_a_lado(l, Path::new(destino), j)?;
        s = format!("{s}\nimagem {destino}");
    }
    if o.tem("detalhe") {
        s = format!(
            "{s}\n{}",
            serde_json::to_string_pretty(&c).unwrap_or_default()
        );
    }
    Ok(s)
}

fn regras_da(t: &Trabalho, versao: &str) -> Result<Vec<Regra>, String> {
    let perfil = &t.ficha.perfil;
    let analise = |v: &str| {
        let a = t.arquivo(v)?;
        Ok::<_, String>(analise_com(&a.to_string_lossy(), perfil, &t.config)?.relatorio)
    };
    let base = match t.versao(versao)?.base.as_deref() {
        // Quem começou do zero não tem com que comparar.
        Some(b) if t.ficha.entrada.is_empty() && t.cena_ou_vazia(b)?.objetos.is_empty() => None,
        b => b.map(analise).transpose()?,
    };
    Ok(t.ficha.criterio.revisar(&analise(versao)?, base.as_ref()))
}

fn regras_em_texto(l: &[Regra]) -> String {
    let ruins: Vec<String> = l
        .iter()
        .filter(|r| !r.certo)
        .map(|r| format!("{} {:.1} (limite {:.1})", r.nome, r.valor, r.limite))
        .collect();
    if ruins.is_empty() {
        format!("critério: {} regras, todas ok", l.len())
    } else {
        format!(
            "critério: {} de {} fora: {}",
            ruins.len(),
            l.len(),
            ruins.join("; ")
        )
    }
}

pub fn validar(args: &[&str]) -> Result<String, Falha> {
    let o = Opcoes::ler(args, &["nota"], &["sem-diario"])?;
    let &[alvo] = &o.livres[..] else {
        return uso("validar NOME[/vNN] [--nota \"o que mudou\"] [--sem-diario]");
    };
    let (t, v) = olhar(alvo)?;
    let mut l = Vec::new();
    let mut certo = true;
    if let Some(base) = &t.versao(&v)?.base {
        let z = zona_da_versao(&t, &v)?.unwrap_or(Zona::Tudo);
        let c = contra(
            &t.cena_ou_vazia(base)?,
            &t.cena(&v)?,
            &z,
            &t.guia()?,
            t.config.perfil(&t.ficha.perfil)?.parede_min_mm,
        )?;
        certo &= c.passou();
        l.push(format!("{v} contra {base}: {}", julgamento(&c)));
    }
    let a = t.arquivo(&v)?;
    let r = analise_com(&a.to_string_lossy(), &t.ficha.perfil, &t.config)?.relatorio;
    l.push(format!(
        "impede ({}): {}",
        r.impede.len(),
        poucos(&r.impede)
    ));
    let regras = regras_da(&t, &v)?;
    certo &= regras.iter().all(|r| r.certo);
    l.push(regras_em_texto(&regras));
    let fim = if certo { "validada" } else { "não passou" };
    l.push(format!("{v}: {fim}"));
    if !o.tem("sem-diario") {
        let titulo = o.valor("nota").unwrap_or(&t.versao(&v)?.rotulo).to_owned();
        anotar_no_diario(&t.pasta, &format!("{v} — {titulo}"), &l.join("\n"))?;
    }
    if certo {
        Ok(l.join("\n"))
    } else {
        Err(Falha::Nao(l.join("\n")))
    }
}

pub fn revisar(args: &[&str]) -> Result<String, String> {
    let o = Opcoes::ler(args, &["aprovar", "reprovar"], &[])?;
    let &[alvo] = &o.livres[..] else {
        return uso("revisar NOME[/vNN] [--aprovar \"nota\" | --reprovar \"motivo\"]");
    };
    let (t, v) = olhar(alvo)?;
    let (aprovada, motivo) = match (o.valor("aprovar"), o.valor("reprovar")) {
        (None, None) => {
            let l = regras_da(&t, &v)?;
            let modo = json!(t.ficha.criterio.modo);
            let modo = modo.as_str().unwrap_or_default().to_owned();
            let l: Vec<String> = [format!("{v}, modo {modo}. {}", regras_em_texto(&l))]
                .into_iter()
                .chain(l.chunks(3).map(|l| {
                    let l = l
                        .iter()
                        .map(|r| format!("{} {:.1}/{:.1}", r.nome, r.valor, r.limite));
                    format!("  {}", l.collect::<Vec<_>>().join(" · "))
                }))
                .collect();
            return Ok(l.join("\n"));
        }
        (Some(n), None) => (true, n),
        (None, Some(m)) if !m.trim().is_empty() => (false, m),
        _ => return Err("diga --aprovar ou --reprovar, e o motivo da reprovação".into()),
    };
    drop(t);
    let mut t = Trabalho::abrir_com(&separar(alvo).0, &ativa()?)?;
    t.julgar(&v, aprovada, motivo)?;
    if !aprovada {
        return Ok(format!("{v} reprovada: {motivo}"));
    }
    // O que foi aprovado numa área não muda mais sem ordem.
    let area = zona_da_versao(&t, &v)?
        .map(|z| z.area(&t.regioes()?))
        .transpose()?
        .flatten();
    let Some(area) = area else {
        return Ok(format!("{v} aprovada"));
    };
    if t.estado.atual != v || t.travas()?.contains_key(&v) {
        return Ok(format!(
            "{v} aprovada; a área não foi travada porque ela não é a atual ou já estava"
        ));
    }
    proteger(&mut t, &v, area, Origem::Aprovada, motivo)?;
    Ok(format!(
        "{v} aprovada, e a área dela ficou travada com o nome {v}"
    ))
}

pub fn criterio(args: &[&str]) -> Result<String, String> {
    let Some((&alvo, mudancas)) = args.split_first() else {
        return uso("criterio NOME [basico|avancado] [regra=limite]...");
    };
    let mut t = if mudancas.is_empty() {
        olhar(alvo)?.0
    } else {
        abrir(alvo)?
    };
    for m in mudancas {
        match (*m, m.split_once('=')) {
            ("basico", _) => t.ficha.criterio.modo = Modo::Basico,
            ("avancado", _) => t.ficha.criterio.modo = Modo::Avancado,
            (_, Some((regra, limite))) => {
                let limite = json_de(&format!("[{limite}]")).ok();
                let limite = limite.and_then(|l| l[0].as_f64());
                let limite = limite.ok_or(format!("{m}: o limite precisa ser um número"))?;
                t.ficha.criterio.limitar(regra, limite)?;
            }
            _ => {
                return Err(format!(
                    "não entendi {m}: use basico, avancado ou regra=limite"
                ));
            }
        }
    }
    if !mudancas.is_empty() {
        t.guardar_ficha()?;
    }
    let c = &t.ficha.criterio;
    let limites: Vec<String> = c.limites.iter().map(|(n, l)| format!("{n}={l}")).collect();
    let limites = if limites.is_empty() {
        "nenhum limite próprio".into()
    } else {
        limites.join(", ")
    };
    let modo = json!(c.modo);
    Ok(format!(
        "critério {}: {limites}",
        modo.as_str().unwrap_or_default()
    ))
}
