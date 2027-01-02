//! Abre a figura e guarda a análise dela ao lado do arquivo.

#[cfg(test)]
use crate::config::config_de;
use crate::config::trabalho_de;
use motor::{
    Cena, Mesa,
    aceitos::resolver_parede,
    analise::{self, Detalhe, Relatorio},
    arquivos,
    camadas::Config,
    exame::{Exame, examinadores},
    guia::Guia,
    imprimir::diagnosticar,
    mapa::Mapa,
    plugin::Autorizacao,
    problemas::Lista,
    regiao::{Regiao, Regioes, Selecao, ler_regioes},
    trabalho::{Trabalho, gravar_json},
};
use std::{
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
};

pub struct Figura {
    pub arquivo: String,
    pub cena: Cena,
}

impl Figura {
    /// Só as peças visíveis, já no lugar. `pecas` escolhe por nome, com vírgula. O objeto real,
    /// que não se imprime, só vem quando é chamado pelo nome.
    pub fn abrir(arquivo: &str, pecas: Option<&str>) -> Result<Self, String> {
        Self::abrir_com(arquivo, pecas, false)
    }

    /// Como [`Figura::abrir`], com os objetos reais, para desenhar.
    pub fn abrir_com_reais(arquivo: &str, pecas: Option<&str>) -> Result<Self, String> {
        Self::abrir_com(arquivo, pecas, true)
    }

    fn abrir_com(arquivo: &str, pecas: Option<&str>, reais: bool) -> Result<Self, String> {
        let lida = arquivos::ler(Path::new(arquivo), None)?;
        for a in &lida.avisos {
            eprintln!("aviso: {a}");
        }
        let mut cena = lida.cena.no_lugar_com_reais();
        if let Some(pecas) = pecas {
            let nomes: Vec<String> = cena.objetos.iter().map(|o| o.nome.clone()).collect();
            let mut ficam = Vec::new();
            for p in pecas.split(',').map(str::trim) {
                let achou = nomes
                    .iter()
                    .position(|n| n == p || n.strip_suffix(p).is_some_and(|r| r.ends_with('.')))
                    .ok_or(format!("não há peça {p}. Existem: {}", nomes.join(", ")))?;
                ficam.push(nomes[achou].clone());
            }
            cena.objetos.retain(|o| ficam.contains(&o.nome));
        } else if !reais {
            cena.objetos.retain(|o| !o.e_real());
        }
        if cena.objetos.is_empty() {
            return Err(format!("{arquivo}: nenhuma peça visível com triângulos"));
        }
        Ok(Self {
            arquivo: arquivo.into(),
            cena,
        })
    }

    pub fn regiao(&self, nome: &str, arquivo: Option<&str>) -> Result<(Regiao, Selecao), String> {
        let onde = arquivo_de_regioes(&self.arquivo, arquivo);
        let todas = ler_regioes(&onde)?;
        let r = todas
            .get(nome)
            .ok_or_else(|| nao_existe(nome, &todas, &onde))?;
        let s = r
            .achar(&self.cena)
            .map_err(|e| format!("região {nome}: {e}"))?;
        if let Some(a) = &s.aviso {
            eprintln!("aviso: região {nome}: {a}");
        }
        Ok((r.clone(), s))
    }
}

pub fn nao_existe(nome: &str, todas: &Regioes, onde: &Path) -> String {
    let nomes: Vec<&str> = todas.keys().map(String::as_str).collect();
    format!(
        "não há região {nome} em {}. Existem: {}",
        onde.display(),
        if nomes.is_empty() {
            "nenhuma".into()
        } else {
            nomes.join(", ")
        }
    )
}

/// `regioes.json` na pasta da figura: as versões do mesmo trabalho dividem.
pub fn arquivo_de_regioes(figura: &str, pedido: Option<&str>) -> PathBuf {
    pedido.map_or_else(
        || {
            let pasta = Path::new(figura).parent();
            pasta.unwrap_or(Path::new("")).join("regioes.json")
        },
        PathBuf::from,
    )
}

/// `analise/<nome>` na pasta da figura.
pub fn pasta_da_analise(figura: &str) -> PathBuf {
    let p = Path::new(figura);
    let nome = p.file_stem().unwrap_or_default();
    p.parent()
        .unwrap_or(Path::new(""))
        .join("analise")
        .join(nome)
}

