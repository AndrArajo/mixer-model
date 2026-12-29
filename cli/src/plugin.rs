//! Comandos `insumos` e `plugin`.

use crate::{
    config::ativa,
    opcoes::Opcoes,
    saida::Falha,
    trabalho::{
        TRABALHOS, abrir, curto, fechar, json_de, olhar, resposta, separar, uso, veredito, zona,
    },
};
use motor::{
    arquivos,
    camadas::Config,
    esforco::{Cargas, Forca, Queda, empacotar_fisica},
    insumos::{Escolha, Insumo, TODOS, empacotar},
    plugin::{self, Autorizacao, Chamado, Plugin, Tipo},
    sessao::Sessao,
    zona::Zona,
};
use serde_json::{Value, json};
use std::{
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
};

pub const PLUGINS: &str = "plugins";

/// Onde procurar plug-in, do mais forte para o mais fraco: o trabalho, o projeto e o motor.
/// Só as pastas que existem.
pub fn pastas(c: &Config, raiz: &Path) -> Vec<PathBuf> {
    let c = c.clone().com_plugins(raiz);
    c.plugins().map(Path::to_path_buf).collect()
}

pub fn insumos(args: &[&str]) -> Result<String, String> {
    let o = Opcoes::ler(
        args,
        &[
            "zona", "regiao", "area", "saida", "vistas", "lado", "partes", "fixa", "forca", "queda",
        ],
        &[],
    )?;
    let &[alvo] = &o.livres[..] else {
        return uso(
            "insumos NOME[/vNN] --regiao R | --zona JSON | --area \"PEDIDO\" [--saida PASTA] [--vistas frente,topo] [--lado PONTOS] [--partes recorte,textura,vistas,mapas,fisica] [--fixa ÁREA] [--forca \"ÁREA=X,Y,Z\"] [--queda \"ÁREA=MM\"]",
        );
    };
    let partes: Vec<Insumo> = match o.valor("partes") {
        None => TODOS.to_vec(),
        Some(p) => p
            .split(',')
            .map(|p| serde_json::from_value(json!(p)))
            .collect::<Result<_, _>>()
            .map_err(|_| "--partes: recorte, textura, vistas, mapas e fisica")?,
    };
    let cargas = cargas(&o)?;
    let fisica = partes.contains(&Insumo::Fisica);
    if !fisica && !cargas.vazias() {
        return Err("--fixa, --forca e --queda vão com --partes fisica".into());
    }
    let (t, versao) = olhar(alvo)?;
    let (guia, cena) = (t.guia()?, t.cena(&versao)?);
    let lado = o.numero("lado")?.unwrap_or(768);
    if !(64..=4000).contains(&lado) {
        return Err("--lado precisa ficar entre 64 e 4000 pontos".into());
    }
    let vistas: Vec<&str> = o
        .valor("vistas")
        .iter()
        .flat_map(|v| v.split(','))
        .collect();
    let pasta = match o.valor("saida") {
        Some(p) => p.into(),
        None => pasta_nova(&t.pasta.join("insumos"), &versao)?,
    };
    let corpo = |pasta: &Path| -> Result<usize, String> {
        let perfil = t.config.perfil(&t.ficha.perfil)?;
        let c = t.config.encaixes()?.conferir;
        let l = empacotar_fisica(&cena, &perfil, &c, Some((&cargas, &guia)), pasta)?;
        Ok(l.len())
    };
    if partes == [Insumo::Fisica] {
        let n = corpo(&pasta)?;
        return Ok(format!("{n} arquivos em {}", pasta.display()));
    }
    let zona = zona(&o)?.ok_or("diga a área com --regiao, --zona ou --area")?;
    let zona = guia.trocar(&zona, &cena)?;
    let escolha = Escolha {
        versao: &versao,
        zona: &zona,
        regioes: &guia.regioes,
        partes: &partes,
        vistas: &vistas,
        lado,
    };
    let p = empacotar(&cena, &escolha, &pasta)?;
    let mais = if fisica { corpo(&pasta)? } else { 0 };
    let m = &p.resumo["medidas"];
    let mm = |n: &str| {
        m[n].as_f64()
            .map_or("sem medida".into(), |v| format!("{v:.2} mm"))
    };
    Ok(format!(
        "{}: {} vértices, {} triângulos, {} na borda que não pode se mexer\n\
         parede mínima {}, aresta comum {}\n{} arquivos em {}",
        p.encaixe.peca,
        p.encaixe.vertices.len(),
        p.encaixe.triangulos.len(),
        p.encaixe.borda.len(),
        mm("parede_minima_mm"),
        mm("aresta_mediana_mm"),
        p.resumo["arquivos"].as_array().map_or(0, Vec::len) + 1 + mais,
        pasta.display()
    ))
}

