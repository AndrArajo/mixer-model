//! Árvore de busca da malha: raio, ponto mais perto e "está dentro?".

use crate::Malha;
use glam::DVec3;
use parry3d::{
    bounding_volume::Aabb,
    partitioning::{Bvh, BvhBuildStrategy, BvhNode},
    query::{PointQuery, Ray},
};
use rayon::prelude::*;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Vale para a malha como ela estava: mudou a malha, monte de novo.
pub struct Arvore<'a> {
    malha: &'a Malha,
    bvh: Arc<Bvh>,
}

/// Numa figura grande a árvore leva segundos para montar, e um pedido só pergunta várias vezes
/// à mesma malha: antes, depois e na conferência. As últimas ficam aqui, com a marca da malha.
static ULTIMAS: Mutex<Vec<(Marca, Arc<Bvh>)>> = Mutex::new(Vec::new());
/// Malha menor do que isto se monta tão depressa quanto se procura.
const GRANDE: usize = 20_000;
/// Triângulos nas árvores guardadas, somados: uns 240 MB.
const GUARDA: usize = 3_000_000;

fn ultimas() -> MutexGuard<'static, Vec<(Marca, Arc<Bvh>)>> {
    // Quem parou no meio não deixa a lista pela metade: ela só troca de item inteiro.
    ULTIMAS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// O que diz que duas malhas têm a mesma árvore: quantos vértices e triângulos, e 128 bits
/// tirados de todos eles.
#[derive(Clone, Copy, PartialEq)]
struct Marca {
    vertices: usize,
    faces: usize,
    soma: [u64; 2],
}

impl Marca {
    fn nova(m: &Malha) -> Self {
        let mistura = |[a, b]: [u64; 2], n: u64| {
            [
                (a.rotate_left(23) ^ n).wrapping_mul(0x9E37_79B9_7F4A_7C15),
                (b.rotate_left(41) ^ n).wrapping_mul(0xD6E8_FEB8_6659_FD93),
            ]
        };
        let pedaco = |l: &[[u32; 3]]| {
            (l.iter().flatten()).fold([1, 2], |s, &n| mistura(s, u64::from(n) + 1))
        };
        let pontos: &[[u32; 3]] = bytemuck::cast_slice(&m.posicoes);
        // Em pedaços de tamanho fixo, somados na ordem: dá o mesmo com qualquer número de núcleos.
        let l = [pontos, &m.triangulos].map(|l| l.par_chunks(1 << 16).map(pedaco));
        let [a, b] = l.map(|l| l.collect::<Vec<_>>());
        let l = a.iter().chain(&b).flatten();
        Self {
            vertices: m.posicoes.len(),
            faces: m.triangulos.len(),
            soma: l.fold([3, 4], |s, &n| mistura(s, n)),
        }
    }
}

/// Onde o raio bateu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Batida {
    pub face: u32,
    pub distancia: f64,
    pub ponto: DVec3,
    /// Normal do triângulo, com tamanho 1.
    pub normal: DVec3,
}

/// O ponto da superfície mais perto do ponto pedido.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Perto {
    pub face: u32,
    pub distancia: f64,
    pub ponto: DVec3,
}

/// Direções sem alinhamento com nada, para o raio não passar rente a uma aresta.
const DIRECOES: [[f64; 3]; 3] = [
    [0.267_949_19, 0.534_522_48, 0.801_783_73],
    [-0.712_345_67, 0.301_511_34, 0.633_724_56],
    [0.408_248_29, -0.816_496_58, 0.408_248_31],
];

