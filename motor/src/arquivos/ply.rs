//! Lê e grava `.ply`, em texto ou binário.

use super::tudo_junto;
use crate::{Cena, Malha};
use std::io::{self, Write};

#[derive(Clone, Copy, PartialEq)]
enum Tipo {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    F32,
    F64,
}

struct Propriedade {
    nome: String,
    /// Tipo da contagem, quando é uma lista.
    lista: Option<Tipo>,
    tipo: Tipo,
}

struct Elemento {
    nome: String,
    quantos: usize,
    propriedades: Vec<Propriedade>,
}

/// De onde saem os números, em texto ou em binário.
enum Fonte<'a> {
    Texto(std::str::SplitAsciiWhitespace<'a>),
    Binario { resto: &'a [u8], grande: bool },
}

impl Fonte<'_> {
    fn numero(&mut self, tipo: Tipo) -> Option<f64> {
        match self {
            // Ler direto em f32 evita arredondar duas vezes.
            Fonte::Texto(t) if tipo == Tipo::F32 => t.next()?.parse::<f32>().ok().map(f64::from),
            Fonte::Texto(t) => t.next()?.parse().ok(),
            Fonte::Binario { resto, grande } => {
                macro_rules! tirar {
                    ($t:ty) => {{
                        let (b, r) = resto.split_first_chunk()?;
                        *resto = r;
                        f64::from(if *grande {
                            <$t>::from_be_bytes(*b)
                        } else {
                            <$t>::from_le_bytes(*b)
                        })
                    }};
                }
                Some(match tipo {
                    Tipo::I8 => tirar!(i8),
                    Tipo::U8 => tirar!(u8),
                    Tipo::I16 => tirar!(i16),
                    Tipo::U16 => tirar!(u16),
                    Tipo::I32 => tirar!(i32),
                    Tipo::U32 => tirar!(u32),
                    Tipo::F32 => tirar!(f32),
                    Tipo::F64 => tirar!(f64),
                })
            }
        }
    }
}

pub fn ler(dados: &[u8]) -> Result<Malha, String> {
    let (elementos, mut fonte) = cabecalho(dados)?;
    let mut m = Malha::default();
    let mut valores = Vec::new();
    for e in &elementos {
        for i in 0..e.quantos {
            let erro = || format!("{} {i}: arquivo cortado ou número inválido", e.nome);
            match e.nome.as_str() {
                "vertex" => vertice(&mut m, e, &mut fonte).ok_or_else(erro)?,
                "face" => face(&mut m, e, &mut fonte, &mut valores).ok_or_else(erro)?,
                _ => {
                    for p in &e.propriedades {
                        ler_lista(p, &mut fonte, &mut valores).ok_or_else(erro)?;
                    }
                }
            }
        }
    }
    if m.uv.iter().flatten().flatten().all(|&c| c == 0.0) {
        m.uv.clear();
    }
    Ok(m)
}

fn cabecalho(dados: &[u8]) -> Result<(Vec<Elemento>, Fonte<'_>), String> {
    if !dados.starts_with(b"ply") {
        return Err("não é um arquivo PLY".into());
    }
    let mut elementos: Vec<Elemento> = Vec::new();
    let (mut formato, mut lido) = (String::new(), 0);
    loop {
        let fim = dados[lido..]
            .iter()
            .position(|&b| b == b'\n')
            .ok_or("cabeçalho sem fim")?;
        let linha = String::from_utf8_lossy(&dados[lido..lido + fim]).into_owned();
        lido += fim + 1;
        let p: Vec<&str> = linha.split_ascii_whitespace().collect();
        let tipo = |t: &str| tipo(t).ok_or_else(|| format!("tipo {t} desconhecido"));
        match p[..] {
            ["format", f, _] => formato = f.into(),
            ["element", nome, n] => elementos.push(Elemento {
                nome: nome.into(),
                quantos: n.parse().map_err(|_| "quantidade inválida no cabeçalho")?,
                propriedades: vec![],
            }),
            ["property", ref resto @ ..] => {
                let (lista, t, nome) = match *resto {
                    ["list", c, t, nome] => (Some(tipo(c)?), t, nome),
                    [t, nome] => (None, t, nome),
                    _ => return Err(format!("não entendi: {linha}")),
                };
                let e = elementos.last_mut().ok_or("propriedade sem elemento")?;
                e.propriedades.push(Propriedade {
                    nome: nome.into(),
                    lista,
                    tipo: tipo(t)?,
                });
            }
            ["end_header"] => break,
            _ => {}
        }
    }
    let resto = &dados[lido..];
    let fonte = match formato.as_str() {
        "ascii" => Fonte::Texto(
            std::str::from_utf8(resto)
                .map_err(|_| "texto inválido")?
                .split_ascii_whitespace(),
        ),
        "binary_little_endian" => Fonte::Binario {
            resto,
            grande: false,
        },
        "binary_big_endian" => Fonte::Binario {
            resto,
            grande: true,
        },
        f => return Err(format!("formato {f:?} desconhecido")),
    };
    Ok((elementos, fonte))
}

