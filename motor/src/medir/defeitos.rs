//! Defeitos da malha: furos, arestas ruins, cascas, faces sem área e faces que
//! se atravessam.

use crate::{Arvore, Malha, Vizinhanca, soldar};
use glam::DVec3;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

/// Face com menos área do que isto, em mm², conta como sem área.
pub const AREA_NULA: f64 = 1e-6;

/// Um pedaço ligado da malha.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Casca {
    pub triangulos: usize,
    /// Em mm³. Negativo quando as faces olham para dentro.
    pub volume: f64,
    pub minimo: [f64; 3],
    pub maximo: [f64; 3],
    pub papel: Papel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Papel {
    /// Tem material dentro.
    Cheia,
    /// Parede de um vazio dentro de outra casca.
    Vazio,
    /// Casca com as faces viradas para dentro por engano.
    Avesso,
}

/// Cascas da maior para a menor, e a casca de cada face.
#[derive(Clone, Debug)]
pub struct Cascas {
    pub lista: Vec<Casca>,
    pub da_face: Vec<u32>,
}

/// Contorno aberto da malha.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Furo {
    pub arestas: usize,
    /// Em mm.
    pub perimetro: f64,
    pub centro: [f64; 3],
}

/// Contagem de defeitos de uma malha.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Defeitos {
    pub arestas_de_borda: usize,
    /// Arestas com três ou mais faces.
    pub arestas_ramificadas: usize,
    /// Arestas em que as duas faces olham para lados contrários.
    pub arestas_viradas: usize,
    pub faces_sem_area: usize,
    pub vertices_soltos: usize,
    /// Do maior para o menor.
    pub furos: Vec<Furo>,
    /// O que o fatiador vê: num STL os vértices no mesmo lugar viram um só.
    pub ramificadas_apos_soldar: usize,
    pub borda_apos_soldar: usize,
}

/// União de conjuntos. A raiz é sempre o menor número do grupo.
pub(crate) struct Grupos(Vec<u32>);

impl Grupos {
    pub fn novo(n: usize) -> Self {
        Self((0..n as u32).collect())
    }

    pub fn raiz(&mut self, mut i: u32) -> u32 {
        while self.0[i as usize] != i {
            let avo = self.0[self.0[i as usize] as usize];
            self.0[i as usize] = avo;
            i = avo;
        }
        i
    }

    pub fn unir(&mut self, a: u32, b: u32) {
        let (a, b) = (self.raiz(a), self.raiz(b));
        self.0[a.max(b) as usize] = a.min(b);
    }
}

impl Cascas {
    /// Duas faces são da mesma casca quando dividem um vértice.
    pub fn nova(arvore: &Arvore) -> Self {
        let m = arvore.malha();
        let mut g = Grupos::novo(m.posicoes.len());
        for t in &m.triangulos {
            g.unir(t[0], t[1]);
            g.unir(t[1], t[2]);
        }
        let mut numero = vec![u32::MAX; m.posicoes.len()];
        let mut lista: Vec<Casca> = Vec::new();
        let mut da_face: Vec<u32> = Vec::with_capacity(m.triangulos.len());
        let mut primeira = Vec::new();
        for (f, t) in m.triangulos.iter().enumerate() {
            let r = g.raiz(t[0]) as usize;
            if numero[r] == u32::MAX {
                numero[r] = lista.len() as u32;
                primeira.push(f as u32);
                lista.push(Casca {
                    triangulos: 0,
                    volume: 0.0,
                    minimo: [f64::INFINITY; 3],
                    maximo: [f64::NEG_INFINITY; 3],
                    papel: Papel::Cheia,
                });
            }
            da_face.push(numero[r]);
            let c = &mut lista[numero[r] as usize];
            c.triangulos += 1;
            for p in m.cantos(f) {
                for i in 0..3 {
                    c.minimo[i] = c.minimo[i].min(p[i]);
                    c.maximo[i] = c.maximo[i].max(p[i]);
                }
            }
        }
        // Medido do meio da casca, o volume tem sinal certo mesmo com furos.
        for (f, &c) in da_face.iter().enumerate() {
            let c = &mut lista[c as usize];
            let meio = (DVec3::from(c.minimo) + DVec3::from(c.maximo)) / 2.0;
            let [a, b, d] = m.cantos(f).map(|p| DVec3::from(p) - meio);
            c.volume += a.dot(b.cross(d)) / 6.0;
        }
        for i in 0..lista.len() {
            if lista[i].volume < 0.0 {
                let p = arvore.cantos(primeira[i])[0];
                let dentro = arvore.voltas_de(p, |f| da_face[f as usize] != i as u32) > 0;
                lista[i].papel = if dentro { Papel::Vazio } else { Papel::Avesso };
            }
        }
        let mut ordem: Vec<usize> = (0..lista.len()).collect();
        ordem.sort_by(|&a, &b| {
            let v = |i: usize| lista[i].volume.abs();
            v(b).total_cmp(&v(a)).then(a.cmp(&b))
        });
        let mut novo = vec![0; lista.len()];
        for (n, &velho) in ordem.iter().enumerate() {
            novo[velho] = n as u32;
        }
        Self {
            da_face: da_face.into_iter().map(|c| novo[c as usize]).collect(),
            lista: ordem.into_iter().map(|i| lista[i].clone()).collect(),
        }
    }

