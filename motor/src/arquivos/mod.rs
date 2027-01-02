//! Leitura e gravação. O formato é escolhido pela extensão do arquivo.

pub mod caso;
mod glb;
mod mixer;
pub mod npz;
mod obj;
mod ply;
mod stl;
pub mod tmf;

pub use mixer::digital;

use crate::{Cena, Malha};
use std::{
    fs::{self, File},
    io::{self, BufWriter, Write},
    path::Path,
};

/// Eixo que aponta para cima dentro do arquivo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cima {
    Y,
    Z,
}

#[derive(Debug)]
pub struct Leitura {
    pub cena: Cena,
    /// O que o arquivo tinha e não entrou.
    pub avisos: Vec<String>,
}

/// Lê `.mixer`, `.stl`, `.obj`, `.glb` ou `.ply`, ou a pasta de uma versão
/// feita pelo conversor.
///
/// STL, OBJ e PLY não dizem qual eixo é o de cima. Sem `cima`, vale o costume:
/// Y no OBJ e Z nos outros dois.
pub fn ler(caminho: &Path, cima: Option<Cima>) -> Result<Leitura, String> {
    let l = ler_ou_vazia(caminho, cima)?;
    if l.cena.triangulos() == 0 {
        let porque = if l.cena.objetos.is_empty() && extensao(caminho) == "mixer" {
            SEM_PECA
        } else {
            "não tem nenhum triângulo"
        };
        return Err(format!("{}: {porque}", caminho.display()));
    }
    Ok(l)
}

/// O que dizer quando um comando precisa de peça e o trabalho não tem nenhuma.
pub const SEM_PECA: &str = "o trabalho ainda não tem peça. Faça a primeira com o pedido \
                            `construir peca=base forma=cilindro diametro=60 altura=4`";

/// Como [`ler`], aceitando a figura sem peça de um trabalho que começou do zero.
pub fn ler_ou_vazia(caminho: &Path, cima: Option<Cima>) -> Result<Leitura, String> {
    let erro = |e: String| format!("{}: {e}", caminho.display());
    if caminho.is_dir() {
        let cena = caso::abrir_versao(caminho)?;
        return Ok(Leitura {
            cena,
            avisos: vec![],
        });
    }
    let extensao = extensao(caminho);
    let costume = match extensao.as_str() {
        "obj" => Some(Cima::Y),
        "stl" | "ply" => Some(Cima::Z),
        "mixer" | "glb" => None,
        _ => return Err(erro("só leio .mixer, .stl, .obj, .glb e .ply".into())),
    };
    if cima.is_some() && costume.is_none() {
        return Err(erro("este formato já diz qual eixo é o de cima".into()));
    }
    let dados = fs::read(caminho).map_err(|e| erro(e.to_string()))?;
    let nome = caminho
        .file_stem()
        .map_or_else(|| "objeto".into(), |n| n.to_string_lossy().into_owned());
    let mut avisos = Vec::new();
    let mut cena = match extensao.as_str() {
        "obj" => obj::ler(&dados, caminho, &nome, &mut avisos),
        "stl" => stl::ler(&dados).map(|m| Cena::de(nome, m)),
        "ply" => ply::ler(&dados).map(|m| Cena::de(nome, m)),
        "glb" => glb::ler(&dados, &mut avisos),
        _ => mixer::ler(&dados, caminho.parent().unwrap_or(Path::new(""))),
    }
    .map_err(erro)?;
    if cima.or(costume) == Some(Cima::Y) {
        for p in cena.objetos.iter_mut().flat_map(|o| &mut o.malha.posicoes) {
            *p = de_y_para_z(*p);
        }
    }
    cena.verificar().map_err(erro)?;
    Ok(Leitura { cena, avisos })
}

/// Grava `.3mf` com o que o perfil manda ir junto.
pub fn gravar_3mf(cena: &Cena, caminho: &Path, x: &tmf::Extras) -> Result<(), String> {
    let erro = |e: String| format!("{}: {e}", caminho.display());
    cena.verificar().map_err(erro)?;
    if cena.tem_real() {
        return gravar_3mf(&cena.sem_reais(), caminho, x);
    }
    let pronta = crate::operacoes::com_modificadores(cena).map_err(erro)?;
    salvar(caminho, |w| tmf::gravar(&pronta, w, x))
}

