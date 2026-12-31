//! Várias peças de vários arquivos numa imagem, cada uma com nome e cor. Serve a qualquer
//! comando que desenha.

use motor::{Cena, Malha, Material, Objeto, arquivos, mapas::Legenda, tela::Cor};
use std::path::Path;

/// As cores de quem não diz nenhuma: as peças, uma de cada, e as contrapartes em cinza.
pub const PECAS: [Cor; 3] = [[33, 107, 217], [235, 130, 40], [60, 160, 90]];
pub const CONTRAPARTES: [Cor; 2] = [[165, 170, 178], [125, 130, 140]];

pub struct Item {
    pub nome: String,
    pub malha: Malha,
    pub cor: Cor,
}

/// `nome=arquivo:#cor`, separados por `;`. A cor é opcional.
pub fn lista(texto: &str, opcao: &str, cores: &[Cor]) -> Result<Vec<Item>, String> {
    let mut l = Vec::new();
    for x in texto.split(';').map(str::trim).filter(|x| !x.is_empty()) {
        let (nome, resto) = x
            .split_once('=')
            .ok_or_else(|| format!("{opcao}: esperava NOME=ARQUIVO, veio {x}"))?;
        let (arq, cor) = match resto.rsplit_once(":#") {
            Some((a, c)) => (
                a,
                cor(c).ok_or_else(|| format!("{opcao}: #{c} não é cor (#216BD9)"))?,
            ),
            None => (resto, cores[l.len() % cores.len()]),
        };
        let mut cena = arquivos::ler(Path::new(arq), None)?.cena.no_lugar();
        if cena.objetos.len() != 1 {
            return Err(format!("{arq} precisa ter uma peça só, visível"));
        }
        l.push(Item {
            nome: nome.trim().into(),
            malha: cena.objetos.remove(0).malha,
            cor,
        });
    }
    if l.is_empty() {
        return Err(format!("{opcao}: nenhuma peça"));
    }
    Ok(l)
}

fn cor(t: &str) -> Option<Cor> {
    let certo = t.len() == 6 && t.bytes().all(|b| b.is_ascii_hexdigit());
    let n = u32::from_str_radix(t, 16).ok().filter(|_| certo)?;
    let [_, r, g, b] = n.to_be_bytes();
    Some([r, g, b])
}

/// Uma cena em que cada peça tem um material, da cor dela.
pub fn cena(l: &[Item]) -> Cena {
    let mut c = Cena::default();
    for (i, x) in l.iter().enumerate() {
        let linear = |c: u8| {
            let c = f32::from(c) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        let [r, g, b] = x.cor.map(linear);
        c.materiais.push(Material {
            nome: x.nome.clone(),
            cor: [r, g, b, 1.0],
            imagem: None,
        });
        let malha = Malha {
            posicoes: x.malha.posicoes.clone(),
            triangulos: x.malha.triangulos.clone(),
            material: vec![i as u16; x.malha.triangulos.len()],
            ..Malha::default()
        };
        c.objetos.push(Objeto::novo(&x.nome, malha));
    }
    c
}

/// O nome de cada peça, ao lado da cor dela.
pub fn legenda<'a>(l: impl IntoIterator<Item = &'a Item>) -> Legenda {
    l.into_iter().map(|i| (i.cor, i.nome.clone())).collect()
}