    pub fn papel_da_face(&self, face: u32) -> Papel {
        self.lista[self.da_face[face as usize] as usize].papel
    }

    /// Casca de cada vértice, ou `u32::MAX` no vértice solto.
    pub fn dos_vertices(&self, m: &Malha) -> Vec<u32> {
        let mut v = vec![u32::MAX; m.posicoes.len()];
        for (t, &c) in m.triangulos.iter().zip(&self.da_face) {
            for &i in t {
                v[i as usize] = c;
            }
        }
        v
    }
}

impl Defeitos {
    pub fn achar(m: &Malha, v: &Vizinhanca) -> Self {
        let mut usado = vec![false; m.posicoes.len()];
        for t in &m.triangulos {
            for &i in t {
                usado[i as usize] = true;
            }
        }
        let (arestas_de_borda, arestas_ramificadas) = ruins(v);
        let (pontos, cantos) = soldar(&m.posicoes);
        let (borda_apos_soldar, ramificadas_apos_soldar) = if pontos.len() == m.posicoes.len() {
            (arestas_de_borda, arestas_ramificadas)
        } else {
            ruins(&Vizinhanca::nova(&Malha {
                posicoes: pontos,
                triangulos: trocar(&m.triangulos, &cantos),
                ..Malha::default()
            }))
        };
        Self {
            arestas_de_borda,
            arestas_ramificadas,
            arestas_viradas: viradas(m, v),
            faces_sem_area: (0..m.triangulos.len())
                .into_par_iter()
                .filter(|&f| area(m.cantos(f)) < AREA_NULA)
                .count(),
            vertices_soltos: usado.iter().filter(|u| !**u).count(),
            furos: furos(m, v),
            ramificadas_apos_soldar,
            borda_apos_soldar,
        }
    }
}

fn trocar(triangulos: &[[u32; 3]], novo: &[u32]) -> Vec<[u32; 3]> {
    triangulos
        .iter()
        .map(|t| t.map(|v| novo[v as usize]))
        .collect()
}

fn ruins(v: &Vizinhanca) -> (usize, usize) {
    let conta = |f: fn(&crate::Aresta) -> bool| v.arestas().iter().filter(|a| f(a)).count();
    (
        conta(crate::Aresta::e_borda),
        conta(crate::Aresta::e_ramificada),
    )
}

fn area(p: [[f64; 3]; 3]) -> f64 {
    let [a, b, c] = p.map(DVec3::from);
    (b - a).cross(c - a).length() / 2.0
}

/// Em malha bem orientada, cada aresta é percorrida uma vez em cada sentido.
fn viradas(m: &Malha, v: &Vizinhanca) -> usize {
    (0..v.arestas().len() as u32)
        .into_par_iter()
        .filter(|&a| {
            let [x, y] = v.arestas()[a as usize].vertices;
            let [f, g] = *v.faces_da_aresta(a) else {
                return false;
            };
            let sobe = |f: u32| {
                let t = m.triangulos[f as usize];
                (0..3).any(|k| t[k] == x && t[(k + 1) % 3] == y)
            };
            sobe(f) == sobe(g)
        })
        .count()
}

/// Cada grupo de arestas de borda ligadas entre si é um furo.
fn furos(m: &Malha, v: &Vizinhanca) -> Vec<Furo> {
    let bordas: Vec<[u32; 2]> = v
        .arestas()
        .iter()
        .filter(|a| a.e_borda())
        .map(|a| a.vertices)
        .collect();
    let mut nos: Vec<u32> = bordas.iter().flatten().copied().collect();
    nos.sort_unstable();
    nos.dedup();
    let no = |v: u32| nos.binary_search(&v).unwrap_or(0) as u32;
    let mut g = Grupos::novo(nos.len());
    for b in &bordas {
        g.unir(no(b[0]), no(b[1]));
    }
    let ponto = |v: u32| DVec3::from(m.posicoes[v as usize].map(f64::from));
    let mut soma = vec![(0_usize, 0.0, DVec3::ZERO, 0_usize); nos.len()];
    for b in &bordas {
        let s = &mut soma[g.raiz(no(b[0])) as usize];
        s.0 += 1;
        s.1 += ponto(b[0]).distance(ponto(b[1]));
    }
    for (i, &v) in nos.iter().enumerate() {
        let s = &mut soma[g.raiz(i as u32) as usize];
        s.2 += ponto(v);
        s.3 += 1;
    }
    let mut furos: Vec<Furo> = soma
        .into_iter()
        .filter(|s| s.0 > 0)
        .map(|(arestas, perimetro, centro, n)| Furo {
            arestas,
            perimetro,
            centro: (centro / n as f64).to_array(),
        })
        .collect();
    furos.sort_by(|a, b| b.perimetro.total_cmp(&a.perimetro));
    furos
}

