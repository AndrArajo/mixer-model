//! Comandos que respondem com números.

use crate::{
    config::{com_rosca, config_de, perfil_de},
    figura::{
        Avulsa, Figura, abrir_no_lado, analise_com, analise_no_lado, lado_de, pasta_da_analise,
    },
    opcoes::{Opcoes, numeros},
    plugin::autorizacao,
    ver,
};
use motor::{
    Arvore,
    analise::{Detalhe, Peca, Relatorio, lugar},
    defeitos::Cascas,
    regiao::{Forma, borda},
    superficie::{CORTE_ABERTO, Degrau, degrau, frestas, rugosidade, secao},
};
use std::{fmt::Write as _, path::Path, time::Instant};

fn curto(nome: &str) -> &str {
    nome.strip_prefix("Figura.").unwrap_or(nome)
}

fn uma<'a>(o: &Opcoes<'a>, uso: &str) -> Result<&'a str, String> {
    match o.livres[..] {
        [a] => Ok(a),
        _ => Err(format!("uso: mixer {uso}")),
    }
}

pub fn pre_analisar(args: &[&str]) -> Result<String, String> {
    let o = Opcoes::ler(args, &["perfil"], &[])?;
    let arquivo = uma(&o, "pre-analisar ARQUIVO [--perfil NOME]")?;
    let t = Instant::now();
    let config = config_de(arquivo)?;
    let perfil = &perfil_de(arquivo, o.valor("perfil"), &config);
    let a = analise_com(arquivo, perfil, &config)?;
    let r = &a.relatorio;
    Ok(format!(
        "{} em {:.1} s: {} impedimento(s), {} aviso(s)\n{}",
        if a.nova.is_none() {
            "já estava pronta"
        } else {
            "analisada"
        },
        t.elapsed().as_secs_f64(),
        r.impede.len(),
        r.avisos.len(),
        a.guardada_em.display()
    ))
}

pub fn analisar(args: &[&str]) -> Result<String, String> {
    let com = ["perfil", "imagem", "autorizar", "lado", "saida"];
    let o = Opcoes::ler(args, &com, &["sem-imagem", "rosca"])?;
    let arquivo = uma(
        &o,
        "analisar ARQUIVO [--perfil NOME] [--lado X,Y,Z] [--rosca] [--saida ARQ.json] [--imagem ARQ.png] [--sem-imagem] [--autorizar fora,dinheiro]",
    )?;
    let t = Instant::now();
    let config = config_de(arquivo)?;
    let perfil = &perfil_de(arquivo, o.valor("perfil"), &config);
    let config = com_rosca(config, perfil, o.tem("rosca"))?;
    let autorizado = autorizacao(o.valor("autorizar"))?;
    let saida = o.valor("saida").map(Path::new);
    if saida.is_some_and(|s| s.canonicalize().ok() == Path::new(arquivo).canonicalize().ok()) {
        return Err("--saida: é o próprio arquivo da figura".into());
    }
    let avulsa = Avulsa {
        lado: lado_de(arquivo, o.numeros("lado")?)?,
        saida,
    };
    let a = analise_no_lado(arquivo, perfil, &config, autorizado, &avulsa)?;
    let (r, pronta) = (&a.relatorio, a.nova.is_none());
    // Imagem só quando pedida ou quando algo passa do limite.
    let pedida = o.valor("imagem");
    let imagem =
        if pedida.is_some() || !r.impede.is_empty() && saida.is_none() && !o.tem("sem-imagem") {
            let destino = pedida.map_or_else(
                || pasta_da_analise(arquivo).join(format!("problemas_{perfil}.png")),
                Into::into,
            );
            // A imagem guardada vale enquanto a análise valer.
            if !pronta || pedida.is_some() || !destino.exists() {
                let (f, detalhes) = match a.nova {
                    Some(n) => n,
                    None => {
                        let f = abrir_no_lado(arquivo, avulsa.lado)?;
                        let d = f.cena.objetos.iter().map(|o| Detalhe::medir(&o.malha));
                        let d = d.collect();
                        (f, d)
                    }
                };
                ver::painel_de_problemas(&f, &detalhes, &config.perfil(perfil)?, &destino)?;
            }
            Some(destino)
        } else {
            None
        };
    let mut s = resumo(r);
    let _ = write!(
        s,
        "\ntudo em {} ({:.1} s{})",
        a.guardada_em.display(),
        t.elapsed().as_secs_f64(),
        if pronta { ", análise guardada" } else { "" }
    );
    if let Some(i) = imagem {
        let _ = write!(s, "\nimagem {}", i.display());
    }
    Ok(s)
}