impl<'a> Arvore<'a> {
    /// # Panics
    /// Se a malha não passar em [`Malha::verificar`].
    pub fn nova(malha: &'a Malha) -> Self {
        if malha.triangulos.len() < GRANDE {
            let bvh = Arc::new(Self::montar(malha));
            return Self { malha, bvh };
        }
        let marca = Marca::nova(malha);
        let mut l = ultimas();
        if let Some(i) = l.iter().position(|x| x.0 == marca) {
            // Usada agora: vai para o fim da fila de sair.
            let x = l.remove(i);
            let bvh = x.1.clone();
            l.push(x);
            return Self { malha, bvh };
        }
        drop(l);
        let bvh = Arc::new(Self::montar(malha));
        if marca.faces <= GUARDA {
            let mut l = ultimas();
            l.retain(|x| x.0 != marca);
            l.push((marca, bvh.clone()));
            while l.iter().map(|x| x.0.faces).sum::<usize>() > GUARDA {
                l.remove(0);
            }
        }
        Self { malha, bvh }
    }

    fn montar(malha: &Malha) -> Bvh {
        // A busca usa f32: a folga evita perder um triângulo por arredondamento.
        let maior = malha
            .posicoes
            .iter()
            .flatten()
            .fold(0.0_f32, |m, c| m.max(c.abs()));
        let folga = maior * 1e-6;
        let caixas = malha.triangulos.iter().map(|t| {
            let p = t.map(|v| malha.posicoes[v as usize]);
            let lado = |f: fn(f32, f32) -> f32, s: f32| {
                [0, 1, 2].map(|i| f(f(p[0][i], p[1][i]), p[2][i]) + s)
            };
            Aabb::new(lado(f32::min, -folga).into(), lado(f32::max, folga).into())
        });
        Bvh::from_iter(BvhBuildStrategy::Binned, caixas.enumerate())
    }

    pub fn malha(&self) -> &'a Malha {
        self.malha
    }

    pub fn cantos(&self, face: u32) -> [DVec3; 3] {
        let [a, b, c] = self.malha.cantos(face as usize);
        [a.into(), b.into(), c.into()]
    }

    /// Normal do triângulo pela ordem dos cantos. Sem área, devolve zero.
    pub fn normal(&self, face: u32) -> DVec3 {
        let [a, b, c] = self.cantos(face);
        (b - a).cross(c - a).normalize_or_zero()
    }

    /// Primeira batida até `alcance` mm. `direcao` precisa ter tamanho 1.
    pub fn raio(&self, origem: DVec3, direcao: DVec3, alcance: f64) -> Option<Batida> {
        let (face, (_, distancia)) = self.bvh.find_best(
            alcance as f32,
            {
                let r = raio_f32(origem, direcao);
                move |no, melhor| no.cast_ray(&r, melhor)
            },
            |face, _| {
                let k = bate(origem, direcao, self.cantos(face), 1e-12)?;
                Some((k as f32, k))
            },
        )?;
        Some(Batida {
            face,
            distancia,
            ponto: origem + direcao * distancia,
            normal: self.normal(face),
        })
    }

    /// Ponto da superfície mais perto de `p`, se houver algum até `alcance` mm.
    pub fn mais_perto(&self, p: DVec3, alcance: f64) -> Option<Perto> {
        let q = p.as_vec3().to_array();
        let (face, (_, distancia, ponto)) = self
            .bvh
            .find_best(
                alcance as f32,
                |no, _| no.aabb().distance_to_local_point(q.into(), true),
                |face, _| {
                    let ponto = ponto_no_triangulo(p, self.cantos(face));
                    let d = ponto.distance(p);
                    Some(Candidato(d as f32, d, ponto))
                },
            )
            .map(|(f, c)| (f, (c.0, c.1, c.2)))?;
        Some(Perto {
            face,
            distancia,
            ponto,
        })
    }

    /// Faces cuja caixa encosta na caixa pedida, sem ordem definida.
    pub fn na_caixa(&self, minimo: DVec3, maximo: DVec3) -> impl Iterator<Item = u32> + '_ {
        let caixa = Aabb::new(
            minimo.as_vec3().to_array().into(),
            maximo.as_vec3().to_array().into(),
        );
        let caixa = BvhNode::leaf(caixa, 0);
        self.bvh.leaves(move |no| no.intersects(&caixa))
    }

    /// Quantas vezes a superfície dá a volta em `p`: 0 é fora, 1 é dentro, 2 é
    /// dentro de duas cascas ao mesmo tempo. Precisa de malha fechada.
    pub fn voltas(&self, p: DVec3) -> i32 {
        self.voltas_de(p, |_| true)
    }

    /// O mesmo, contando só as faces aceitas por `vale`.
    pub fn voltas_de(&self, p: DVec3, vale: impl Fn(u32) -> bool) -> i32 {
        // Três raios e fica o valor do meio: um raio azarado não decide sozinho.
        let mut v = DIRECOES.map(|d| {
            let l = self.cruzadas(p, DVec3::from(d).normalize());
            l.filter(|c| vale(c.0)).map(|c| c.2).sum::<i32>()
        });
        v.sort_unstable();
        v[1]
    }

    /// Todas as faces que o raio atravessa, sem ordem definida: a face, a distância, e 1 se
    /// ele sai da peça por ali ou -1 se entra.
    pub fn cruzadas(&self, p: DVec3, d: DVec3) -> impl Iterator<Item = (u32, f64, i32)> + '_ {
        let r = raio_f32(p, d);
        self.bvh
            .leaves(move |no| no.cast_ray(&r, f32::MAX) < f32::MAX)
            .filter_map(move |f| {
                let c = self.cantos(f);
                let k = bate(p, d, c, 0.0)?;
                let lado = (c[1] - c[0]).cross(c[2] - c[0]).dot(d);
                Some((f, k, if lado > 0.0 { 1 } else { -1 }))
            })
    }

    pub fn dentro(&self, p: DVec3) -> bool {
        self.voltas(p) != 0
    }
}

