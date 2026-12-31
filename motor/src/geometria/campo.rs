//! Volume em grade: a distância até a superfície, negativa dentro, guardada em blocos só
//! perto dela. E o caminho de volta: do volume para uma malha fechada.

use crate::{Arvore, Malha, grade::Grade, obra::em_f32};
use glam::{DVec3, IVec3};
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Cantos da grade por lado de um bloco.
const LADO: i32 = 8;
const NO_BLOCO: usize = (LADO * LADO * LADO) as usize;
/// Mais blocos do que isto não cabem com folga na memória. Cada um custa uns 65 KB até virar
/// malha de novo, com a pintura: no total, perto de 3 GB.
pub const BLOCOS_MAX: usize = 45_000;

/// Que parte do espaço vira volume.
#[derive(Clone, Copy, Debug)]
pub struct Faixa {
    /// Lado do quadradinho, em mm.
    pub passo: f64,
    /// Até quantos mm da superfície a distância é guardada.
    pub alcance: f64,
    /// Só dentro desta caixa. Sem ela, a malha toda.
    pub caixa: Option<(DVec3, DVec3)>,
    /// Quantos blocos de 8 x 8 x 8 quadradinhos a conta pode usar.
    pub blocos: usize,
}

pub struct Campo {
    pub passo: f64,
    blocos: BTreeMap<[i32; 3], Vec<f32>>,
}

impl Campo {
    /// Mede a distância com sinal até a superfície da árvore. Está dentro quem a maioria de
    /// três raios, um por eixo, diz que está: um furo pequeno não engana os três.
    pub fn novo(a: &Arvore, f: Faixa) -> Result<Self, String> {
        let m = a.malha();
        let medidas = m.medir();
        let folga = DVec3::splat(f.alcance + f.passo * 2.0);
        let (mut min, mut max) = (
            DVec3::from(medidas.minimo) - folga,
            DVec3::from(medidas.maximo) + folga,
        );
        if let Some((x, y)) = f.caixa {
            (min, max) = (min.max(x), max.min(y));
        }
        let bloco = f64::from(LADO) * f.passo;
        let de = |p: DVec3| (p / bloco).floor().as_ivec3();
        let (b0, b1) = (de(min), de(max));
        // O bloco entra se o meio dele está perto o bastante para um canto alcançar.
        let perto = f.alcance + bloco * 0.87 + f.passo;
        let mut lista = Vec::new();
        // De cima para baixo: um cubo grande longe da superfície sai de uma vez.
        let mut cubos = vec![(b0, 1_i32 << 10)];
        let maior = (b1 - b0).max_element().max(0) + 1;
        if maior > 1 << 10 {
            return Err(grande(f.passo));
        }
        while let Some((c, n)) = cubos.pop() {
            if (0..3).any(|k| c[k] > b1[k]) || (0..3).any(|k| c[k] + n <= b0[k]) {
                continue;
            }
            let meio = (c.as_dvec3() + DVec3::splat(f64::from(n) / 2.0)) * bloco;
            let raio = perto + bloco * 0.87 * f64::from(n - 1);
            if n <= 32 && a.mais_perto(meio, raio).is_none() {
                continue;
            }
            if n == 1 {
                lista.push(c);
                if lista.len() > f.blocos {
                    return Err(grande(f.passo));
                }
                continue;
            }
            for k in 0..8 {
                let d = IVec3::new(k & 1, k >> 1 & 1, k >> 2 & 1) * (n / 2);
                cubos.push((c + d, n / 2));
            }
        }
        lista.sort_unstable_by_key(|c| c.to_array());
        let sinais = Sinais::novos(m, f.passo, &lista);
        let blocos = lista.par_iter().map(|&c| {
            let linhas = sinais.no_bloco(c);
            // De um canto para o vizinho a distância muda no máximo um passo: a busca já começa
            // curta, e acha o mesmo ponto. A folga cobre o arredondamento da árvore.
            let mut antes = f.alcance;
            let l = (0..NO_BLOCO).map(|i| {
                let r = no_bloco(i);
                let p = (c * LADO + r).as_dvec3() * f.passo;
                let ate = if r.x == 0 {
                    f.alcance
                } else {
                    f.alcance.min(antes + f.passo * 1.01)
                };
                let d = a.mais_perto(p, ate).map_or(f.alcance, |x| x.distancia);
                antes = d;
                // Em cima da parede de uma casca por dentro de outra também é dentro.
                (if dentro(&linhas, r, p) {
                    -d.max(f.passo * 1e-6)
                } else {
                    d
                }) as f32
            });
            (c.to_array(), l.collect())
        });
        Ok(Self {
            passo: f.passo,
            blocos: blocos.collect::<Vec<_>>().into_iter().collect(),
        })
    }

