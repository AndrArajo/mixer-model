//! Formato próprio. Guarda a cena inteira, sem perder nada:
//!
//! 1. 8 bytes de assinatura e a versão do formato (`u32`);
//! 2. tamanho (`u64`) e cabeçalho em JSON, compactado;
//! 3. os blocos na ordem do cabeçalho: sete listas por objeto e depois as imagens.
//!
//! Cabeçalho e blocos são `zstd` com soma de conferência: arquivo estragado
//! é recusado, não lido errado.
//!
//! A versão 3 é a que tem peça por fórmula: a casca de uma peça mista vai como mais um
//! objeto, no fim da lista. Programa antigo recusa o arquivo, em vez de perder a fórmula.
//!
//! Na versão 2 do formato o arquivo guarda só o que mudou em relação a outro
//! `.mixer` da mesma pasta. Bloco igual ao da base não ocupa nada; bloco parecido
//! é compactado contra o da base.

use crate::{Cena, Imagem, Malha, Material, Objeto};
use bytemuck::{AnyBitPattern, NoUninit, cast_slice};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Read, Write},
    path::Path,
};
use zstd::zstd_safe::CParameter;

/// Os bytes finais mudam se alguém tratar o arquivo como texto.
const ASSINATURA: &[u8; 8] = b"MIXER\r\n\x1a";
const VERSAO: u32 = 1;
const VERSAO_COM_BASE: u32 = 2;
const VERSAO_COM_FORMULA: u32 = 3;
/// O fim do nome do objeto que guarda a casca de outro.
const CASCA: &str = "\u{1}casca";
/// Versões ligadas em fila mais do que isto só acontecem em arquivo estragado.
const MAIOR_FILA: u32 = 64;
const LISTAS: usize = 7;
const MAIOR_CABECALHO: u64 = 1 << 28;

