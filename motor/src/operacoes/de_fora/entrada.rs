//! O que vem calculado de fora: posições novas, malha nova, casca nova, a escultura
//! feita no Blender e peça de outro arquivo.

use crate::operacoes::{arrumar::remendar, registro::operacao};
use crate::{
    Arvore, Cena, Malha, Objeto,
    arquivos::{self, npz::Tabelas},
    contrato::{Dado, Operacao},
    grade::Grade,
    obra::{Obra, lados, par},
    pintura::repintar,
    zona::Zona,
};
use glam::DVec3;
use rayon::prelude::*;
use schemars::JsonSchema;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

pub(in crate::operacoes) fn uma(alvo: &[usize]) -> Result<usize, String> {
    match alvo {
        &[i] => Ok(i),
        _ => Err("isto vale para uma peça só: diga qual em objeto".into()),
    }
}

/// Em que vértice de agora cada ponto de antes está. Sem os pontos de antes, valem os
/// números do arquivo.
fn quem_e(o: &Obra, t: &Tabelas, v0: Option<&[DVec3]>) -> Result<Vec<u32>, String> {
    let idx = t.uma(&["idx"])?.indices(usize::MAX)?;
    let n = o.p.len();
    let Some(v0) = v0 else {
        return t.uma(&["idx"])?.indices(n);
    };
    if v0.len() != idx.len() {
        return Err(format!(
            "o arquivo tem {} vértices e {} posições",
            idx.len(),
            v0.len()
        ));
    }
    const EM_CIMA: f64 = 0.002;
    let certo = |(&i, p): (&u32, &DVec3)| {
        o.p.get(i as usize)
            .is_some_and(|q| q.distance(*p) <= EM_CIMA)
    };
    if idx.iter().zip(v0).all(certo) {
        return Ok(idx);
    }
    // A malha foi renumerada: o lugar de antes diz quem é quem.
    let g = Grade::nova(&o.p, EM_CIMA);
    let l = v0.iter().map(|&p| {
        let l = g.perto(p, EM_CIMA);
        l.min_by(|&a, &b| {
            let d = |v: u32| o.p[v as usize].distance_squared(p);
            d(a).total_cmp(&d(b)).then(a.cmp(&b))
        })
    });
    let l: Vec<Option<u32>> = l.collect();
    let faltam = l.iter().filter(|v| v.is_none()).count();
    if faltam > 0 {
        return Err(format!(
            "{faltam} de {} vértices do arquivo não estão nesta malha: ele é de outra versão",
            l.len()
        ));
    }
    Ok(l.into_iter().flatten().collect())
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AplicarPosicoes {
    /// `.npz` com `idx` (vértices) e `v` (lugar novo). Com `v0`, o lugar de antes, só anda
    /// quem mudou, e a malha pode ter sido renumerada.
    pub arquivo: String,
}

operacao! {
    AplicarPosicoes: "aplicar_posicoes",
    "leva os vértices para o lugar calculado fora do motor",
    ["posições", "npz", "calculado fora", "importar mudança"],
    altera [Dado::Forma], exige [], ate 50.0;

    fn folga(&self) -> f64 {
        50.0
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let i = uma(alvo)?;
        let t = Tabelas::ler(Path::new(&self.arquivo))?;
        let v = t.pontos(&["v"])?;
        let v0 = t.tem("v0").then(|| t.pontos(&["v0"])).transpose()?;
        let mut o = Obra::abrir(cena, i);
        let quem = quem_e(&o, &t, v0.as_deref())?;
        if quem.len() != v.len() {
            return Err(format!("o arquivo tem {} vértices e {} posições", quem.len(), v.len()));
        }
        for (k, (&q, p)) in quem.iter().zip(&v).enumerate() {
            if v0.as_ref().is_none_or(|v0| v0[k].distance(*p) > 1e-5) {
                o.p[q as usize] = *p;
            }
        }
        o.fechar(cena, i);
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoverVerticesNpz {
    /// `.npz` com `idx` (vértices), `co` (lugar novo) e `nverts` (quantos a malha tem).
    pub arquivo: String,
}

operacao! {
    MoverVerticesNpz: "mover_vertices_npz",
    "leva os vértices para o lugar do arquivo, se a malha for a mesma",
    ["mover vértices", "npz", "ajuste à mão"],
    altera [Dado::Forma], exige [], ate 50.0;

    fn folga(&self) -> f64 {
        50.0
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let i = uma(alvo)?;
        let t = Tabelas::ler(Path::new(&self.arquivo))?;
        let mut o = Obra::abrir(cena, i);
        let n = t.uma(&["nverts"])?.numeros.first().copied().unwrap_or(0.0);
        if n != o.p.len() as f64 {
            return Err(format!(
                "o arquivo é de uma malha com {n} vértices, e esta tem {}",
                o.p.len()
            ));
        }
        let (idx, co) = (t.uma(&["idx"])?.indices(o.p.len())?, t.pontos(&["co"])?);
        if idx.len() != co.len() {
            return Err(format!("o arquivo tem {} vértices e {} posições", idx.len(), co.len()));
        }
        idx.iter().zip(co).for_each(|(&v, p)| o.p[v as usize] = p);
        o.fechar(cena, i);
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TransferirPosicoesEscala {
    /// `.npz` com `idx`, `v0` (antes) e `v` (depois), feito na peça em outro tamanho.
    pub arquivo: String,
    /// O ponto que ficou parado quando a peça mudou de tamanho.
    pub pivo: [f64; 3],
    /// Quanto a peça pode diferir da de antes, fora o tamanho.
    #[serde(default = "resto")]
    #[schemars(range(min = 0.0001, max = 5.0))]
    pub resid_max_mm: f64,
}

fn resto() -> f64 {
    0.05
}

operacao! {
    TransferirPosicoesEscala: "transferir_posicoes_escala",
    "traz para esta peça uma mudança feita nela em outro tamanho",
    ["transferir", "outra escala", "outro tamanho", "npz"],
    altera [Dado::Forma], exige [], ate 50.0;

    fn folga(&self) -> f64 {
        50.0
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let i = uma(alvo)?;
        let t = Tabelas::ler(Path::new(&self.arquivo))?;
        let mut o = Obra::abrir(cena, i);
        let idx = t.uma(&["idx"])?.indices(o.p.len())?;
        let (v, v0) = (t.pontos(&["v"])?, t.pontos(&["v0"])?);
        if idx.len() != v.len() || idx.len() != v0.len() || idx.is_empty() {
            return Err("idx, v e v0 precisam ter o mesmo tamanho".into());
        }
        let c = DVec3::from(self.pivo);
        // A escala que melhor leva a peça de antes até a de agora.
        let (mut a, mut b) = (0.0, 0.0);
        for (&k, p) in idx.iter().zip(&v0) {
            a += (o.p[k as usize] - c).dot(*p - c);
            b += (*p - c).length_squared();
        }
        let s = a / b.max(1e-12);
        let resto = idx.iter().zip(&v0).map(|(&k, p)| (c + (*p - c) * s).distance(o.p[k as usize]));
        let resto = resto.fold(0.0, f64::max);
        if s <= 0.0 || resto > self.resid_max_mm {
            return Err(format!(
                "a peça não é a mesma em outro tamanho: sobra até {resto:.3} mm (limite {}). \
                 Confira o pivo",
                self.resid_max_mm
            ));
        }
        for ((&k, p), p0) in idx.iter().zip(&v).zip(&v0) {
            o.p[k as usize] += (*p - *p0) * s;
        }
        o.fechar(cena, i);
        Ok(())
    }
}

/// Faces de um arquivo, com os vértices que existem.
pub(in crate::operacoes) fn faces(
    t: &Tabelas,
    chaves: &[&str],
    vertices: usize,
) -> Result<Vec<[u32; 3]>, String> {
    let f = t.uma(chaves)?;
    if f.forma.last() != Some(&3) {
        return Err(format!(
            "{} precisa ter triângulos, três por linha",
            chaves[0]
        ));
    }
    Ok(f.indices(vertices)?.as_chunks::<3>().0.to_vec())
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SubstituirMalhaNpz {
    /// `.npz` com `V` (pontos) e `F` (triângulos).
    pub arquivo: String,
}

operacao! {
    SubstituirMalhaNpz: "substituir_malha_npz",
    "troca a malha da peça por outra calculada fora; a pintura vem da de antes",
    ["substituir malha", "trocar malha", "npz", "malha nova"],
    altera [Dado::Forma, Dado::Triangulos, Dado::Cor], exige [], ate 50.0;

    fn folga(&self) -> f64 {
        50.0
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let i = uma(alvo)?;
        let t = Tabelas::ler(Path::new(&self.arquivo))?;
        let p = t.pontos(&["V", "v"])?;
        let f = faces(&t, &["F", "f"], p.len())?;
        if f.is_empty() {
            return Err("a malha nova não tem triângulos".into());
        }
        let antes = Obra::abrir(cena, i);
        let mut o = Obra::de(&Malha {
            posicoes: p.iter().map(|p| crate::obra::em_f32(*p)).collect(),
            triangulos: f,
            ..Malha::default()
        });
        o.mexida();
        let (v, f): (Vec<_>, Vec<_>) = ((0..o.p.len() as u32).collect(), (0..o.t.len() as u32).collect());
        repintar(&mut o, &antes, &v, &f);
        o.fechar(cena, i);
        Ok(())
    }
}

/// Apaga a face mais perto de cada ponto. Devolve quantas.
fn apagar_nos_pontos(o: &mut Obra, pontos: &[DVec3], longe: f64) -> usize {
    let m = o.malha();
    let a = Arvore::nova(&m);
    let l = pontos
        .par_iter()
        .filter_map(|&p| a.mais_perto(p, longe))
        .map(|b| b.face);
    let l: BTreeSet<u32> = l.collect();
    l.iter().for_each(|&f| o.matar(f));
    l.len()
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InserirCascaNpz {
    /// `.npz` com `v` (pontos) e `f` (triângulos) da casca nova.
    pub arquivo: String,
    /// Nome de uma tabela do mesmo arquivo: antes, sai a face mais perto de cada ponto dela.
    pub apagar_pontos: Option<String>,
    /// Até quantos mm do ponto a face a apagar pode estar.
    #[serde(default = "tres_centesimos")]
    #[schemars(range(min = 0.0001, max = 5.0))]
    pub dist_max_mm: f64,
}

fn tres_centesimos() -> f64 {
    0.03
}

operacao! {
    InserirCascaNpz: "inserir_casca_npz",
    "junta à peça uma casca calculada fora, com a pintura de quem está perto",
    ["inserir casca", "peça calculada", "npz", "remendo"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 50.0;

    fn folga(&self) -> f64 {
        50.0
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let i = uma(alvo)?;
        let t = Tabelas::ler(Path::new(&self.arquivo))?;
        let p = t.pontos(&["v", "V"])?;
        let f = faces(&t, &["f", "F"], p.len())?;
        let mut o = Obra::abrir(cena, i);
        let antes = o.clone();
        if let Some(chave) = &self.apagar_pontos {
            let l = t.pontos(&[chave])?;
            if apagar_nos_pontos(&mut o, &l, self.dist_max_mm) == 0 {
                return Err(format!(
                    "nenhuma face a até {} mm dos pontos de {chave}",
                    self.dist_max_mm
                ));
            }
        }
        let casca = Obra::de(&Malha {
            posicoes: p.iter().map(|p| crate::obra::em_f32(*p)).collect(),
            triangulos: f,
            ..Malha::default()
        });
        let (v, f) = (o.p.len() as u32, o.t.len() as u32);
        o.juntar(&casca);
        let (v, f): (Vec<_>, Vec<_>) = ((v..o.p.len() as u32).collect(), (f..o.t.len() as u32).collect());
        repintar(&mut o, &antes, &v, &f);
        o.fechar(cena, i);
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ApagarFacesPontos {
    /// `.npy` com um ponto por linha.
    pub arquivo: String,
    /// Até quantos mm do ponto a face pode estar.
    #[serde(default = "dois_centesimos")]
    #[schemars(range(min = 0.0001, max = 5.0))]
    pub dist_max_mm: f64,
    /// Tampar os furos que isso abrir, até tantos mm de contorno. Com 0, ficam abertos.
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 1000.0))]
    pub preencher_max_mm: f64,
}

fn dois_centesimos() -> f64 {
    0.02
}

operacao! {
    ApagarFacesPontos: "apagar_faces_pontos",
    "apaga a face que passa por cada ponto do arquivo",
    ["apagar faces", "pontos", "npy", "tirar triângulos"],
    altera [Dado::Forma, Dado::Triangulos, Dado::Abertura], exige [], ate 50.0;

    fn folga(&self) -> f64 {
        self.preencher_max_mm.min(50.0)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let i = uma(alvo)?;
        let t = Tabelas::ler(Path::new(&self.arquivo))?;
        let pontos = t.pontos(&["", "pontos"])?;
        let mut o = Obra::abrir(cena, i);
        let furos = |o: &Obra| -> BTreeSet<[u32; 2]> {
            let l = o.furos().into_iter();
            l.flat_map(|l| {
                let n = l.len();
                (0..n).map(move |k| par(l[k], l[(k + 1) % n]))
            })
            .collect()
        };
        let antes = furos(&o);
        if apagar_nos_pontos(&mut o, &pontos, self.dist_max_mm) == 0 {
            return Err(format!("nenhuma face a até {} mm dos pontos", self.dist_max_mm));
        }
        if o.mortas.iter().all(|m| *m) {
            return Err("isso apagaria a peça inteira".into());
        }
        for l in o.furos() {
            let n = l.len();
            let novo = (0..n).any(|k| !antes.contains(&par(l[k], l[(k + 1) % n])));
            let volta = (0..n).map(|k| o.p[l[k] as usize].distance(o.p[l[(k + 1) % n] as usize]));
            if novo && volta.sum::<f64>() <= self.preencher_max_mm {
                remendar(&mut o, &l, 0.0, 0);
            }
        }
        o.fechar(cena, i);
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AplicarEscultura {
    /// O arquivo com a escultura: `.mixer`, `.glb`, `.obj` ou `.ply`. Um `.blend` passa
    /// antes por `./dev converter`.
    pub arquivo: String,
    /// Nome da peça lá. Sem ele, o desta.
    pub peca_do_arquivo: Option<String>,
    /// Até quantos mm a figura toda pode ter mudado antes de se desconfiar do arquivo.
    #[serde(default = "meio")]
    #[schemars(range(min = 0.001, max = 50.0))]
    pub residuo_max_mm: f64,
}

fn meio() -> f64 {
    0.5
}

operacao! {
    AplicarEscultura: "aplicar_escultura",
    "traz de volta a escultura feita à mão sobre esta mesma malha",
    ["escultura", "esculpido", "blender", "feito à mão"],
    altera [Dado::Forma], exige [], ate 50.0;

    fn folga(&self) -> f64 {
        50.0
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let i = uma(alvo)?;
        let lida = arquivos::ler(Path::new(&self.arquivo), None)?.cena;
        let la = lida.peca(self.peca_do_arquivo.as_deref().unwrap_or(&cena.objetos[i].nome))?;
        let e = Obra::abrir(&lida, la);
        let mut o = Obra::abrir(cena, i);
        if e.p.len() != o.p.len() || e.t.len() != o.t.len() {
            return Err(format!(
                "a malha não é a mesma: a escultura tem {} vértices e {} triângulos, e a peça {} \
                 e {}. Esculpa em cima desta versão, sem refazer a malha",
                e.p.len(), e.t.len(), o.p.len(), o.t.len()
            ));
        }
        let arestas = |o: &Obra| -> BTreeSet<[u32; 2]> { o.t.iter().flat_map(lados).collect() };
        if e.t != o.t && arestas(&e) != arestas(&o) {
            return Err("os vértices foram renumerados: não dá para saber quem é quem".into());
        }
        // A maior parte não foi esculpida: o quanto ela andou é a mudança de lugar da peça.
        let meio = |e_: usize| {
            let mut l: Vec<f64> = e.p.iter().zip(&o.p).map(|(a, b)| a[e_] - b[e_]).collect();
            let k = l.len() / 2;
            *l.select_nth_unstable_by(k, f64::total_cmp).1
        };
        let mut passo = DVec3::new(meio(0), meio(1), meio(2));
        let conta = |passo: DVec3| -> Vec<f64> {
            let l = e.p.iter().zip(&o.p);
            l.map(|(a, b)| (*a - passo).distance(*b)).collect()
        };
        let mut andou = conta(passo);
        let parados = andou.iter().filter(|d| **d < 1e-3).count() as f64 / andou.len() as f64;
        if parados < 0.3 {
            // Quase tudo foi esculpido: o andar do meio é escultura, e não mudança de lugar.
            passo = DVec3::ZERO;
            andou = conta(passo);
        }
        let mut l = andou.clone();
        let k = l.len() / 2;
        let mediana = *l.select_nth_unstable_by(k, f64::total_cmp).1;
        if parados < 0.3 && mediana > self.residuo_max_mm {
            return Err(format!(
                "a figura inteira mudou {mediana:.2} mm: a escultura foi girada ou mudou de \
                 tamanho. Confira a peça no Blender"
            ));
        }
        for ((p, q), d) in o.p.iter_mut().zip(&e.p).zip(andou) {
            if d > 1e-4 {
                *p = *q - passo;
            }
        }
        o.fechar(cena, i);
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Trazer {
    /// O arquivo de onde a peça vem.
    pub arquivo: Option<String>,
    /// Ou o nome de uma peça guardada na biblioteca. Veja `mixer biblioteca`.
    pub pronta: Option<String>,
    /// Que peça do arquivo. Sem dizer, todas.
    pub peca_do_arquivo: Option<String>,
    /// Onde fica o meio da base dela. Sem dizer, onde estava.
    #[schemars(inner(range(min = -1000.0, max = 1000.0)))]
    pub posicao: Option<[f64; 3]>,
    /// Vezes o tamanho.
    #[serde(default = "inteiro")]
    #[schemars(range(min = 0.001, max = 1000.0))]
    pub escala: f64,
    /// Nome da peça nova. Sem ele, o de lá.
    pub nome: Option<String>,
}

fn inteiro() -> f64 {
    1.0
}

operacao! {
    Trazer: "trazer",
    "põe na cena uma peça de outro arquivo ou da biblioteca",
    ["trazer", "importar", "biblioteca", "peça pronta", "pino", "base", "acessório"],
    altera [Dado::Pecas], exige [], ate 1000.0;

    const JA_DIZ_ONDE: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, _alvo: &[usize]) -> Result<(), String> {
        let arquivo = match (&self.arquivo, &self.pronta) {
            (Some(a), None) => Path::new(a).to_owned(),
            (None, Some(n)) => crate::biblioteca::arquivo(n)?,
            _ => return Err("diga de onde vem a peça: arquivo ou pronta, um só".into()),
        };
        let lida = arquivos::ler(&arquivo, None)?.cena;
        let quais = match &self.peca_do_arquivo {
            Some(n) => vec![lida.peca(n)?],
            None => (0..lida.objetos.len()).collect(),
        };
        let cheia = |i: &usize| !lida.objetos[*i].malha.triangulos.is_empty();
        let quais: Vec<usize> = quais.into_iter().filter(cheia).collect();
        if quais.is_empty() {
            return Err(format!("{}: não há peça com triângulos", arquivo.display()));
        }
        juntar_cena(cena, &lida, &quais, self)
    }
}

/// Copia as peças de `outra` com os materiais e as imagens que elas usam.
fn juntar_cena(cena: &mut Cena, outra: &Cena, quais: &[usize], t: &Trazer) -> Result<(), String> {
    let vazia = (DVec3::INFINITY, DVec3::NEG_INFINITY);
    let mut novas: Vec<(String, Obra)> = quais
        .iter()
        .map(|&i| (outra.objetos[i].nome.clone(), Obra::abrir(outra, i)))
        .collect();
    let pontos = novas.iter().flat_map(|n| &n.1.p);
    let (a, b) = pontos.fold(vazia, |s, p| (s.0.min(*p), s.1.max(*p)));
    let base = ((a + b) / 2.0).with_z(a.z);
    let para = t.posicao.map_or(base, DVec3::from);
    // Peça sem material usa o primeiro da lista: sem isto, o material novo trocaria a cor
    // das que já estavam aqui.
    if cena.materiais.is_empty() && !outra.materiais.is_empty() {
        cena.materiais.push(crate::Material::novo("neutro"));
    }
    let neutro = if outra.materiais.is_empty() {
        cena.neutro()
    } else {
        None
    };
    let mut materiais: BTreeMap<u16, u16> = BTreeMap::new();
    for (nome, o) in &mut novas {
        o.p.iter_mut()
            .for_each(|p| *p = para + (*p - base) * t.escala);
        o.mexida();
        if o.material.is_empty() && !outra.materiais.is_empty() {
            o.material = vec![0; o.t.len()];
        }
        if let Some(n) = neutro {
            o.material = vec![n; o.t.len()];
        }
        for m in o.material.iter_mut().filter(|_| neutro.is_none()) {
            let novo = match materiais.get(m) {
                Some(n) => *n,
                None => {
                    let mut material = outra.materiais[usize::from(*m)].clone();
                    if let Some(i) = material.imagem {
                        let imagem = &outra.imagens[i];
                        let ja = cena.imagens.iter().position(|x| x == imagem);
                        material.imagem = Some(ja.unwrap_or_else(|| {
                            cena.imagens.push(imagem.clone());
                            cena.imagens.len() - 1
                        }));
                    }
                    let ja = cena.materiais.iter().position(|x| *x == material);
                    let n = ja.unwrap_or_else(|| {
                        cena.materiais.push(material);
                        cena.materiais.len() - 1
                    });
                    let n = u16::try_from(n).map_err(|_| "materiais demais")?;
                    materiais.insert(*m, n);
                    n
                }
            };
            *m = novo;
        }
        let nome = cena.nome_livre(t.nome.as_deref().unwrap_or(nome));
        cena.objetos.push(Objeto::novo(nome, Malha::default()));
        let k = cena.objetos.len() - 1;
        std::mem::take(o).fechar(cena, k);
    }
    Ok(())
}
