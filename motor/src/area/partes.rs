//! Divide a superfície em partes, só com conta: casca solta, vinco, afinamento,
//! cor e material.
//!
//! Primeiro a pele vira retalhos pequenos e quase planos. Depois eles se juntam,
//! começando pelas emendas mais fracas, até só sobrar emenda que separa.

use crate::{
    Arvore,
    area::pele::{Passo, Pele},
};
use glam::DVec3;
use rayon::prelude::*;
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, BinaryHeap, VecDeque},
};

/// Um pedacinho quase plano da pele.
#[derive(Clone, Debug)]
pub struct Retalho {
    pub area: f64,
    pub centro: DVec3,
    pub normal: DVec3,
    pub cor: DVec3,
    pub material: u16,
    /// Face perto do meio, para medir a espessura.
    pub face: u32,
}

/// A pele cortada em retalhos, e quais encostam em quais.
pub struct Retalhos {
    /// Retalho de cada face, ou `u32::MAX` fora da área pedida.
    pub da_face: Vec<u32>,
    pub lista: Vec<Retalho>,
    /// Os dois retalhos, o menor primeiro, e quantos mm eles dividem.
    pub ligas: Vec<(u32, u32, f64)>,
}

/// O que se sabe de cada face além da forma.
#[derive(Clone, Copy, Default)]
pub struct Tinta<'a> {
    /// Cor em Oklab. Vazia quando a peça não tem cor.
    pub cores: &'a [DVec3],
    pub materiais: &'a [u16],
}

impl Tinta<'_> {
    fn cor(&self, f: u32) -> DVec3 {
        self.cores.get(f as usize).copied().unwrap_or_default()
    }

    fn material(&self, f: u32) -> u16 {
        self.materiais.get(f as usize).copied().unwrap_or(0)
    }
}

impl Retalhos {
    /// `lado` é o tamanho do retalho, em mm.
    pub fn novos(pele: &Pele, onde: &[bool], tinta: Tinta, lado: f64) -> Self {
        /// Mais inclinada do que isto (35°), a face começa outro retalho.
        const RETO: f64 = 0.82;
        const MESMA_COR: f64 = 0.07;
        let mut da_face = vec![u32::MAX; pele.faces()];
        let mut lista = Vec::new();
        let mut fila = VecDeque::new();
        for semente in 0..pele.faces() as u32 {
            if !onde[semente as usize] || da_face[semente as usize] != u32::MAX {
                continue;
            }
            let eu = lista.len() as u32;
            let (c, n) = (pele.centro(semente), pele.normal(semente));
            let (cor, material) = (tinta.cor(semente), tinta.material(semente));
            let (mut area, mut soma, mut vetor, mut tom) =
                (0.0, DVec3::ZERO, DVec3::ZERO, DVec3::ZERO);
            da_face[semente as usize] = eu;
            fila.push_back(semente);
            while let Some(f) = fila.pop_front() {
                let v = pele.vetor(f);
                let a = v.length();
                area += a;
                soma += pele.centro(f) * a;
                vetor += v;
                tom += tinta.cor(f) * a;
                for (g, _) in pele.vizinhas(f) {
                    let livre = onde[g as usize] && da_face[g as usize] == u32::MAX;
                    if !livre || pele.centro(g).distance(c) > lado * 0.6 {
                        continue;
                    }
                    let m = pele.normal(g);
                    let reta = m == DVec3::ZERO || n == DVec3::ZERO || m.dot(n) >= RETO;
                    let igual = tinta.cor(g).distance(cor) <= MESMA_COR;
                    if reta && igual && tinta.material(g) == material {
                        da_face[g as usize] = eu;
                        fila.push_back(g);
                    }
                }
            }
            lista.push(Retalho {
                area,
                centro: if area > 0.0 { soma / area } else { c },
                normal: vetor.normalize_or_zero(),
                cor: if area > 0.0 { tom / area } else { cor },
                material,
                face: semente,
            });
        }
        let mut lados: Vec<(u32, u32, f64)> = (0..pele.faces() as u32)
            .into_par_iter()
            .flat_map_iter(|f| {
                let a = da_face[f as usize];
                let l: Vec<_> = pele
                    .vizinhas(f)
                    .map(|(g, mm)| (a, da_face[g as usize], mm))
                    .filter(|x| x.0 < x.1 && x.1 != u32::MAX)
                    .collect();
                l
            })
            .collect();
        lados.par_sort_unstable_by(|x, y| (x.0, x.1).cmp(&(y.0, y.1)).then(x.2.total_cmp(&y.2)));
        let ligas = lados
            .chunk_by(|x, y| (x.0, x.1) == (y.0, y.1))
            .map(|l| (l[0].0, l[0].1, l.iter().map(|x| x.2).sum()))
            .collect();
        Self {
            da_face,
            lista,
            ligas,
        }
    }

