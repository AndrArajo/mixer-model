//! Trocar os triângulos sem trocar a forma: refazer a malha por volume e reduzir a conta.

use crate::operacoes::registro::operacao;
use crate::{
    Arvore, Cena, Malha,
    campo::{BLOCOS_MAX, Campo, Faixa},
    contrato::{Dado, Operacao},
    cruzar,
    defeitos::{Cascas, Grupos, cruzamentos},
    impressao::Espessura,
    obra::{Obra, em_f32},
    onde::Onde,
    pintura::repintar,
    ponto_no_triangulo,
    recorte::caixa_de,
    zona::Zona,
};
use glam::DVec3;
use meshopt::{SimplifyOptions, VertexDataAdapter};
use rayon::prelude::*;
use schemars::JsonSchema;
use serde::Deserialize;
use std::collections::{BTreeSet, HashSet};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemeshVoxel {
    /// Lado do quadradinho. Detalhe menor do que dois deles se perde.
    #[serde(default = "quarto")]
    #[schemars(range(min = 0.05, max = 5.0))]
    pub voxel_mm: f64,
    /// Quanta parede mais fina que o voxel pode sumir, em mm². Passou disso, a operação recusa
    /// e diz onde.
    #[serde(default = "um_mm2")]
    #[schemars(range(min = 0.0, max = 10_000.0))]
    pub pode_sumir_mm2: f64,
}

fn um_mm2() -> f64 {
    1.0
}

fn quarto() -> f64 {
    0.25
}

operacao! {
    RemeshVoxel: "remesh_voxel",
    "refaz a malha inteira por volume: tudo vira um sólido só, sem cruzamento nem furo pequeno",
    ["remesh", "refazer malha", "voxel", "uma casca só", "fundir cascas"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 5.0;

    const JA_DIZ_ONDE: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        for &i in alvo {
            let antes = Obra::abrir(cena, i);
            let nome = cena.objetos[i].nome.clone();
            let o = refazer(&antes, self.voxel_mm, self.pode_sumir_mm2).map_err(|e| format!("{nome}: {e}"))?;
            o.fechar(cena, i);
        }
        Ok(())
    }
}