    pub fn blocos(&self) -> usize {
        self.blocos.len()
    }

    /// Os cantos do bloco e os do começo dos vizinhos. O que não foi medido é NaN.
    fn com_vizinhos(&self, b: IVec3) -> Vec<f32> {
        const N: i32 = LADO + 1;
        let vizinho = [0, 1, 2, 3, 4, 5, 6, 7].map(|k| {
            self.blocos
                .get(&(b + IVec3::new(k & 1, k >> 1 & 1, k >> 2)).to_array())
        });
        let l = (0..N * N * N).map(|i| {
            let q = IVec3::new(i % N, i / N % N, i / N / N);
            let (d, r) = (q / LADO, q % LADO);
            let v = vizinho[(d.x + 2 * d.y + 4 * d.z) as usize];
            v.map_or(f32::NAN, |v| v[(r.x + LADO * (r.y + LADO * r.z)) as usize])
        });
        l.collect()
    }

    fn no(&self, bloco: &[i32; 3], i: usize) -> DVec3 {
        (IVec3::from(*bloco) * LADO + no_bloco(i)).as_dvec3() * self.passo
    }

    /// Outro volume nos mesmos lugares, com a conta `f(ponto, distância)`.
    pub fn com(&self, f: impl Fn(DVec3, f64) -> f64 + Sync) -> Self {
        let l = self.blocos.par_iter().map(|(b, l)| {
            let l = l.iter().enumerate();
            (
                *b,
                l.map(|(i, d)| f(self.no(b, i), f64::from(*d)) as f32)
                    .collect(),
            )
        });
        Self {
            passo: self.passo,
            blocos: l.collect::<Vec<_>>().into_iter().collect(),
        }
    }

    /// Os cantos da grade em que a distância está entre `de` e `ate` e que passam em `vale`.
    pub fn pontos(&self, de: f64, ate: f64, vale: impl Fn(DVec3) -> bool + Sync) -> Vec<DVec3> {
        let l = self.blocos.par_iter().flat_map_iter(|(b, l)| {
            let l = l.iter().enumerate();
            let l = l.filter(|(_, d)| f64::from(**d) > de && f64::from(**d) <= ate);
            l.map(|(i, _)| self.no(b, i))
                .filter(|p| vale(*p))
                .collect::<Vec<_>>()
        });
        l.collect()
    }

    /// Só os blocos em que há um dos pontos e os que encostam neles.
    pub fn perto_de(&self, pontos: &[DVec3]) -> Self {
        let bloco = self.passo * f64::from(LADO);
        // Um nada para cima: o canto da grade cai sempre no bloco dele.
        let de = |p: &DVec3| (*p / bloco + 1e-6).floor().as_ivec3().to_array();
        let com: BTreeSet<[i32; 3]> = pontos.iter().map(de).collect();
        let volta = |b: [i32; 3]| {
            (0..27).map(move |k| [b[0] + k % 3 - 1, b[1] + k / 3 % 3 - 1, b[2] + k / 9 - 1])
        };
        let quais: BTreeSet<[i32; 3]> = com.into_iter().flat_map(volta).collect();
        let l = quais
            .into_iter()
            .filter_map(|b| Some((b, self.blocos.get(&b)?.clone())));
        Self {
            passo: self.passo,
            blocos: l.collect(),
        }
    }

    /// O sólido que enche os vãos de até `2 g` em volta dos `pontos`: infla `g` mm e desinfla
    /// o mesmo tanto. Ele entra um pouco na peça e some aos poucos em volta, para a emenda
    /// não ter faces rentes.
    pub fn enchimento(&self, g: f64, pontos: &[DVec3]) -> Self {
        let m = self.superficie(g);
        let a = Arvore::nova(&m);
        let longe = f64::from(f32::MAX);
        let alcance = self.passo * 4.0;
        let grade = Grade::nova(pontos, alcance);
        self.perto_de(pontos).com(|p, d| {
            let l = grade
                .perto(p, alcance)
                .map(|i| pontos[i as usize].distance(p));
            let volta = l.fold(alcance, f64::min);
            if volta >= alcance {
                return self.passo;
            }
            let s = a.mais_perto(p, longe).map_or(longe, |x| x.distancia);
            let cheio = (if d < g { -s } else { s }) + g;
            (cheio + volta * 0.5).max(volta - self.passo * 3.0)
        })
    }