    /// Para onde cada retalho olha, já sem as dobras miúdas: a média com os
    /// vizinhos, `voltas` vezes. Anda pela pele, então o avesso não entra.
    pub fn normais_lisas(&self, voltas: usize) -> Vec<DVec3> {
        let mut n: Vec<DVec3> = self.lista.iter().map(|r| r.normal * r.area).collect();
        for _ in 0..voltas {
            let mut novo = n.clone();
            for &(a, b, _) in &self.ligas {
                novo[a as usize] += n[b as usize];
                novo[b as usize] += n[a as usize];
            }
            let mut quantos = vec![1.0; n.len()];
            for &(a, b, _) in &self.ligas {
                quantos[a as usize] += 1.0;
                quantos[b as usize] += 1.0;
            }
            for (n, q) in novo.iter_mut().zip(&quantos) {
                *n /= *q;
            }
            n = novo;
        }
        n.into_iter().map(DVec3::normalize_or_zero).collect()
    }

    /// Parede no meio de cada retalho, em mm.
    pub fn espessuras(&self, arvore: &Arvore) -> Vec<f64> {
        const LONGE: f64 = 60.0;
        self.lista
            .par_iter()
            .map(|r| {
                let c = arvore.cantos(r.face).iter().sum::<DVec3>() / 3.0;
                let n = if r.normal == DVec3::ZERO {
                    arvore.normal(r.face)
                } else {
                    r.normal
                };
                let b = arvore.raio(c - n * 1e-3, -n, LONGE);
                b.map_or(LONGE, |b| b.distancia.max(0.05))
            })
            .collect()
    }
}

/// O quanto dividir.
#[derive(Clone, Copy, Debug)]
pub struct Ajuste {
    /// Parte menor do que isto se junta com a vizinha, em mm².
    pub menor: f64,
    /// Área da figura, em mm²: o que é parte grande ou pequena sai dela.
    pub total: f64,
    /// Emenda que separa. Quanto menor, mais partes.
    pub corte: f64,
}

/// Força da emenda entre dois retalhos, de 0 (lisa) a mais ou menos 1,5.
fn emenda(a: &Retalho, b: &Retalho) -> f64 {
    let angulo = a.normal.dot(b.normal).clamp(-1.0, 1.0).acos().to_degrees();
    // Vinco para dentro separa partes; quina para fora quase sempre é da mesma.
    let para_dentro = (b.normal - a.normal).dot(b.centro - a.centro) < 0.0;
    let vinco = if para_dentro {
        ((angulo - 12.0) / 50.0).clamp(0.0, 1.0)
    } else {
        0.35 * ((angulo - 30.0) / 60.0).clamp(0.0, 1.0)
    };
    let cor = (a.cor.distance(b.cor) / 0.13).min(1.2);
    let material = if a.material == b.material { 0.0 } else { 1.0 };
    vinco.max(cor).max(material)
}

#[derive(Clone, Default)]
struct Grupo {
    area: f64,
    cor: DVec3,
    /// Soma do logaritmo da espessura, pesada pela área.
    parede: f64,
    versao: u32,
    /// Vizinho: mm de contato e a soma da força da emenda.
    ligas: BTreeMap<u32, (f64, f64)>,
}

#[derive(PartialEq)]
struct Par(f64, u32, u32, u32, u32);

impl Eq for Par {}

impl PartialOrd for Par {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}

impl Ord for Par {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        let chave = |p: &Self| (p.1, p.2, p.3, p.4);
        self.0.total_cmp(&o.0).then(chave(self).cmp(&chave(o)))
    }
}

