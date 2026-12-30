//! Copiar para uma área a forma ou a cor de outro lugar: do outro lado de um espelho, ou da
//! mesma área em outro arquivo, que pode ser uma versão antiga.

use crate::operacoes::{Parte, Plano, Quem, registro::operacao};
use crate::{
    Arvore, Cena, Malha, Material, Perto,
    contrato::{Dado, Exigencia, Operacao},
    grade::Grade,
    obra::{Obra, baricentro, em_f32, par},
    onde::Onde,
    pincel::{Pincel, Usado},
    textura::{Textura, abrir_todas, em_srgb},
};
use glam::DVec3;
use rayon::prelude::*;
use schemars::JsonSchema;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

/// Até quantas vezes a distância do ponto mais perto a reta da normal pode andar.
const RETO: f64 = 3.0;

/// Um espelho, ou nenhum: o ponto fica onde está.
type Leva = Option<(DVec3, DVec3)>;

fn levar(e: Leva, p: DVec3) -> DVec3 {
    e.map_or(p, |e| Plano::refletir(e, p))
}

/// A malha só com estas faces.
pub(super) fn so_estas(m: Malha, faces: &[bool]) -> Malha {
    let l = m.triangulos.iter().zip(faces).filter(|x| *x.1);
    Malha {
        triangulos: l.map(|x| *x.0).collect(),
        posicoes: m.posicoes,
        ..Malha::default()
    }
}

/// A superfície de onde a forma vem, e onde ela acaba.
struct Modelo<'a> {
    arvore: Arvore<'a>,
    /// As arestas de uma face só.
    beira: BTreeSet<[u32; 2]>,
    /// As faces encostadas na beira. Ali a forma já sobe para a parte vizinha, como a pele junto
    /// de uma pulseira, e copiá-la deixaria a marca dela.
    na_beira: Vec<bool>,
}

impl<'a> Modelo<'a> {
    fn novo(m: &'a Malha) -> Self {
        let mut vezes: BTreeMap<[u32; 2], u32> = BTreeMap::new();
        for &[a, b, c] in &m.triangulos {
            for (x, y) in [(a, b), (b, c), (c, a)] {
                *vezes.entry(par(x, y)).or_default() += 1;
            }
        }
        let beira: BTreeSet<[u32; 2]> = vezes
            .into_iter()
            .filter(|x| x.1 == 1)
            .map(|x| x.0)
            .collect();
        Self {
            na_beira: Self::junto(m, &beira),
            arvore: Arvore::nova(m),
            beira,
        }
    }

    /// As faces a menos de uma faixa da beira.
    fn junto(m: &Malha, beira: &BTreeSet<[u32; 2]>) -> Vec<bool> {
        /// Largura da faixa, em partes do tamanho do modelo.
        const FAIXA: f64 = 0.02;
        if beira.is_empty() {
            return vec![false; m.triangulos.len()];
        }
        let ponto = |v: u32| DVec3::from(m.posicoes[v as usize].map(f64::from));
        let usados = m.triangulos.iter().flatten().map(|&v| ponto(v));
        let (min, max) = usados.fold((DVec3::MAX, DVec3::MIN), |c, p| (c.0.min(p), c.1.max(p)));
        let faixa = min.distance(max) * FAIXA;
        let pontos: Vec<DVec3> = beira.iter().flatten().map(|&v| ponto(v)).collect();
        let grade = Grade::nova(&pontos, faixa);
        let junto = |t: &[u32; 3]| {
            t.iter()
                .any(|&v| grade.perto(ponto(v), faixa).next().is_some())
        };
        m.triangulos.par_iter().map(junto).collect()
    }

