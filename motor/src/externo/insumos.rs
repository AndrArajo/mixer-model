//! Insumos: a área escolhida num pacote que qualquer programa consegue usar, e o
//! encaixe para trazer o resultado de volta ao lugar.

use crate::{
    Arvore, Camera, Cena, Imagem, Malha, SEM_REGIAO, VISTAS, arquivos,
    conferencia::PARADO,
    defeitos::Cascas,
    desenho::{Desenhista, Pedido, Pintura},
    formula::Valores,
    grade::Grade,
    impressao::Espessura,
    mapas::gravar_mapas,
    regiao::{Regioes, Selecao},
    superficie::percentil,
    trabalho::gravar_json,
    zona::Zona,
};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{fs, path::Path};

/// Partes do pacote que dá para pedir. O recorte e o encaixe vão sempre.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Insumo {
    Recorte,
    Textura,
    Vistas,
    Mapas,
    /// O corpo de cada peça, para conta de queda e de esforço. Vale para a figura toda.
    Fisica,
    /// A fórmula da peça, com as medidas e quanto cada uma vale.
    Formula,
}

/// As partes que olham para a área escolhida.
pub const TODOS: [Insumo; 4] = [
    Insumo::Recorte,
    Insumo::Textura,
    Insumo::Vistas,
    Insumo::Mapas,
];

/// De onde o recorte saiu, para o resultado voltar sem conta de olho.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Encaixe {
    pub versao: String,
    pub peca: String,
    /// Da peça inteira: se ela mudou, o recorte não serve mais.
    digital: String,
    /// Vértice da peça para cada vértice do recorte.
    pub vertices: Vec<u32>,
    pub triangulos: Vec<u32>,
    /// Vértices do recorte ligados ao resto da peça. Estes não podem se mexer.
    pub borda: Vec<u32>,
}

fn digital(m: &Malha) -> String {
    arquivos::digital([
        bytemuck::cast_slice::<_, u8>(&m.posicoes),
        bytemuck::cast_slice(&m.triangulos),
    ])
}

/// Separa as faces que têm algum vértice marcado. O recorte sai no lugar dele.
pub fn recortar(
    cena: &Cena,
    peca: usize,
    marcados: &[bool],
    versao: &str,
) -> Result<(Malha, Encaixe), String> {
    let m = cena.malha_no_lugar(peca);
    let entra: Vec<bool> = m
        .triangulos
        .iter()
        .map(|t| t.iter().any(|&v| marcados[v as usize]))
        .collect();
    let mut numero = vec![u32::MAX; m.posicoes.len()];
    let mut e = Encaixe {
        versao: versao.into(),
        peca: cena.objetos[peca].nome.clone(),
        digital: digital(&cena.objetos[peca].malha),
        vertices: vec![],
        triangulos: (0..entra.len() as u32)
            .filter(|&f| entra[f as usize])
            .collect(),
        borda: vec![],
    };
    if e.triangulos.is_empty() {
        return Err("a área não pegou nenhum triângulo".into());
    }
    let mut r = Malha::default();
    for &f in &e.triangulos {
        let t = m.triangulos[f as usize];
        for v in t {
            if numero[v as usize] == u32::MAX {
                numero[v as usize] = e.vertices.len() as u32;
                e.vertices.push(v);
            }
        }
        r.triangulos.push(t.map(|v| numero[v as usize]));
        r.uv.extend(m.uv.get(f as usize));
    }
    let de = |v: &u32| *v as usize;
    r.posicoes = e.vertices.iter().map(|v| m.posicoes[de(v)]).collect();
    r.cor = e
        .vertices
        .iter()
        .filter_map(|v| m.cor.get(de(v)).copied())
        .collect();
    let resto = m.triangulos.iter().zip(&entra).filter(|x| !x.1);
    let mut liga = vec![false; e.vertices.len()];
    for v in resto.flat_map(|x| *x.0) {
        if let Some(l) = liga.get_mut(numero[v as usize] as usize) {
            *l = true;
        }
    }
    e.borda = (0..liga.len() as u32)
        .filter(|&v| liga[v as usize])
        .collect();
    Ok((r, e))
}