/// A mesma forma com a malha tirada do volume, e a pintura de antes.
fn refazer(antes: &Obra, voxel: f64, pode_sumir: f64) -> Result<Obra, String> {
    // Um furo pequeno perde na votação dos três eixos; um grande engana dois deles.
    let volta = |l: &Vec<u32>| -> f64 {
        (0..l.len())
            .map(|k| antes.p[l[k] as usize].distance(antes.p[l[(k + 1) % l.len()] as usize]))
            .sum()
    };
    let maior = antes.furos().iter().map(volta).fold(0.0, f64::max);
    let limite = voxel * 20.0;
    if maior > limite {
        return Err(format!(
            "há um furo de {maior:.1} mm em volta, e por ele não se sabe o que é dentro (limite \
             {limite:.1}). Use preencher_buracos ou reparar_furos antes"
        ));
    }
    let m = antes.malha();
    let a = Arvore::nova(&m);
    let faixa = Faixa {
        passo: voxel,
        alcance: voxel * 2.0,
        caixa: None,
        blocos: BLOCOS_MAX,
    };
    let nova = Campo::novo(&a, faixa)?.superficie(0.0);
    if nova.triangulos.is_empty() {
        return Err(format!(
            "não sobra nada com voxel de {voxel} mm: a peça é fina demais ou não tem dentro"
        ));
    }
    // O que é mais fino que o voxel some: o ponto que não achou a malha nova diz onde.
    let b = Arvore::nova(&nova);
    let cascas = Cascas::nova(&a);
    let parede = Espessura::nova(&a, &cascas);
    let sumiu = |f: &u32| {
        let c = antes.cantos(*f).iter().sum::<DVec3>() / 3.0;
        let n = antes.normal(*f);
        let casca = cascas.da_face[*f as usize];
        let Some(era) = parede.em(c, n, casca).filter(|e| *e < voxel * 1.2) else {
            return false;
        };
        // De fora para dentro: o que a malha nova tem ali. Casca por dentro de outra some
        // de propósito.
        let de = c + n * voxel;
        let raio = |p: DVec3| b.raio(p, -n, voxel * 3.0).map(|x| x.distancia);
        let ficou = raio(de).and_then(|d| raio(de - n * (d + 1e-6)));
        a.voltas(c + n * 1e-3) == 0 && ficou.is_none_or(|e| e < era * 0.5) && !b.dentro(c)
    };
    let faces = (0..antes.t.len() as u32).into_par_iter();
    let faces: Vec<u32> = faces
        .filter(|&f| !antes.mortas[f as usize])
        .filter(sumiu)
        .collect();
    let area: f64 = faces.iter().map(|&f| antes.vetor(f).length() / 2.0).sum();
    if area > pode_sumir {
        let c = antes.cantos(faces[0])[0];
        return Err(format!(
            "{area:.1} mm² de parede mais fina que o voxel de {voxel} mm sumiriam, como em \
             {:.1}, {:.1}, {:.1}. Use um voxel menor, engrosse antes ou aceite a perda em \
             pode_sumir_mm2",
            c.x, c.y, c.z
        ));
    }
    let mut o = Obra::de(&nova);
    o.regioes.clone_from(&antes.regioes);
    o.mexida();
    let v: Vec<u32> = (0..o.p.len() as u32).collect();
    let f: Vec<u32> = (0..o.t.len() as u32).collect();
    repintar(&mut o, antes, &v, &f);
    Ok(o)
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Decimar {
    /// Quantos triângulos devem ficar na área pedida.
    #[schemars(range(min = 4, max = 100_000_000))]
    pub alvo_tris: Option<u32>,
    /// Ou a parte deles que fica: 0,5 é a metade.
    #[schemars(range(min = 0.001, max = 1.0))]
    pub razao: Option<f64>,
    /// Até quantos mm a superfície pode sair do lugar.
    #[serde(default = "vigesimo")]
    #[schemars(range(min = 0.0001, max = 5.0))]
    pub erro_max_mm: f64,
}

fn vigesimo() -> f64 {
    0.05
}

operacao! {
    Decimar: "decimar",
    "reduz os triângulos sem mudar a forma, sem rasgar a textura e sem abrir furo",
    ["decimar", "reduzir triângulos", "simplificar", "arquivo menor", "leve"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 5.0;

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let pedacos = onde.pedacos(cena, alvo)?;
        let conta = |f: &[bool], i: usize| {
            if f.is_empty() { cena.objetos[i].malha.triangulos.len() } else { f.iter().filter(|x| **x).count() }
        };
        let todos: usize = pedacos.iter().map(|(i, p)| conta(&p.faces, *i)).sum();
        let razao = match (self.alvo_tris, self.razao) {
            (Some(n), None) => f64::from(n) / todos.max(1) as f64,
            (None, Some(r)) => r,
            _ => return Err("diga quanto fica: alvo_tris ou razao, um só".into()),
        };
        if razao >= 1.0 {
            return Err(format!("a área já tem {todos} triângulos: não há o que reduzir"));
        }
        let mut ficou = 0;
        let mut novas = Vec::new();
        for (i, p) in &pedacos {
            let o = Obra::abrir(cena, *i);
            let sel = if p.faces.is_empty() { vec![true; o.t.len()] } else { p.faces.clone() };
            let quero = (sel.iter().filter(|s| **s).count() as f64 * razao).round() as usize;
            let (o, n) = reduzir(&o, &sel, quero, self.erro_max_mm);
            ficou += n;
            novas.push((*i, o));
        }
        let quero = todos as f64 * razao;
        if ficou as f64 > quero * 1.1 + 4.0 {
            return Err(format!(
                "com até {} mm de erro ficam {ficou} triângulos, e não {quero:.0}. Aumente \
                 erro_max_mm ou peça menos",
                self.erro_max_mm
            ));
        }
        novas.into_iter().for_each(|(i, o)| o.fechar(cena, i));
        Ok(())
    }
}

/// Quanto fica depois de uma passada, no mínimo. Tirando mais do que isso de uma vez, as
/// manchas de [`Troca`] se juntam numa só, e um ponto ruim desfaz tudo.
const PASSADA: f64 = 0.8;

/// A peça antes de todas as passadas: é dela que o erro é medido.
struct Antes<'a> {
    arvore: Arvore<'a>,
    usados: Vec<bool>,
    /// Arestas que já não tinham as duas faces certas.
    abertas: BTreeSet<[u32; 2]>,
}