    /// Se o ponto mais perto ficou na beira: quem o procurava passou de onde o modelo acaba.
    fn passou(&self, p: &Perto) -> bool {
        const PERTO: f64 = 0.05;
        if self.beira.is_empty() || p.distancia < PERTO {
            return false;
        }
        if self.na_beira[p.face as usize] {
            return true;
        }
        let t = self.arvore.malha().triangulos[p.face as usize];
        let b = baricentro(p.ponto, self.arvore.cantos(p.face));
        (0..3).any(|i| b[i] < 1e-6 && self.beira.contains(&par(t[(i + 1) % 3], t[(i + 2) % 3])))
    }
}

/// Para onde um vértice vai.
enum Destino {
    /// O lugar, e para onde a superfície olha lá.
    Ali(DVec3, DVec3),
    /// O modelo acaba antes: ele acompanha os vizinhos.
    SemPar,
    /// O outro lado é diferente demais.
    Longe,
}

/// O passo de quem não tem par: dos vizinhos que têm, espalhado até ficar liso.
fn acompanhar(antes: &[DVec3], t: &[[u32; 3]], novos: &mut [DVec3], soltos: &BTreeSet<u32>) {
    const ALISA: usize = 200;
    let mut vizinhos: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    for &[a, b, c] in t {
        for (x, y) in [(a, b), (b, c), (c, a)] {
            for (x, y) in [(x, y), (y, x)] {
                if soltos.contains(&x) {
                    vizinhos.entry(x).or_default().insert(y);
                }
            }
        }
    }
    let mut passo: BTreeMap<u32, DVec3> = BTreeMap::new();
    let de = |v: u32, passo: &BTreeMap<u32, DVec3>, novos: &[DVec3]| {
        if soltos.contains(&v) {
            passo.get(&v).copied()
        } else {
            Some(novos[v as usize] - antes[v as usize])
        }
    };
    let medio = |v: &u32, passo: &BTreeMap<u32, DVec3>, novos: &[DVec3]| {
        let l: Vec<DVec3> = vizinhos[v]
            .iter()
            .filter_map(|&u| de(u, passo, novos))
            .collect();
        (!l.is_empty()).then(|| l.iter().sum::<DVec3>() / l.len() as f64)
    };
    // Primeiro uma fila de cada vez, de fora para dentro.
    loop {
        let l = vizinhos.keys().filter(|v| !passo.contains_key(v));
        let fila: Vec<_> = l
            .filter_map(|v| Some((*v, medio(v, &passo, novos)?)))
            .collect();
        if fila.is_empty() {
            break;
        }
        passo.extend(fila);
    }
    for _ in 0..ALISA {
        let l = passo
            .keys()
            .filter_map(|v| Some((*v, medio(v, &passo, novos)?)));
        passo = l.collect();
    }
    for (v, d) in passo {
        novos[v as usize] = antes[v as usize] + d;
    }
}