impl Encaixe {
    /// Põe o recorte mudado de volta na peça. Recusa se a borda se mexeu.
    pub fn aplicar(&self, cena: &Cena, novo: &Malha) -> Result<Cena, String> {
        novo.verificar()?;
        let i = cena.peca(&self.peca)?;
        if digital(&cena.objetos[i].malha) != self.digital {
            return Err(format!("a peça {} mudou depois do recorte", self.peca));
        }
        let mut cena = cena.clone();
        let marcados = |l: &[u32], n: usize| {
            let mut m = vec![false; n];
            l.iter().for_each(|&v| m[v as usize] = true);
            m
        };
        let posta = cena.malha_no_lugar(i);
        let volta = cena.matriz(i).inverse();
        #[allow(clippy::cast_possible_truncation)]
        let local = |p: [f32; 3]| {
            if volta == glam::DAffine3::IDENTITY {
                return p;
            }
            let p = volta.transform_point3(DVec3::from(p.map(f64::from)));
            p.to_array().map(|c| c as f32)
        };
        let longe = |p: [f32; 3], q: [f32; 3]| {
            DVec3::from(p.map(f64::from)).distance(DVec3::from(q.map(f64::from))) > PARADO
        };
        let borda = marcados(&self.borda, self.vertices.len());
        let mut numero = vec![u32::MAX; posta.posicoes.len()];
        for (n, &v) in self.vertices.iter().enumerate() {
            numero[v as usize] = n as u32;
        }
        let mesmos = self.triangulos.iter().map(|&f| {
            let t = posta.triangulos[f as usize];
            t.map(|v| numero[v as usize])
        });
        let mesma_ligacao = novo.posicoes.len() == self.vertices.len()
            && mesmos.eq(novo.triangulos.iter().copied());
        let m = &mut cena.objetos[i].malha;
        if !novo.cor.is_empty() && !m.uv.is_empty() {
            return Err("a peça tem textura: a cor precisa voltar como imagem".into());
        }
        if mesma_ligacao {
            for (n, &v) in self.vertices.iter().enumerate() {
                if novo.posicoes[n] == posta.posicoes[v as usize] {
                    continue;
                }
                if !borda[n] {
                    m.posicoes[v as usize] = local(novo.posicoes[n]);
                } else if longe(novo.posicoes[n], posta.posicoes[v as usize]) {
                    return Err("a borda do recorte se mexeu: ela precisa ficar parada".into());
                }
            }
            if !novo.cor.is_empty() {
                let texturas = crate::textura::abrir_todas(&cena)?;
                let cores = crate::textura::cores_dos_vertices(&cena, i, &texturas);
                let m = &mut cena.objetos[i].malha;
                if m.cor.is_empty() {
                    let byte = |c: [f32; 3]| c.map(|c| (c * 255.0).round() as u8);
                    let cheia = |[r, g, b]: [u8; 3]| [r, g, b, 255];
                    m.cor = cores.into_iter().map(|c| cheia(byte(c))).collect();
                }
                for (&v, c) in self.vertices.iter().zip(&novo.cor) {
                    m.cor[v as usize] = *c;
                }
            }
            return Ok(cena);
        }
        self.trocar(m, &posta, novo, &borda, &local)?;
        Ok(cena)
    }