/// Pares de faces que se atravessam ou ficam uma em cima da outra, em ordem.
/// Encostar só numa aresta ou num vértice em comum não conta.
pub fn cruzamentos(arvore: &Arvore) -> Vec<[u32; 2]> {
    let m = arvore.malha();
    let (pontos, novo) = soldar(&m.posicoes);
    let soldados = trocar(&m.triangulos, &novo);
    drop(pontos);
    let blocos: Vec<Vec<[u32; 2]>> = (0..soldados.len() as u32)
        .collect::<Vec<_>>()
        .par_chunks(4096)
        .map(|faces| {
            let mut achados = Vec::new();
            for &f in faces {
                let a = arvore.cantos(f);
                if area(a.map(Into::into)) < 1e-12 {
                    continue;
                }
                let (min, max) = (a[0].min(a[1]).min(a[2]), a[0].max(a[1]).max(a[2]));
                for g in arvore.na_caixa(min, max) {
                    if g > f
                        && atravessa(
                            a,
                            soldados[f as usize],
                            arvore.cantos(g),
                            soldados[g as usize],
                        )
                    {
                        achados.push([f, g]);
                    }
                }
            }
            achados
        })
        .collect();
    let mut pares = blocos.concat();
    pares.sort_unstable();
    pares
}

/// De que lado do plano `abc` está `d`: 1, -1, ou 0 quando a conta não garante.
fn lado(a: DVec3, b: DVec3, c: DVec3, d: DVec3) -> i8 {
    let (u, v, w) = (a - d, b - d, c - d);
    let x = v.cross(w);
    let det = u.dot(x);
    let limite = u.abs().dot(v.abs().cross_abs(w.abs())) * 8e-16;
    if det > limite {
        1
    } else if det < -limite {
        -1
    } else {
        0
    }
}

trait SomaDeProdutos {
    fn cross_abs(self, o: Self) -> Self;
}

impl SomaDeProdutos for DVec3 {
    /// Como o produto vetorial, mas somando: é o maior erro possível dele.
    fn cross_abs(self, o: Self) -> Self {
        DVec3::new(
            self.y * o.z + self.z * o.y,
            self.z * o.x + self.x * o.z,
            self.x * o.y + self.y * o.x,
        )
    }
}

/// Vizinhas de uma face plana inclinada: o arredondamento do arquivo tira cada vértice um
/// nada do plano, e as duas parecem se cruzar. Só cruzam se dividem área de verdade.
fn so_arredondamento(a: [DVec3; 3], b: [DVec3; 3]) -> bool {
    let maior = (a.iter().chain(&b)).fold(0.0_f64, |m, p| m.max(p.abs().max_element()));
    // O erro de um número de 32 bits, nas três medidas e nas duas pontas.
    let erro = maior * f64::from(f32::EPSILON) * 3.0;
    let rente = |t: [DVec3; 3], l: [DVec3; 3]| {
        let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
        n != DVec3::ZERO && l.iter().all(|p| (*p - t[0]).dot(n).abs() <= erro)
    };
    if !rente(a, b) || !rente(b, a) {
        return false;
    }
    let n = (a[1] - a[0]).cross(a[2] - a[0]).normalize_or_zero();
    let sentido = (b[1] - b[0]).cross(b[2] - b[0]).dot(n);
    // O que sobra de `a` depois de aparar pelos três lados de `b`.
    let mut sobra = a.to_vec();
    for k in 0..3 {
        let (p, q) = (b[k], b[(k + 1) % 3]);
        let dentro = |x: DVec3| (q - p).cross(x - p).dot(n) * sentido.signum();
        let mut novo = Vec::with_capacity(sobra.len() + 1);
        for (i, &x) in sobra.iter().enumerate() {
            let y = sobra[(i + 1) % sobra.len()];
            let (dx, dy) = (dentro(x), dentro(y));
            if dx >= 0.0 {
                novo.push(x);
            }
            if dx * dy < 0.0 {
                novo.push(x + (y - x) * (dx / (dx - dy)));
            }
        }
        sobra = novo;
    }
    let Some(&o) = sobra.first() else { return true };
    let l = sobra.windows(2).map(|l| (l[0] - o).cross(l[1] - o));
    let comum = l.sum::<DVec3>().length() / 2.0;
    let volta = |t: [DVec3; 3]| (0..3).map(|k| t[k].distance(t[(k + 1) % 3])).sum::<f64>();
    comum <= erro * volta(a).min(volta(b))
}

