//! GLB guarda metros com Y para cima; aqui é milímetro com Z para cima.
//! As posições só trocam de eixo, sem perder casa nenhuma: a escala de 0,001
//! fica no objeto. A leitura usa a biblioteca `gltf`; a gravação é nossa.

use super::{byte, de_y_para_z, de_z_para_y, para_linear, para_srgb, por_material, separar};
use crate::{Cena, Imagem, Malha, Material, Objeto, soldar};
use gltf::{
    Accessor, Gltf, Primitive, Semantic,
    accessor::{DataType, Dimensions},
    mesh::Mode,
};
use serde_json::{Value, json};
use std::{
    io::{self, Write},
    panic::{AssertUnwindSafe, catch_unwind},
};

const MM_POR_METRO: f64 = 1000.0;
/// Número do vértice na malha original. GLB repete vértices onde o UV muda;
/// com isto a malha volta igual, sem precisar soldar.
const VERTICE: &str = "_VERTICE";
/// Até aqui um f32 guarda números inteiros sem errar.
const MAIOR_INTEIRO: usize = 1 << 24;

/// A biblioteca `gltf` para o programa em alguns arquivos estragados; aqui isso
/// vira um erro comum.
pub fn ler(dados: &[u8], avisos: &mut Vec<String>) -> Result<Cena, String> {
    catch_unwind(AssertUnwindSafe(|| ler_cena(dados, avisos)))
        .unwrap_or_else(|_| Err("arquivo estragado".into()))
}

fn ler_cena(dados: &[u8], avisos: &mut Vec<String>) -> Result<Cena, String> {
    let g = Gltf::from_slice(dados).map_err(|e| e.to_string())?;
    let blob = g.blob.as_deref().unwrap_or_default();
    let mut cena = Cena::default();

    let mut imagens = Vec::new();
    for i in g.images() {
        let nome = i
            .name()
            .map_or_else(|| format!("imagem_{}", i.index()), Into::into);
        imagens.push(match i.source() {
            gltf::image::Source::View { view, .. } => {
                let dados = blob
                    .get(view.offset()..)
                    .and_then(|b| b.get(..view.length()))
                    .ok_or("imagem fora do arquivo")?
                    .to_vec();
                cena.imagens.push(Imagem { nome, dados });
                Some(cena.imagens.len() - 1)
            }
            gltf::image::Source::Uri { .. } => {
                avisos.push(format!("a imagem {nome} está fora do arquivo e não entrou"));
                None
            }
        });
    }
    for m in g.materials() {
        let p = m.pbr_metallic_roughness();
        let extra = p.metallic_roughness_texture().is_some()
            || m.normal_texture().is_some()
            || m.occlusion_texture().is_some()
            || m.emissive_texture().is_some();
        let nome = m.name().unwrap_or("material").to_owned();
        if extra {
            avisos.push(format!("{nome}: só a imagem de cor é usada"));
        }
        cena.materiais.push(Material {
            nome,
            cor: p.base_color_factor().map(|c| c.clamp(0.0, 1.0)),
            imagem: p
                .base_color_texture()
                .and_then(|t| imagens[t.texture().source().index()]),
        });
    }

    let cenario = g
        .default_scene()
        .or_else(|| g.scenes().next())
        .ok_or("não tem cena")?;
    let mut visto = vec![false; g.nodes().len()];
    let mut fila: Vec<_> = cenario.nodes().map(|n| (n, None)).collect();
    fila.reverse();
    while let Some((no, pai)) = fila.pop() {
        if std::mem::replace(&mut visto[no.index()], true) {
            return Err("objeto com dois pais".into());
        }
        let malha = match no.mesh() {
            Some(m) => malha(&m, blob, &mut cena)
                .map_err(|e| format!("{}: {e}", m.name().unwrap_or("malha")))?,
            None => Malha::default(),
        };
        let (t, r, s) = no.transform().decomposed();
        // Só a raiz troca de unidade: os filhos herdam a escala dela.
        let k = if pai.is_none() { MM_POR_METRO } else { 1.0 };
        let [x, y, z, w] = r.map(f64::from);
        let n = (x * x + y * y + z * z + w * w).sqrt();
        let nome = cena.nome_livre(no.name().unwrap_or("objeto"));
        cena.objetos.push(Objeto {
            posicao: de_y_para_z(t).map(|c| arredondar(f64::from(c) * k)),
            rotacao: if n > 0.0 {
                [x / n, -z / n, y / n, w / n]
            } else {
                [0.0, 0.0, 0.0, 1.0]
            },
            escala: [s[0], s[2], s[1]].map(|c| arredondar(f64::from(c) * k)),
            pai,
            ..Objeto::novo(nome, malha)
        });
        let eu = cena.objetos.len() - 1;
        let filhos: Vec<_> = no.children().map(|f| (f, Some(eu))).collect();
        fila.extend(filhos.into_iter().rev());
    }
    sem_pontas_vazias(&mut cena);
    Ok(cena)
}

