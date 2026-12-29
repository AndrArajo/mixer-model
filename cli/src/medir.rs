//! Comandos que respondem com números.

use crate::{
    config::{config_de, perfil_de},
    figura::{
        Figura, analise_autorizada, analise_com, arquivo_de_regioes, nao_existe, pasta_da_analise,
    },
    opcoes::{Opcoes, numeros},
    plugin::autorizacao,
    ver,
};
use motor::{
    Arvore,
    analise::{Detalhe, Peca, Relatorio, lugar},
    defeitos::Cascas,
    regiao::{Forma, Regiao, borda, cor_em, gravar_regioes, ler_regioes},
    superficie::{CORTE_ABERTO, Degrau, degrau, frestas, rugosidade, secao},
};
use std::{fmt::Write as _, fs, path::Path, time::Instant};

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
    let o = Opcoes::ler(args, &["perfil", "imagem", "autorizar"], &["sem-imagem"])?;
    let arquivo = uma(
        &o,
        "analisar ARQUIVO [--perfil NOME] [--imagem ARQ.png] [--sem-imagem] [--autorizar fora,dinheiro]",
    )?;
    let t = Instant::now();
    let config = config_de(arquivo)?;
    let perfil = &perfil_de(arquivo, o.valor("perfil"), &config);
    let autorizado = autorizacao(o.valor("autorizar"))?;
    let a = analise_autorizada(arquivo, perfil, &config, autorizado)?;
    let (r, pronta) = (&a.relatorio, a.nova.is_none());
    // Imagem só quando pedida ou quando algo passa do limite.
    let pedida = o.valor("imagem");
    let imagem = if pedida.is_some() || !r.impede.is_empty() && !o.tem("sem-imagem") {
        let destino = pedida.map_or_else(
            || pasta_da_analise(arquivo).join(format!("problemas_{perfil}.png")),
            Into::into,
        );
        // A imagem guardada vale enquanto a análise valer.
        if !pronta || pedida.is_some() || !destino.exists() {
            let (f, detalhes) = match a.nova {
                Some(n) => n,
                None => {
                    let f = Figura::abrir(arquivo, None)?;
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
            "balanço {:.1}% da área, contato {:.1} mm², margem de apoio {:.1} mm, {:.1} g",
            p.balanco.pct, p.apoio.area_mm2, p.apoio.margem_mm, p.apoio.massa_g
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

const USO_REGIAO: &str = "\
uso: mixer regiao ARQUIVO                       lista e confere todas
     mixer regiao ARQUIVO criar NOME FORMA      FORMA é uma destas:
       --esfera X,Y,Z,RAIO      --caixa X0,Y0,Z0,X1,Y1,Z1      --casca X,Y,Z
       --cor R,G,B | --cor-em X,Y,Z   [--tolerancia 0.06] [--limite X,Y,Z,RAIO]
       --pontos ARQUIVO.json          [--tolerancia MM]
     mixer regiao ARQUIVO apagar NOME";

pub fn regiao(args: &[&str]) -> Result<String, String> {
    let o = Opcoes::ler(
        args,
        &[
            "esfera",
            "caixa",
            "casca",
            "cor",
            "cor-em",
            "pontos",
            "tolerancia",
            "limite",
            "peca",
            "regioes",
        ],
        &["trocar"],
    )?;
    let Some(&arquivo) = o.livres.first() else {
        return Err(USO_REGIAO.into());
    };
    let onde = arquivo_de_regioes(arquivo, o.valor("regioes"));
    let mut todas = ler_regioes(&onde)?;
    match o.livres[1..] {
        [] => {
            if todas.is_empty() {
                return Ok(format!("nenhuma região em {}", onde.display()));
            }
            let f = Figura::abrir(arquivo, None)?;
            let l: Vec<String> = todas
                .iter()
                .map(|(nome, r)| match r.achar(&f.cena) {
                    Ok(s) => {
                        let aviso = s.aviso.map(|a| format!(" · {a}")).unwrap_or_default();
                        format!(
                            "{nome}: {} vértices, {:.1} mm²{aviso}",
                            s.tamanho.vertices, s.tamanho.area_mm2
                        )
                    }
                    Err(e) => format!("{nome}: {e}"),
                })
                .collect();
            Ok(l.join("\n"))
        }
        ["criar", nome] => {
            if todas.contains_key(nome) && !o.tem("trocar") {
                return Err(format!(
                    "a região {nome} já existe; use --trocar para refazer"
                ));
            }
            let f = Figura::abrir(arquivo, None)?;
            let mut r = Regiao::nova(forma(&o, &f)?);
            if let Some(p) = o.valor("peca") {
                let achada = Figura::abrir(arquivo, Some(p))?;
                r.peca = Some(achada.cena.objetos[0].nome.clone());
            }
            let t = r.achar(&f.cena)?.tamanho;
            r.criada_com = Some(t);
            todas.insert(nome.into(), r);
            gravar_regioes(&onde, &todas)?;
            let [x, y, z] = t.centro;
            Ok(format!(
                "região {nome}: {} vértices, {:.1} mm², centro {x:.1},{y:.1},{z:.1}, guardada em {}",
                t.vertices,
                t.area_mm2,
                onde.display()
            ))
        }
        ["apagar", nome] => {
            todas
                .remove(nome)
                .ok_or_else(|| nao_existe(nome, &todas, &onde))?;
            gravar_regioes(&onde, &todas)?;
            Ok(format!("região {nome} apagada; ficaram {}", todas.len()))
        }
        _ => Err(USO_REGIAO.into()),
    }
}

fn forma(o: &Opcoes, f: &Figura) -> Result<Forma, String> {
    let tolerancia = o.numero("tolerancia")?;
    let mut formas = Vec::new();
    if let Some([x, y, z, raio]) = o.numeros("esfera")? {
        formas.push(Forma::Esfera {
            centro: [x, y, z],
            raio,
        });
    }
    if let Some([a, b, c, d, e, f]) = o.numeros("caixa")? {
        formas.push(Forma::Caixa {
            min: [a, b, c],
            max: [d, e, f],
        });
    }
    if let Some(centro) = o.numeros("casca")? {
        formas.push(Forma::Casca { centro });
    }
    let cor = match (o.numeros::<3>("cor")?, o.numeros::<3>("cor-em")?) {
        (Some(c), None) if c.iter().all(|c| (0.0..=255.0).contains(c)) => Some(c.map(|c| c as u8)),
        (None, Some(p)) => Some(cor_em(&f.cena, p.into())?),
        (None, None) => None,
        _ => {
            return Err("diga a cor com --cor R,G,B (0 a 255) ou com --cor-em, não os dois".into());
        }
    };
    if let Some(cor) = cor {
        formas.push(Forma::Cor {
            cor,
            tolerancia: tolerancia.unwrap_or(0.06),
            limite: o.numeros("limite")?.map(|[x, y, z, r]| ([x, y, z], r)),
        });
    }
    if let Some(a) = o.valor("pontos") {
        let b = fs::read(Path::new(a)).map_err(|e| format!("{a}: {e}"))?;
        // Aceita a lista pura ou o arquivo do projeto antigo.
        #[derive(serde::Deserialize)]
        #[serde(untagged)]
        enum Lista {
            Pura(Vec<[f64; 3]>),
            Antiga { pontos: Vec<[f64; 3]> },
        }
        let (Lista::Pura(pontos) | Lista::Antiga { pontos }) =
            serde_json::from_slice(&b).map_err(|e| format!("{a}: {e}"))?;
        formas.push(Forma::Pontos {
            pontos,
            tolerancia: tolerancia.unwrap_or(0.6),
        });
    }
    match <[Forma; 1]>::try_from(formas) {
        Ok([f]) => Ok(f),
        Err(_) => Err(format!("diga uma forma, e só uma\n{USO_REGIAO}")),
    }
}