/// Número que muda quando qualquer byte do arquivo (ou da pasta) muda.
fn impressao_digital(p: &Path) -> Result<u64, String> {
    let erro = |e: std::io::Error| format!("{}: {e}", p.display());
    let mut arquivos = vec![p.to_path_buf()];
    if p.is_dir() {
        arquivos = fs::read_dir(p)
            .map_err(erro)?
            .filter_map(|i| i.ok().map(|i| i.path()))
            .filter(|p| p.is_file())
            .collect();
        arquivos.sort();
    }
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    let mut bloco = vec![0_u8; 1 << 20];
    for a in arquivos {
        let mut f = File::open(&a).map_err(erro)?;
        loop {
            let n = f.read(&mut bloco).map_err(erro)?;
            if n == 0 {
                break;
            }
            bloco[n..].fill(0);
            for p in bloco[..n.next_multiple_of(8)].as_chunks::<8>().0 {
                h = (h ^ u64::from_le_bytes(*p)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
                h ^= h >> 32;
            }
            h = (h ^ n as u64).wrapping_mul(0x0100_0000_01b3);
        }
    }
    Ok(h)
}

/// As áreas com nome que ficam ao lado da figura.
pub fn guia_de(arquivo: &str) -> Result<Guia, String> {
    let pasta = Path::new(arquivo).parent().unwrap_or(Path::new(""));
    Ok(Guia {
        regioes: ler_regioes(&arquivo_de_regioes(arquivo, None))?,
        mapa: Mapa::ler(&pasta.join(motor::trabalho::MAPA))?,
        ..Guia::default()
    })
}

pub struct Analise {
    pub relatorio: Relatorio,
    pub guardada_em: PathBuf,
    /// Só existe quando a conta foi feita agora, e não lida do disco.
    pub nova: Option<(Figura, Vec<Detalhe>)>,
}

/// A análise com a configuração que vale para o arquivo.
#[cfg(test)]
pub fn analise_de(arquivo: &str, perfil: &str) -> Result<Analise, String> {
    analise_com(arquivo, perfil, &config_de(arquivo)?)
}

/// O número que muda quando a figura, a configuração ou uma área com nome muda, e as áreas.
fn chave(arquivo: &str, perfil: &str, config: &Config) -> Result<(String, Guia), String> {
    let com_area = config.regras()?.iter().any(|r| r.1.area.is_some());
    let guia = if com_area {
        guia_de(arquivo)?
    } else {
        Guia::default()
    };
    // Plug-in que mudou olha a figura de novo; um que falte já para aqui.
    let mut de_fora = String::new();
    for (p, x) in examinadores(config)? {
        let pasta = impressao_digital(&p.pasta)?;
        de_fora = format!("{de_fora} {}@{}:{pasta:016x}", x.nome, p.ficha.versao);
    }
    let chave = format!(
        "{:016x} {} {}{de_fora}",
        impressao_digital(Path::new(arquivo))?,
        config.digital(perfil)?,
        if com_area {
            arquivos::digital([format!("{guia:?}").as_bytes()])
        } else {
            String::new()
        }
    );
    Ok((chave, guia))
}

fn onde_guardar(arquivo: &str, perfil: &str) -> PathBuf {
    pasta_da_analise(arquivo).join(format!("analise_{perfil}.json"))
}

fn guardar(onde: &Path, chave: &str, r: &Relatorio) -> Result<(), String> {
    let erro = |e: std::io::Error| format!("{}: {e}", onde.display());
    if let Some(p) = onde.parent() {
        fs::create_dir_all(p).map_err(erro)?;
    }
    let texto = serde_json::to_string_pretty(&(chave, r)).map_err(|e| e.to_string())?;
    fs::write(onde, texto).map_err(erro)
}

/// Guarda a análise que já foi feita de uma versão nova, para ninguém repetir a conta.
pub fn guardar_analise(
    arquivo: &str,
    perfil: &str,
    config: &Config,
    r: &Relatorio,
) -> Result<(), String> {
    let (chave, _) = chave(arquivo, perfil, config)?;
    guardar(&onde_guardar(arquivo, perfil), &chave, r)
}

/// A análise guardada, se ainda valer; senão analisa e guarda. Outra figura, outro número na
/// configuração ou outra área com nome pedem conta nova.
pub fn analise_com(arquivo: &str, perfil: &str, config: &Config) -> Result<Analise, String> {
    analise_autorizada(arquivo, perfil, config, Autorizacao::default())
}

/// O mesmo, com o que o dono da figura deixa os plug-ins escolhidos fazerem.
pub fn analise_autorizada(
    arquivo: &str,
    perfil: &str,
    config: &Config,
    autorizado: Autorizacao,
) -> Result<Analise, String> {
    analise_no_lado(arquivo, perfil, config, autorizado, &Avulsa::default())
}

/// Mede as versões que foram feitas aceitando parede fina e que ninguém analisou ainda, e aceita
/// a parede delas. Sem isso não dá para dizer se ela piorou depois.
pub fn resolver_paredes(
    t: &Path,
    quais: &[(String, String)],
    perfil: &str,
    config: &Config,
    autorizado: Autorizacao,
) -> Result<(), String> {
    for (versao, arquivo) in quais {
        let r = analise_autorizada(arquivo, perfil, config, autorizado)?.relatorio;
        let achados = diagnosticar(&r, &config.perfil(perfil)?, usize::MAX);
        let lista = Lista::ler(t)?;
        let l = lista.seguinte(versao, perfil, achados);
        lista.com_os_de(&l).gravar(t)?;
        resolver_parede(t, &l, &r)?;
    }
    Ok(())
}

/// As versões de que esta veio, sem ela, que [`resolver_paredes`] tem de medir.
pub fn paredes_de_antes(t: &Trabalho, versao: &str) -> Result<Vec<(String, String)>, String> {
    let l = t.paredes_a_resolver(versao)?.into_iter();
    l.filter(|v| v != versao)
        .map(|v| {
            let a = t.arquivo(&v)?.to_string_lossy().into();
            Ok((v, a))
        })
        .collect()
}

/// O que muda na análise de um arquivo que não é de trabalho nenhum.
#[derive(Default)]
pub struct Avulsa<'a> {
    /// O lado que vai para a mesa. A figura não guarda: vale só nesta conta.
    pub lado: Option<Mesa>,
    /// Onde gravar só o relatório. Com ele, nada é escrito ao lado da figura.
    pub saida: Option<&'a Path>,
}