fn atravessa(a: [DVec3; 3], ia: [u32; 3], b: [DVec3; 3], ib: [u32; 3]) -> bool {
    let iguais = ia.iter().filter(|v| ib.contains(v)).count();
    cruzam(a, ia, b, ib) && (iguais > 1 || !so_arredondamento(a, b))
}

fn cruzam(a: [DVec3; 3], ia: [u32; 3], b: [DVec3; 3], ib: [u32; 3]) -> bool {
    let em_b = ia.map(|v| ib.contains(&v));
    let em_a = ib.map(|v| ia.contains(&v));
    let iguais = em_b.iter().filter(|x| **x).count();
    if iguais == 3 {
        return true;
    }
    let la = a.map(|p| lado(b[0], b[1], b[2], p));
    if la == [0; 3] {
        return iguais < 2 && no_mesmo_plano(a, b) || iguais == 2 && dobrada(a, em_b, b, em_a);
    }
    if iguais == 2 {
        return false;
    }
    let lb = b.map(|p| lado(a[0], a[1], a[2], p));
    let fura = |p: [DVec3; 3], l: [i8; 3], comum: [bool; 3], t: [DVec3; 3]| {
        (0..3).any(|k| {
            let j = (k + 1) % 3;
            !comum[k] && !comum[j] && l[k] * l[j] < 0 && {
                let s = [0, 1, 2].map(|i| lado(p[k], p[j], t[i], t[(i + 1) % 3]));
                let (soma, zeros) = (s.iter().sum::<i8>(), s.iter().filter(|x| **x == 0).count());
                usize::from(soma.unsigned_abs()) + zeros == 3 && zeros < 2
            }
        })
    };
    fura(a, la, em_b, b) || fura(b, lb, em_a, a)
}

/// Dois triângulos no mesmo plano dividem área?
fn no_mesmo_plano(a: [DVec3; 3], b: [DVec3; 3]) -> bool {
    let n = (a[1] - a[0]).cross(a[2] - a[0]).abs();
    let plano = |p: DVec3| {
        if n.x >= n.y && n.x >= n.z {
            [p.y, p.z]
        } else if n.y >= n.z {
            [p.z, p.x]
        } else {
            [p.x, p.y]
        }
    };
    let (a, b) = (a.map(plano), b.map(plano));
    let gira = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| {
        let (x, y) = ((q[0] - p[0]) * (r[1] - p[1]), (q[1] - p[1]) * (r[0] - p[0]));
        let d = x - y;
        if d.abs() <= (x.abs() + y.abs()) * 4e-16 {
            0.0
        } else {
            d.signum()
        }
    };
    let cruza = (0..3).any(|i| {
        (0..3).any(|j| {
            let (p, q, r, s) = (a[i], a[(i + 1) % 3], b[j], b[(j + 1) % 3]);
            gira(p, q, r) * gira(p, q, s) < 0.0 && gira(r, s, p) * gira(r, s, q) < 0.0
        })
    });
    let contem = |t: [[f64; 2]; 3], p: [f64; 2]| {
        let s = [0, 1, 2].map(|i| gira(t[i], t[(i + 1) % 3], p));
        s == [1.0; 3] || s == [-1.0; 3]
    };
    cruza || b.iter().any(|&p| contem(a, p)) || a.iter().any(|&p| contem(b, p))
}

/// Duas faces com uma aresta em comum, no mesmo plano: dobradas uma sobre a outra?
fn dobrada(a: [DVec3; 3], ca: [bool; 3], b: [DVec3; 3], cb: [bool; 3]) -> bool {
    let livre = |c: [bool; 3]| c.iter().position(|x| !*x).unwrap_or(0);
    let (i, j) = (livre(ca), livre(cb));
    let (p, q) = (a[(i + 1) % 3], a[(i + 2) % 3]);
    let eixo = q - p;
    eixo.cross(a[i] - p).dot(eixo.cross(b[j] - p)) > 0.0
}

/// Vértices em arestas com três ou mais faces ou de borda, sem repetir.
pub fn vertices_ruins(v: &Vizinhanca) -> Vec<u32> {
    let mut l: Vec<u32> = v
        .arestas()
        .iter()
        .filter(|a| a.faces() != 2)
        .flat_map(|a| a.vertices)
        .collect();
    l.sort_unstable();
    l.dedup();
    l
}
