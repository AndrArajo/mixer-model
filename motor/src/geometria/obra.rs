//! A malha enquanto é mudada: em coordenadas da cena, com conta em `f64`, e levando
//! junto cor, UV, material e aresta viva. Quem não foi tocado volta igual, até a última
//! casa.

use crate::{Cena, Malha, SEM_ARESTA, Vizinhanca, defeitos::Grupos, poligono};
use glam::DVec3;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Um lado da borda de uma área: a face de dentro, qual lado dela e os vértices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lado {
    pub face: u32,
    pub k: usize,
    pub de: u32,
    pub ate: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Obra {
    pub p: Vec<DVec3>,
    pub t: Vec<[u32; 3]>,
    pub uv: Vec<[[f32; 2]; 3]>,
    pub material: Vec<u16>,
    pub regiao: Vec<u16>,
    pub regioes: Vec<String>,
    pub cor: Vec<[u8; 4]>,
    pub mascara: Vec<f32>,
    pub vivas: BTreeSet<[u32; 2]>,
    /// Faces que saem quando a obra acaba. Até lá servem de modelo para as novas.
    pub mortas: Vec<bool>,
    /// Como o vértice estava no arquivo e o lugar dele na cena.
    antes: Vec<Option<([f32; 3], DVec3)>>,
    /// Vértices que já não tinham face nenhuma.
    soltos: Vec<bool>,
    /// Faces em volta de cada vértice, para quem corta aos poucos. Ver [`Obra::rodear`].
    roda: Option<Roda>,
}

/// As faces em volta dos vértices: de todos, ou só dos que estão perto do trabalho.
#[derive(Clone, Debug)]
enum Roda {
    Toda(Vec<Vec<u32>>),
    Perto(HashMap<u32, Vec<u32>>),
}

impl Roda {
    fn de(&self, v: u32) -> Option<&Vec<u32>> {
        match self {
            Self::Toda(r) => r.get(v as usize),
            Self::Perto(r) => r.get(&v),
        }
    }

    fn por(&mut self, v: u32, f: u32) {
        let l = match self {
            Self::Toda(r) => r.get_mut(v as usize),
            Self::Perto(r) => r.get_mut(&v),
        };
        l.into_iter().for_each(|l| l.push(f));
    }

    fn novo(&mut self, v: u32) {
        match self {
            Self::Toda(r) => r.push(vec![]),
            Self::Perto(r) => drop(r.insert(v, vec![])),
        }
    }
}

pub fn par(a: u32, b: u32) -> [u32; 2] {
    [a.min(b), a.max(b)]
}

#[allow(clippy::cast_possible_truncation)]
pub fn em_f32(p: DVec3) -> [f32; 3] {
    p.to_array().map(|c| c as f32)
}

/// Pesos dos três cantos que dão o ponto `p`, no plano do triângulo.
pub fn baricentro(p: DVec3, [a, b, c]: [DVec3; 3]) -> [f64; 3] {
    let (u, v, w) = (b - a, c - a, p - a);
    let (uu, uv, vv) = (u.dot(u), u.dot(v), v.dot(v));
    let (wu, wv) = (w.dot(u), w.dot(v));
    let d = uu * vv - uv * uv;
    if d <= 0.0 {
        return [1.0, 0.0, 0.0];
    }
    let (s, t) = ((vv * wu - uv * wv) / d, (uu * wv - uv * wu) / d);
    [1.0 - s - t, s, t]
}

impl Obra {
    /// Uma malha nova, com os pontos na conta inteira, sem passar por `f32`.
    pub fn feita(p: Vec<DVec3>, t: Vec<[u32; 3]>) -> Self {
        Self {
            mortas: vec![false; t.len()],
            antes: vec![None; p.len()],
            soltos: vec![false; p.len()],
            p,
            t,
            ..Self::default()
        }
    }

    pub fn de(m: &Malha) -> Self {
        let p: Vec<DVec3> = (m.posicoes.iter())
            .map(|p| DVec3::from(p.map(f64::from)))
            .collect();
        let mut soltos = vec![true; p.len()];
        m.triangulos
            .iter()
            .flatten()
            .for_each(|&v| soltos[v as usize] = false);
        Self {
            antes: m
                .posicoes
                .iter()
                .copied()
                .zip(p.iter().copied())
                .map(Some)
                .collect(),
            mortas: vec![false; m.triangulos.len()],
            p,
            t: m.triangulos.clone(),
            uv: m.uv.clone(),
            material: m.material.clone(),
            regiao: m.regiao.clone(),
            regioes: m.regioes.clone(),
            cor: m.cor.clone(),
            mascara: m.mascara.clone(),
            vivas: BTreeSet::new(),
            soltos,
            roda: None,
        }
    }

    pub fn abrir(cena: &Cena, i: usize) -> Self {
        let o = &cena.objetos[i];
        let m = cena.matriz(i);
        let mut s = Self::de(&o.malha);
        s.vivas = o.arestas_vivas.iter().copied().collect();
        for (p, a) in s.p.iter_mut().zip(&mut s.antes) {
            *p = m.transform_point3(*p);
            if let Some(a) = a {
                a.1 = *p;
            }
        }
        if m.matrix3.determinant() < 0.0 {
            s.avesso();
        }
        s
    }

    /// Quem não tem face nenhuma deixa de ser guardado.
    pub fn sem_soltos(&mut self) {
        self.soltos.fill(false);
    }

    /// A peça saiu do lugar: nenhum vértice guardado serve mais como estava.
    pub fn mexida(&mut self) {
        self.antes.fill(None);
    }

    /// Troca o lado de fora por o de dentro.
    pub fn avesso(&mut self) {
        self.t.iter_mut().for_each(|t| t.swap(1, 2));
        self.uv.iter_mut().for_each(|t| t.swap(1, 2));
    }

    pub fn fechar(mut self, cena: &mut Cena, i: usize) {
        self.compactar();
        let m = cena.matriz(i);
        if m.matrix3.determinant() < 0.0 {
            self.avesso();
        }
        let volta = m.inverse();
        let posicoes = (self.p.iter().zip(&self.antes)).map(|(p, a)| match a {
            Some((f, q)) if q == p => *f,
            _ => em_f32(volta.transform_point3(*p)),
        });
        let o = &mut cena.objetos[i];
        o.arestas_vivas = self.vivas.iter().copied().collect();
        o.malha = Malha {
            posicoes: posicoes.collect(),
            triangulos: self.t,
            uv: self.uv,
            material: self.material,
            cor: self.cor,
            mascara: self.mascara,
            regiao: self.regiao,
            regioes: self.regioes,
        };
    }

    /// Tira as faces mortas e os vértices que ficaram sem face.
    pub fn compactar(&mut self) {
        fn filtrar<T>(l: &mut Vec<T>, fica: &[bool]) {
            let mut n = fica.iter();
            l.retain(|_| *n.next().unwrap_or(&true));
        }
        let fica: Vec<bool> = self.mortas.iter().map(|m| !m).collect();
        filtrar(&mut self.t, &fica);
        filtrar(&mut self.uv, &fica);
        filtrar(&mut self.material, &fica);
        filtrar(&mut self.regiao, &fica);
        self.mortas = vec![false; self.t.len()];
        let mut usado = self.soltos.clone();
        usado.resize(self.p.len(), false);
        self.t
            .iter()
            .flatten()
            .for_each(|&v| usado[v as usize] = true);
        let mut novo = vec![u32::MAX; usado.len()];
        let ficam = (0..usado.len()).filter(|&v| usado[v]);
        ficam.zip(0..).for_each(|(v, n)| novo[v] = n);
        filtrar(&mut self.p, &usado);
        filtrar(&mut self.antes, &usado);
        filtrar(&mut self.soltos, &usado);
        filtrar(&mut self.cor, &usado);
        filtrar(&mut self.mascara, &usado);
        self.t
            .iter_mut()
            .flatten()
            .for_each(|v| *v = novo[*v as usize]);
        let vivas = std::mem::take(&mut self.vivas).into_iter();
        let vivas = vivas.map(|e| e.map(|v| novo.get(v as usize).copied().unwrap_or(u32::MAX)));
        let mut vivas: BTreeSet<_> = vivas.filter(|e| !e.contains(&u32::MAX)).collect();
        if !vivas.is_empty() {
            let ha: BTreeSet<_> = self.t.iter().flat_map(lados).collect();
            vivas.retain(|e| ha.contains(e));
        }
        self.vivas = vivas;
    }

    /// Só com as posições e os triângulos que valem, para as buscas.
    pub fn malha(&self) -> Malha {
        let t = self.t.iter().zip(&self.mortas);
        Malha {
            posicoes: self.p.iter().map(|p| em_f32(*p)).collect(),
            // Triângulo que repete vértice fica fora de qualquer conta de vizinhança.
            triangulos: t.map(|(t, m)| if *m { [0; 3] } else { *t }).collect(),
            ..Malha::default()
        }
    }

    pub fn vizinhanca(&self) -> Vizinhanca {
        Vizinhanca::nova(&self.malha())
    }

    /// Arestas sem as duas faces certas: abertas, com três ou com as duas viradas uma
    /// contra a outra.
    pub fn arestas_ruins(&self) -> Vec<[u32; 2]> {
        let m = self.malha();
        let viz = Vizinhanca::nova(&m);
        let certa = |i: u32, a: [u32; 2]| {
            let &[f, g] = viz.faces_da_aresta(i) else {
                return false;
            };
            let sobe = |f: u32| {
                let t = m.triangulos[f as usize];
                (0..3).any(|k| t[k] == a[0] && t[(k + 1) % 3] == a[1])
            };
            sobe(f) != sobe(g)
        };
        let l = (0..).zip(viz.arestas()).map(|(i, a)| (i, a.vertices));
        l.filter(|x| !certa(x.0, x.1)).map(|x| x.1).collect()
    }

    pub fn cantos(&self, f: u32) -> [DVec3; 3] {
        self.t[f as usize].map(|v| self.p[v as usize])
    }

    /// Para onde a face olha, com o dobro da área dela.
    pub fn vetor(&self, f: u32) -> DVec3 {
        let [a, b, c] = self.cantos(f);
        (b - a).cross(c - a)
    }

    pub fn normal(&self, f: u32) -> DVec3 {
        self.vetor(f).normalize_or_zero()
    }

    /// Para onde cada vértice olha, contando só as faces de `sel`, cada uma com o peso
    /// do ângulo dela.
    pub fn normais(&self, sel: &dyn Fn(u32) -> bool) -> Vec<DVec3> {
        let mut l = vec![DVec3::ZERO; self.p.len()];
        for f in (0..self.t.len() as u32).filter(|&f| !self.mortas[f as usize] && sel(f)) {
            let (n, p) = (self.normal(f), self.cantos(f));
            for k in 0..3 {
                let (u, v) = (p[(k + 1) % 3] - p[k], p[(k + 2) % 3] - p[k]);
                l[self.t[f as usize][k] as usize] += n * u.cross(v).length().atan2(u.dot(v));
            }
        }
        l.into_iter().map(DVec3::normalize_or_zero).collect()
    }

    /// Vértice novo com a cor e a máscara misturadas dos que estão em `de`.
    pub fn novo(&mut self, p: DVec3, de: &[(u32, f64)]) -> u32 {
        self.p.push(p);
        self.antes.push(None);
        self.soltos.push(false);
        if let Some(r) = &mut self.roda {
            r.novo(self.p.len() as u32 - 1);
        }
        if !self.cor.is_empty() {
            let c = [0, 1, 2, 3].map(|i| {
                let l = de
                    .iter()
                    .map(|&(v, w)| f64::from(self.cor[v as usize][i]) * w);
                l.sum::<f64>().round().clamp(0.0, 255.0) as u8
            });
            self.cor.push(if de.is_empty() { [255; 4] } else { c });
        }
        if !self.mascara.is_empty() {
            let m = de
                .iter()
                .map(|&(v, w)| f64::from(self.mascara[v as usize]) * w);
            self.mascara.push(m.sum::<f64>().clamp(0.0, 1.0) as f32);
        }
        self.p.len() as u32 - 1
    }

    /// Outro vértice no mesmo lugar.
    pub fn copia(&mut self, v: u32) -> u32 {
        self.novo(self.p[v as usize], &[(v, 1.0)])
    }

    pub fn entre(&mut self, a: u32, b: u32, t: f64) -> u32 {
        let p = self.p[a as usize].lerp(self.p[b as usize], t);
        self.novo(p, &[(a, 1.0 - t), (b, t)])
    }

    /// Triângulo novo com o material, a região e a pintura de `modelo`. Vale o lugar
    /// dos vértices agora: ponha a face antes de levar os vértices dela.
    pub fn por(&mut self, t: [u32; 3], modelo: Option<u32>) -> u32 {
        let m = modelo.map(|m| m as usize);
        if !self.uv.is_empty() {
            let uv = m.map_or([[0.0; 2]; 3], |m| {
                let (cantos, uv) = (self.cantos(m as u32), self.uv[m]);
                t.map(|v| {
                    if let Some(k) = (0..3).find(|&k| self.t[m][k] == v) {
                        return uv[k];
                    }
                    let b = baricentro(self.p[v as usize], cantos);
                    [0, 1].map(|i| (0..3).map(|k| f64::from(uv[k][i]) * b[k]).sum::<f64>() as f32)
                })
            });
            self.uv.push(uv);
        }
        if !self.material.is_empty() {
            self.material.push(m.map_or(0, |m| self.material[m]));
        }
        if !self.regiao.is_empty() {
            self.regiao
                .push(m.map_or(crate::SEM_REGIAO, |m| self.regiao[m]));
        }
        let f = self.t.len() as u32;
        if let Some(r) = &mut self.roda {
            t.iter().for_each(|&v| r.por(v, f));
        }
        self.t.push(t);
        self.mortas.push(false);
        f
    }

    /// Passa a saber as faces em volta de cada vértice, e segue sabendo a cada corte.
    pub fn rodear(&mut self) {
        let mut r = vec![vec![]; self.p.len()];
        for (f, t) in self.t.iter().enumerate().filter(|x| !self.mortas[x.0]) {
            t.iter().for_each(|&v| r[v as usize].push(f as u32));
        }
        self.roda = Some(Roda::Toda(r));
    }

    /// O mesmo, já pronto só perto das faces dadas. Longe delas cada pergunta percorre a
    /// malha.
    pub fn rodear_perto(&mut self, faces: &[u32]) {
        let mut quais = vec![false; self.p.len()];
        let l = faces.iter().flat_map(|&f| self.t[f as usize]);
        l.for_each(|v| quais[v as usize] = true);
        for _ in 0..2 {
            let toca = |t: &&[u32; 3]| t.iter().any(|&v| quais[v as usize]);
            let l: Vec<[u32; 3]> = self.t.par_iter().filter(toca).copied().collect();
            l.iter().flatten().for_each(|&v| quais[v as usize] = true);
        }
        let l = (0..quais.len() as u32).filter(|&v| quais[v as usize]);
        let mut r: HashMap<u32, Vec<u32>> = l.map(|v| (v, vec![])).collect();
        for (f, t) in self.t.iter().enumerate().filter(|x| !self.mortas[x.0]) {
            for v in t.iter().filter(|v| quais[**v as usize]) {
                r.entry(*v).or_default().push(f as u32);
            }
        }
        self.roda = Some(Roda::Perto(r));
    }

    /// As faces vivas em volta do vértice, depois de [`Obra::rodear`].
    pub fn em_volta(&self, v: u32) -> Vec<u32> {
        let Some(r) = &self.roda else { return vec![] };
        if let Some(l) = r.de(v) {
            let l = l.iter().copied();
            return l.filter(|&f| !self.mortas[f as usize]).collect();
        }
        let l = (0..self.t.len() as u32).into_par_iter();
        l.filter(|&f| !self.mortas[f as usize] && self.t[f as usize].contains(&v))
            .collect()
    }

    /// Parte uma aresta só no vértice `x`, sem percorrer a malha toda.
    pub fn partir_uma(&mut self, a: u32, b: u32, x: u32) {
        for f in self.em_volta(a) {
            let t = self.t[f as usize];
            let Some(k) = (0..3).find(|&k| par(t[k], t[(k + 1) % 3]) == par(a, b)) else {
                continue;
            };
            let [p, q, r] = [t[k], t[(k + 1) % 3], t[(k + 2) % 3]];
            self.por([p, x, r], Some(f));
            self.por([x, q, r], Some(f));
            self.matar(f);
        }
        if self.vivas.remove(&par(a, b)) {
            self.vivas.extend([par(a, x), par(b, x)]);
        }
    }

    /// UV do vértice `v` na face `f`, se ele é canto dela.
    pub fn uv_no(&self, v: u32, f: u32) -> Option<[f32; 2]> {
        let k = self.t[f as usize].iter().position(|&x| x == v)?;
        Some(self.uv.get(f as usize)?[k])
    }

    /// Tampa um laço de vértices, com os furos dele se houver.
    pub fn poligono(
        &mut self,
        fora: &[u32],
        furos: &[Vec<u32>],
        modelo: Option<u32>,
    ) -> Option<()> {
        let pontos = |l: &[u32]| -> Vec<DVec3> { l.iter().map(|&v| self.p[v as usize]).collect() };
        let l = pontos(fora);
        let n = poligono::normal_do_laco(&l);
        let furos_p: Vec<_> = furos.iter().map(|f| pontos(f)).collect();
        let t = poligono::triangular(&l, &furos_p, n)?;
        let todos: Vec<u32> = fora.iter().chain(furos.iter().flatten()).copied().collect();
        for t in t {
            self.por(t.map(|i| todos[i]), modelo);
        }
        Some(())
    }

    pub fn matar(&mut self, f: u32) {
        self.mortas[f as usize] = true;
    }

    /// Lados em que as faces de `sel` acabam: do outro lado não há face de `sel`.
    pub fn borda(&self, sel: &[bool]) -> Vec<Lado> {
        self.borda_dos(&|f| sel.get(f as usize).filter(|s| **s).map(|_| 0))
    }

    /// Lados em que cada grupo de faces acaba.
    pub fn borda_dos(&self, grupo: &dyn Fn(u32) -> Option<u32>) -> Vec<Lado> {
        let viz = self.vizinhanca();
        let mut l = Vec::new();
        for f in (0..self.t.len() as u32).filter(|&f| !self.mortas[f as usize]) {
            let Some(meu) = grupo(f) else { continue };
            for (k, a) in viz.arestas_da_face(f).into_iter().enumerate() {
                let dentro = |&g: &&u32| grupo(*g) == Some(meu);
                if a != SEM_ARESTA && viz.faces_da_aresta(a).iter().filter(dentro).count() == 1 {
                    let t = self.t[f as usize];
                    let (de, ate) = (t[k], t[(k + 1) % 3]);
                    l.push(Lado {
                        face: f,
                        k,
                        de,
                        ate,
                    });
                }
            }
        }
        l
    }

    /// Abre a malha nas arestas `cortes`. Em volta de cada vértice, cada leque de faces
    /// que ficou solto ganha um vértice só dele. Com `sai`, quem ganha é sempre o leque
    /// dessas faces; sem, o primeiro leque fica com o vértice que havia.
    pub fn descosturar(&mut self, cortes: &BTreeSet<[u32; 2]>, sai: Option<&[bool]>) {
        let viz = self.vizinhanca();
        let mut g = Grupos::novo(self.t.len() * 3);
        for (a, aresta) in viz.arestas().iter().enumerate() {
            if cortes.contains(&aresta.vertices) {
                continue;
            }
            let l = viz.faces_da_aresta(a as u32);
            for &v in &aresta.vertices {
                let canto = |f: u32| 3 * f + self.canto(f, v) as u32;
                l.windows(2).for_each(|w| g.unir(canto(w[0]), canto(w[1])));
            }
        }
        let mexe: BTreeSet<u32> = cortes.iter().flatten().copied().collect();
        let mut dono: HashMap<(u32, u32), u32> = HashMap::new();
        let mut tem = BTreeSet::new();
        for &v in &mexe {
            for &f in viz.faces_do_vertice(v) {
                let k = self.canto(f, v);
                let raiz = g.raiz(3 * f + k as u32);
                let sai = sai.map(|s| s.get(f as usize) == Some(&true));
                let novo = *dono.entry((v, raiz)).or_insert_with(|| match sai {
                    Some(false) => v,
                    None if tem.insert(v) => v,
                    _ => self.novo(self.p[v as usize], &[(v, 1.0)]),
                });
                self.t[f as usize][k] = novo;
            }
        }
    }

    fn canto(&self, f: u32, v: u32) -> usize {
        self.t[f as usize].iter().position(|&x| x == v).unwrap_or(0)
    }

    /// Parte arestas: cada uma de `novos` ganha o vértice dado no meio, e as faces dela
    /// são cortadas por ali. Duas partidas na mesma face ficam ligadas por uma aresta.
    ///
    /// Devolve cada face nova com aquela de onde ela saiu.
    pub fn partir(&mut self, novos: &BTreeMap<[u32; 2], u32>) -> Vec<(u32, u32)> {
        let mut feitas = Vec::new();
        for f in 0..self.t.len() as u32 {
            if self.mortas[f as usize] {
                continue;
            }
            let t = self.t[f as usize];
            let m = [0, 1, 2].map(|k| novos.get(&par(t[k], t[(k + 1) % 3])).copied());
            let faces: Vec<[u32; 3]> = match m {
                [None, None, None] => continue,
                [Some(x), Some(y), Some(z)] => {
                    vec![[t[0], x, z], [x, t[1], y], [z, y, t[2]], [x, y, z]]
                }
                _ => {
                    // Gira até a primeira partida ser o lado 0 e a que falta, o lado 2.
                    let g = (0..3).find(|&g| m[g].is_some() && m[(g + 2) % 3].is_none());
                    let g = g.unwrap_or(0);
                    let v = [t[g], t[(g + 1) % 3], t[(g + 2) % 3]];
                    let x = m[g].unwrap_or(v[0]);
                    match m[(g + 1) % 3] {
                        None => vec![[v[0], x, v[2]], [x, v[1], v[2]]],
                        Some(y) => {
                            let d =
                                |a: u32, b: u32| self.p[a as usize].distance(self.p[b as usize]);
                            let mut l = vec![[x, v[1], y]];
                            if d(v[0], y) <= d(x, v[2]) {
                                l.extend([[v[0], x, y], [v[0], y, v[2]]]);
                            } else {
                                l.extend([[v[0], x, v[2]], [x, y, v[2]]]);
                            }
                            l
                        }
                    }
                }
            };
            for t in faces {
                feitas.push((self.por(t, Some(f)), f));
            }
            self.matar(f);
        }
        for (e, &v) in novos {
            if self.vivas.remove(e) {
                self.vivas.extend(e.map(|x| par(x, v)));
            }
        }
        feitas
    }

    /// Junta vértices: cada um vira o que `para` disser. Face que perde um canto morre.
    pub fn trocar(&mut self, para: &[u32]) {
        self.roda = None;
        for (t, m) in self.t.iter_mut().zip(&mut self.mortas) {
            *t = t.map(|v| para[v as usize]);
            *m = *m || t[0] == t[1] || t[1] == t[2] || t[2] == t[0];
        }
        let l = std::mem::take(&mut self.vivas).into_iter();
        let l = l.map(|[a, b]| par(para[a as usize], para[b as usize]));
        self.vivas = l.filter(|e| e[0] != e[1]).collect();
    }

    /// Junta outra malha a esta.
    pub fn juntar(&mut self, o: &Self) -> u32 {
        self.roda = None;
        let base = self.p.len() as u32;
        let (nv, nt) = (self.p.len(), self.t.len());
        self.p.extend(&o.p);
        self.antes.extend(o.p.iter().map(|_| None));
        self.soltos.extend(&o.soltos);
        self.t.extend(o.t.iter().map(|t| t.map(|v| v + base)));
        self.mortas.extend(&o.mortas);
        self.vivas
            .extend(o.vivas.iter().map(|e| e.map(|v| v + base)));
        emendar(&mut self.uv, &o.uv, nt, o.t.len(), [[0.0; 2]; 3]);
        emendar(&mut self.material, &o.material, nt, o.t.len(), 0);
        emendar(&mut self.cor, &o.cor, nv, o.p.len(), [255; 4]);
        emendar(&mut self.mascara, &o.mascara, nv, o.p.len(), 0.0);
        let muda: Vec<u16> = (o.regioes.iter())
            .map(|r| {
                let i = self.regioes.iter().position(|x| x == r);
                i.unwrap_or_else(|| {
                    self.regioes.push(r.clone());
                    self.regioes.len() - 1
                }) as u16
            })
            .collect();
        let regiao: Vec<u16> = (o.regiao.iter())
            .map(|&r| {
                muda.get(usize::from(r))
                    .copied()
                    .unwrap_or(crate::SEM_REGIAO)
            })
            .collect();
        emendar(&mut self.regiao, &regiao, nt, o.t.len(), crate::SEM_REGIAO);
        base
    }

    /// Os furos da peça, cada um como laço de vértices no sentido que falta tampar.
    /// Laço que passa duas vezes no mesmo vértice é partido em dois.
    pub fn furos(&self) -> Vec<Vec<u32>> {
        let sel: Vec<bool> = self.mortas.iter().map(|m| !m).collect();
        // Andar ao contrário da face deixa a tampa olhando para fora.
        lacos(self.borda(&sel).iter().map(|l| [l.ate, l.de]))
    }
}

fn emendar<T: Copy>(l: &mut Vec<T>, o: &[T], antes: usize, mais: usize, vazio: T) {
    if l.is_empty() && o.is_empty() {
        return;
    }
    l.resize(antes, vazio);
    l.extend(o);
    l.resize(antes + mais, vazio);
}

/// Os três lados de um triângulo, sem direção.
pub fn lados(t: &[u32; 3]) -> [[u32; 2]; 3] {
    [par(t[0], t[1]), par(t[1], t[2]), par(t[2], t[0])]
}

/// Emenda lados soltos em laços fechados. O que não fecha fica de fora.
pub fn lacos(l: impl Iterator<Item = [u32; 2]>) -> Vec<Vec<u32>> {
    let mut segue: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    l.for_each(|[a, b]| segue.entry(a).or_default().push(b));
    let mut saida = Vec::new();
    while let Some((&inicio, _)) = segue.iter().find(|x| !x.1.is_empty()) {
        let mut caminho = vec![inicio];
        while let Some(v) = (caminho.last()).and_then(|v| segue.get_mut(v)?.pop()) {
            if let Some(i) = caminho.iter().position(|&x| x == v) {
                saida.push(caminho.split_off(i));
            }
            caminho.push(v);
        }
        segue.retain(|_, l| !l.is_empty());
    }
    saida.retain(|l| l.len() >= 3);
    saida
}
