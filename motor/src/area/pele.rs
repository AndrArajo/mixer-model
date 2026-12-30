//! A pele de uma peça: quem encosta em quem e quanto se anda por cima dela.
//! Toda área cresce por aqui, e nunca pelo ar: assim ela não pega o dedo vizinho
//! nem o outro lado da parede.

use crate::{Malha, Vizinhanca, defeitos::Grupos, soldar};
use glam::DVec3;
use std::{
    borrow::Cow,
    cmp::Reverse,
    collections::{BTreeMap, BinaryHeap, HashMap},
};

/// Um sim ou não por triângulo.
pub type Faces = Vec<bool>;

pub struct Pele<'a> {
    /// Com os vértices do mesmo lugar juntos: a costura da textura não separa.
    malha: Cow<'a, Malha>,
    viz: Vizinhanca,
    /// Os triângulos como vieram no arquivo.
    do_arquivo: &'a [[u32; 3]],
}

/// Distância em ordem, para a fila andar sempre do mais perto para o mais longe.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Passo(pub f64, pub u32);

impl Eq for Passo {}

impl PartialOrd for Passo {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}

impl Ord for Passo {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&o.0).then(self.1.cmp(&o.1))
    }
}

impl<'a> Pele<'a> {
    pub fn nova(malha: &'a Malha) -> Self {
        let do_arquivo = &malha.triangulos[..];
        let (posicoes, novo) = soldar(&malha.posicoes);
        let malha = if posicoes.len() == malha.posicoes.len() {
            Cow::Borrowed(malha)
        } else {
            let troca = |t: &[u32; 3]| t.map(|v| novo[v as usize]);
            Cow::Owned(Malha {
                posicoes,
                triangulos: malha.triangulos.iter().map(troca).collect(),
                ..Malha::default()
            })
        };
        let viz = Vizinhanca::nova(&malha);
        Self {
            malha,
            viz,
            do_arquivo,
        }
    }

    pub fn faces(&self) -> usize {
        self.malha.triangulos.len()
    }

    pub fn cantos(&self, face: u32) -> [DVec3; 3] {
        self.malha.cantos(face as usize).map(DVec3::from)
    }

    pub fn centro(&self, face: u32) -> DVec3 {
        self.cantos(face).iter().sum::<DVec3>() / 3.0
    }

    /// Para onde a face olha, com o tamanho da área dela.
    pub fn vetor(&self, face: u32) -> DVec3 {
        let [a, b, c] = self.cantos(face);
        (b - a).cross(c - a) / 2.0
    }

    pub fn normal(&self, face: u32) -> DVec3 {
        self.vetor(face).normalize_or_zero()
    }

    pub fn area(&self, face: u32) -> f64 {
        self.vetor(face).length()
    }