    /// Troca os triângulos do recorte por outros, costurando na borda.
    fn trocar(
        &self,
        m: &mut Malha,
        posta: &Malha,
        novo: &Malha,
        borda: &[bool],
        local: &dyn Fn([f32; 3]) -> [f32; 3],
    ) -> Result<(), String> {
        let falta = |o: &str| Err(format!("a peça tem {o}, e a volta não trouxe"));
        if !m.uv.is_empty() && novo.uv.is_empty() {
            return falta("UV");
        }
        if !m.cor.is_empty() && novo.cor.is_empty() {
            return falta("cor");
        }
        let pontos: Vec<DVec3> = novo
            .posicoes
            .iter()
            .map(|p| DVec3::from(p.map(f64::from)))
            .collect();
        let grade = Grade::nova(&pontos, PARADO);
        let mut destino = vec![u32::MAX; pontos.len()];
        for (&v, _) in self.vertices.iter().zip(borda).filter(|x| *x.1) {
            let p = DVec3::from(posta.posicoes[v as usize].map(f64::from));
            let achado = grade.perto(p, PARADO).next();
            let n = achado.ok_or("a borda do recorte se mexeu: ela precisa ficar parada")?;
            destino[n as usize] = v;
        }
        let mut tintas: Vec<u16> = self
            .triangulos
            .iter()
            .filter_map(|&f| m.material.get(f as usize).copied())
            .collect();
        tintas.sort_unstable();
        tintas.dedup();
        if tintas.len() > 1 {
            return Err(
                "a área tem mais de um material: não sei qual dar aos triângulos novos".into(),
            );
        }
        for (n, d) in destino.iter_mut().enumerate().filter(|d| *d.1 == u32::MAX) {
            *d = m.posicoes.len() as u32;
            m.posicoes.push(local(novo.posicoes[n]));
            if !m.cor.is_empty() {
                m.cor.push(novo.cor[n]);
            }
            if !m.mascara.is_empty() {
                m.mascara.push(0.0);
            }
        }
        let mut sai = vec![false; m.triangulos.len()];
        self.triangulos.iter().for_each(|&f| sai[f as usize] = true);
        fn tirar<T>(l: &mut Vec<T>, sai: &[bool]) {
            let mut f = sai.iter();
            l.retain(|_| f.next() != Some(&true));
        }
        tirar(&mut m.triangulos, &sai);
        tirar(&mut m.uv, &sai);
        tirar(&mut m.material, &sai);
        tirar(&mut m.regiao, &sai);
        let n = novo.triangulos.len();
        let novos = novo
            .triangulos
            .iter()
            .map(|t| t.map(|v| destino[v as usize]));
        m.triangulos.extend(novos);
        if !m.uv.is_empty() {
            m.uv.extend(&novo.uv);
        }
        if let Some(&t) = tintas.first() {
            m.material.extend(std::iter::repeat_n(t, n));
        }
        if !m.regiao.is_empty() {
            m.regiao.extend(std::iter::repeat_n(SEM_REGIAO, n));
        }
        // Vértices que só o recorte antigo usava.
        let mut usado = vec![false; m.posicoes.len()];
        m.triangulos
            .iter()
            .flatten()
            .for_each(|&v| usado[v as usize] = true);
        let mut dentro = vec![false; m.posicoes.len()];
        self.vertices
            .iter()
            .for_each(|&v| dentro[v as usize] = true);
        let fica: Vec<bool> = (0..usado.len()).map(|v| usado[v] || !dentro[v]).collect();
        let mut casa = 0;
        let casas: Vec<u32> = fica
            .iter()
            .map(|&f| {
                casa += u32::from(f);
                casa.wrapping_sub(1)
            })
            .collect();
        let sobra: Vec<bool> = fica.iter().map(|f| !f).collect();
        tirar(&mut m.posicoes, &sobra);
        tirar(&mut m.cor, &sobra);
        tirar(&mut m.mascara, &sobra);
        for v in m.triangulos.as_flattened_mut() {
            *v = casas[*v as usize];
        }
        Ok(())
    }
}

/// O que empacotar.
pub struct Escolha<'a> {
    pub versao: &'a str,
    pub zona: &'a Zona,
    pub regioes: &'a Regioes,
    pub partes: &'a [Insumo],
    /// Vazio: as duas que veem a área mais de frente.
    pub vistas: &'a [&'a str],
    /// Lado das imagens, em pontos.
    pub lado: usize,
}