/// Emenda média entre dois grupos, contando a diferença de cor e de grossura do
/// conjunto: um pescoço liso não tem vinco nenhum, mas é bem mais fino.
fn forca(a: &Grupo, b: &Grupo, (mm, soma): (f64, f64)) -> f64 {
    let media = |g: &Grupo| g.parede / g.area.max(1e-9);
    let grossura = ((media(a) - media(b)).abs() - 0.45).max(0.0) * 0.55;
    let cor = |g: &Grupo| g.cor / g.area.max(1e-9);
    let tom = (cor(a).distance(cor(b)) - 0.05).max(0.0) * 3.0;
    soma / mm.max(1e-9) + grossura.min(0.6) + tom.min(0.8)
}

/// Junta os retalhos em partes. Devolve a parte de cada retalho, sem buracos na
/// contagem.
pub fn juntar(r: &Retalhos, espessura: &[f64], a: Ajuste) -> Vec<u32> {
    let mut g: Vec<Grupo> = r
        .lista
        .iter()
        .zip(espessura)
        .map(|(r, e)| Grupo {
            area: r.area,
            cor: r.cor * r.area,
            parede: e.ln() * r.area,
            ..Grupo::default()
        })
        .collect();
    for &(x, y, mm) in &r.ligas {
        let f = emenda(&r.lista[x as usize], &r.lista[y as usize]) * mm;
        g[x as usize].ligas.insert(y, (mm, f));
        g[y as usize].ligas.insert(x, (mm, f));
    }
    let mut dono: Vec<u32> = (0..g.len() as u32).collect();
    // Na primeira volta só junta o que combina. Na segunda, a sobra miúda vai
    // para a vizinha mais parecida, combine ou não.
    for miudas in [false, true] {
        let par = |g: &[Grupo], x: u32, y: u32| {
            let (x, y) = (x.min(y), x.max(y));
            let (p, q) = (&g[x as usize], &g[y as usize]);
            // Entre duas partes grandes, uma emenda fraca já separa. Uma pequena só fica
            // sozinha quando a emenda é forte.
            let peso = (p.area.min(q.area) / a.total.max(1e-9)).sqrt();
            Reverse(Par(
                forca(p, q, p.ligas[&y]) * peso,
                x,
                y,
                p.versao,
                q.versao,
            ))
        };
        let mut fila: BinaryHeap<_> = (0..g.len() as u32)
            .flat_map(|x| g[x as usize].ligas.keys().map(move |&y| (x, y)))
            .filter(|(x, y)| x < y)
            .map(|(x, y)| par(&g, x, y))
            .collect();
        while let Some(Reverse(Par(f, x, y, vx, vy))) = fila.pop() {
            let (p, q) = (&g[x as usize], &g[y as usize]);
            if p.versao == u32::MAX || q.versao == u32::MAX || !p.ligas.contains_key(&y) {
                continue;
            }
            if (p.versao, q.versao) != (vx, vy) {
                // Um dos dois cresceu desde a conta: se a emenda pesa mais agora, ela
                // volta para a fila no lugar certo.
                let agora = par(&g, x, y);
                if agora.0.0 > f {
                    fila.push(agora);
                    continue;
                }
            }
            let junta = if miudas {
                p.area.min(q.area) < a.menor
            } else {
                f <= a.corte
            };
            if !junta {
                continue;
            }
            // O que tem mais vizinhos fica: mudar os do outro custa menos.
            let (fica, sai) = if p.ligas.len() >= q.ligas.len() {
                (x, y)
            } else {
                (y, x)
            };
            let velho = std::mem::take(&mut g[sai as usize]);
            g[sai as usize].versao = u32::MAX;
            dono[sai as usize] = fica;
            let herdadas: Vec<u32> = velho.ligas.keys().copied().filter(|&z| z != fica).collect();
            for (&z, &(mm, s)) in velho.ligas.iter().filter(|l| *l.0 != fica) {
                g[z as usize].ligas.remove(&sai);
                for (de, para) in [(z, fica), (fica, z)] {
                    let l = g[de as usize].ligas.entry(para).or_default();
                    *l = (l.0 + mm, l.1 + s);
                }
            }
            let n = &mut g[fica as usize];
            n.ligas.remove(&sai);
            n.area += velho.area;
            n.cor += velho.cor;
            n.parede += velho.parede;
            n.versao += 1;
            for z in herdadas {
                fila.push(par(&g, fica, z));
            }
        }
    }
    let raiz = |mut i: u32| {
        while dono[i as usize] != i {
            i = dono[i as usize];
        }
        i
    };
    let mut numero = BTreeMap::new();
    (0..dono.len() as u32)
        .map(|i| {
            let n = numero.len() as u32;
            *numero.entry(raiz(i)).or_insert(n)
        })
        .collect()
}