/// Até 8 linhas, para a resposta inteira caber em 10.
fn resumo(r: &Relatorio) -> String {
    let mut l = Vec::new();
    if let [p] = &r.pecas[..] {
        l.push(format!("{}: {}", curto(&p.nome), tamanho(p)));
        l.push(format!(
            "furos {}, cascas {}, arestas ruins {}, faces sem área {}, faces que se cruzam {}",
            p.defeitos.furos.len(),
            p.cascas,
            p.defeitos.arestas_ramificadas,
            p.defeitos.faces_sem_area,
            p.faces_que_se_cruzam
        ));
        let finas: Vec<String> = p
            .parede
            .regioes_finas
            .iter()
            .take(3)
            .map(|m| {
                format!(
                    "{:.2} mm em {}",
                    m.menor,
                    lugar(m.centro, p.minimo, p.maximo)
                )
            })
            .collect();
        l.push(format!("parede {}: {}", parede(p), finas.join("; ")));
        l.push(format!(
            "balanço {:.1}% da área, contato {:.1} mm², margem de apoio {:.1} mm, {:.1} g \
             impressa, já com o preenchimento ({:.1} g maciça)",
            p.balanco.pct,
            p.apoio.area_mm2,
            p.apoio.margem_mm,
            p.apoio.massa_g,
            p.apoio.massa_macica_g
        ));
    } else {
        const NA_TELA: usize = 5;
        for p in r.pecas.iter().take(NA_TELA) {
            l.push(format!(
                "{}: {}, furos {}, cascas {}, parede {}, balanço {:.0}%",
                curto(&p.nome),
                tamanho(p),
                p.defeitos.furos.len(),
                p.cascas,
                parede(p),
                p.balanco.pct
            ));
        }
        if r.pecas.len() > NA_TELA {
            l.push(format!("e mais {} peça(s)", r.pecas.len() - NA_TELA));
        }
    }
    l.push(format!(
        "impede ({}): {}",
        r.impede.len(),
        poucos(&r.impede)
    ));
    l.push(format!(
        "avisos ({}): {}",
        r.avisos.len(),
        poucos(&r.avisos)
    ));
    l.join("\n")
}

fn tamanho(p: &Peca) -> String {
    let [x, y, z] = [0, 1, 2].map(|i| p.maximo[i] - p.minimo[i]);
    format!(
        "{x:.1} × {y:.1} × {z:.1} mm, {:.1} cm³",
        p.apoio.volume_mm3 / 1000.0
    )
}

fn parede(p: &Peca) -> String {
    let w = &p.parede;
    let minima = w
        .minima_mm
        .map_or("sem medida".into(), |m| format!("mínima {m:.3} mm"));
    format!(
        "{minima}, {:.1}% fina ({:.1}% da área)",
        w.abaixo_do_minimo_pct, w.area_abaixo_do_minimo_pct
    )
}

pub fn poucos(l: &[String]) -> String {
    const CABEM: usize = 6;
    if l.is_empty() {
        return "nada".into();
    }
    let l: Vec<&str> = l.iter().map(|t| curto(t)).collect();
    let mut t = l[..l.len().min(CABEM)].join("; ");
    if l.len() > CABEM {
        let _ = write!(t, "; e mais {}", l.len() - CABEM);
    }
    t
}

pub fn medir_rugosidade(args: &[&str]) -> Result<String, String> {
    let o = Opcoes::ler(args, &["regiao", "regioes", "esfera", "peca"], &[])?;
    let f = Figura::abrir(
        uma(&o, "rugosidade ARQUIVO --esfera X,Y,Z,RAIO | --regiao NOME")?,
        o.valor("peca"),
    )?;
    let [x, y, z, raio] = match (o.numeros::<4>("esfera")?, o.valor("regiao")) {
        (Some(e), None) => e,
        (None, Some(n)) => match f.regiao(n, o.valor("regioes"))?.0.forma {
            Forma::Esfera {
                centro: [x, y, z],
                raio,
            } => [x, y, z, raio],
            _ => return Err("rugosidade só mede região do tipo esfera".into()),
        },
        _ => return Err("diga a área com --esfera ou com --regiao".into()),
    };
    let mut l = Vec::new();
    for p in &f.cena.objetos {
        let r = rugosidade(&p.malha, [x, y, z].into(), raio);
        if r.triangulos == 0 {
            continue;
        }
        let v = |x: Option<f64>, casas: usize| x.map_or("–".into(), |x| format!("{x:.casas$}"));
        l.push(format!(
            "{}: {} triângulos, aresta {} mm, listras {}/{}/{}° (metade/75%/95%), facetado {}, relevo {} mm, {}",
            curto(&p.nome),
            r.triangulos,
            v(r.aresta_mediana_mm, 3),
            v(r.listras_p50, 1),
            v(r.listras_p75, 1),
            v(r.listras_p95, 1),
            v(r.facetado, 3),
            v(r.altura_p95_mm, 4),
            r.veredito.join(", ")
        ));
    }
    if l.is_empty() {
        return Err("não há superfície nessa área".into());
    }
    Ok(l.join("\n"))
}