    /// Faces do outro lado de cada aresta, com o comprimento da aresta.
    pub fn vizinhas(&self, face: u32) -> impl Iterator<Item = (u32, f64)> + '_ {
        let lados = self.viz.arestas_da_face(face).into_iter();
        lados
            .filter(|&a| a != crate::SEM_ARESTA)
            .flat_map(move |a| {
                let [p, q] = self.viz.arestas()[a as usize].vertices;
                let mm = self.ponto(p).distance(self.ponto(q));
                let faces = self.viz.faces_da_aresta(a).iter().copied();
                faces.filter(move |&f| f != face).map(move |f| (f, mm))
            })
    }

    /// Faces do outro lado de cada aresta, com os dois vértices que elas dividem.
    pub fn lados(&self, face: u32) -> impl Iterator<Item = (u32, [u32; 2])> + '_ {
        let l = self.viz.arestas_da_face(face).into_iter();
        l.filter(|&a| a != crate::SEM_ARESTA).flat_map(move |a| {
            let v = self.viz.arestas()[a as usize].vertices;
            let faces = self.viz.faces_da_aresta(a).iter().copied();
            faces.filter(move |&f| f != face).map(move |f| (f, v))
        })
    }

    fn arestas(&self, face: u32) -> impl Iterator<Item = &crate::Aresta> {
        let l = self.viz.arestas_da_face(face).into_iter();
        l.filter(|&a| a != crate::SEM_ARESTA)
            .map(|a| &self.viz.arestas()[a as usize])
    }

    /// Se a face encosta num furo.
    pub fn na_borda(&self, face: u32) -> bool {
        self.arestas(face).any(crate::Aresta::e_borda)
    }

    /// Quantos contornos abertos passam por estas faces: um furo conta uma vez, seja qual for o
    /// tamanho dele.
    pub fn contornos(&self, faces: impl Iterator<Item = u32>) -> usize {
        fn raiz(de: &mut BTreeMap<u32, u32>, mut v: u32) -> u32 {
            // Encurta o caminho enquanto anda: um furo grande tem milhares de pontos.
            while let Some(&p) = de.get(&v).filter(|p| **p != v) {
                let q = de.get(&p).copied().unwrap_or(p);
                de.insert(v, q);
                v = q;
            }
            de.insert(v, v);
            v
        }
        let mut de = BTreeMap::new();
        for a in faces.flat_map(|f| self.arestas(f)).filter(|a| a.e_borda()) {
            let [p, q] = a.vertices.map(|v| raiz(&mut de, v));
            de.insert(p.max(q), p.min(q));
        }
        de.iter().filter(|(v, p)| v == p).count()
    }

    /// Se três ou mais faces dividem uma aresta desta.
    pub fn em_aresta_ruim(&self, face: u32) -> bool {
        self.arestas(face).any(crate::Aresta::e_ramificada)
    }

    /// Os três vértices da face, com os números que [`Pele::andar`] usa.
    pub fn vertices(&self, face: u32) -> [u32; 3] {
        self.malha.triangulos[face as usize]
    }

    /// Os três vértices da face com os números do arquivo.
    pub fn do_arquivo(&self, face: u32) -> [u32; 3] {
        self.do_arquivo[face as usize]
    }

    pub fn ponto(&self, v: u32) -> DVec3 {
        DVec3::from(self.malha.posicoes[v as usize].map(f64::from))
    }

    /// Distância de cada vértice até as origens, andando só pelas faces que `pode`
    /// aceita. Quem está a mais de `ate` mm não leva adiante, e depois dele é infinita.
    pub fn andar(&self, origens: &[(u32, f64)], ate: f64, pode: &dyn Fn(u32) -> bool) -> Vec<f64> {
        let mut d = vec![f64::INFINITY; self.malha.posicoes.len()];
        let mut pronto = vec![false; d.len()];
        let mut fila = BinaryHeap::new();
        for &(v, mm) in origens {
            if mm < d[v as usize] {
                d[v as usize] = mm;
                fila.push(Reverse(Passo(mm, v)));
            }
        }
        while let Some(Reverse(Passo(mm, v))) = fila.pop() {
            if std::mem::replace(&mut pronto[v as usize], true) || mm > ate {
                continue;
            }
            for &f in self.viz.faces_do_vertice(v) {
                if !pode(f) {
                    continue;
                }
                let t = self.malha.triangulos[f as usize];
                let k = (0..3).find(|&k| t[k] == v).unwrap_or(0);
                let (a, b) = (t[(k + 1) % 3], t[(k + 2) % 3]);
                for (alvo, outro) in [(a, b), (b, a)] {
                    if pronto[alvo as usize] {
                        continue;
                    }
                    let mut novo = mm + self.ponto(v).distance(self.ponto(alvo));
                    if pronto[outro as usize] {
                        let p = [v, outro, alvo].map(|v| self.ponto(v));
                        novo = novo.min(por_dentro(p, mm, d[outro as usize]));
                    }
                    if novo < d[alvo as usize] {
                        d[alvo as usize] = novo;
                        fila.push(Reverse(Passo(novo, alvo)));
                    }
                }
            }
        }
        d
    }

    /// Faces a até `mm` do ponto `p`, que está na face `f`.
    pub fn em_volta(&self, f: u32, p: DVec3, mm: f64) -> Faces {
        let t = self.malha.triangulos[f as usize];
        let origens = t.map(|v| (v, self.ponto(v).distance(p)));
        let d = self.andar(&origens, mm, &|_| true);
        let mut l = self.ate(&d, mm);
        l[f as usize] = true;
        l
    }

    /// Faces cujo meio está a até `mm`.
    fn ate(&self, d: &[f64], mm: f64) -> Faces {
        let meio = |t: &[u32; 3]| t.iter().map(|&v| d[v as usize]).sum::<f64>() / 3.0;
        self.malha
            .triangulos
            .iter()
            .map(|t| meio(t) <= mm)
            .collect()
    }

    /// A área mais o que está a até `mm` dela, só pelas faces que `pode` aceita.
    pub fn crescer(&self, area: &[bool], mm: f64, pode: &dyn Fn(u32) -> bool) -> Faces {
        let mut origens = Vec::new();
        for (f, _) in area.iter().enumerate().filter(|x| *x.1) {
            if self.vizinhas(f as u32).any(|(g, _)| !area[g as usize]) {
                origens.extend(self.malha.triangulos[f].map(|v| (v, 0.0)));
            }
        }
        let passa = |f: u32| !area[f as usize] && pode(f);
        let d = self.andar(&origens, mm, &passa);
        let perto = self.ate(&d, mm);
        (0..area.len())
            .map(|f| area[f] || (perto[f] && pode(f as u32)))
            .collect()
    }

    /// Tira da área o que está a até `mm` de onde ela acaba.
    pub fn encolher(&self, area: &[bool], mm: f64) -> Faces {
        let resto: Faces = area.iter().map(|a| !a).collect();
        self.crescer(&resto, mm, &|_| true)
            .into_iter()
            .map(|a| !a)
            .collect()
    }

    /// Tira as pontas e tapa as reentrâncias mais estreitas que `mm`.
    pub fn alisar_borda(&self, area: &[bool], mm: f64) -> Faces {
        let todas = |_| true;
        let maior = self.crescer(area, mm, &todas);
        let menor = self.encolher(&maior, 2.0 * mm);
        self.crescer(&menor, mm, &todas)
    }

    /// Pedaços ligados da área: o de cada face (`u32::MAX` fora dela) e o tamanho
    /// de cada um em mm².
    pub fn pedacos(&self, area: &[bool]) -> (Vec<u32>, Vec<f64>) {
        let mut de = vec![u32::MAX; area.len()];
        let mut tamanho = Vec::new();
        let mut pilha = Vec::new();
        for f in 0..area.len() as u32 {
            if !area[f as usize] || de[f as usize] != u32::MAX {
                continue;
            }
            let n = tamanho.len() as u32;
            tamanho.push(0.0);
            de[f as usize] = n;
            pilha.push(f);
            while let Some(f) = pilha.pop() {
                tamanho[n as usize] += self.area(f);
                for (g, _) in self.vizinhas(f) {
                    if area[g as usize] && de[g as usize] == u32::MAX {
                        de[g as usize] = n;
                        pilha.push(g);
                    }
                }
            }
        }
        (de, tamanho)
    }

    /// As cascas soltas: a de cada face e o tamanho de cada uma em mm². Duas que só se
    /// encostam continuam duas, mesmo com vértices no mesmo lugar.
    pub fn cascas(&self) -> (Vec<u32>, Vec<f64>) {
        let mut g = Grupos::novo(self.faces());
        for (a, aresta) in self.viz.arestas().iter().enumerate() {
            let l = self.viz.faces_da_aresta(a as u32);
            for (k, &f) in l.iter().enumerate() {
                for &h in &l[k + 1..] {
                    if !aresta.e_ramificada() || self.mesma_aresta(f, h) {
                        g.unir(f, h);
                    }
                }
            }
        }
        let mut numero = HashMap::new();
        let mut tamanho = Vec::new();
        let de = (0..self.faces() as u32)
            .map(|f| {
                let n = *numero.entry(g.raiz(f)).or_insert_with(|| {
                    tamanho.push(0.0);
                    tamanho.len() - 1
                });
                tamanho[n] += self.area(f);
                n as u32
            })
            .collect();
        (de, tamanho)
    }

    /// Se as duas faces dividem dois vértices já no arquivo, sem juntar nada.
    fn mesma_aresta(&self, f: u32, h: u32) -> bool {
        let [f, h] = [f, h].map(|f| self.do_arquivo[f as usize]);
        f.iter().filter(|v| h.contains(v)).count() >= 2
    }

    /// Dentro de `onde`, tira os farelos da área e tapa os buraquinhos dela, os
    /// dois com menos de `minimo` mm².
    pub fn limpar(&self, area: &mut Faces, onde: &[bool], minimo: f64) {
        for dentro in [false, true] {
            let l: Faces = (0..area.len())
                .map(|f| onde[f] && area[f] == dentro)
                .collect();
            let (de, tamanho) = self.pedacos(&l);
            // Só vira o que está cercado pelo outro lado, e não uma casca inteira.
            let mut cercado = vec![false; tamanho.len()];
            for f in (0..area.len()).filter(|&f| l[f]) {
                let c = &mut cercado[de[f] as usize];
                *c = *c
                    || self
                        .vizinhas(f as u32)
                        .any(|(g, _)| area[g as usize] != dentro);
            }
            for f in (0..area.len()).filter(|&f| l[f]) {
                let n = de[f] as usize;
                if tamanho[n] < minimo && cercado[n] {
                    area[f] = !dentro;
                }
            }
        }
    }
}

/// Caminho reto por dentro do triângulo `v`, `w`, `alvo`, sabendo quanto se andou
/// até `v` e `w`. Infinito quando a reta não passa entre os dois.
fn por_dentro([v, w, alvo]: [DVec3; 3], dv: f64, dw: f64) -> f64 {
    let l = v.distance(w);
    let Some(x) = (w - v).try_normalize() else {
        return f64::INFINITY;
    };
    // De onde o caminho teria vindo, no mesmo plano e do outro lado da aresta.
    let ox = (dv * dv - dw * dw + l * l) / (2.0 * l);
    let oy2 = dv * dv - ox * ox;
    if oy2 < 0.0 {
        return f64::INFINITY;
    }
    let oy = oy2.sqrt();
    let ax = (alvo - v).dot(x);
    let ay = ((alvo - v) - x * ax).length();
    let cruza = if ay + oy > 0.0 {
        ox + (ax - ox) * oy / (ay + oy)
    } else {
        ox
    };
    if (0.0..=l).contains(&cruza) {
        (ax - ox).hypot(ay + oy)
    } else {
        f64::INFINITY
    }
}