/// Reduz as faces de `sel` até `quero`, e diz com quantas ficou. Cada passada devolve ao que
/// eram só as manchas que estragariam a peça, e a seguinte não mexe mais ali.
pub fn reduzir(o: &Obra, sel: &[bool], quero: usize, erro: f64) -> (Obra, usize) {
    let m = o.malha();
    let antes = Antes {
        arvore: Arvore::nova(&m),
        usados: usados(o),
        abertas: o.arestas_ruins().into_iter().collect(),
    };
    let mut presos = vec![false; o.p.len()];
    let fora = o.t.iter().zip(sel).filter(|x| !x.1).flat_map(|x| x.0);
    let quais = fora.chain(antes.abertas.iter().chain(&o.vivas).flatten());
    quais.for_each(|&v| presos[v as usize] = true);
    let mut sel = sel.to_vec();
    let mut n = o.clone();
    let mut tinha = sel.iter().filter(|s| **s).count();
    let mut parte = PASSADA;
    for _ in 0..40 {
        let alvo = quero.max((tinha as f64 * parte) as usize);
        let p = uma_passada(&mut n, &sel, alvo, erro, &antes, &mut presos);
        sel.resize(n.t.len(), true);
        // O erro pedido, ou o que está preso, não deixa ir muito além.
        let parou = !p.chegou && p.ficou * 100 > tinha * 97;
        tinha = p.ficou;
        if tinha <= quero || parou {
            break;
        }
        // Onde nada dá errado, dá para ir mais depressa.
        parte = if p.limpa { parte * parte } else { PASSADA };
    }
    (n, tinha)
}

/// Como a passada acabou.
struct Passada {
    ficou: usize,
    /// O meshopt chegou no pedido, antes de alguma mancha voltar.
    chegou: bool,
    /// Nenhuma mancha voltou.
    limpa: bool,
}

/// Os vértices em que há alguma face.
fn usados(o: &Obra) -> Vec<bool> {
    let mut l = vec![false; o.p.len()];
    let t = o.t.iter().zip(&o.mortas).filter(|x| !x.1);
    t.flat_map(|x| x.0).for_each(|&v| l[v as usize] = true);
    l
}