/// Leva cada fronteira para cima do vinco ou da troca de cor mais perto dela.
pub fn acertar_bordas(pele: &Pele, tinta: Tinta, partes: &mut [u32], faixa: f64) {
    // O miolo de cada parte fica; a faixa em volta da fronteira é disputada.
    let mut origens = Vec::new();
    for f in 0..partes.len() as u32 {
        if partes[f as usize] == u32::MAX {
            continue;
        }
        let borda = pele
            .vizinhas(f)
            .any(|(g, _)| partes[g as usize] != partes[f as usize]);
        if borda {
            origens.extend(pele.vertices(f).map(|v| (v, 0.0)));
        }
    }
    let d = pele.andar(&origens, faixa, &|_| true);
    let na_faixa = |f: u32| pele.vertices(f).iter().any(|&v| d[v as usize] <= faixa);
    let antes = partes.to_vec();
    let mut fila = BinaryHeap::new();
    let mut custo = vec![f64::INFINITY; partes.len()];
    let miolo: Vec<bool> = (0..partes.len() as u32).map(|f| !na_faixa(f)).collect();
    // Parte sem miolo sumiria da disputa: ela fica inteira como estava.
    let mut tem_miolo = BTreeSet::new();
    for f in 0..partes.len() {
        if miolo[f] {
            tem_miolo.insert(antes[f]);
        }
    }
    for f in 0..partes.len() as u32 {
        let p = antes[f as usize];
        if p == u32::MAX {
            continue;
        }
        if miolo[f as usize] || !tem_miolo.contains(&p) {
            custo[f as usize] = 0.0;
            fila.push(Reverse(Passo(0.0, f)));
        }
    }
    let mut pronta = vec![false; partes.len()];
    while let Some(Reverse(Passo(c, f))) = fila.pop() {
        if std::mem::replace(&mut pronta[f as usize], true) {
            continue;
        }
        let (n, m) = (pele.normal(f), pele.centro(f));
        for (g, _) in pele.vizinhas(f) {
            if pronta[g as usize] || antes[g as usize] == u32::MAX {
                continue;
            }
            let (k, o) = (pele.normal(g), pele.centro(g));
            let passo = m.distance(o).max(1e-6);
            let vira = if (k - n).dot(o - m) < 0.0 {
                (k - n).length()
            } else {
                0.0
            };
            let cor = tinta.cor(f).distance(tinta.cor(g));
            let outro = f64::from(u8::from(tinta.material(f) != tinta.material(g)));
            // Andar no liso é barato; cruzar vinco, cor ou material custa caro.
            let novo = c + passo * 0.2 + vira * 2.0 + cor * 20.0 + outro * 10.0;
            if novo < custo[g as usize] {
                custo[g as usize] = novo;
                partes[g as usize] = partes[f as usize];
                fila.push(Reverse(Passo(novo, g)));
            }
        }
    }
}

/// Corta a área em partes. Devolve a de cada face, contando de zero, ou
/// `u32::MAX` fora dela.
pub fn dividir(
    pele: &Pele,
    arvore: &Arvore,
    onde: &[bool],
    tinta: Tinta,
    lado: f64,
    a: Ajuste,
) -> Vec<u32> {
    let r = Retalhos::novos(pele, onde, tinta, lado);
    let dos_retalhos = juntar(&r, &r.espessuras(arvore), a);
    let mut partes: Vec<u32> = r
        .da_face
        .iter()
        .map(|&i| dos_retalhos.get(i as usize).copied().unwrap_or(u32::MAX))
        .collect();
    acertar_bordas(pele, tinta, &mut partes, lado);
    partes
}
