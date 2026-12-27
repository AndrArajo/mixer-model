//! Lê e grava `.obj`, com o `.mtl` e as imagens.

use super::{de_z_para_y, por_material, salvar, separar};
use crate::{Cena, Imagem, Malha, Material, Objeto, SEM_REGIAO};
use std::{
    collections::HashMap,
    fs,
    io::{self, Write},
    path::Path,
};

/// Uma peça enquanto o arquivo é lido; os índices ainda valem para o arquivo todo.
#[derive(Default)]
struct Peca {
    nome: String,
    triangulos: Vec<[u32; 3]>,
    uv: Vec<[[f32; 2]; 3]>,
    tem_uv: bool,
    material: Vec<u16>,
    regiao: Vec<u16>,
    regioes: Vec<String>,
}

pub fn ler(
    dados: &[u8],
    caminho: &Path,
    nome: &str,
    avisos: &mut Vec<String>,
) -> Result<Cena, String> {
    let texto = String::from_utf8_lossy(dados);
    let mut cena = Cena::default();
    let mut materiais: HashMap<String, u16> = HashMap::new();
    let (mut v, mut vt): (Vec<[f32; 3]>, Vec<[f32; 2]>) = (vec![], vec![]);
    let mut pecas = vec![Peca {
        nome: nome.into(),
        ..Peca::default()
    }];
    let (mut material, mut regiao) = (None, SEM_REGIAO);
    let mut canto = Vec::new();

    for (i, linha) in texto.lines().enumerate() {
        let erro = |m: &str| format!("linha {}: {m}", i + 1);
        let linha = linha.trim();
        let (chave, resto) = linha.split_once(char::is_whitespace).unwrap_or((linha, ""));
        let resto = resto.trim();
        let peca = pecas.last_mut().expect("sempre há uma peça");
        match chave {
            "v" => v.push(numeros(resto).ok_or_else(|| erro("vértice inválido"))?),
            "vt" => {
                // O segundo número pode faltar.
                let p = numeros(resto).or_else(|| numeros(resto).map(|[u]: [f32; 1]| [u, 0.0]));
                vt.push(p.ok_or_else(|| erro("UV inválido"))?);
            }
            "f" => {
                canto.clear();
                for c in resto.split_ascii_whitespace() {
                    let mut p = c.split('/');
                    let a = indice(p.next(), v.len()).ok_or_else(|| erro("face inválida"))?;
                    let b = match p.next() {
                        None | Some("") => None,
                        t => Some(indice(t, vt.len()).ok_or_else(|| erro("face com UV inválido"))?),
                    };
                    canto.push((a, b));
                }
                if canto.len() < 3 {
                    return Err(erro("face com menos de três cantos"));
                }
                // Face de vários lados vira leque a partir do primeiro canto.
                for k in 1..canto.len() - 1 {
                    let t = [canto[0], canto[k], canto[k + 1]];
                    peca.triangulos.push(t.map(|c| c.0));
                    peca.uv
                        .push(t.map(|c| c.1.map_or([0.0; 2], |u| vt[u as usize])));
                    peca.tem_uv |= t.iter().any(|c| c.1.is_some());
                    peca.material.push(material.unwrap_or(u16::MAX));
                    peca.regiao.push(regiao);
                }
            }
            "o" => {
                regiao = SEM_REGIAO;
                if peca.triangulos.is_empty() {
                    *peca = Peca {
                        nome: resto.into(),
                        ..Peca::default()
                    };
                } else {
                    pecas.push(Peca {
                        nome: resto.into(),
                        ..Peca::default()
                    });
                }
            }
            "g" => {
                regiao = if resto.is_empty() || resto == "default" || resto == "off" {
                    SEM_REGIAO
                } else {
                    let achada = peca.regioes.iter().position(|r| r == resto);
                    let r = achada.unwrap_or_else(|| {
                        peca.regioes.push(resto.into());
                        peca.regioes.len() - 1
                    });
                    u16::try_from(r)
                        .ok()
                        .filter(|&r| r != SEM_REGIAO)
                        .ok_or_else(|| erro("grupos demais"))?
                };
            }
            "mtllib" => ler_mtl(
                &caminho.with_file_name(resto),
                &mut cena,
                &mut materiais,
                avisos,
            ),
            "usemtl" => {
                material = Some(match materiais.get(resto) {
                    Some(&m) => m,
                    None => novo_material(&mut cena, &mut materiais, resto)
                        .ok_or_else(|| erro("materiais demais"))?,
                });
            }
            _ => {}
        }
    }

    // Só ganha material padrão quem ficou sem, num arquivo em que outros têm.
    let sem = |p: &Peca| p.material.contains(&u16::MAX);
    let padrao = if !cena.materiais.is_empty() && pecas.iter().any(sem) {
        novo_material(&mut cena, &mut materiais, "sem material").ok_or("materiais demais")?
    } else {
        0
    };
    for p in pecas.into_iter().filter(|p| !p.triangulos.is_empty()) {
        // Os vértices da peça são os que ela usa, na ordem do arquivo.
        let mut usados: Vec<u32> = p.triangulos.as_flattened().to_vec();
        usados.sort_unstable();
        usados.dedup();
        let mut troca = vec![0; usados.last().map_or(0, |&u| u as usize + 1)];
        for (novo, &velho) in (0_u32..).zip(&usados) {
            troca[velho as usize] = novo;
        }
        let malha = Malha {
            posicoes: usados.iter().map(|&u| v[u as usize]).collect(),
            triangulos: p
                .triangulos
                .iter()
                .map(|t| t.map(|i| troca[i as usize]))
                .collect(),
            uv: if p.tem_uv { p.uv } else { vec![] },
            material: if cena.materiais.is_empty() {
                vec![]
            } else {
                p.material
                    .iter()
                    .map(|&m| if m == u16::MAX { padrao } else { m })
                    .collect()
            },
            regiao: if p.regioes.is_empty() {
                vec![]
            } else {
                p.regiao
            },
            regioes: p.regioes,
            ..Malha::default()
        };
        let nome = cena.nome_livre(&p.nome);
        cena.objetos.push(Objeto::novo(nome, malha));
    }
    Ok(cena)
}