fn uma_passada(
    o: &mut Obra,
    sel: &[bool],
    quero: usize,
    erro: f64,
    antes: &Antes,
    presos: &mut [bool],
) -> Passada {
    let vale = |f: &u32| sel[*f as usize] && !o.mortas[*f as usize];
    // O meshopt joga fora a face com dois cantos no mesmo lugar, e abriria a malha ali: ela
    // fica de fora, e quem encosta nela não anda.
    let nula = |f: &u32| {
        let c = o.cantos(*f).map(em_f32);
        c[0] == c[1] || c[1] == c[2] || c[2] == c[0]
    };
    let (nulas, dentro): (Vec<u32>, Vec<u32>) = (0..o.t.len() as u32).filter(vale).partition(nula);
    let l = nulas.iter().flat_map(|&f| o.t[f as usize]);
    l.for_each(|v| presos[v as usize] = true);
    let cantos = Cantos::de(o, &dentro);
    let pede = quero.saturating_sub(nulas.len());
    let t = simplificar(o, &dentro, &cantos, presos, pede, erro);
    let troca = Troca::fazer(o, &dentro, &cantos, &t);
    // Aresta que abriu, que colou em outra ou que tem as faces viradas uma contra a outra.
    let mut ruins: Vec<u32> = (o.arestas_ruins().into_iter())
        .filter(|e| !antes.abertas.contains(e))
        .flat_map(|e| troca.na_aresta(e))
        .collect();
    let vivas = (0..o.t.len() as u32).filter(|&f| !o.mortas[f as usize]);
    let vivas: Vec<u32> = vivas.collect();
    let m = so(o, &vivas);
    // Vértice que ficou não saiu do lugar: só é preciso procurar os que sumiram.
    let ha = usados(o);
    let sumiu = |v: &usize| antes.usados[*v] && !ha[*v];
    let nova = Nova {
        vivas,
        arvore: Arvore::nova(&m),
        sumidos: (0..ha.len()).filter(sumiu).map(|v| o.p[v]).collect(),
        erro,
    };
    ruins.extend(nova.estragos(o, &troca, antes));
    let limpa = ruins.is_empty();
    let mut perto = vec![false; o.p.len()];
    while !ruins.is_empty() {
        let l = ruins.iter().flat_map(|&f| o.t[f as usize]);
        l.for_each(|v| perto[v as usize] = true);
        let (voltaram, sairam) = troca.desfazer(o, &ruins);
        ruins = nova.estragos_da_volta(o, &troca, &voltaram, &sairam);
    }
    if !limpa {
        prender_em_volta(o, &perto, presos);
    }
    let ficou = |f: &usize| sel.get(*f).is_none_or(|s| *s) && !o.mortas[*f];
    Passada {
        ficou: (0..o.t.len()).filter(ficou).count(),
        chegou: t.len() <= pede * 3,
        limpa,
    }
}

/// A malha logo depois da troca, antes de alguma mancha voltar.
struct Nova<'a> {
    /// As faces da árvore.
    vivas: Vec<u32>,
    arvore: Arvore<'a>,
    /// Onde estavam os vértices da peça de antes que não existem mais.
    sumidos: Vec<DVec3>,
    erro: f64,
}

impl Nova<'_> {
    /// As faces que passam do erro, e as novas que atravessam outra: o que já se atravessava
    /// antes não é estrago desta conta.
    fn estragos(&self, o: &Obra, troca: &Troca, antes: &Antes) -> Vec<u32> {
        // De um lado e do outro: ponto da peça de antes contra a malha nova, e face nova
        // contra a peça de antes.
        let longe = |p: DVec3| self.arvore.mais_perto(p, self.erro).is_none();
        let mut l = troca.quem_cobria(o, &self.sumidos, longe, self.erro);
        let longe = |f: &&u32| {
            let meio = o.cantos(**f).iter().sum::<DVec3>() / 3.0;
            antes.arvore.mais_perto(meio, self.erro).is_none()
        };
        l.par_extend(troca.entra.par_iter().filter(longe));
        // Para poucas faces, procurar só em volta delas é mais rápido.
        if troca.entra.len() * 50 > self.vivas.len() {
            let x = cruzamentos(&self.arvore).into_iter().flatten();
            let x = x.map(|f| self.vivas[f as usize]);
            l.extend(x.filter(|f| troca.entrou(*f)));
        } else {
            l.extend(troca.atravessadas(o, &troca.entra));
        }
        l
    }

    /// O que voltou pode atravessar uma face nova, e o que saiu pode ter deixado um ponto
    /// longe da superfície.
    fn estragos_da_volta(
        &self,
        o: &Obra,
        troca: &Troca,
        voltaram: &[u32],
        sairam: &[u32],
    ) -> Vec<u32> {
        let (x, y) = (so(o, sairam), so(o, voltaram));
        let (x, y) = (Arvore::nova(&x), Arvore::nova(&y));
        let erro = self.erro;
        let resta = |p: DVec3| {
            let l = self.arvore.na_caixa(p - erro, p + erro);
            l.filter(|&k| !o.mortas[self.vivas[k as usize] as usize])
                .any(|k| ponto_no_triangulo(p, self.arvore.cantos(k)).distance(p) <= erro)
        };
        let longe = |p: DVec3| {
            x.mais_perto(p, erro).is_some() && y.mais_perto(p, erro).is_none() && !resta(p)
        };
        let mut l = troca.quem_cobria(o, &self.sumidos, longe, erro);
        l.extend(troca.atravessadas(o, voltaram));
        l
    }
}