pub struct Pacote {
    pub encaixe: Encaixe,
    /// O conteúdo de `insumos.json`.
    pub resumo: Value,
    /// Imagem de cor da peça, em `Cena::imagens`.
    pub imagem: Option<usize>,
}

/// Escreve o pacote em `pasta`, que precisa ser nova ou estar vazia.
pub fn empacotar(cena: &Cena, e: &Escolha, pasta: &Path) -> Result<Pacote, String> {
    let erro = |a: &Path, e: std::io::Error| format!("{}: {e}", a.display());
    if fs::read_dir(pasta).is_ok_and(|mut l| l.next().is_some()) {
        return Err(format!("{}: a pasta não está vazia", pasta.display()));
    }
    // Só o que se vê: a área é escolhida olhando para a figura.
    let vista = cena.clone().no_lugar();
    let s = e.zona.marcar(&vista, e.regioes)?;
    let pegas: Vec<usize> = (0..vista.objetos.len())
        .filter(|&i| s.vertices[i].contains(&true))
        .collect();
    let &[p] = &pegas[..] else {
        let l: Vec<&str> = pegas
            .iter()
            .map(|&i| vista.objetos[i].nome.as_str())
            .collect();
        return Err(format!(
            "a área pega {} peças ({}): escolha uma só",
            l.len(),
            l.join(", ")
        ));
    };
    let original = cena.peca(&vista.objetos[p].nome)?;
    let (recorte, encaixe) = recortar(cena, original, &s.vertices[p], e.versao)?;
    fs::create_dir_all(pasta).map_err(|x| erro(pasta, x))?;
    let mut arquivos_feitos = vec!["recorte.ply".to_owned(), "encaixe.json".into()];
    arquivos::gravar(
        &Cena::de("recorte", recorte.clone()),
        &pasta.join("recorte.ply"),
    )?;
    gravar_json(&pasta.join("encaixe.json"), &encaixe)?;

    let tinta = cena.objetos[original]
        .malha
        .material
        .get(encaixe.triangulos[0] as usize);
    let tinta = cena.materiais.get(usize::from(tinta.copied().unwrap_or(0)));
    let imagem = tinta
        .and_then(|t| t.imagem)
        .filter(|_| !recorte.uv.is_empty());
    if let Some(i) = imagem.filter(|_| e.partes.contains(&Insumo::Textura)) {
        let img: &Imagem = &cena.imagens[i];
        let nome = format!("textura.{}", img.tipo().unwrap_or("bin"));
        fs::write(pasta.join(&nome), &img.dados).map_err(|x| erro(pasta, x))?;
        arquivos_feitos.push(nome);
    }
    let cameras = cameras(&vista, &s, p, e)?;
    if e.partes.contains(&Insumo::Vistas) {
        let pedido = Pedido {
            pintura: if imagem.is_some() {
                Pintura::Textura
            } else {
                Pintura::Cinza
            },
            grade: false,
            ..Pedido::default()
        };
        let d = Desenhista::novo(&vista, &pedido)?;
        for c in &cameras {
            let nome = format!("{}.png", c.vista);
            d.desenhar(c, &pedido, "")?.gravar(&pasta.join(&nome))?;
            arquivos_feitos.push(nome);
        }
    }
    if e.partes.contains(&Insumo::Mapas) {
        let area = [("area".to_owned(), s.vertices.clone())];
        for c in &cameras {
            for a in gravar_mapas(&vista, c, &area, pasta)? {
                let nome = a.file_name().unwrap_or_default();
                arquivos_feitos.push(nome.to_string_lossy().into_owned());
            }
        }
    }
    if e.partes.contains(&Insumo::Formula) {
        gravar_json(&pasta.join("formula.json"), &formula_da(cena, original)?)?;
        arquivos_feitos.push("formula.json".into());
    }
    let t = s.tamanho;
    let resumo = json!({
        "unidade": "mm, Z para cima, figura olhando para -Y",
        "versao": e.versao,
        "peca": encaixe.peca,
        "area": t,
        "medidas": medir(&vista.objetos[p].malha, &s.vertices[p]),
        "cameras": cameras,
        "arquivos": arquivos_feitos,
        "volta": "devolva o recorte.ply mudado; os vértices de `borda`, em encaixe.json, não podem se mexer",
    });
    gravar_json(&pasta.join("insumos.json"), &resumo)?;
    Ok(Pacote {
        encaixe,
        resumo,
        imagem,
    })
}

