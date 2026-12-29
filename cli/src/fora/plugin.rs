//! Comando `plugin`: listar, testar, rodar e cancelar programas de fora.

use crate::{
    config::ativa,
    insumos::cargas,
    opcoes::Opcoes,
    saida::Falha,
    trabalho::{
        TRABALHOS, abrir, curto, fechar, json_de, olhar, resposta, separar, uso, veredito, zona,
    },
};
use motor::{
    arquivos,
    camadas::Config,
    insumos::Insumo,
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

pub fn pasta_nova(raiz: &Path, nome: &str) -> Result<PathBuf, String> {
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