    /// O volume ao contrário: o que era fora é dentro.
    pub fn avesso(&self) -> Self {
        self.com(|_, d| -d)
    }

    /// A superfície a `nivel` mm da original, para fora se positivo: fechada, com cada
    /// aresta em duas faces. Onde a caixa corta o volume, ela fica aberta.
    pub fn superficie(&self, nivel: f64) -> Malha {
        tecer(self, nivel as f32)
    }
}

fn grande(passo: f64) -> String {
    format!(
        "um volume com {passo} mm não cabe na memória nesta peça: aumente o voxel ou use uma área"
    )
}

fn no_bloco(i: usize) -> IVec3 {
    let i = i as i32;
    IVec3::new(i % LADO, i / LADO % LADO, i / LADO / LADO)
}

/// Onde uma reta cruza a superfície, em mm, e quantas cascas há dali para cima.
type Passagens = Vec<(f64, i32)>;
/// As retas de um eixo que passam num bloco.
type Linhas<'a> = Vec<Option<&'a Passagens>>;

/// Por onde a superfície passa em cada reta da grade, nos três eixos.
struct Sinais {
    /// Para cada eixo, as retas: onde a reta entra e sai da superfície, em ordem.
    retas: [HashMap<[i32; 2], Passagens>; 3],
}

impl Sinais {
    fn novos(m: &Malha, passo: f64, blocos: &[IVec3]) -> Self {
        let retas = [0, 1, 2].map(|e| {
            let (u, v) = ((e + 1) % 3, (e + 2) % 3);
            let usadas: HashSet<[i32; 2]> = blocos.iter().map(|b| [b[u], b[v]]).collect();
            // Um nada fora do lugar: a reta nunca passa rente a uma aresta da malha.
            let desvio = [passo * 1.234_567e-4, passo * 2.345_678e-4];
            let achados = m.triangulos.par_chunks(1 << 14).map(|l| {
                let mut saida: Vec<([i32; 2], (f64, i32))> = Vec::new();
                for t in l {
                    let p = t.map(|i| m.posicoes[i as usize].map(f64::from));
                    let q = p.map(|p| [p[u] - desvio[0], p[v] - desvio[1]]);
                    let faixa = |k: usize| {
                        let l = q.map(|q| q[k] / passo);
                        let min = l.iter().copied().fold(f64::MAX, f64::min).ceil() as i32;
                        let max = l.iter().copied().fold(f64::MIN, f64::max).floor() as i32;
                        min..=max
                    };
                    let gira = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
                        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
                    };
                    let area = gira(q[0], q[1], q[2]);
                    if area == 0.0 {
                        continue;
                    }
                    for i in faixa(0) {
                        for j in faixa(1) {
                            let b = [i.div_euclid(LADO), j.div_euclid(LADO)];
                            if !usadas.contains(&b) {
                                continue;
                            }
                            let c = [f64::from(i) * passo, f64::from(j) * passo];
                            // A aresta em comum entre duas faces é sempre contada na
                            // mesma ordem, e só uma das duas a leva.
                            let mut w = [0.0; 3];
                            let mut dentro = true;
                            for (k, w) in w.iter_mut().enumerate() {
                                let (a, b) = ((k + 1) % 3, (k + 2) % 3);
                                let troca = t[a] > t[b];
                                let (x, y) = if troca { (b, a) } else { (a, b) };
                                let g = gira(q[x], q[y], c);
                                *w = if troca { -g } else { g };
                                let zero = g == 0.0 && troca;
                                dentro &= *w * area > 0.0 || zero;
                            }
                            if dentro {
                                let z = (0..3).map(|k| w[k] * p[k][e]).sum::<f64>() / area;
                                saida.push(([i, j], (z, if area > 0.0 { 1 } else { -1 })));
                            }
                        }
                    }
                }
                saida
            });
            let achados: Vec<_> = achados.collect();
            let mut retas: HashMap<[i32; 2], Passagens> = HashMap::new();
            for (r, x) in achados.into_iter().flatten() {
                retas.entry(r).or_default().push(x);
            }
            retas.par_iter_mut().for_each(|x| {
                x.1.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                // De cima para baixo: a soma diz quantas cascas há em volta do ponto.
                let mut soma = 0;
                for x in x.1.iter_mut().rev() {
                    soma += x.1;
                    x.1 = soma;
                }
            });
            retas
        });
        Self { retas }
    }

    /// As retas que passam no bloco, por eixo.
    fn no_bloco(&self, b: IVec3) -> [Linhas<'_>; 3] {
        [0, 1, 2].map(|e| {
            let base = b * LADO;
            let l = (0..LADO * LADO).map(|i| {
                let (u, v) = (base[(e + 1) % 3] + i % LADO, base[(e + 2) % 3] + i / LADO);
                self.retas[e].get(&[u, v])
            });
            l.collect()
        })
    }
}