/// Prende os vértices de `perto` e os vizinhos deles: o que estraga uma aresta é o vizinho que
/// se juntou a ela.
fn prender_em_volta(o: &Obra, perto: &[bool], presos: &mut [bool]) {
    let vivas = o.t.iter().zip(&o.mortas).filter(|x| !x.1).map(|x| x.0);
    for t in vivas.filter(|t| t.iter().any(|&v| perto[v as usize])) {
        t.iter().for_each(|&v| presos[v as usize] = true);
    }
}

/// A malha só com as faces dadas, na ordem delas e com os mesmos vértices.
fn so(o: &Obra, faces: &[u32]) -> Malha {
    Malha {
        posicoes: o.p.iter().map(|p| em_f32(*p)).collect(),
        triangulos: faces.iter().map(|&f| o.t[f as usize]).collect(),
        ..Malha::default()
    }
}

/// Na costura da textura ou do material, o mesmo vértice é um canto para cada lado: assim a
/// costura encurta dos dois lados juntos e nenhum triângulo a atravessa.
struct Cantos {
    /// O vértice e a textura.
    de: Vec<(u32, [f32; 2])>,
    /// Uma face de cada canto, de quem a nova herda a pintura.
    modelo: Vec<u32>,
    faces: Vec<[u32; 3]>,
}

impl Cantos {
    const NENHUM: u32 = u32::MAX;

    fn de(o: &Obra, dentro: &[u32]) -> Self {
        let pinta = |f: u32| {
            let l = [&o.material, &o.regiao];
            l.map(|l| l.get(f as usize).copied().unwrap_or(0))
        };
        // O último canto de cada vértice, e o que veio antes dele no mesmo vértice.
        let (mut ultimo, mut anterior) = (vec![Self::NENHUM; o.p.len()], Vec::new());
        let (mut de, mut modelo): (Vec<(u32, [f32; 2])>, Vec<u32>) = (vec![], vec![]);
        let mut canto = |f: u32, k: usize| {
            let v = o.t[f as usize][k];
            let uv = o.uv.get(f as usize).map_or([0.0; 2], |uv| uv[k]);
            let mut c = ultimo[v as usize];
            while c != Self::NENHUM {
                let i = c as usize;
                if de[i].1.map(f32::to_bits) == uv.map(f32::to_bits) && pinta(modelo[i]) == pinta(f)
                {
                    return c;
                }
                c = anterior[i];
            }
            de.push((v, uv));
            modelo.push(f);
            anterior.push(ultimo[v as usize]);
            ultimo[v as usize] = de.len() as u32 - 1;
            ultimo[v as usize]
        };
        let faces = dentro
            .iter()
            .map(|&f| [0, 1, 2].map(|k| canto(f, k)))
            .collect();
        Self { de, modelo, faces }
    }
}