#[derive(Serialize, Deserialize)]
struct Cabecalho {
    objetos: Vec<Objeto>,
    /// Nomes das regiões de cada objeto.
    regioes: Vec<Vec<String>>,
    materiais: Vec<Material>,
    imagens: Vec<Imagem>,
    /// Tamanho compactado e tamanho real de cada bloco.
    blocos: Vec<[u64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    base: Option<Base>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Base {
    /// Nome do arquivo, na mesma pasta.
    pub arquivo: String,
    /// Para notar se a base foi trocada.
    digital: String,
    /// Quantos arquivos é preciso abrir além deste.
    pub fila: u32,
    /// Bloco da base que serve para cada bloco daqui.
    blocos: Vec<Option<usize>>,
}

/// Número que muda quando qualquer byte muda.
pub fn digital(partes: impl IntoIterator<Item = impl AsRef<[u8]>>) -> String {
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    for parte in partes {
        let b = parte.as_ref();
        let (inteiros, resto) = b.as_chunks::<8>();
        let mut ultimo = [0; 8];
        ultimo[..resto.len()].copy_from_slice(resto);
        for p in inteiros.iter().chain([&ultimo]) {
            h = (h ^ u64::from_le_bytes(*p)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            h ^= h >> 32;
        }
        h = (h ^ b.len() as u64).wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// Os objetos como vão para o arquivo: os da cena e, depois deles, as cascas.
fn guardados(cena: &Cena) -> Vec<(String, &Objeto)> {
    let l = cena.objetos.iter().map(|o| (o.nome.clone(), o));
    let cascas = cena.objetos.iter().filter_map(|o| {
        let c = o.casca.as_deref()?;
        Some((format!("{}{CASCA}", o.nome), c))
    });
    l.chain(cascas).collect()
}

/// Devolve cada casca à peça dela.
fn recolher(cena: &mut Cena) -> Result<(), String> {
    let e_casca = |o: &Objeto| o.nome.ends_with(CASCA);
    while cena.objetos.last().is_some_and(e_casca) {
        let Some(mut c) = cena.objetos.pop() else {
            break;
        };
        let dona = c.nome.trim_end_matches(CASCA).to_owned();
        let dona = cena.objetos.iter_mut().find(|o| o.nome == dona);
        c.nome = "casca".into();
        dona.ok_or("há uma casca sem a peça dela")?.casca = Some(Box::new(c));
    }
    Ok(())
}

fn crus(cena: &Cena) -> Vec<&[u8]> {
    let mut crus: Vec<&[u8]> = Vec::new();
    for (_, Objeto { malha: m, .. }) in guardados(cena) {
        crus.extend([
            cast_slice(&m.posicoes),
            cast_slice(&m.triangulos),
            cast_slice(&m.uv),
            cast_slice(&m.material),
            cast_slice(&m.cor),
            cast_slice(&m.mascara),
            cast_slice(&m.regiao),
        ]);
    }
    crus.extend(cena.imagens.iter().map(|i| i.dados.as_slice()));
    crus
}

pub fn gravar(cena: &Cena, w: &mut impl Write) -> io::Result<()> {
    escrever(cena, None, w)
}

/// Grava só o que mudou de `cena_base`, que é o conteúdo do arquivo `base`.
pub fn gravar_sobre(
    cena: &Cena,
    (base, dados, cena_base): (&str, &[u8], &Cena),
    w: &mut impl Write,
) -> io::Result<()> {
    let erro = |e: String| io::Error::other(e);
    let fila = cabecalho(dados).map_err(erro)?.0.base.map_or(0, |b| b.fila) + 1;
    // Peça e imagem são casadas pelo nome.
    let da_base = guardados(cena_base);
    let peca = |n: &str| {
        let acha = |n: &str| da_base.iter().position(|o| o.0 == n);
        // Casca nova costuma ser a peça como ela era.
        acha(n).or_else(|| acha(n.strip_suffix(CASCA)?))
    };
    let imagem = |n: &str| cena_base.imagens.iter().position(|i| i.nome == n);
    let depois_das_pecas = da_base.len() * LISTAS;
    let mut blocos: Vec<Option<usize>> = Vec::new();
    for (nome, _) in guardados(cena) {
        let i = peca(&nome);
        blocos.extend((0..LISTAS).map(|l| i.map(|i| i * LISTAS + l)));
    }
    let imagens = cena.imagens.iter().map(|i| imagem(&i.nome));
    blocos.extend(imagens.map(|i| i.map(|i| i + depois_das_pecas)));
    let base = Base {
        arquivo: base.into(),
        digital: digital([dados]),
        fila,
        blocos,
    };
    escrever(cena, Some((base, crus(cena_base))), w)
}

fn escrever(cena: &Cena, base: Option<(Base, Vec<&[u8]>)>, w: &mut impl Write) -> io::Result<()> {
    let crus = crus(cena);
    let da_base = |i: usize| {
        let (b, c) = base.as_ref()?;
        Some(c[b.blocos[i]?])
    };
    let blocos: Vec<Vec<u8>> = crus
        .par_iter()
        .enumerate()
        .map(|(i, b)| match da_base(i) {
            Some(a) if a == *b => Ok(vec![]),
            Some(a) if !a.is_empty() => remendar(a, b),
            _ => compactar(b),
        })
        .collect::<Result<_, _>>()?;
    let guardados = guardados(cena);
    let versao = if cena.objetos.iter().any(|o| o.formula.is_some()) {
        VERSAO_COM_FORMULA
    } else if base.is_some() {
        VERSAO_COM_BASE
    } else {
        VERSAO
    };
    let cabecalho = compactar(&serde_json::to_vec(&Cabecalho {
        objetos: (guardados.iter())
            .map(|(nome, o)| Objeto {
                nome: nome.clone(),
                ..o.sem_malha()
            })
            .collect(),
        regioes: (guardados.iter())
            .map(|o| o.1.malha.regioes.clone())
            .collect(),
        materiais: cena.materiais.clone(),
        imagens: cena
            .imagens
            .iter()
            .map(|i| Imagem {
                nome: i.nome.clone(),
                dados: vec![],
            })
            .collect(),
        blocos: blocos
            .iter()
            .zip(&crus)
            .map(|(b, c)| [b.len() as u64, c.len() as u64])
            .collect(),
        base: base.map(|b| b.0),
    })?)?;
    w.write_all(ASSINATURA)?;
    w.write_all(&versao.to_le_bytes())?;
    w.write_all(&(cabecalho.len() as u64).to_le_bytes())?;
    w.write_all(&cabecalho)?;
    blocos.iter().try_for_each(|b| w.write_all(b))
}

/// Cabeçalho e o resto do arquivo, com os blocos.
fn cabecalho(dados: &[u8]) -> Result<(Cabecalho, &[u8]), String> {
    let cortado = || "arquivo cortado".to_owned();
    let resto = dados
        .strip_prefix(ASSINATURA)
        .ok_or("não é um arquivo .mixer")?;
    let (versao, resto) = resto.split_first_chunk().ok_or_else(cortado)?;
    let versao = u32::from_le_bytes(*versao);
    if !(VERSAO..=VERSAO_COM_FORMULA).contains(&versao) {
        return Err(format!(
            "versão {versao} do formato; este programa lê da {VERSAO} à {VERSAO_COM_FORMULA}"
        ));
    }
    let (tamanho, resto) = resto.split_first_chunk().ok_or_else(cortado)?;
    let (cabecalho, resto) = partir(resto, u64::from_le_bytes(*tamanho)).ok_or_else(cortado)?;
    let c: Cabecalho = serde_json::from_slice(&abrir(cabecalho, MAIOR_CABECALHO, &[])?)
        .map_err(|e| format!("cabeçalho inválido: {e}"))?;
    let esperados = c.objetos.len() * LISTAS + c.imagens.len();
    let da_base = c.base.as_ref().is_none_or(|b| b.blocos.len() == esperados);
    if c.blocos.len() != esperados || c.regioes.len() != c.objetos.len() || !da_base {
        return Err("cabeçalho não combina com o conteúdo".into());
    }
    Ok((c, resto))
}

/// A base em que este arquivo se apoia, sem abrir o resto.
pub fn base(dados: &[u8]) -> Result<Option<Base>, String> {
    Ok(cabecalho(dados)?.0.base)
}

/// `pasta` é onde procurar a base, se o arquivo guardar só o que mudou.
pub fn ler(dados: &[u8], pasta: &Path) -> Result<Cena, String> {
    ler_ate(dados, pasta, MAIOR_FILA)
}

fn ler_ate(dados: &[u8], pasta: &Path, faltam: u32) -> Result<Cena, String> {
    let cortado = || "arquivo cortado".to_owned();
    let (c, mut resto) = cabecalho(dados)?;
    let cena_base = match &c.base {
        None => None,
        Some(b) => {
            let nome = &b.arquivo;
            if Path::new(nome).file_name() != Some(nome.as_ref()) || faltam == 0 {
                return Err(format!("base inválida: {nome}"));
            }
            let erro = |e: String| format!("a base {nome}: {e}");
            let bytes = std::fs::read(pasta.join(nome)).map_err(|e| erro(e.to_string()))?;
            if digital([&bytes]) != b.digital {
                return Err(erro("não é mais a mesma".into()));
            }
            Some(ler_ate(&bytes, pasta, faltam - 1).map_err(erro)?)
        }
    };
    let crus_da_base = cena_base.as_ref().map(crus).unwrap_or_default();
    let da_base = |i: usize| -> Result<&[u8], String> {
        match c.base.as_ref().and_then(|b| b.blocos[i]) {
            None => Ok(&[]),
            Some(j) => Ok(crus_da_base.get(j).ok_or("a base não tem o bloco pedido")?),
        }
    };
    let esperados = c.blocos.len();
    let mut partes = Vec::with_capacity(esperados);
    for (i, &[guardado, cru]) in c.blocos.iter().enumerate() {
        let (bloco, sobra) = partir(resto, guardado).ok_or_else(cortado)?;
        partes.push((bloco, cru, da_base(i)?));
        resto = sobra;
    }
    if !resto.is_empty() {
        return Err("sobram bytes no fim do arquivo".into());
    }
    let blocos: Vec<Vec<u8>> = partes
        .par_iter()
        .map(|&(bloco, cru, base)| {
            let b = if bloco.is_empty() {
                base.to_vec()
            } else {
                abrir(bloco, cru, base)?
            };
            if b.len() as u64 == cru {
                Ok(b)
            } else {
                Err("bloco com tamanho errado".to_owned())
            }
        })
        .collect::<Result<_, _>>()?;
    let mut blocos = blocos.into_iter();
    let mut bloco = || blocos.next().unwrap_or_default();

    let mut cena = Cena {
        objetos: c.objetos,
        materiais: c.materiais,
        imagens: c.imagens,
    };
    for (o, regioes) in cena.objetos.iter_mut().zip(c.regioes) {
        o.malha = Malha {
            posicoes: lista(&bloco())?,
            triangulos: lista(&bloco())?,
            uv: lista(&bloco())?,
            material: lista(&bloco())?,
            cor: lista(&bloco())?,
            mascara: lista(&bloco())?,
            regiao: lista(&bloco())?,
            regioes,
        };
    }
    for i in &mut cena.imagens {
        i.dados = bloco();
    }
    recolher(&mut cena)?;
    Ok(cena)
}

fn partir(dados: &[u8], n: u64) -> Option<(&[u8], &[u8])> {
    dados.split_at_checked(usize::try_from(n).ok()?)
}

fn lista<T: NoUninit + AnyBitPattern>(bytes: &[u8]) -> Result<Vec<T>, String> {
    if bytes.len().is_multiple_of(size_of::<T>()) {
        Ok(bytemuck::pod_collect_to_vec(bytes))
    } else {
        Err("bloco com tamanho errado".into())
    }
}

fn compactar(dados: &[u8]) -> io::Result<Vec<u8>> {
    let mut c = zstd::bulk::Compressor::new(3)?;
    c.set_parameter(CParameter::ChecksumFlag(true))?;
    c.compress(dados)
}

/// Compacta `dados` contra uma lista parecida: só o que é novo ocupa espaço.
fn remendar(base: &[u8], dados: &[u8]) -> io::Result<Vec<u8>> {
    let mut c = zstd::Encoder::with_ref_prefix(Vec::new(), 3, base)?;
    // A janela precisa alcançar a base inteira.
    let janela = (base.len() + dados.len()).next_power_of_two().ilog2();
    c.window_log(janela.clamp(10, JANELA))?;
    c.long_distance_matching(true)?;
    c.include_checksum(true)?;
    c.set_pledged_src_size(Some(dados.len() as u64))?;
    c.write_all(dados)?;
    c.finish()
}

/// Maior janela do `zstd`: 2 GB.
const JANELA: u32 = 31;

/// Abre um bloco sem confiar no tamanho anotado: para se passar de `limite`.
fn abrir(bloco: &[u8], limite: u64, base: &[u8]) -> Result<Vec<u8>, String> {
    let mut fim = Vec::new();
    zstd::Decoder::with_ref_prefix(bloco, base)
        .and_then(|mut d| {
            d.window_log_max(JANELA)?;
            d.take(limite.saturating_add(1)).read_to_end(&mut fim)
        })
        .map_err(|e| format!("arquivo estragado: {e}"))?;
    if fim.len() as u64 > limite {
        return Err("bloco maior do que o anotado".into());
    }
    Ok(fim)
}