fn tipo(nome: &str) -> Option<Tipo> {
    Some(match nome {
        "char" | "int8" => Tipo::I8,
        "uchar" | "uint8" => Tipo::U8,
        "short" | "int16" => Tipo::I16,
        "ushort" | "uint16" => Tipo::U16,
        "int" | "int32" => Tipo::I32,
        "uint" | "uint32" => Tipo::U32,
        "float" | "float32" => Tipo::F32,
        "double" | "float64" => Tipo::F64,
        _ => return None,
    })
}

#[allow(clippy::cast_possible_truncation)]
fn vertice(m: &mut Malha, e: &Elemento, fonte: &mut Fonte) -> Option<()> {
    let (mut p, mut cor, mut mascara) = ([0.0; 3], [255; 4], None);
    let mut tem_cor = false;
    for q in &e.propriedades {
        if q.lista.is_some() {
            ler_lista(q, fonte, &mut Vec::new())?;
            continue;
        }
        let n = fonte.numero(q.tipo)?;
        match q.nome.as_str() {
            "x" => p[0] = n as f32,
            "y" => p[1] = n as f32,
            "z" => p[2] = n as f32,
            "mascara" => mascara = Some(n as f32),
            nome => {
                if let Some(i) = ["red", "green", "blue", "alpha"]
                    .iter()
                    .position(|c| *c == nome)
                {
                    // Inteiro vai de 0 a 255; decimal, de 0 a 1.
                    let decimal = matches!(q.tipo, Tipo::F32 | Tipo::F64);
                    cor[i] = super::byte(if decimal { n } else { n / 255.0 });
                    tem_cor = true;
                }
            }
        }
    }
    m.posicoes.push(p);
    if tem_cor {
        m.cor.push(cor);
    }
    m.mascara.extend(mascara);
    Some(())
}

#[allow(clippy::cast_possible_truncation)]
fn face(m: &mut Malha, e: &Elemento, fonte: &mut Fonte, valores: &mut Vec<f64>) -> Option<()> {
    let (mut cantos, mut uv): (Vec<u32>, Vec<[f32; 2]>) = (vec![], vec![]);
    for p in &e.propriedades {
        ler_lista(p, fonte, valores)?;
        match p.nome.as_str() {
            "vertex_indices" | "vertex_index" => {
                for &v in &*valores {
                    cantos.push(inteiro(v)?);
                }
            }
            "texcoord" => uv.extend(
                valores
                    .as_chunks()
                    .0
                    .iter()
                    .map(|p| p.map(|c: f64| c as f32)),
            ),
            _ => {}
        }
    }
    // Face de vários lados vira leque a partir do primeiro canto.
    for k in 1..cantos.len().checked_sub(1)? {
        let t = [0, k, k + 1];
        m.triangulos.push(t.map(|i| cantos[i]));
        m.uv.push(t.map(|i| uv.get(i).copied().unwrap_or_default()));
    }
    Some(())
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn inteiro(n: f64) -> Option<u32> {
    (n >= 0.0 && n <= f64::from(u32::MAX) && n.fract() == 0.0).then_some(n as u32)
}

fn ler_lista(p: &Propriedade, fonte: &mut Fonte, valores: &mut Vec<f64>) -> Option<()> {
    valores.clear();
    let n = match p.lista {
        Some(t) => inteiro(fonte.numero(t)?)?,
        None => 1,
    };
    for _ in 0..n {
        valores.push(fonte.numero(p.tipo)?);
    }
    Some(())
}

pub fn gravar(cena: &Cena, w: &mut impl Write) -> io::Result<()> {
    let m = tudo_junto(cena);
    write!(
        w,
        "ply\nformat binary_little_endian 1.0\ncomment Mixer Model, mm, Z para cima\n\
         element vertex {}\nproperty float x\nproperty float y\nproperty float z\n",
        m.posicoes.len()
    )?;
    if !m.cor.is_empty() {
        for c in ["red", "green", "blue", "alpha"] {
            writeln!(w, "property uchar {c}")?;
        }
    }
    if !m.mascara.is_empty() {
        writeln!(w, "property float mascara")?;
    }
    writeln!(
        w,
        "element face {}\nproperty list uchar int vertex_indices",
        m.triangulos.len()
    )?;
    if !m.uv.is_empty() {
        writeln!(w, "property list uchar float texcoord")?;
    }
    writeln!(w, "end_header")?;
    for (i, p) in m.posicoes.iter().enumerate() {
        w.write_all(bytemuck::bytes_of(p))?;
        if let Some(c) = m.cor.get(i) {
            w.write_all(c)?;
        }
        if let Some(c) = m.mascara.get(i) {
            w.write_all(&c.to_le_bytes())?;
        }
    }
    for (i, t) in m.triangulos.iter().enumerate() {
        w.write_all(&[3])?;
        w.write_all(bytemuck::bytes_of(t))?;
        if let Some(uv) = m.uv.get(i) {
            w.write_all(&[6])?;
            w.write_all(bytemuck::bytes_of(uv))?;
        }
    }
    Ok(())
}