/// O que o meshopt faz das faces de `dentro`, sem mexer nos vértices presos: os cantos de
/// cada face que fica.
fn simplificar(
    o: &Obra,
    dentro: &[u32],
    cantos: &Cantos,
    presos: &[bool],
    quero: usize,
    erro: f64,
) -> Vec<u32> {
    let posicoes: Vec<[f32; 3]> = (cantos.de.iter())
        .map(|c| em_f32(o.p[c.0 as usize]))
        .collect();
    // Quanto vale, em mm, andar um inteiro na textura.
    let (mut mm2, mut uv2) = (0.0, 0.0);
    for &f in dentro {
        mm2 += o.vetor(f).length();
        if let Some([a, b, c]) = o.uv.get(f as usize) {
            let d = |p: &[f32; 2]| [f64::from(p[0] - a[0]), f64::from(p[1] - a[1])];
            let (b, c) = (d(b), d(c));
            uv2 += (b[0] * c[1] - b[1] * c[0]).abs();
        }
    }
    let (a, b) = caixa_de(cantos.de.iter().map(|c| o.p[c.0 as usize]));
    let lado = (b - a).max_element().max(1e-6);
    // O meshopt mede tudo contra o tamanho da peça.
    let mm_por_uv = if uv2 > 0.0 { (mm2 / uv2).sqrt() } else { 0.0 };
    let (w_uv, w_cor) = ((mm_por_uv / lado / 2.0) as f32, (0.5 / lado) as f32);
    let pesos = [w_uv, w_uv, w_cor, w_cor, w_cor];
    let atributos: Vec<f32> = (cantos.de.iter())
        .flat_map(|(v, uv)| {
            let c = o
                .cor
                .get(*v as usize)
                .map_or([0.0; 3], |c| [0, 1, 2].map(|k| f32::from(c[k]) / 255.0));
            [uv[0], uv[1], c[0], c[1], c[2]]
        })
        .collect();
    // Para o meshopt, vértices no mesmo lugar são um só: se um está preso, todos estão.
    let bits = |p: &[f32; 3]| p.map(f32::to_bits);
    let l = cantos.de.iter().zip(&posicoes);
    let l = l.filter(|x| presos[x.0.0 as usize]);
    let parados: HashSet<[u32; 3]> = l.map(|x| bits(x.1)).collect();
    let trava: Vec<bool> = (posicoes.iter())
        .map(|p| parados.contains(&bits(p)))
        .collect();
    let indices = cantos.faces.as_flattened();
    let Ok(v) = VertexDataAdapter::new(bytemuck::cast_slice(&posicoes), 12, 0) else {
        return indices.to_vec();
    };
    // Abaixo de um milésimo da peça o meshopt não distingue mais nada: quem manda é a
    // distância medida depois.
    let limite = erro.max(lado * 1e-3);
    meshopt::simplify_with_attributes_and_locks(
        indices,
        &v,
        &atributos,
        &pesos,
        20,
        &trava,
        quero * 3,
        limite as f32,
        SimplifyOptions::ErrorAbsolute,
        None,
    )
}

/// Vértices da aresta, os cantos deles na ordem em que a face passa, e a face.
type Beira = ([u32; 2], [u32; 2], u32);

/// O que uma passada trocou, em manchas: cada uma acaba em arestas que são iguais na malha de
/// antes e na nova. Por isso uma mancha pode voltar sozinha ao que era, e nada se abre.
struct Troca {
    sai: Vec<u32>,
    entra: Vec<u32>,
    lados: Vec<Beira>,
    /// De cada face, a de menor número na mesma mancha.
    mancha: Vec<u32>,
}

impl Troca {
    /// Troca as faces de `dentro` pelas de `t`. Quem está nas duas não sai do lugar.
    fn fazer(o: &mut Obra, dentro: &[u32], cantos: &Cantos, t: &[u32]) -> Self {
        // A mesma face pode começar em outro canto.
        let em_ordem = |[a, b, c]: [u32; 3]| [a, b, c].min([b, c, a]).min([c, a, b]);
        let eram = cantos.faces.par_iter().zip(dentro);
        let mut eram: Vec<([u32; 3], u32)> = eram.map(|(t, f)| (em_ordem(*t), *f)).collect();
        let sao = t.as_chunks::<3>().0.par_iter();
        let mut sao: Vec<[u32; 3]> = sao.map(|t| em_ordem(*t)).collect();
        eram.par_sort_unstable();
        sao.par_sort_unstable();
        let (mut sai, mut entra) = (vec![], vec![]);
        let mut eram = eram.into_iter().peekable();
        for t in sao {
            while let Some(x) = eram.next_if(|x| x.0 < t) {
                sai.push(x);
            }
            if eram.next_if(|x| x.0 == t).is_none() {
                entra.push(t);
            }
        }
        sai.extend(eram);
        let primeira = o.t.len() as u32;
        for &t in &entra {
            let modelo = cantos.modelo[t[0] as usize];
            let f = o.por(t.map(|c| cantos.de[c as usize].0), Some(modelo));
            if let Some(uv) = o.uv.get_mut(f as usize) {
                *uv = t.map(|c| cantos.de[c as usize].1);
            }
        }
        sai.iter().for_each(|x| o.matar(x.1));
        let entra: Vec<([u32; 3], u32)> = entra.into_iter().zip(primeira..).collect();
        let lados = sai.par_iter().chain(&entra).flat_map_iter(|&(t, f)| {
            (0..3).map(move |k| {
                let c = [t[k], t[(k + 1) % 3]];
                let mut e = c.map(|c| cantos.de[c as usize].0);
                e.sort_unstable();
                (e, c, f)
            })
        });
        let mut lados: Vec<Beira> = lados.collect();
        lados.par_sort_unstable();
        let mut g = Grupos::novo(o.t.len());
        for l in lados.chunk_by(|a, b| a.0 == b.0) {
            let igual = |l: &[Beira]| l.iter().filter(|x| x.2 < primeira).count() * 2 == l.len();
            let mesmo = |a: &Beira, b: &Beira| a.1 == b.1;
            // Na aresta que não mudou, cada lado continua na sua mancha. Nas outras, tudo o
            // que está ali só volta junto.
            if l.chunk_by(mesmo).all(igual) {
                let l = l.chunk_by(mesmo);
                l.for_each(|l| l.iter().for_each(|x| g.unir(l[0].2, x.2)));
            } else {
                l.iter().for_each(|x| g.unir(l[0].2, x.2));
            }
        }
        Self {
            sai: sai.into_iter().map(|x| x.1).collect(),
            entra: entra.into_iter().map(|x| x.1).collect(),
            lados,
            mancha: (0..o.t.len() as u32).map(|f| g.raiz(f)).collect(),
        }
    }