/// O que prende e o que age na figura: `--fixa pes --forca "espada=0,0,-5" --queda "capa=800"`.
fn cargas(o: &Opcoes) -> Result<Cargas, String> {
    let lista = |nome: &str| -> Vec<&str> {
        let l = o.valor(nome).unwrap_or_default().split(';');
        l.map(str::trim).filter(|t| !t.is_empty()).collect()
    };
    let par = |nome: &str, t: &str, mostra: &str| {
        let (area, n) = t.rsplit_once('=').ok_or(format!("--{nome}: {mostra}"))?;
        let n: Result<Vec<f64>, _> = n.split(',').map(|n| n.trim().parse()).collect();
        let n = n.map_err(|_| format!("--{nome}: {mostra}"))?;
        Ok::<_, String>((area.trim().to_owned(), n))
    };
    let forcas = lista("forca").into_iter().map(|t| {
        const MOSTRA: &str = "\"ÁREA=X,Y,Z\", em newtons";
        let (area, n) = par("forca", t, MOSTRA)?;
        let newtons = n.try_into().map_err(|_| format!("--forca: {MOSTRA}"))?;
        Ok(Forca { area, newtons })
    });
    let queda = lista("queda").first().map(|t| {
        const MOSTRA: &str = "\"ÁREA=ALTURA\", em mm";
        let (area, n) = par("queda", t, MOSTRA)?;
        let [altura_mm] = n[..] else {
            return Err(format!("--queda: {MOSTRA}"));
        };
        Ok(Queda { area, altura_mm })
    });
    Ok(Cargas {
        fixas: lista("fixa").into_iter().map(str::to_owned).collect(),
        forcas: forcas.collect::<Result<_, String>>()?,
        queda: queda.transpose()?,
    })
}

fn pasta_nova(raiz: &Path, nome: &str) -> Result<PathBuf, String> {
    (1..10_000)
        .map(|n| raiz.join(format!("{nome}_{n:03}")))
        .find(|p| !p.exists())
        .ok_or_else(|| format!("{}: pastas demais", raiz.display()))
}

const USO: &str = "plugin listar\n     \
     mixer plugin testar NOME [--autorizar fora,dinheiro]\n     \
     mixer plugin rodar NOME TRABALHO --regiao R | --zona JSON | --area \"PEDIDO\" [--parametros JSON] [--rotulo R] [--fixa ÁREA] [--forca \"ÁREA=X,Y,Z\"] [--queda \"ÁREA=MM\"] [--autorizar fora,dinheiro]\n     \
     mixer plugin rodar NOME ENTRADA SAIDA           (tipo arquivo)\n     \
     mixer plugin cancelar TRABALHO";

pub fn plugin(args: &[&str]) -> Result<String, Falha> {
    plugin_em(args, Path::new(PLUGINS), Path::new(TRABALHOS))
}

pub fn plugin_em(args: &[&str], raiz: &Path, trabalhos: &Path) -> Result<String, Falha> {
    let o = Opcoes::ler(
        args,
        &[
            "autorizar",
            "regiao",
            "zona",
            "area",
            "parametros",
            "rotulo",
            "fixa",
            "forca",
            "queda",
        ],
        &[],
    )?;
    let autorizado = autorizacao(o.valor("autorizar"))?;
    let mut raizes = pastas(&ativa()?, raiz);
    if let ["rodar", _, alvo] = o.livres[..] {
        raizes = pastas(&olhar(alvo)?.0.config, raiz);
    }
    match o.livres[..] {
        ["listar"] => Ok(listar(&raizes)),
        ["testar", nome] => {
            let p = plugin::achar_em(&raizes, nome)?;
            let pasta = trabalhos.join(format!(".teste-{nome}-{}", std::process::id()));
            let r = p.testar(&pasta, autorizado);
            // A pasta é só deste teste: o nome leva o número do processo.
            let _ = fs::remove_dir_all(&pasta);
            Ok(format!("{nome} {}: {}", p.ficha.versao, r?))
        }
        ["cancelar", alvo] => match plugin::cancelar(&separar(alvo).0)? {
            0 => Err("nenhum plug-in rodando nesse trabalho".into()),
            n => Ok(format!("mandei parar {n}")),
        },
        ["rodar", nome, entrada, saida] => {
            let p = plugin::achar_em(&raizes, nome)?;
            let pasta = pasta_nova(&trabalhos.join(".arquivos"), nome)?;
            Ok(converter(
                &p,
                Path::new(entrada),
                Path::new(saida),
                &pasta,
                autorizado,
            )?)
        }
        ["rodar", nome, alvo] => {
            let p = plugin::achar_em(&raizes, nome)?;
            let zona = match zona(&o)? {
                Some(z) => z,
                // O corpo é da figura inteira: não há área para escolher.
                None if p.ficha.recebe == [Insumo::Fisica] => Zona::Tudo,
                None => return Err("diga a área com --regiao, --zona ou --area".into()),
            };
            let parametros = o.valor("parametros").map_or(Ok(json!({})), json_de)?;
            let c = Chamado {
                plugin: &p,
                zona,
                parametros,
                autorizado,
                cargas: cargas(&o)?,
            };
            rodar(&c, alvo, o.valor("rotulo"))
        }
        _ => uso(USO),
    }
}