/// A fórmula de uma peça e o que cada medida dela vale agora, em mm.
fn formula_da(cena: &Cena, i: usize) -> Result<Value, String> {
    let o = &cena.objetos[i];
    let f = o.formula.as_ref();
    let f = f.ok_or_else(|| format!("{} é malha: não tem fórmula para entregar", o.nome))?;
    let v = Valores::novos(f)?;
    Ok(json!({
        "peca": o.nome,
        "formula": f,
        "valores": v.medidas,
        "folgas": v.folgas(),
        "casca_esculpida": o.casca.is_some(),
        "volta": "devolva a fórmula inteira mudada, no campo `formula` da resposta",
    }))
}

/// Parede e tamanho de aresta dentro da área.
fn medir(m: &Malha, marcados: &[bool]) -> Value {
    let arvore = Arvore::nova(m);
    let cascas = Cascas::nova(&arvore);
    let e = Espessura::nova(&arvore, &cascas);
    let dentro = (0..marcados.len() as u32).filter(|&v| marcados[v as usize]);
    let mut parede: Vec<f64> = dentro.filter_map(|v| e.no_vertice(v)).collect();
    let faces = m.triangulos.iter().enumerate();
    let faces = faces.filter(|(_, t)| t.iter().all(|&v| marcados[v as usize]));
    let mut arestas: Vec<f64> = faces
        .flat_map(|(f, _)| {
            let [a, b, c] = m.cantos(f).map(DVec3::from);
            [a.distance(b), b.distance(c), c.distance(a)]
        })
        .collect();
    json!({
        "parede_minima_mm": percentil(&mut parede, 0.0),
        "parede_mediana_mm": percentil(&mut parede, 50.0),
        "aresta_mediana_mm": percentil(&mut arestas, 50.0),
    })
}

fn cameras(vista: &Cena, s: &Selecao, peca: usize, e: &Escolha) -> Result<Vec<Camera>, String> {
    let (a, b) = (DVec3::from(s.tamanho.minimo), DVec3::from(s.tamanho.maximo));
    let raio = ((b - a).length() / 2.0 * 1.1).max(0.5);
    let nomes: Vec<&str> = if e.vistas.is_empty() {
        let m = &vista.objetos[peca].malha;
        let n: DVec3 = (0..m.triangulos.len())
            .filter(|&f| {
                m.triangulos[f]
                    .iter()
                    .all(|&v| s.vertices[peca][v as usize])
            })
            .map(|f| {
                let [a, b, c] = m.cantos(f).map(DVec3::from);
                (b - a).cross(c - a)
            })
            .sum();
        let mut l: Vec<(f64, &str)> = VISTAS
            .iter()
            .filter_map(|v| {
                let c = Camera::da_vista(v.0, DVec3::ZERO).ok()?;
                Some((DVec3::from(c.frente).dot(n), v.0))
            })
            .collect();
        l.sort_by(|a, b| a.0.total_cmp(&b.0));
        l.iter().take(2).map(|v| v.1).collect()
    } else {
        e.vistas.to_vec()
    };
    let nova = |n: &str| {
        let mut c = Camera::da_vista(n, (a + b) / 2.0)?;
        (c.largura, c.altura) = (e.lado, e.lado);
        c.mm_por_ponto = 2.0 * raio / e.lado as f64;
        Ok(c)
    };
    nomes.into_iter().map(nova).collect()
}