/// O arquivo guarda `f32`: 0,001 lido e multiplicado por 1000 dá 1,00000005.
/// Voltar para `f32` devolve o 1.
#[allow(clippy::cast_possible_truncation)]
fn arredondar(c: f64) -> f64 {
    f64::from(c as f32)
}

/// Tira câmeras, luzes e outros objetos sem malha que não carregam ninguém.
fn sem_pontas_vazias(cena: &mut Cena) {
    let mut fica = vec![false; cena.objetos.len()];
    // O pai vem sempre antes do filho, então de trás para a frente basta uma volta.
    for i in (0..cena.objetos.len()).rev() {
        fica[i] |= !cena.objetos[i].malha.triangulos.is_empty();
        if let (true, Some(p)) = (fica[i], cena.objetos[i].pai) {
            fica[p] = true;
        }
    }
    let novo: Vec<usize> = fica
        .iter()
        .scan(0, |n, &f| {
            *n += usize::from(f);
            Some(n.saturating_sub(1))
        })
        .collect();
    let mut f = fica.iter();
    cena.objetos.retain(|_| f.next() == Some(&true));
    for o in &mut cena.objetos {
        o.pai = o.pai.map(|p| novo[p]);
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn malha(m: &gltf::Mesh, blob: &[u8], cena: &mut Cena) -> Result<Malha, String> {
    let mut fim = Malha::default();
    let (mut posicoes, mut cores, mut originais) = (vec![], vec![], vec![]);
    let (mut tem_uv, mut tem_material) = (false, false);
    for p in m.primitives() {
        if p.mode() != Mode::Triangles {
            return Err("só leio malha de triângulos soltos, sem faixas, linhas ou pontos".into());
        }
        let base = posicoes.len() as u32;
        let conjunto = p.material().pbr_metallic_roughness().base_color_texture();
        let conjunto = conjunto.map_or(0, |t| t.tex_coord());
        conferir(&p, blob.len(), conjunto)?;
        let leitor = p.reader(|b| (b.index() == 0).then_some(blob));
        let lidas = leitor
            .read_positions()
            .ok_or("falta a posição dos vértices")?;
        posicoes.extend(lidas.map(de_y_para_z));
        let n = posicoes.len() - base as usize;

        let indices: Vec<u32> = match leitor.read_indices() {
            Some(i) => i.into_u32().collect(),
            None => (0..n as u32).collect(),
        };
        if !indices.len().is_multiple_of(3) || indices.iter().any(|&i| i as usize >= n) {
            return Err("índice de triângulo inválido".into());
        }
        fim.triangulos
            .extend(indices.as_chunks().0.iter().map(|t| t.map(|i| i + base)));
        let quantos = indices.len() / 3;
        match leitor.read_tex_coords(conjunto) {
            Some(uv) => {
                let uv: Vec<[f32; 2]> = uv.into_f32().map(|[u, v]| [u, 1.0 - v]).collect();
                if uv.len() != n {
                    return Err("quantidade de UV diferente da de vértices".into());
                }
                tem_uv = true;
                fim.uv.extend(
                    indices
                        .as_chunks()
                        .0
                        .iter()
                        .map(|t| t.map(|i| uv[i as usize])),
                );
            }
            None => fim.uv.extend(std::iter::repeat_n([[0.0; 2]; 3], quantos)),
        }
        if let Some(c) = leitor.read_colors(0) {
            cores.resize(base as usize, [255; 4]);
            cores.extend(c.into_rgba_u16().map(|c| {
                let [r, g, b, a] = c.map(|c| f64::from(c) / 65535.0);
                [
                    byte(para_srgb(r)),
                    byte(para_srgb(g)),
                    byte(para_srgb(b)),
                    byte(a),
                ]
            }));
        }
        if let Some(a) = atributo_vertice(&p) {
            let i = gltf::accessor::Iter::<f32>::new(a, |b| (b.index() == 0).then_some(blob));
            originais.extend(i.into_iter().flatten());
        }
        let material = match p.material().index() {
            Some(i) => {
                tem_material = true;
                i
            }
            None => usize::MAX,
        };
        fim.material.extend(std::iter::repeat_n(
            u16::try_from(material).unwrap_or(u16::MAX),
            quantos,
        ));
    }
    if !tem_uv {
        fim.uv.clear();
    }
    if !tem_material {
        fim.material.clear();
    } else if fim.material.contains(&u16::MAX) {
        cena.materiais.push(Material::novo("sem material"));
        let novo = u16::try_from(cena.materiais.len() - 1).map_err(|_| "materiais demais")?;
        fim.material
            .iter_mut()
            .filter(|m| **m == u16::MAX)
            .for_each(|m| *m = novo);
    }
    if !cores.is_empty() {
        cores.resize(posicoes.len(), [255; 4]);
    }

    let (juntas, troca) =
        pelos_originais(&posicoes, &originais).unwrap_or_else(|| soldar(&posicoes));
    if !cores.is_empty() {
        fim.cor = vec![[255; 4]; juntas.len()];
        // De trás para a frente, para valer a cor da primeira vez que aparece.
        for (&v, &c) in troca.iter().zip(&cores).rev() {
            fim.cor[v as usize] = c;
        }
    }
    fim.posicoes = juntas;
    fim.triangulos
        .as_flattened_mut()
        .iter_mut()
        .for_each(|v| *v = troca[*v as usize]);
    Ok(fim)
}

/// Refaz os vértices pelo número gravado. Se os números não fecharem com as
/// posições, porque outro programa mexeu no arquivo, devolve nada.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn pelos_originais(posicoes: &[[f32; 3]], originais: &[f32]) -> Option<(Vec<[f32; 3]>, Vec<u32>)> {
    if originais.len() != posicoes.len() {
        return None;
    }
    let mut fim: Vec<Option<[f32; 3]>> = vec![None; posicoes.len()];
    let mut troca = Vec::with_capacity(posicoes.len());
    for (p, &n) in posicoes.iter().zip(originais) {
        let i = n as u32;
        if n.fract() != 0.0 || n < 0.0 || fim.get(i as usize)?.is_some_and(|q| q != *p) {
            return None;
        }
        fim[i as usize] = Some(*p);
        troca.push(i);
    }
    let usados = fim.iter().take_while(|p| p.is_some()).count();
    if fim[usados..].iter().any(Option::is_some) {
        return None;
    }
    Some((fim.into_iter().flatten().collect(), troca))
}

fn atributo_vertice<'a>(p: &Primitive<'a>) -> Option<Accessor<'a>> {
    p.attributes()
        .find(
            |(s, _)| matches!(s, Semantic::Extras(n) if n.trim_start_matches('_') == &VERTICE[1..]),
        )
        .map(|(_, a)| a)
}