/// O ponto `p`, de lugar `r` no bloco, está dentro? Vale a maioria dos três eixos.
fn dentro(linhas: &[Linhas; 3], r: IVec3, p: DVec3) -> bool {
    let votos = (0..3).filter(|&e| {
        let i = r[(e + 1) % 3] + LADO * r[(e + 2) % 3];
        linhas[e][i as usize].is_some_and(|l| {
            let i = l.partition_point(|x| x.0 <= p[e]);
            l.get(i).is_some_and(|x| x.1 > 0)
        })
    });
    votos.count() >= 2
}

/// As doze arestas de um cubinho: canto de onde sai e eixo.
const ARESTAS: [([i32; 3], usize); 12] = [
    ([0, 0, 0], 0),
    ([0, 1, 0], 0),
    ([0, 0, 1], 0),
    ([0, 1, 1], 0),
    ([0, 0, 0], 1),
    ([1, 0, 0], 1),
    ([0, 0, 1], 1),
    ([1, 0, 1], 1),
    ([0, 0, 0], 2),
    ([1, 0, 0], 2),
    ([0, 1, 0], 2),
    ([1, 1, 0], 2),
];

fn qual_aresta(canto: IVec3, eixo: usize) -> usize {
    let c = canto.to_array();
    ARESTAS.iter().position(|a| *a == (c, eixo)).unwrap_or(0)
}

/// Um cubinho por onde a superfície passa: a distância nos oito cantos, o vértice que
/// cuida de cada aresta e onde ficam os vértices.
struct Cubinho {
    canto: [i32; 3],
    d: [f32; 8],
    dono: [u8; 12],
    pontos: Vec<DVec3>,
}

const NENHUM: u32 = u32::MAX;

/// Os quatro cantos, em volta, da face do cubinho no lado dado de um eixo.
fn da_face(eixo: usize, lado: usize) -> [usize; 4] {
    let (u, v) = (1 << ((eixo + 1) % 3), 1 << ((eixo + 2) % 3));
    [0, u, u | v, v].map(|c| c | lado << eixo)
}

/// Numa face com os cantos trocados dois a dois, cada canto de dentro é um pedaço à parte.
/// A regra só olha para a face: os dois cubinhos que a dividem fazem a mesma escolha.
fn ambigua(d: &[f32; 8], nivel: f32, eixo: usize, lado: usize) -> bool {
    let [a, b, c, e] = da_face(eixo, lado).map(|c| d[c] < nivel);
    a == c && b == e && a != b
}