/// Leva cada vértice da área até a superfície de `malhas`, vista pelo espelho.
pub(super) fn encostar(
    cena: &mut Cena,
    alvo: &[usize],
    quem: &Quem,
    malhas: &[Malha],
    leva: Leva,
    max_mm: f64,
) -> Result<(), String> {
    let modelos: Vec<_> = malhas.iter().map(Modelo::novo).collect();
    let origem = levar(leva, DVec3::ZERO);
    // O lugar em que o vértice, que olha para `n`, fica igual ao outro lado.
    let novo = |p: DVec3, n: DVec3| -> Destino {
        let (q, n) = (levar(leva, p), levar(leva, n) - origem);
        let l = modelos
            .iter()
            .filter_map(|m| Some((m, m.arvore.mais_perto(q, max_mm)?)));
        let Some((m, perto)) = l.min_by(|a, b| a.1.distancia.total_cmp(&b.1.distancia)) else {
            return Destino::Longe;
        };
        if m.passou(&perto) {
            return Destino::SemPar;
        }
        // Andar pela normal acerta a ponta de um calombo; o ponto mais perto, só o lado
        // dele. Se a reta passa longe, vale o mais perto.
        let alcance = (perto.distancia * RETO).min(max_mm);
        let raios = modelos
            .iter()
            .flat_map(|m| [n, -n].map(|d| m.arvore.raio(q, d, alcance)));
        let mesma = raios.flatten().filter(|b| b.normal.dot(n) > 0.0);
        let reta = mesma.min_by(|a, b| a.distancia.total_cmp(&b.distancia));
        let (p, n) = reta.map_or_else(
            || (perto.ponto, m.arvore.normal(perto.face)),
            |b| (b.ponto, b.normal),
        );
        Destino::Ali(levar(leva, p), levar(leva, n) - origem)
    };
    for (k, &i) in alvo.iter().enumerate() {
        let mut o = Obra::abrir(cena, i);
        let normais = o.normais(&|_| true);
        // `Some(false)`: é da área e não tem par do outro lado.
        let novos: Option<Vec<(DVec3, DVec3, Option<bool>)>> = (o
            .p
            .par_iter()
            .zip(normais)
            .enumerate())
        .map(|(v, (&p, n))| {
            let peso = quem.de(k, v, p);
            if peso == 0.0 {
                return Some((p, n, None));
            }
            match novo(p, n) {
                Destino::Longe => None,
                Destino::SemPar => Some((p, n, Some(false))),
                Destino::Ali(q, olha) if em_f32(p) == em_f32(q) => Some((p, olha, Some(true))),
                Destino::Ali(q, olha) => Some((p.lerp(q, peso), n.lerp(olha, peso), Some(true))),
            }
        })
        .collect();
        let novos = novos.ok_or_else(|| {
            let (de, confira) = match leva {
                Some(_) => ("o outro lado do espelho", "o plano"),
                None => ("a mesma área no outro arquivo", "o arquivo"),
            };
            format!(
                "{de} é diferente demais: há ponto a mais de {max_mm} mm. Confira {confira} ou \
                 aumente max_mm"
            )
        })?;
        let sao = |quer: Option<bool>| {
            let l = (0..).zip(&novos).filter(move |x| x.1.2 == quer);
            l.map(|x| x.0).collect::<BTreeSet<u32>>()
        };
        let soltos = sao(Some(false));
        if !soltos.is_empty() && sao(Some(true)).is_empty() {
            return Err("nada nesta área tem par na outra".into());
        }
        let olham: Vec<DVec3> = novos.iter().map(|x| x.1).collect();
        let mut novos: Vec<DVec3> = novos.into_iter().map(|x| x.0).collect();
        if !soltos.is_empty() {
            acompanhar(&o.p, &o.t, &mut novos, &soltos);
        }
        desdobrar(&o.p, &o.t, &mut novos, &olham);
        o.p = novos;
        o.fechar(cena, i);
    }
    Ok(())
}

/// Onde o lado de lá não combina, vértices vizinhos vão para lugares longe um do outro e a face
/// vira do avesso. Ali o passo passa a ser o médio dos vizinhos, até desvirar. `olham` é para
/// onde a superfície deve olhar em cada vértice.
fn desdobrar(antes: &[DVec3], t: &[[u32; 3]], novos: &mut [DVec3], olham: &[DVec3]) {
    /// Depois de tantas voltas, o que ainda está virado não tem jeito, e a conferência recusa.
    const VOLTAS: usize = 60;
    let andou = |v: u32, novos: &[DVec3]| antes[v as usize] != novos[v as usize];
    let faces: Vec<[u32; 3]> = (t.iter().copied())
        .filter(|t| t.iter().any(|&v| andou(v, novos)))
        .collect();
    let presos: BTreeSet<u32> = (faces.iter().flatten().copied())
        .filter(|&v| !andou(v, novos))
        .collect();
    let mut vizinhos: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    for &[a, b, c] in &faces {
        for (x, y) in [(a, b), (b, c), (c, a)] {
            vizinhos.entry(x).or_default().insert(y);
            vizinhos.entry(y).or_default().insert(x);
        }
    }
    for _ in 0..VOLTAS {
        let virada = |t: &&[u32; 3]| {
            let [a, b, c] = t.map(|v| novos[v as usize]);
            let olha: DVec3 = t.iter().map(|&v| olham[v as usize]).sum();
            (b - a).cross(c - a).dot(olha) < 0.0
        };
        let mexe: BTreeSet<u32> = (faces.iter().filter(virada).flatten())
            .flat_map(|v| &vizinhos[v])
            .copied()
            .filter(|v| !presos.contains(v))
            .collect();
        if mexe.is_empty() {
            return;
        }
        let passo = |v: u32| novos[v as usize] - antes[v as usize];
        let medios: Vec<(u32, DVec3)> = (mexe.into_iter())
            .map(|v| {
                let l = &vizinhos[&v];
                let soma = l.iter().map(|&u| passo(u)).sum::<DVec3>() + passo(v);
                (v, soma / (l.len() + 1) as f64)
            })
            .collect();
        for (v, d) in medios {
            novos[v as usize] = antes[v as usize] + d;
        }
    }
}