/// Grava `.mixer`, `.stl`, `.obj`, `.glb`, `.ply` ou `.3mf` e devolve a lista
/// do que o formato não guarda. Nunca escreve por cima de um arquivo.
pub fn gravar(cena: &Cena, caminho: &Path) -> Result<Vec<String>, String> {
    let erro = |e: String| format!("{}: {e}", caminho.display());
    cena.verificar().map_err(erro)?;
    let extensao = extensao(caminho);
    // O que cada formato guarda, além da forma.
    let guarda: &[Dado] = match extensao.as_str() {
        "mixer" => return salvar(caminho, |w| mixer::gravar(cena, w)).map(|()| vec![]),
        // Os outros são para imprimir ou mostrar, e o objeto real não se imprime.
        _ if cena.tem_real() => return gravar(&cena.sem_reais(), caminho),
        // Os outros formatos não têm pilha: o que está ligado sai já feito.
        _ if cena.objetos.iter().any(crate::Objeto::tem_modificador) => {
            let pronta = crate::operacoes::com_modificadores(cena).map_err(erro)?;
            return gravar(&pronta, caminho);
        }
        "stl" => &[],
        "ply" => &[Dado::Uv, Dado::CorDeVertice, Dado::Mascara],
        "obj" => &[
            Dado::Uv,
            Dado::Material,
            Dado::Imagem,
            Dado::Regiao,
            Dado::Pecas,
        ],
        "glb" => &[
            Dado::Uv,
            Dado::Material,
            Dado::Imagem,
            Dado::CorDeVertice,
            Dado::Pecas,
            Dado::Pais,
        ],
        "3mf" => &[Dado::Material, Dado::Pecas],
        _ => {
            return Err(erro(
                "só gravo .mixer, .stl, .obj, .glb, .ply e .3mf".into(),
            ));
        }
    };
    match extensao.as_str() {
        "stl" => salvar(caminho, |w| stl::gravar(cena, w)),
        "ply" => salvar(caminho, |w| ply::gravar(cena, w)),
        "glb" => salvar(caminho, |w| glb::gravar(cena, w)),
        "3mf" => salvar(caminho, |w| tmf::gravar(cena, w, &tmf::Extras::default())),
        _ => obj::gravar(cena, caminho),
    }?;
    Ok(perdas(cena, guarda))
}

/// Grava um `.mixer` só com o que mudou de `base`, que é o arquivo de `cena_base` e
/// fica na mesma pasta. Quem abrir depois precisa dos dois.
pub fn gravar_sobre(
    cena: &Cena,
    caminho: &Path,
    base: &Path,
    cena_base: &Cena,
) -> Result<(), String> {
    let erro = |e: String| format!("{}: {e}", caminho.display());
    cena.verificar().map_err(erro)?;
    if base.parent() != caminho.parent() || extensao(caminho) != "mixer" {
        return Err(erro("precisa ser .mixer e ficar na pasta da base".into()));
    }
    let dados = fs::read(base).map_err(|e| format!("{}: {e}", base.display()))?;
    let nome = base.file_name().unwrap_or_default().to_string_lossy();
    salvar(caminho, |w| {
        mixer::gravar_sobre(cena, (&nome, &dados, cena_base), w)
    })
}

/// Nome da base de um `.mixer` e quantos arquivos ele precisa além dele. `None` se
/// ele se abre sozinho.
pub fn base_de(caminho: &Path) -> Result<Option<(String, u32)>, String> {
    let erro = |e: String| format!("{}: {e}", caminho.display());
    let dados = fs::read(caminho).map_err(|e| erro(e.to_string()))?;
    let base = mixer::base(&dados).map_err(erro)?;
    Ok(base.map(|b| (b.arquivo, b.fila)))
}

#[derive(PartialEq, Eq)]
enum Dado {
    Uv,
    Material,
    Imagem,
    CorDeVertice,
    Mascara,
    Regiao,
    Pecas,
    Pais,
    Estado,
}

fn perdas(cena: &Cena, guarda: &[Dado]) -> Vec<String> {
    let alguma = |f: fn(&Malha) -> bool| cena.objetos.iter().any(|o| f(&o.malha));
    [
        (Dado::Uv, alguma(|m| !m.uv.is_empty()), "UV"),
        (Dado::Material, !cena.materiais.is_empty(), "material"),
        (Dado::Imagem, !cena.imagens.is_empty(), "imagem"),
        (
            Dado::CorDeVertice,
            alguma(|m| !m.cor.is_empty()),
            "cor de vértice",
        ),
        (Dado::Mascara, alguma(|m| !m.mascara.is_empty()), "máscara"),
        (Dado::Regiao, alguma(|m| !m.regioes.is_empty()), "regiões"),
        (Dado::Pecas, cena.objetos.len() > 1, "separação das peças"),
        (
            Dado::Pais,
            cena.objetos.iter().any(|o| o.pai.is_some()),
            "ligação entre pais e filhos",
        ),
        (
            Dado::Estado,
            cena.objetos
                .iter()
                .any(|o| o.grupo.is_some() || !o.visivel || o.travado),
            "grupo, visível e travado",
        ),
    ]
    .into_iter()
    .filter(|(dado, tem, _)| *tem && !guarda.contains(dado))
    .map(|(_, _, nome)| nome.to_owned())
    .collect()
}