impl Cubinho {
    fn novo(canto: IVec3, d: [f32; 8], nivel: f32, passo: f64) -> Option<Self> {
        let dentro = d.map(|d| d < nivel);
        if d.iter().any(|d| d.is_nan()) || dentro == [dentro[0]; 8] {
            return None;
        }
        let bits = |c: usize| IVec3::new(c as i32 & 1, c as i32 >> 1 & 1, c as i32 >> 2);
        let aresta =
            |a: usize, b: usize| qual_aresta(bits(a.min(b)), (a ^ b).trailing_zeros() as usize);
        // Cada face liga duas a duas as arestas por onde a superfície passa.
        let mut grupo: [usize; 12] = std::array::from_fn(|i| i);
        let mut unir = |a: usize, b: usize| {
            let (x, y) = (grupo[a].min(grupo[b]), grupo[a].max(grupo[b]));
            grupo.iter_mut().filter(|g| **g == y).for_each(|g| *g = x);
        };
        for (eixo, lado) in (0..3).flat_map(|e| [(e, 0), (e, 1)]) {
            let c = da_face(eixo, lado);
            let corta = |k: usize| dentro[c[k]] != dentro[c[(k + 1) % 4]];
            let em = |k: usize| aresta(c[k], c[(k + 1) % 4]);
            if ambigua(&d, nivel, eixo, lado) {
                (0..4)
                    .filter(|&k| dentro[c[k]])
                    .for_each(|k| unir(em(k), em((k + 3) % 4)));
            } else {
                let l: Vec<usize> = (0..4).filter(|&k| corta(k)).collect();
                if let [a, b] = l[..] {
                    unir(em(a), em(b));
                }
            }
        }
        let (mut dono, mut pontos, mut quantos) = ([u8::MAX; 12], vec![], vec![]);
        let mut numero = [u8::MAX; 12];
        for (i, &(c, e)) in ARESTAS.iter().enumerate() {
            let a = (c[0] + 2 * c[1] + 4 * c[2]) as usize;
            let b = a | 1 << e;
            if dentro[a] == dentro[b] {
                continue;
            }
            let g = grupo[i];
            if numero[g] == u8::MAX {
                numero[g] = pontos.len() as u8;
                pontos.push(DVec3::ZERO);
                quantos.push(0.0);
            }
            dono[i] = numero[g];
            let k = usize::from(numero[g]);
            pontos[k] += passagem(canto + IVec3::from(c), e, d[a], d[b], nivel, passo);
            quantos[k] += 1.0;
        }
        pontos.iter_mut().zip(quantos).for_each(|(p, n)| *p /= n);
        Some(Self {
            canto: canto.to_array(),
            d,
            dono,
            pontos,
        })
    }
}

/// Onde a superfície cruza a aresta da grade que sai de `q`.
fn passagem(q: IVec3, eixo: usize, a: f32, b: f32, nivel: f32, passo: f64) -> DVec3 {
    let mut p = q.as_dvec3();
    p[eixo] += f64::from((nivel - a) / (b - a));
    p * passo
}

/// Um quadro da malha: os vértices, por onde ele passa para cada vizinho e o ponto da
/// aresta da grade em volta da qual ele está.
struct Quadro {
    v: [u32; 4],
    passa: [Porta; 4],
    ponto: DVec3,
}

/// Uma face da grade e, quando ela tem dois pedaços da superfície, o canto que o pedaço
/// contorna.
type Porta = (u8, [i32; 3], [i32; 3]);

const SO_UM: [i32; 3] = [i32::MIN; 3];

/// A malha do volume. Cada cubinho por onde a superfície passa ganha um vértice por pedaço
/// dela, e não um só: assim duas paredes no mesmo cubinho não se colam.
fn tecer(campo: &Campo, nivel: f32) -> Malha {
    // Os blocos de antes também: o cubinho da beirada começa neles.
    let todos = campo
        .blocos
        .keys()
        .flat_map(|b| (0..8).map(move |k| [b[0] - (k & 1), b[1] - (k >> 1 & 1), b[2] - (k >> 2)]));
    let todos: BTreeSet<[i32; 3]> = todos.collect();
    let todos: Vec<[i32; 3]> = todos.into_iter().collect();
    let feitos: Vec<Vec<Cubinho>> = (todos.par_iter())
        .map(|b| {
            let l = campo.com_vizinhos(IVec3::from(*b));
            let base = IVec3::from(*b) * LADO;
            let n = LADO + 1;
            let l = (0..NO_BLOCO).filter_map(|i| {
                let r = no_bloco(i);
                let em = |c: i32| {
                    let q = r + IVec3::new(c & 1, c >> 1 & 1, c >> 2);
                    l[(q.x + n * (q.y + n * q.z)) as usize]
                };
                let d = [0, 1, 2, 3, 4, 5, 6, 7].map(em);
                Cubinho::novo(base + r, d, nivel, campo.passo)
            });
            l.collect()
        })
        .collect();
    let feitos: Vec<Cubinho> = feitos.into_iter().flatten().collect();
    let mut pontos = Vec::new();
    let mut onde: HashMap<[i32; 3], (u32, u32)> = HashMap::with_capacity(feitos.len());
    for (i, c) in feitos.iter().enumerate() {
        onde.insert(c.canto, (i as u32, pontos.len() as u32));
        pontos.extend(&c.pontos);
    }
    let quadros: Vec<Vec<Quadro>> = (feitos.par_iter())
        .map(|c| {
            (0..3)
                .filter_map(|e| quadro(c, e, nivel, campo.passo, &feitos, &onde))
                .collect()
        })
        .collect();
    let quadros: Vec<Quadro> = quadros.into_iter().flatten().collect();
    costurar(pontos, &quadros)
}