pub fn autorizacao(texto: Option<&str>) -> Result<Autorizacao, String> {
    let mut a = Autorizacao::default();
    for t in texto.iter().flat_map(|t| t.split(',')) {
        match t {
            "fora" => a.mandar_para_fora = true,
            "dinheiro" => a.gastar_dinheiro = true,
            t => return Err(format!("--autorizar {t}: só existe fora e dinheiro")),
        }
    }
    Ok(a)
}

fn listar(raizes: &[PathBuf]) -> String {
    let l: Vec<String> = raizes
        .iter()
        .flat_map(|r| plugin::listar(r))
        .map(|(nome, p)| match p {
            Err(e) => format!("{nome}: com defeito: {}", curto(&e, 160)),
            Ok(Plugin { ficha: f, .. }) => {
                let tipo: Value = json!(f.tipo);
                let mut s = format!(
                    "{nome} {} ({}, {}): {}",
                    f.versao,
                    tipo.as_str().unwrap_or_default(),
                    f.licenca,
                    f.descricao
                );
                for (tem, diz) in [
                    (f.usa_gpu, "usa GPU"),
                    (f.custa_dinheiro, "custa dinheiro"),
                    (f.manda_para_fora, "manda o modelo para fora"),
                ] {
                    if tem {
                        s = format!("{s} · {diz}");
                    }
                }
                s
            }
        })
        .collect();
    if l.is_empty() {
        let l: Vec<String> = raizes.iter().map(|r| r.display().to_string()).collect();
        format!("nenhum plug-in em {}", l.join(", "))
    } else {
        l.join("\n")
    }
}

fn converter(
    p: &Plugin,
    entrada: &Path,
    saida: &Path,
    pasta: &Path,
    a: Autorizacao,
) -> Result<String, String> {
    let e = entrada
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    let triangulos = if p.ficha.le.contains(&e) {
        let cena = p.ler(entrada, pasta, a)?;
        arquivos::gravar(&cena, saida)?;
        cena.triangulos()
    } else {
        let cena = arquivos::ler(entrada, None)?.cena;
        p.gravar(&cena, saida, pasta, a)?;
        cena.triangulos()
    };
    Ok(format!(
        "{triangulos} triângulos gravados em {}",
        saida.display()
    ))
}

fn rodar(c: &Chamado, alvo: &str, rotulo: Option<&str>) -> Result<String, Falha> {
    let mut s = Sessao::abrir(abrir(alvo)?)?;
    match c.plugin.ficha.tipo {
        Tipo::Operacao => {
            let r = c.propor(&mut s)?;
            let texto = if r.motivos.is_empty() {
                fechar(&mut s, &r, rotulo)?
            } else {
                resposta(&r, &s.lugar())
            };
            veredito(&r, texto)
        }
        Tipo::Medida => {
            let n = c.medir(&mut s)?;
            let mut t = format!("nota {} {}\n{}", n.valor, n.unidade, curto(&n.texto, 500));
            if let Some(p) = &n.pior {
                let [x, y, z] = p.ponto;
                let _ = write!(
                    t,
                    "\npior: {} {} em {}, {x:.1},{y:.1},{z:.1}",
                    p.valor, n.unidade, p.peca
                );
            }
            for m in &n.mapas {
                let _ = write!(t, "\nmapa: {}", s.trabalho.pasta.join(m).display());
            }
            Ok(t)
        }
        Tipo::Alvo => {
            let a = c.mirar(&mut s)?;
            Ok(format!(
                "alvo a até {:.2} mm da {}, guardado em {}",
                a.maior_distancia_mm, a.versao, a.arquivo
            ))
        }
        Tipo::Arquivo => uso("plugin rodar NOME ENTRADA SAIDA"),
        Tipo::Pedido => Err(format!(
            "{} é um pedido: use pedir NOME {} \"ÁREA\"",
            c.plugin.nome(),
            c.plugin.composto()
        )
        .into()),
        Tipo::Detector | Tipo::Validador => Err(format!(
            "{} olha a figura quando está em detectores ou validadores, em regras.json",
            c.plugin.nome()
        )
        .into()),
    }
}