fn numeros<const N: usize>(texto: &str) -> Option<[f32; N]> {
    let mut n = texto.split_ascii_whitespace();
    let mut fim = [0.0; N];
    for c in &mut fim {
        *c = n.next()?.parse().ok()?;
    }
    Some(fim)
}

/// No arquivo a contagem começa em 1; número negativo conta do fim para trás.
fn indice(texto: Option<&str>, n: usize) -> Option<u32> {
    let i: i64 = texto?.parse().ok()?;
    let n = i64::try_from(n).ok()?;
    let i = if i < 0 { n + i } else { i - 1 };
    if (0..n).contains(&i) {
        u32::try_from(i).ok()
    } else {
        None
    }
}

fn novo_material(cena: &mut Cena, nomes: &mut HashMap<String, u16>, nome: &str) -> Option<u16> {
    let i = u16::try_from(cena.materiais.len())
        .ok()
        .filter(|&i| i != u16::MAX)?;
    cena.materiais.push(Material::novo(nome));
    nomes.insert(nome.into(), i);
    Some(i)
}

fn ler_mtl(
    caminho: &Path,
    cena: &mut Cena,
    nomes: &mut HashMap<String, u16>,
    avisos: &mut Vec<String>,
) {
    let Ok(dados) = fs::read(caminho) else {
        avisos.push(format!(
            "faltou o arquivo de materiais {}",
            caminho.display()
        ));
        return;
    };
    let mut atual = None;
    for linha in String::from_utf8_lossy(&dados).lines() {
        let linha = linha.trim();
        let (chave, resto) = linha.split_once(char::is_whitespace).unwrap_or((linha, ""));
        let resto = resto.trim();
        if chave == "newmtl" {
            atual = novo_material(cena, nomes, resto).map(usize::from);
            continue;
        }
        let Some(m) = atual else { continue };
        match chave {
            "Kd" => {
                if let Some(c) = numeros::<3>(resto) {
                    cena.materiais[m].cor[..3].copy_from_slice(&c.map(|c| c.clamp(0.0, 1.0)));
                }
            }
            "d" => {
                if let Some([c]) = numeros::<1>(resto) {
                    cena.materiais[m].cor[3] = c.clamp(0.0, 1.0);
                }
            }
            "map_Kd" => {
                let imagem = caminho.with_file_name(resto);
                match fs::read(&imagem) {
                    Ok(dados) => {
                        let igual = cena.imagens.iter().position(|i| i.dados == dados);
                        cena.materiais[m].imagem = Some(igual.unwrap_or_else(|| {
                            let nome = imagem.file_stem().unwrap_or_default();
                            let nome = nome.to_string_lossy().into_owned();
                            cena.imagens.push(Imagem { nome, dados });
                            cena.imagens.len() - 1
                        }));
                    }
                    Err(_) => avisos.push(format!("faltou a imagem {}", imagem.display())),
                }
            }
            c if c.starts_with("map_") || c == "bump" || c == "norm" => {
                avisos.push(format!("{c} não é usado: {resto}"));
            }
            _ => {}
        }
    }
}