fn cinco() -> f64 {
    5.0
}

fn abrir(arquivo: &str) -> Result<Cena, String> {
    crate::arquivos::ler(Path::new(arquivo), None).map(|l| l.cena)
}

fn no_lugar(c: &Cena) -> Vec<Malha> {
    (0..c.objetos.len()).map(|i| c.malha_no_lugar(i)).collect()
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CopiarSuperficie {
    /// O arquivo de onde a forma vem, com a figura no mesmo lugar: uma versão, por exemplo.
    pub arquivo: String,
    /// Quanto a área pode mudar, em mm. Se lá ela for mais diferente, recusa.
    #[serde(default = "cinco")]
    #[schemars(range(min = 0.01, max = 50.0))]
    pub max_mm: f64,
}

operacao! {
    CopiarSuperficie: "copiar_superficie",
    "deixa a área com a forma que ela tem em outro arquivo, sem mudar os triângulos",
    ["como em", "versão antiga", "trazer de volta", "restaurar", "igual à versão"],
    altera [Dado::Forma], exige [Exigencia::ZonaLocal], ate 50.0;

    fn folga(&self) -> f64 {
        self.max_mm
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let quem = Parte::quem(None, cena, alvo, onde)?;
        if quem.e_todos() {
            return Err("diga a área que vai ficar como no outro arquivo".into());
        }
        let outra = abrir(&self.arquivo)?;
        if self.mesmos_vertices(cena, alvo, &quem, &outra)? {
            return Ok(());
        }
        let malhas = no_lugar(&outra);
        encostar(cena, alvo, &quem, &malhas, None, self.max_mm)
    }
}

impl CopiarSuperficie {
    /// Quando as peças têm os mesmos triângulos nos dois arquivos, cada vértice volta para o
    /// lugar dele, sem procurar. `false`: não têm.
    fn mesmos_vertices(
        &self,
        cena: &mut Cena,
        alvo: &[usize],
        quem: &Quem,
        outra: &Cena,
    ) -> Result<bool, String> {
        let par = |&i: &usize| {
            let o = &cena.objetos[i];
            let j = outra.objetos.iter().position(|x| x.nome == o.nome)?;
            let x = &outra.objetos[j].malha;
            let iguais =
                x.triangulos == o.malha.triangulos && x.posicoes.len() == o.malha.posicoes.len();
            iguais.then(|| outra.malha_no_lugar(j).posicoes)
        };
        let Some(la) = alvo.iter().map(par).collect::<Option<Vec<_>>>() else {
            return Ok(false);
        };
        for ((k, &i), la) in alvo.iter().enumerate().zip(la) {
            let la: Vec<DVec3> = la.iter().map(|p| DVec3::from(p.map(f64::from))).collect();
            let mut o = Obra::abrir(cena, i);
            let peso: Vec<f64> =
                o.p.iter()
                    .enumerate()
                    .map(|(v, p)| quem.de(k, v, *p))
                    .collect();
            let andou = |v: u32| em_f32(o.p[v as usize]) != em_f32(la[v as usize]);
            // Se em volta da área nada mudou, ela volta inteira, sem borda macia.
            let em_volta =
                o.t.iter()
                    .filter(|t| t.iter().any(|&v| peso[v as usize] > 0.0));
            let solta = em_volta
                .flatten()
                .any(|&v| peso[v as usize] == 0.0 && andou(v));
            for v in (0..o.p.len()).filter(|&v| peso[v] > 0.0) {
                let (p, q) = (o.p[v], la[v]);
                if p.distance(q) > self.max_mm {
                    return Err(format!(
                        "a mesma área no outro arquivo é diferente demais: há ponto a mais de {} \
                         mm. Confira o arquivo ou aumente max_mm",
                        self.max_mm
                    ));
                }
                if em_f32(p) != em_f32(q) {
                    o.p[v] = if solta { p.lerp(q, peso[v]) } else { q };
                }
            }
            o.fechar(cena, i);
        }
        Ok(true)
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CopiarCor {
    /// O espelho é o plano X = tantos mm, que separa a direita da esquerda.
    #[schemars(range(min = -1000.0, max = 1000.0))]
    pub plano_x: Option<f64>,
    /// Um espelho em qualquer direção: `ponto` e `normal`.
    pub plano: Option<Plano>,
    /// No lugar do espelho, o arquivo de onde a cor vem, com a figura no mesmo lugar.
    pub arquivo: Option<String>,
    /// Até que distância, em mm, procurar a cor.
    #[serde(default = "cinco")]
    #[schemars(range(min = 0.01, max = 50.0))]
    pub max_mm: f64,
}

/// As cores de uma figura, para perguntar a de um ponto.
struct Cores {
    malhas: Vec<Malha>,
    materiais: Vec<Material>,
    texturas: Vec<Option<Textura>>,
}

impl Cores {
    fn de(c: &Cena, quais: &[usize]) -> Result<Self, String> {
        Ok(Self {
            malhas: quais.iter().map(|&i| c.malha_no_lugar(i)).collect(),
            materiais: c.materiais.clone(),
            texturas: abrir_todas(c)?,
        })
    }

    fn material(&self, k: usize, f: usize) -> usize {
        usize::from(self.malhas[k].material.get(f).copied().unwrap_or(0))
    }

    /// A cor em sRGB no ponto `p` da face `f`.
    fn no_ponto(&self, k: usize, f: usize, p: DVec3) -> [f32; 3] {
        let m = &self.malhas[k];
        let b = baricentro(p, m.cantos(f).map(DVec3::from)).map(|b| b.clamp(0.0, 1.0));
        if m.uv.is_empty() && !m.cor.is_empty() {
            let t = m.triangulos[f];
            return [0, 1, 2].map(|i| {
                let c = (0..3).map(|j| f64::from(m.cor[t[j] as usize][i]) * b[j]);
                (c.sum::<f64>() / 255.0) as f32
            });
        }
        let material = self.materiais.get(self.material(k, f));
        let imagem = material.and_then(|m| self.texturas.get(m.imagem?)?.as_ref());
        match (imagem, m.uv.get(f)) {
            (Some(t), Some(uv)) => {
                let em = [0, 1].map(|i| (0..3).map(|j| f64::from(uv[j][i]) * b[j]).sum());
                t.cor(em, 1.0)
            }
            _ => material.map_or([0.8; 3], |m| [0, 1, 2].map(|i| em_srgb(m.cor[i]))),
        }
    }
}

const SEM_COR: &str = "não achei de onde trazer a cor: o outro lado fica longe demais. Confira o \
                       espelho ou aumente max_mm";

operacao! {
    CopiarCor: "copiar_cor",
    "deixa a área com a cor que está do outro lado do espelho ou em outro arquivo",
    ["cor", "pintura", "igualar cor", "mesma cor", "textura do outro lado"],
    altera [Dado::Cor], exige [Exigencia::ZonaLocal], ate 0.01;

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        if onde.e_tudo() {
            return Err("diga a área que vai receber a cor".into());
        }
        let espelho = self.plano_x.is_some() || self.plano.is_some();
        let (cores, leva) = match &self.arquivo {
            Some(_) if espelho => return Err("a cor vem do espelho ou do arquivo, um só".into()),
            Some(a) => {
                let c = abrir(a)?;
                let todas: Vec<usize> = (0..c.objetos.len()).collect();
                (Cores::de(&c, &todas)?, None)
            }
            None => {
                let e = Plano::um_so(self.plano_x, self.plano.as_ref())?;
                (Cores::de(cena, alvo)?, Some(e))
            }
        };
        let arvores: Vec<_> = cores.malhas.iter().map(Arvore::nova).collect();
        // De que peça e face vem a cor de um ponto, e em que lugar dela.
        let fonte = |p: DVec3| {
            let q = levar(leva, p);
            let l = arvores.iter().enumerate();
            let l = l.filter_map(|(k, a)| Some((k, a.mais_perto(q, self.max_mm)?)));
            let (k, perto) = l.min_by(|a, b| a.1.distancia.total_cmp(&b.1.distancia))?;
            Some((k, perto.face as usize, perto.ponto))
        };
        let cor = |p: DVec3| fonte(p).map(|(k, f, q)| cores.no_ponto(k, f, q));
        // As faces da área em cada peça. A cor não tem borda macia: o que é da área muda todo.
        let mut faces: Vec<Vec<usize>> = vec![vec![]; alvo.len()];
        for (i, p) in onde.pedacos(cena, alvo)? {
            let n = cena.objetos[i].malha.triangulos.len();
            let k = alvo.iter().position(|&a| a == i).ok_or("falta a peça")?;
            faces[k] = (0..n).filter(|&f| p.faces.is_empty() || p.faces[f]).collect();
        }
        let mut imagens = BTreeSet::new();
        for (l, &i) in faces.iter().zip(alvo) {
            if cena.objetos[i].malha.uv.is_empty() {
                pintar_sem_imagem(cena, i, l, &cor, &fonte, &cores, self.arquivo.is_some())?;
                continue;
            }
            imagens.extend(l.iter().filter_map(|&f| imagem_da(cena, i, f)));
        }
        for g in imagens {
            pintar_imagem(cena, g, alvo, &faces, &cor)?;
        }
        Ok(())
    }
}

fn material_da(c: &Cena, i: usize, f: usize) -> usize {
    usize::from(c.objetos[i].malha.material.get(f).copied().unwrap_or(0))
}

fn imagem_da(c: &Cena, i: usize, f: usize) -> Option<usize> {
    c.materiais.get(material_da(c, i, f))?.imagem
}

/// Peça pintada por vértice, ou com um material por face.
fn pintar_sem_imagem(
    cena: &mut Cena,
    i: usize,
    faces: &[usize],
    cor: &impl Fn(DVec3) -> Option<[f32; 3]>,
    fonte: &impl Fn(DVec3) -> Option<(usize, usize, DVec3)>,
    cores: &Cores,
    de_fora: bool,
) -> Result<(), String> {
    let posta = cena.malha_no_lugar(i);
    if !posta.cor.is_empty() {
        // O vértice da borda é também do vizinho, que não muda.
        let mut dentro = vec![true; posta.triangulos.len()];
        faces.iter().for_each(|&f| dentro[f] = false);
        let de_fora: BTreeSet<u32> = (posta.triangulos.iter().zip(&dentro))
            .filter(|x| *x.1)
            .flat_map(|x| *x.0)
            .collect();
        let da_area = faces.iter().flat_map(|&f| posta.triangulos[f]);
        let da_area: BTreeSet<u32> = da_area.filter(|v| !de_fora.contains(v)).collect();
        for v in da_area {
            let p = DVec3::from(posta.posicoes[v as usize].map(f64::from));
            let novo = cor(p).ok_or(SEM_COR)?;
            let era = &mut cena.objetos[i].malha.cor[v as usize];
            for (c, n) in era.iter_mut().zip(novo) {
                *c = (n * 255.0).round() as u8;
            }
        }
        return Ok(());
    }
    for &f in faces {
        let meio = posta.cantos(f).map(DVec3::from).iter().sum::<DVec3>() / 3.0;
        let (k, g, _) = fonte(meio).ok_or(SEM_COR)?;
        let mut m = cores.material(k, g);
        if let Some(novo) = cores.materiais.get(m) {
            if novo.imagem.is_some() && !cores.malhas[k].uv.is_empty() {
                return Err(format!(
                    "{} não tem textura para receber a pintura do outro lado",
                    cena.objetos[i].nome
                ));
            }
            if de_fora {
                let igual = |x: &Material| x.cor == novo.cor && x.imagem.is_none();
                m = cena.materiais.iter().position(igual).unwrap_or_else(|| {
                    cena.materiais.push(Material {
                        imagem: None,
                        ..novo.clone()
                    });
                    cena.materiais.len() - 1
                });
            }
        }
        let l = &mut cena.objetos[i].malha;
        if l.material.is_empty() {
            l.material = vec![0; l.triangulos.len()];
        }
        l.material[f] = u16::try_from(m).map_err(|_| "há materiais demais")?;
    }
    Ok(())
}

/// Pinta na imagem `g` os pontos que só as faces da área usam.
fn pintar_imagem(
    cena: &mut Cena,
    g: usize,
    alvo: &[usize],
    faces: &[Vec<usize>],
    cor: &(impl Fn(DVec3) -> Option<[f32; 3]> + Sync),
) -> Result<(), String> {
    let mut pincel = Pincel::abrir(&cena.imagens[g].dados)?;
    for (lista, &i) in faces.iter().zip(alvo) {
        let uv = &cena.objetos[i].malha.uv;
        for &f in lista.iter().filter(|&&f| imagem_da(cena, i, f) == Some(g)) {
            uv.get(f).into_iter().for_each(|uv| pincel.querer(*uv));
        }
    }
    for (i, o) in cena.objetos.iter().enumerate() {
        let k = alvo.iter().position(|&a| a == i);
        let mut da_area = vec![false; o.malha.triangulos.len()];
        k.into_iter()
            .flat_map(|k| &faces[k])
            .for_each(|&f| da_area[f] = true);
        for (f, uv) in o.malha.uv.iter().enumerate() {
            if !da_area[f] && imagem_da(cena, i, f) == Some(g) {
                pincel.guardar(*uv);
            }
        }
    }
    let mut l: Vec<(usize, DVec3)> = Vec::new();
    let mut usados: Vec<Usado> = Vec::new();
    for (lista, &i) in faces.iter().zip(alvo) {
        let m = cena.malha_no_lugar(i);
        for &f in lista.iter().filter(|&&f| imagem_da(cena, i, f) == Some(g)) {
            let Some(uv) = m.uv.get(f) else { continue };
            usados.clear();
            pincel.usados(*uv, &mut usados);
            let c = m.cantos(f).map(DVec3::from);
            let no_lugar = |b: &[f64; 3]| c[0] * b[0] + c[1] * b[1] + c[2] * b[2];
            l.extend(usados.iter().map(|(q, b)| (*q, no_lugar(b))));
        }
    }
    if l.is_empty() {
        return Err(
            "a textura desta área é a mesma de outra parte da figura: pintar aqui mudaria a \
             cor de lá também"
                .into(),
        );
    }
    let novas: Option<Vec<[f32; 3]>> = l.par_iter().map(|x| cor(x.1)).collect();
    for ((q, _), c) in l.iter().zip(novas.ok_or(SEM_COR)?) {
        pincel.pintar(*q, c);
    }
    cena.imagens[g].dados = pincel.dados()?;
    Ok(())
}
