//! Abre a figura e guarda a análise dela ao lado do arquivo.

#[cfg(test)]
use crate::config::config_de;
use motor::{
    Cena,
    analise::{self, Detalhe, Relatorio, analisar_com},
    arquivos,
    camadas::Config,
    guia::Guia,
    mapa::Mapa,
    regiao::{Regiao, Regioes, Selecao, ler_regioes},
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
    /// Só as peças visíveis, já no lugar. `pecas` escolhe por nome, com vírgula.
    pub fn abrir(arquivo: &str, pecas: Option<&str>) -> Result<Self, String> {
        let lida = arquivos::ler(Path::new(arquivo), None)?;
        for a in &lida.avisos {
            eprintln!("aviso: {a}");
        }
        let mut cena = lida.cena.no_lugar();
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

/// A análise guardada, se ainda valer; senão analisa e guarda. Outra figura, outro número na
/// configuração ou outra área com nome pedem conta nova.
pub fn analise_com(arquivo: &str, perfil: &str, config: &Config) -> Result<Analise, String> {
    let onde = pasta_da_analise(arquivo).join(format!("analise_{perfil}.json"));
    let com_area = config.regras()?.iter().any(|r| r.1.area.is_some());
    let guia = if com_area {
        guia_de(arquivo)?
    } else {
        Guia::default()
    };
    let chave = format!(
        "{:016x} {} {}",
        impressao_digital(Path::new(arquivo))?,
        config.digital(perfil)?,
        if com_area {
            arquivos::digital([format!("{guia:?}").as_bytes()])
        } else {
            String::new()
        }
    );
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
    let f = Figura::abrir(arquivo, None)?;
    let (r, detalhes) = analisar_com(&f.cena, perfil, config, &guia)?;
    let erro = |e: std::io::Error| format!("{}: {e}", onde.display());
    if let Some(p) = onde.parent() {
        fs::create_dir_all(p).map_err(erro)?;
    }
    let texto = serde_json::to_string_pretty(&(chave, &r)).map_err(|e| e.to_string())?;
    fs::write(&onde, texto).map_err(erro)?;
    Ok(Analise {
        relatorio: r,
        guardada_em: onde,
        nova: Some((f, detalhes)),
    })
}