/// A biblioteca confia nos tamanhos escritos no arquivo; aqui eles são conferidos.
fn conferir(p: &Primitive, blob: usize, conjunto: u32) -> Result<(), String> {
    use DataType::{F32, U8, U16, U32};
    use Dimensions::{Scalar, Vec2, Vec3, Vec4};
    let mut listas: Vec<(Option<Accessor>, &[Dimensions], &[DataType])> = vec![
        (p.get(&Semantic::Positions), &[Vec3], &[F32]),
        (
            p.get(&Semantic::TexCoords(conjunto)),
            &[Vec2],
            &[F32, U8, U16],
        ),
        (p.get(&Semantic::Colors(0)), &[Vec3, Vec4], &[F32, U8, U16]),
        (p.indices(), &[Scalar], &[U8, U16, U32]),
        (atributo_vertice(p), &[Scalar], &[F32]),
    ];
    for (a, dimensoes, tipos) in listas.drain(..).filter_map(|(a, d, t)| Some((a?, d, t))) {
        if !dimensoes.contains(&a.dimensions()) || !tipos.contains(&a.data_type()) {
            return Err("tipo de dado que não leio".into());
        }
        let (Some(v), None) = (a.view(), a.sparse()) else {
            return Err("lista de dados que não leio".into());
        };
        if v.buffer().index() != 0 || !matches!(v.buffer().source(), gltf::buffer::Source::Bin) {
            return Err("os dados estão em outro arquivo".into());
        }
        let fim = a
            .count()
            .saturating_sub(1)
            .saturating_mul(v.stride().unwrap_or(a.size()))
            .saturating_add(a.offset() + a.size());
        if fim > v.length() || v.offset().saturating_add(v.length()) > blob {
            return Err("arquivo cortado".into());
        }
    }
    Ok(())
}