/// Grava o `.obj` e, ao lado, o `.mtl` e as imagens que os materiais usam.
pub fn gravar(cena: &Cena, caminho: &Path) -> Result<(), String> {
    let base = caminho
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    // Espaço em nome de arquivo ou de material confunde outros programas.
    let base = junto(&base);
    let mtl = caminho.with_file_name(format!("{base}.mtl"));
    let mut imagens = HashMap::new();
    for i in cena.materiais.iter().filter_map(|m| m.imagem) {
        let img = &cena.imagens[i];
        let tipo = img
            .tipo()
            .ok_or_else(|| format!("imagem {}: não é PNG nem JPEG", img.nome))?;
        imagens.insert(i, format!("{base}_{i}.{tipo}"));
    }
    let extras = imagens
        .values()
        .map(|n| caminho.with_file_name(n))
        .chain([mtl.clone()]);
    if let Some(e) = extras
        .into_iter()
        .chain([caminho.into()])
        .find(|e| e.exists())
    {
        return Err(format!("{}: já existe; escolha outro nome", e.display()));
    }
    if !cena.materiais.is_empty() {
        for (&i, nome) in &imagens {
            salvar(&caminho.with_file_name(nome), |w| {
                w.write_all(&cena.imagens[i].dados)
            })?;
        }
        salvar(&mtl, |w| {
            for (i, m) in cena.materiais.iter().enumerate() {
                let [r, g, b, a] = m.cor;
                writeln!(
                    w,
                    "newmtl {}\nKd {r} {g} {b}\nd {a}",
                    nome_do_material(cena, i)
                )?;
                if let Some(i) = m.imagem {
                    writeln!(w, "map_Kd {}", imagens[&i])?;
                }
            }
            Ok(())
        })?;
    }
    salvar(caminho, |w| escrever(cena, &base, w))
}

fn escrever(cena: &Cena, base: &str, w: &mut impl Write) -> io::Result<()> {
    writeln!(w, "# Mixer Model, mm, Y para cima")?;
    if !cena.materiais.is_empty() {
        writeln!(w, "mtllib {base}.mtl")?;
    }
    let (mut nv, mut nt) = (1_usize, 1_usize);
    for (i, o) in cena.objetos.iter().enumerate() {
        let m = cena.malha_no_lugar(i);
        if m.triangulos.is_empty() {
            continue;
        }
        writeln!(w, "o {}", o.nome)?;
        for p in &m.posicoes {
            let [x, y, z] = de_z_para_y(*p);
            writeln!(w, "v {x} {y} {z}")?;
        }
        for (material, faces) in por_material(&m) {
            let s = separar(&m, &faces);
            if !m.uv.is_empty() {
                for [u, v] in &s.uv {
                    writeln!(w, "vt {u} {v}")?;
                }
            }
            if !cena.materiais.is_empty() {
                writeln!(w, "usemtl {}", nome_do_material(cena, material.into()))?;
            }
            let mut regiao = SEM_REGIAO;
            for (&f, uv) in faces.iter().zip(&s.indices) {
                if let Some(&r) = m.regiao.get(f as usize)
                    && r != regiao
                {
                    regiao = r;
                    writeln!(
                        w,
                        "g {}",
                        m.regioes.get(usize::from(r)).map_or("off", |n| n)
                    )?;
                }
                w.write_all(b"f")?;
                for (v, t) in m.triangulos[f as usize].iter().zip(uv) {
                    write!(w, " {}", *v as usize + nv)?;
                    if !m.uv.is_empty() {
                        write!(w, "/{}", *t as usize + nt)?;
                    }
                }
                w.write_all(b"\n")?;
            }
            if regiao != SEM_REGIAO {
                writeln!(w, "g off")?;
            }
            if !m.uv.is_empty() {
                nt += s.uv.len();
            }
        }
        nv += m.posicoes.len();
    }
    Ok(())
}

/// Nome sem espaço e sem repetir: dois materiais iguais no nome viram um na leitura.
fn nome_do_material(cena: &Cena, i: usize) -> String {
    let nome = junto(&cena.materiais[i].nome);
    let repetido = cena.materiais[..i].iter().any(|m| junto(&m.nome) == nome);
    if repetido || nome.is_empty() {
        format!("{nome}_{i}")
    } else {
        nome
    }
}

fn junto(nome: &str) -> String {
    nome.split_whitespace().collect::<Vec<_>>().join("_")
}