    /// As faces trocadas, de antes e novas, que têm a aresta.
    fn na_aresta(&self, e: [u32; 2]) -> impl Iterator<Item = u32> {
        let i = self.lados.partition_point(|x| x.0 < e);
        let l = self.lados[i..].iter().take_while(move |x| x.0 == e);
        l.map(|x| x.2)
    }

    fn entrou(&self, f: u32) -> bool {
        self.entra.first().is_some_and(|e| *e <= f)
    }

    /// As faces novas que atravessam uma das `faces`, ou que são uma delas e atravessam outra.
    fn atravessadas(&self, o: &Obra, faces: &[u32]) -> Vec<u32> {
        let l = cruzar::pares(o, &faces.iter().copied().collect());
        l.into_iter()
            .flatten()
            .filter(|&f| self.entrou(f))
            .collect()
    }

    /// De cada ponto que ficou `longe`, a face que saiu e estava mais perto dele.
    fn quem_cobria(
        &self,
        o: &Obra,
        pontos: &[DVec3],
        longe: impl Fn(DVec3) -> bool + Sync,
        erro: f64,
    ) -> Vec<u32> {
        let l: Vec<DVec3> = pontos.par_iter().copied().filter(|p| longe(*p)).collect();
        if l.is_empty() {
            return vec![];
        }
        let m = so(o, &self.sai);
        let a = Arvore::nova(&m);
        l.par_iter()
            .filter_map(|p| Some(self.sai[a.mais_perto(*p, erro * 2.0)?.face as usize]))
            .filter(|&f| o.mortas[f as usize])
            .collect()
    }

    /// Volta ao que eram as manchas das faces dadas. Diz todas as faces que já voltaram, e
    /// todas as novas que já saíram.
    fn desfazer(&self, o: &mut Obra, faces: &[u32]) -> (Vec<u32>, Vec<u32>) {
        let mancha = |f: u32| self.mancha[f as usize] as usize;
        let mut volta = vec![false; self.mancha.len()];
        faces.iter().for_each(|&f| volta[mancha(f)] = true);
        for (l, mortas) in [(&self.sai, false), (&self.entra, true)] {
            for &f in l.iter().filter(|&&f| volta[mancha(f)]) {
                o.mortas[f as usize] = mortas;
            }
        }
        let quais = |l: &[u32], mortas: bool| {
            let l = l.iter().copied();
            l.filter(|&f| o.mortas[f as usize] == mortas).collect()
        };
        (quais(&self.sai, false), quais(&self.entra, true))
    }
}