/// O quadro em volta da aresta que sai do canto do cubinho no eixo `e`, com os quatro
/// cubinhos que a dividem.
fn quadro(
    c: &Cubinho,
    e: usize,
    nivel: f32,
    passo: f64,
    feitos: &[Cubinho],
    onde: &HashMap<[i32; 3], (u32, u32)>,
) -> Option<Quadro> {
    let (x, y) = (c.d[0], c.d[1 << e]);
    if (x < nivel) == (y < nivel) {
        return None;
    }
    let q = IVec3::from(c.canto);
    let (u, v) = ((e + 1) % 3, (e + 2) % 3);
    let mut fundo = q;
    fundo[e] += i32::from(x >= nivel);
    let mut l = [NENHUM; 4];
    let mut passa = [(0, SO_UM, SO_UM); 4];
    for (k, (a, b)) in [(1, 1), (0, 1), (0, 0), (1, 0)].into_iter().enumerate() {
        let mut d = IVec3::ZERO;
        (d[u], d[v]) = (a, b);
        let &(i, base) = onde.get(&(q - d).to_array())?;
        let vizinho = &feitos[i as usize];
        l[k] = base + u32::from(vizinho.dono[qual_aresta(d, e)]);
        // Por que face da grade o quadro passa deste cubinho para o seguinte.
        let (eixo, atras) = if k % 2 == 0 { (u, v) } else { (v, u) };
        let mut canto = q;
        canto[atras] -= i32::from(k == 0 || k == 3);
        let dois = ambigua(&vizinho.d, nivel, eixo, usize::from(k < 2));
        let pedaco = if dois { fundo.to_array() } else { SO_UM };
        passa[k] = (eixo as u8, canto.to_array(), pedaco);
    }
    if x >= nivel {
        l.reverse();
        passa = [passa[2], passa[1], passa[0], passa[3]];
    }
    Some(Quadro {
        v: l,
        passa,
        ponto: passagem(q, e, x, y, nivel, passo),
    })
}

/// Dois pedaços da superfície podem ligar os mesmos dois vértices por portas diferentes.
/// Cada porta a mais ganha um vértice no meio, para a aresta continuar com duas faces.
fn costurar(mut pontos: Vec<DVec3>, quadros: &[Quadro]) -> Malha {
    let lado = |q: &Quadro, k: usize| {
        let (a, b) = (q.v[k], q.v[(k + 1) % 4]);
        [a.min(b), a.max(b)]
    };
    let mut vezes: HashMap<[u32; 2], u8> = HashMap::with_capacity(quadros.len() * 2);
    for q in quadros {
        (0..4).for_each(|k| *vezes.entry(lado(q, k)).or_default() += 1);
    }
    let mut meios: HashMap<Porta, u32> = HashMap::new();
    for q in quadros {
        for k in (0..4).filter(|&k| vezes[&lado(q, k)] > 2) {
            // Cada porta é dividida por dois quadros: o vértice fica no meio dos dois.
            match meios.get(&q.passa[k]) {
                Some(&v) => pontos[v as usize] = (pontos[v as usize] + q.ponto) / 2.0,
                None => {
                    meios.insert(q.passa[k], pontos.len() as u32);
                    pontos.push(q.ponto);
                }
            }
        }
    }
    let mut t = Vec::with_capacity(quadros.len() * 2);
    for q in quadros {
        let mut l = Vec::with_capacity(8);
        for k in 0..4 {
            l.push(q.v[k]);
            if vezes[&lado(q, k)] > 2 {
                l.push(meios[&q.passa[k]]);
            }
        }
        if let [a, b, c, d] = l[..] {
            let p = |v: u32| pontos[v as usize];
            // A diagonal mais curta dobra menos.
            if p(a).distance_squared(p(c)) <= p(b).distance_squared(p(d)) {
                t.extend([[a, b, c], [a, c, d]]);
            } else {
                t.extend([[a, b, d], [b, c, d]]);
            }
        } else {
            let m = pontos.len() as u32;
            pontos.push(q.ponto);
            t.extend((0..l.len()).map(|k| [l[k], l[(k + 1) % l.len()], m]));
        }
    }
    Malha {
        posicoes: pontos.iter().map(|p| em_f32(*p)).collect(),
        triangulos: t,
        ..Malha::default()
    }
}