/// Junta os dados binários e a lista que diz onde cada um está.
#[derive(Default)]
struct Deposito {
    dados: Vec<u8>,
    vistas: Vec<Value>,
    listas: Vec<Value>,
}

impl Deposito {
    fn vista(&mut self, bytes: &[u8], alvo: Option<u32>) -> usize {
        let inicio = self.dados.len();
        self.dados.extend(bytes);
        self.dados.resize(self.dados.len().next_multiple_of(4), 0);
        let mut v = json!({"buffer": 0, "byteOffset": inicio, "byteLength": bytes.len()});
        if let Some(a) = alvo {
            v["target"] = a.into();
        }
        self.vistas.push(v);
        self.vistas.len() - 1
    }

    /// `tipo`: 5123 é u16, 5125 é u32 e 5126 é f32.
    fn lista(&mut self, bytes: &[u8], alvo: u32, tipo: u32, forma: &str, n: usize) -> usize {
        let vista = self.vista(bytes, Some(alvo));
        self.listas
            .push(json!({"bufferView": vista, "componentType": tipo, "type": forma, "count": n}));
        self.listas.len() - 1
    }
}

const DE_VERTICE: u32 = 34962;
const DE_INDICE: u32 = 34963;

#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn gravar_malha(cena: &Cena, m: &Malha, d: &mut Deposito) -> Vec<Value> {
    let mut partes = Vec::new();
    for (material, faces) in por_material(m) {
        let s = separar(m, &faces);
        let n = s.vertices.len();
        let mut atributos = json!({});

        let p: Vec<[f32; 3]> = s
            .vertices
            .iter()
            .map(|&v| de_z_para_y(m.posicoes[v as usize]))
            .collect();
        let (mut menor, mut maior) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for p in &p {
            for i in 0..3 {
                menor[i] = menor[i].min(p[i]);
                maior[i] = maior[i].max(p[i]);
            }
        }
        let a = d.lista(bytemuck::cast_slice(&p), DE_VERTICE, 5126, "VEC3", n);
        d.listas[a]["min"] = json!(menor);
        d.listas[a]["max"] = json!(maior);
        atributos["POSITION"] = a.into();
        if !m.uv.is_empty() {
            let uv: Vec<[f32; 2]> = s.uv.iter().map(|[u, v]| [*u, 1.0 - v]).collect();
            atributos["TEXCOORD_0"] = d
                .lista(bytemuck::cast_slice(&uv), DE_VERTICE, 5126, "VEC2", n)
                .into();
        }
        if !m.cor.is_empty() {
            let c: Vec<[u16; 4]> = s
                .vertices
                .iter()
                .map(|&v| {
                    let [r, g, b, a] = m.cor[v as usize].map(|c| f64::from(c) / 255.0);
                    #[allow(clippy::cast_sign_loss)]
                    [para_linear(r), para_linear(g), para_linear(b), a]
                        .map(|c| (c * 65535.0).round() as u16)
                })
                .collect();
            atributos["COLOR_0"] = d
                .lista(bytemuck::cast_slice(&c), DE_VERTICE, 5123, "VEC4", n)
                .into();
        }
        if m.posicoes.len() <= MAIOR_INTEIRO {
            let v: Vec<f32> = s.vertices.iter().map(|&v| v as f32).collect();
            atributos[VERTICE] = d
                .lista(bytemuck::cast_slice(&v), DE_VERTICE, 5126, "SCALAR", n)
                .into();
        }
        let indices = bytemuck::cast_slice(&s.indices);
        let i = d.lista(indices, DE_INDICE, 5125, "SCALAR", s.indices.len() * 3);
        let mut parte = json!({"attributes": atributos, "indices": i});
        if !cena.materiais.is_empty() {
            parte["material"] = material.into();
        }
        partes.push(parte);
    }
    partes
}