fn extensao(caminho: &Path) -> String {
    caminho
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// Grava num arquivo ao lado e só troca o nome no fim. Se a luz cair no meio,
/// não sobra arquivo pela metade com o nome certo.
fn salvar(
    caminho: &Path,
    escrever: impl FnOnce(&mut BufWriter<File>) -> io::Result<()>,
) -> Result<(), String> {
    let parcial = caminho.with_added_extension("parcial");
    let fazer = || {
        if caminho.exists() {
            return Err(io::Error::other("já existe; escolha outro nome"));
        }
        let mut w = BufWriter::with_capacity(1 << 20, File::create(&parcial)?);
        escrever(&mut w)?;
        w.flush()?;
        w.get_ref().sync_all()?;
        fs::rename(&parcial, caminho)
    };
    fazer().map_err(|e| {
        let _ = fs::remove_file(&parcial);
        format!("{}: {e}", caminho.display())
    })
}

fn de_y_para_z([x, y, z]: [f32; 3]) -> [f32; 3] {
    // Subtrair de zero, em vez de trocar o sinal, evita criar -0.
    [x, 0.0 - z, y]
}

fn de_z_para_y([x, y, z]: [f32; 3]) -> [f32; 3] {
    [x, z, 0.0 - y]
}

/// Todas as peças numa malha só, cada uma no seu lugar. Para STL e PLY.
fn tudo_junto(cena: &Cena) -> Malha {
    let partes: Vec<Malha> = (0..cena.objetos.len())
        .map(|i| cena.malha_no_lugar(i))
        .collect();
    let (uv, cor, mascara) = (
        partes.iter().any(|m| !m.uv.is_empty()),
        partes.iter().any(|m| !m.cor.is_empty()),
        partes.iter().any(|m| !m.mascara.is_empty()),
    );
    let mut fim = Malha::default();
    for m in partes {
        #[allow(clippy::cast_possible_truncation)]
        let base = fim.posicoes.len() as u32;
        let (nv, nt) = (m.posicoes.len(), m.triangulos.len());
        // Peça sem o dado recebe o valor neutro, para as listas não desandarem.
        if uv {
            fim.uv.extend(ou_neutro(m.uv, [[0.0; 2]; 3], nt));
        }
        if cor {
            fim.cor.extend(ou_neutro(m.cor, [255; 4], nv));
        }
        if mascara {
            fim.mascara.extend(ou_neutro(m.mascara, 0.0, nv));
        }
        fim.posicoes.extend(m.posicoes);
        fim.triangulos
            .extend(m.triangulos.into_iter().map(|t| t.map(|v| v + base)));
    }
    fim
}

fn ou_neutro<T: Clone>(lista: Vec<T>, neutro: T, n: usize) -> Vec<T> {
    if lista.is_empty() {
        vec![neutro; n]
    } else {
        lista
    }
}

/// Vértices repetidos só onde o UV muda. GLB pede um UV por vértice.
struct Separada {
    /// Vértice da malha original.
    vertices: Vec<u32>,
    uv: Vec<[f32; 2]>,
    indices: Vec<[u32; 3]>,
}

#[allow(clippy::cast_possible_truncation)]
fn separar(m: &Malha, faces: &[u32]) -> Separada {
    const NADA: u32 = u32::MAX;
    let mut primeiro = vec![NADA; m.posicoes.len()];
    let mut proximo: Vec<u32> = Vec::new();
    let mut s = Separada {
        vertices: vec![],
        uv: vec![],
        indices: Vec::with_capacity(faces.len()),
    };
    for &f in faces {
        let f = f as usize;
        s.indices.push([0, 1, 2].map(|k| {
            let v = m.triangulos[f][k];
            let uv = m.uv.get(f).map_or([0.0; 2], |t| t[k]);
            let mut i = primeiro[v as usize];
            while i != NADA && s.uv[i as usize] != uv {
                i = proximo[i as usize];
            }
            if i == NADA {
                i = s.vertices.len() as u32;
                s.vertices.push(v);
                s.uv.push(uv);
                proximo.push(primeiro[v as usize]);
                primeiro[v as usize] = i;
            }
            i
        }));
    }
    s
}

/// Triângulos de cada material, na ordem da malha.
#[allow(clippy::cast_possible_truncation)]
fn por_material(m: &Malha) -> Vec<(u16, Vec<u32>)> {
    let todas = 0..m.triangulos.len() as u32;
    if m.material.is_empty() {
        return vec![(0, todas.collect())];
    }
    let mut grupos = std::collections::BTreeMap::<u16, Vec<u32>>::new();
    for f in todas {
        grupos.entry(m.material[f as usize]).or_default().push(f);
    }
    grupos.into_iter().collect()
}

/// Cor de tela (sRGB) para cor de conta (linear), de 0 a 1.
fn para_linear(c: f64) -> f64 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn para_srgb(c: f64) -> f64 {
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// De 0 a 1 para um byte, sem estourar.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn byte(c: f64) -> u8 {
    (c * 255.0).round() as u8
}