/// `--lado X,Y,Z`: para onde olha a face que vai para a mesa.
pub fn lado_de(arquivo: &str, lado: Option<[f64; 3]>) -> Result<Option<Mesa>, String> {
    let Some([x, y, z]) = lado else {
        return Ok(None);
    };
    if trabalho_de(arquivo).is_some() {
        return Err(format!(
            "{arquivo} é de um trabalho: o lado dele se guarda com a operação mesa, em corrigir"
        ));
    }
    let n = (x * x + y * y + z * z).sqrt();
    if n < 1e-9 {
        return Err("--lado: a direção é nula".into());
    }
    Ok(Some(Mesa {
        normal: [x / n, y / n, z / n],
    }))
}

/// A figura do arquivo com o lado escolhido para a mesa em todas as peças.
pub fn abrir_no_lado(arquivo: &str, lado: Option<Mesa>) -> Result<Figura, String> {
    let mut f = Figura::abrir(arquivo, None)?;
    if lado.is_some() {
        f.cena.objetos.iter_mut().for_each(|o| o.mesa = lado);
    }
    Ok(f)
}

/// A análise de uma figura já aberta, sem guardar nada. Só os plug-ins, se houver, trabalham em
/// `pasta`.
pub fn examinar(
    f: &Figura,
    perfil: &str,
    config: &Config,
    autorizado: Autorizacao,
    pasta: &Path,
) -> Result<(Relatorio, Vec<Detalhe>), String> {
    let exame = Exame {
        config,
        perfil,
        guia: &chave(&f.arquivo, perfil, config)?.1,
        pasta,
        autorizado,
    };
    exame.com_detalhes(&f.cena)
}

/// A análise com o que se disse só para ela.
pub fn analise_no_lado(
    arquivo: &str,
    perfil: &str,
    config: &Config,
    autorizado: Autorizacao,
    avulsa: &Avulsa,
) -> Result<Analise, String> {
    if let Some(s) = avulsa.saida {
        let f = abrir_no_lado(arquivo, avulsa.lado)?;
        let plugins = s.with_extension("plugins");
        let (r, detalhes) = examinar(&f, perfil, config, autorizado, &plugins)?;
        gravar_json(s, &r)?;
        return Ok(Analise {
            relatorio: r,
            guardada_em: s.into(),
            nova: Some((f, detalhes)),
        });
    }
    let onde = onde_guardar(arquivo, perfil);
    let (mut chave, guia) = chave(arquivo, perfil, config)?;
    if let Some(Mesa { normal: [x, y, z] }) = avulsa.lado {
        chave = format!("{chave} lado {x},{y},{z}");
    }
    if let Ok(b) = fs::read(&onde)
        && let Ok((c, r)) = serde_json::from_slice::<(String, Relatorio)>(&b)
        && c == chave
        && r.versao == analise::VERSAO
    {
        return Ok(Analise {
            relatorio: r,
            guardada_em: onde,
            nova: None,
        });
    }
    let f = abrir_no_lado(arquivo, avulsa.lado)?;
    let exame = Exame {
        config,
        perfil,
        guia: &guia,
        pasta: &pasta_da_analise(arquivo),
        autorizado,
    };
    let (r, detalhes) = exame.com_detalhes(&f.cena)?;
    guardar(&onde, &chave, &r)?;
    Ok(Analise {
        relatorio: r,
        guardada_em: onde,
        nova: Some((f, detalhes)),
    })
}
