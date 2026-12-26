//! Formato próprio. Guarda a cena inteira, sem perder nada:
//!
//! 1. 8 bytes de assinatura e a versão do formato (`u32`);
//! 2. tamanho (`u64`) e cabeçalho em JSON, compactado;
//! 3. os blocos na ordem do cabeçalho: sete listas por objeto e depois as imagens.
//!
//! Cabeçalho e blocos são `zstd` com soma de conferência: arquivo estragado
//! é recusado, não lido errado.

use crate::{Cena, Imagem, Malha, Material, Objeto};
use bytemuck::{AnyBitPattern, NoUninit, cast_slice};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};
use zstd::zstd_safe::CParameter;

/// Os bytes finais mudam se alguém tratar o arquivo como texto.
const ASSINATURA: &[u8; 8] = b"MIXER\r\n\x1a";
const VERSAO: u32 = 1;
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
}

pub fn gravar(cena: &Cena, w: &mut impl Write) -> io::Result<()> {
    let mut crus: Vec<&[u8]> = Vec::new();
    for Objeto { malha: m, .. } in &cena.objetos {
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
    let blocos: Vec<Vec<u8>> = crus
        .par_iter()
        .map(|b| compactar(b))
        .collect::<Result<_, _>>()?;
    let cabecalho = compactar(&serde_json::to_vec(&Cabecalho {
        objetos: cena.objetos.iter().map(sem_malha).collect(),
        regioes: cena
            .objetos
            .iter()
            .map(|o| o.malha.regioes.clone())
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
    })?)?;
    w.write_all(ASSINATURA)?;
    w.write_all(&VERSAO.to_le_bytes())?;
    w.write_all(&(cabecalho.len() as u64).to_le_bytes())?;
    w.write_all(&cabecalho)?;
    blocos.iter().try_for_each(|b| w.write_all(b))
}

pub fn ler(dados: &[u8]) -> Result<Cena, String> {
    let cortado = || "arquivo cortado".to_owned();
    let resto = dados
        .strip_prefix(ASSINATURA)
        .ok_or("não é um arquivo .mixer")?;
    let (versao, resto) = resto.split_first_chunk().ok_or_else(cortado)?;
    let versao = u32::from_le_bytes(*versao);
    if versao != VERSAO {
        return Err(format!(
            "versão {versao} do formato; este programa lê a {VERSAO}"
        ));
    }
    let (tamanho, resto) = resto.split_first_chunk().ok_or_else(cortado)?;
    let (cabecalho, mut resto) = partir(resto, u64::from_le_bytes(*tamanho)).ok_or_else(cortado)?;
    let c: Cabecalho = serde_json::from_slice(&abrir(cabecalho, MAIOR_CABECALHO)?)
        .map_err(|e| format!("cabeçalho inválido: {e}"))?;
    let esperados = c.objetos.len() * LISTAS + c.imagens.len();
    if c.blocos.len() != esperados || c.regioes.len() != c.objetos.len() {
        return Err("cabeçalho não combina com o conteúdo".into());
    }
    let mut partes = Vec::with_capacity(esperados);
    for &[guardado, cru] in &c.blocos {
        let (bloco, sobra) = partir(resto, guardado).ok_or_else(cortado)?;
        partes.push((bloco, cru));
        resto = sobra;
    }
    if !resto.is_empty() {
        return Err("sobram bytes no fim do arquivo".into());
    }
    let blocos: Vec<Vec<u8>> = partes
        .par_iter()
        .map(|&(bloco, cru)| {
            let b = abrir(bloco, cru)?;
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
    Ok(cena)
}

fn sem_malha(o: &Objeto) -> Objeto {
    Objeto {
        nome: o.nome.clone(),
        malha: Malha::default(),
        grupo: o.grupo.clone(),
        ..*o
    }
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

/// Abre um bloco sem confiar no tamanho anotado: para se passar de `limite`.
fn abrir(bloco: &[u8], limite: u64) -> Result<Vec<u8>, String> {
    let mut fim = Vec::new();
    zstd::Decoder::new(bloco)
        .and_then(|d| d.take(limite.saturating_add(1)).read_to_end(&mut fim))
        .map_err(|e| format!("arquivo estragado: {e}"))?;
    if fim.len() as u64 > limite {
        return Err("bloco maior do que o anotado".into());
    }
    Ok(fim)
}