struct Candidato(f32, f64, DVec3);

impl parry3d::partitioning::BvhLeafCost for Candidato {
    fn cost(&self) -> f32 {
        self.0
    }
}

fn raio_f32(origem: DVec3, direcao: DVec3) -> Ray {
    Ray::new(
        origem.as_vec3().to_array().into(),
        direcao.as_vec3().to_array().into(),
    )
}

/// Distância até o triângulo, vindo de qualquer lado. `folga` alarga as bordas
/// para o raio não escapar entre dois triângulos vizinhos.
fn bate(o: DVec3, d: DVec3, [a, b, c]: [DVec3; 3], folga: f64) -> Option<f64> {
    let (e1, e2) = (b - a, c - a);
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det == 0.0 {
        return None;
    }
    let s = o - a;
    let u = s.dot(p) / det;
    let q = s.cross(e1);
    let v = d.dot(q) / det;
    let k = e2.dot(q) / det;
    (u >= -folga && v >= -folga && u + v <= 1.0 + folga && k > 0.0).then_some(k)
}

/// Ponto do triângulo mais perto de `p`.
pub fn ponto_no_triangulo(p: DVec3, [a, b, c]: [DVec3; 3]) -> DVec3 {
    let n = (b - a).cross(c - a);
    let area = n.length_squared();
    if area > 0.0 {
        let dentro = |x: DVec3, y: DVec3| (y - x).cross(p - x).dot(n) >= 0.0;
        if dentro(a, b) && dentro(b, c) && dentro(c, a) {
            return p - n * ((p - a).dot(n) / area);
        }
    }
    let no_lado = |x: DVec3, y: DVec3| {
        let l = y - x;
        let t = (p - x).dot(l) / l.length_squared().max(f64::MIN_POSITIVE);
        x + l * t.clamp(0.0, 1.0)
    };
    let mut melhor = no_lado(a, b);
    for q in [no_lado(b, c), no_lado(c, a)] {
        if q.distance_squared(p) < melhor.distance_squared(p) {
            melhor = q;
        }
    }
    melhor
}