pub fn medir_frestas(args: &[&str]) -> Result<String, String> {
    let o = Opcoes::ler(args, &["max", "peca"], &[])?;
    let f = Figura::abrir(uma(&o, "frestas ARQUIVO [--max MM]")?, o.valor("peca"))?;
    let max = o.numero("max")?.unwrap_or(1.0);
    if !(max > 0.02 && max <= 25.0) {
        return Err("--max precisa ficar entre 0,02 e 25 mm".into());
    }
    let mut l = Vec::new();
    for p in f.cena.objetos.iter().take(7) {
        let a = Arvore::nova(&p.malha);
        let r = frestas(&a, &Cascas::nova(&a), 0.02, max);
        let (Some(menor), Some(meio)) = (r.menor_mm, r.mediana_mm) else {
            l.push(format!("{}: nenhuma fresta até {max} mm", curto(&p.nome)));
            continue;
        };
        let m = p.malha.medir();
        let onde: Vec<String> = r
            .regioes
            .iter()
            .take(3)
            .map(|g| {
                format!(
                    "{:.2} mm em {}",
                    g.menor,
                    lugar(g.centro, m.minimo, m.maximo)
                )
            })
            .collect();
        l.push(format!(
            "{}: {} lugar(es) com fresta até {max} mm, menor {menor:.3}, comum {meio:.2}: {}",
            curto(&p.nome),
            r.regioes.len(),
            onde.join("; ")
        ));
    }
    Ok(l.join("\n"))
}

pub fn medir_secao(args: &[&str]) -> Result<String, String> {
    const USO: &str = "uso: mixer secao ARQUIVO X,Y,Z x|y|z|DX,DY,DZ [--peca NOME] [--perfil NOME]";
    let o = Opcoes::ler(args, &["peca", "perfil"], &[])?;
    let [arquivo, ponto, eixo] = o.livres[..] else {
        return Err(USO.into());
    };
    let eixo = match eixo {
        "x" => [1.0, 0.0, 0.0],
        "y" => [0.0, 1.0, 0.0],
        "z" => [0.0, 0.0, 1.0],
        e => numeros(e)?,
    };
    let ponto = numeros(ponto)?;
    let f = Figura::abrir(arquivo, o.valor("peca"))?;
    let config = config_de(arquivo)?;
    let perfil = perfil_de(arquivo, o.valor("perfil"), &config);
    let minimo = config.perfil(&perfil)?.saliencia_min_diametro_mm;
    let mut erro = String::new();
    for p in &f.cena.objetos {
        match secao(&p.malha, ponto.into(), eixo.into()) {
            Ok(s) => {
                return Ok(format!(
                    "{}: área {:.2} mm², diâmetro de {:.2} a {:.2} mm, {}",
                    curto(&p.nome),
                    s.area_mm2,
                    s.diametro_min_mm,
                    s.diametro_max_mm,
                    if s.diametro_min_mm >= minimo {
                        "ok".into()
                    } else {
                        format!("abaixo do mínimo de {minimo} mm")
                    }
                ));
            }
            Err(e) if e == CORTE_ABERTO => return Err(format!("{}: {e}", curto(&p.nome))),
            Err(e) => erro = e,
        }
    }
    Err(erro)
}

pub fn medir_degrau(args: &[&str]) -> Result<String, String> {
    let o = Opcoes::ler(args, &["regiao", "regioes", "peca"], &[])?;
    let f = Figura::abrir(uma(&o, "degrau ARQUIVO --regiao NOME")?, o.valor("peca"))?;
    let nome = o
        .valor("regiao")
        .ok_or("diga a emenda com --regiao: a borda dela é medida")?;
    let (_, s) = f.regiao(nome, o.valor("regioes"))?;
    let mut l = Vec::new();
    for (p, marcados) in f.cena.objetos.iter().zip(&s.vertices) {
        let emenda = borda(&p.malha, marcados);
        if emenda.is_empty() {
            continue;
        }
        let Degrau {
            medidos,
            p50_mm,
            p90_mm,
            maior_mm,
            piores,
        } = degrau(&Arvore::nova(&p.malha), &emenda)?;
        let [x, y, z] = piores[0].0;
        l.push(format!(
            "{}: {medidos} pontos da borda, salto {p50_mm:.3} mm na metade, {p90_mm:.3} em 90%, maior {maior_mm:.3} em {x:.1},{y:.1},{z:.1}",
            curto(&p.nome)
        ));
    }
    if l.is_empty() {
        return Err(format!(
            "a região {nome} não tem borda: ela pega a peça inteira"
        ));
    }
    Ok(l.join("\n"))
}