pub fn gravar(cena: &Cena, w: &mut impl Write) -> io::Result<()> {
    let mut d = Deposito::default();
    let (mut malhas, mut nos) = (vec![], vec![]);
    for (i, o) in cena.objetos.iter().enumerate() {
        let k = if o.pai.is_none() {
            1.0 / MM_POR_METRO
        } else {
            1.0
        };
        let ([x, y, z], [a, b, c, r], [sx, sy, sz]) = (o.posicao, o.rotacao, o.escala);
        let mut no = json!({
            "name": o.nome,
            "translation": [x * k, z * k, -y * k],
            "rotation": [a, c, -b, r],
            "scale": [sx * k, sz * k, sy * k],
        });
        let filhos: Vec<usize> = (0..cena.objetos.len())
            .filter(|&f| cena.objetos[f].pai == Some(i))
            .collect();
        if !filhos.is_empty() {
            no["children"] = json!(filhos);
        }
        if !o.malha.triangulos.is_empty() {
            no["mesh"] = malhas.len().into();
            let partes = gravar_malha(cena, &o.malha, &mut d);
            malhas.push(json!({"name": o.nome, "primitives": partes}));
        }
        nos.push(no);
    }

    // Só vai a imagem que algum material usa.
    let mut lugar = vec![None; cena.imagens.len()];
    let mut imagens = vec![];
    let mut materiais = vec![];
    for m in &cena.materiais {
        let mut pbr = json!({"baseColorFactor": m.cor, "metallicFactor": 0, "roughnessFactor": 1});
        if let Some(i) = m.imagem {
            let img = &cena.imagens[i];
            if lugar[i].is_none() {
                let tipo = match img.tipo() {
                    Some("png") => "image/png",
                    Some(_) => "image/jpeg",
                    None => {
                        let m = format!("imagem {}: GLB só aceita PNG e JPEG", img.nome);
                        return Err(io::Error::other(m));
                    }
                };
                let vista = d.vista(&img.dados, None);
                imagens.push(json!({"name": img.nome, "bufferView": vista, "mimeType": tipo}));
                lugar[i] = Some(imagens.len() - 1);
            }
            pbr["baseColorTexture"] = json!({"index": lugar[i]});
        }
        let mut material = json!({"name": m.nome, "pbrMetallicRoughness": pbr});
        if m.cor[3] < 1.0 {
            material["alphaMode"] = "BLEND".into();
        }
        materiais.push(material);
    }

    let raizes: Vec<usize> = (0..cena.objetos.len())
        .filter(|&i| cena.objetos[i].pai.is_none())
        .collect();
    let mut raiz = json!({
        "asset": {"version": "2.0", "generator": "Mixer Model"},
        "scene": 0,
        "scenes": [{"nodes": raizes}],
        "nodes": nos,
        "buffers": [{"byteLength": d.dados.len()}],
    });
    let texturas: Vec<Value> = (0..imagens.len()).map(|i| json!({"source": i})).collect();
    for (nome, lista) in [
        ("meshes", malhas),
        ("accessors", d.listas),
        ("bufferViews", d.vistas),
        ("materials", materiais),
        ("images", imagens),
        ("textures", texturas),
    ] {
        // O formato não aceita lista vazia.
        if !lista.is_empty() {
            raiz[nome] = lista.into();
        }
    }
    let mut texto = serde_json::to_vec(&raiz)?;
    texto.resize(texto.len().next_multiple_of(4), b' ');
    let tamanho =
        |n: usize| u32::try_from(n).map_err(|_| io::Error::other("passa de 4 GB, o limite do GLB"));
    w.write_all(b"glTF")?;
    w.write_all(&2_u32.to_le_bytes())?;
    w.write_all(&tamanho(12 + 8 + texto.len() + 8 + d.dados.len())?.to_le_bytes())?;
    for (tipo, dados) in [(b"JSON", &texto), (b"BIN\0", &d.dados)] {
        w.write_all(&tamanho(dados.len())?.to_le_bytes())?;
        w.write_all(tipo)?;
        w.write_all(dados)?;
    }
    Ok(())
}
