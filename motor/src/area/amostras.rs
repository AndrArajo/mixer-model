//! Uma área guardada por amostras da superfície: ponto, para onde ele olha e de
//! quem ele é. Não depende do número dos vértices, então continua valendo quando
//! a malha é trocada. Em outra malha, cada face é de quem for a amostra mais perto.

use crate::{Arvore, Cena, area::pele::Pele, desenho::caixa, superficie::percentil};
use glam::DVec3;
use parry3d::{
    bounding_volume::Aabb,
    partitioning::{Bvh, BvhBuildStrategy, BvhLeafCost},
    query::PointQuery,
};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// De quem é cada face, por peça.
pub type Rotulos = Vec<Vec<u32>>;

/// Quanto pesa olhar para o lado contrário, em mm: o outro lado da parede e o dedo
/// vizinho ficam longe, mesmo encostados.
const PESO_DO_LADO: f64 = 1.5;
/// Quanto pesa ser de outra peça, em mm.
const PESO_DA_PECA: f64 = 0.3;
/// Superfície que saiu mais do que isto do lugar não é mais a mesma, em mm.
const SAIU: f64 = 0.4;

#[derive(Clone, Debug, PartialEq)]
struct Amostra {
    ponto: DVec3,
    normal: DVec3,
    peca: u16,
    rotulo: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Amostras {
    /// Canto mínimo e máximo da figura de onde as amostras saíram.
    caixa: [[f64; 3]; 2],
    pecas: Vec<String>,
    #[serde(with = "compacta")]
    lista: Vec<Amostra>,
}

/// As amostras levadas para uma figura.
#[derive(Clone, Debug)]
pub struct Achadas {
    pub rotulos: Rotulos,
    /// Se a superfície da face saiu do lugar em que a amostra foi tirada.
    pub saiu: Vec<Vec<bool>>,
    /// Quanto a figura inteira cresceu em cada eixo, quando foi isso que mudou.
    pub escala: Option<[f64; 3]>,
}

struct Custo(f64, f64);

impl BvhLeafCost for Custo {
    fn cost(&self) -> f32 {
        self.0 as f32
    }
}

impl Amostras {
    /// Tira amostras de uma figura em que se sabe de quem é cada face. Na mesma
    /// malha, [`Amostras::achar`] devolve exatamente `rotulos`.
    pub fn tirar(cena: &Cena, peles: &[Pele], rotulos: &Rotulos) -> Self {
        let (min, max) = caixa(cena).unwrap_or_default();
        let mut a = Self {
            caixa: [min.to_array(), max.to_array()],
            pecas: cena.objetos.iter().map(|o| o.nome.clone()).collect(),
            lista: Vec::new(),
        };
        a.juntar(peles, rotulos, &|_| true);
        for _ in 0..3 {
            if a.corrigir(cena, peles, rotulos, &|_| true) == 0 {
                break;
            }
        }
        a
    }

    /// Troca as amostras de quem `mudou` pelas da figura de agora.
    pub fn trocar(
        &mut self,
        cena: &Cena,
        peles: &[Pele],
        rotulos: &Rotulos,
        mudou: &dyn Fn(u32) -> bool,
    ) {
        self.lista.retain(|a| !mudou(a.rotulo));
        for o in &cena.objetos {
            if !self.pecas.contains(&o.nome) {
                self.pecas.push(o.nome.clone());
            }
        }
        self.juntar(peles, rotulos, mudou);
        for _ in 0..3 {
            if self.corrigir(cena, peles, rotulos, mudou) == 0 {
                break;
            }
        }
    }

    pub fn quantas(&self) -> usize {
        self.lista.len()
    }

    /// Distância comum entre duas amostras, em mm.
    fn vao(&self) -> f64 {
        let [min, max] = self.caixa.map(DVec3::from);
        ((max - min).length() / 170.0).clamp(0.05, 1.5)
    }

    /// Todas as faces da borda, dos dois lados, e uma por cubinho no miolo. Face maior
    /// que o vão leva várias, para a malha seguinte poder ser mais fina.
    fn juntar(&mut self, peles: &[Pele], rotulos: &Rotulos, vale: &dyn Fn(u32) -> bool) {
        let vao = self.vao();
        for (i, (pele, r)) in peles.iter().zip(rotulos).enumerate() {
            let mut cheios = HashSet::new();
            for f in 0..r.len() as u32 {
                let eu = r[f as usize];
                let borda = pele.vizinhas(f).any(|(g, _)| {
                    let outro = r[g as usize];
                    outro != eu && (vale(outro) || vale(eu))
                });
                let n = pele.normal(f);
                let c = pele.centro(f);
                let mut miolo = || {
                    let oitavo = n.to_array().map(|c| c > 0.0);
                    cheios.insert(((c / vao).floor().as_ivec3().to_array(), oitavo, eu))
                };
                if borda || (vale(eu) && miolo()) {
                    self.por(i, c, n, eu);
                    let l = pele.cantos(f);
                    let maior = (0..3).map(|k| l[k].distance(l[(k + 1) % 3]));
                    let maior = maior.fold(0.0, f64::max);
                    if maior > 3.0 * vao {
                        let partes = (maior / (2.0 * vao)).ceil().min(100.0) as u32;
                        espalhar(l, partes).for_each(|p| self.por(i, p, n, eu));
                    }
                }
            }
        }
    }

    /// Já arredonda como no arquivo: gravar e ler não pode mudar o resultado.
    fn por(&mut self, peca: usize, ponto: DVec3, normal: DVec3, rotulo: u32) {
        self.lista.push(Amostra {
            ponto: (ponto * compacta::FINO).round() / compacta::FINO,
            normal: ((normal * compacta::LADO).round() / compacta::LADO).normalize_or_zero(),
            peca: peca as u16,
            rotulo,
        });
    }

    /// Põe amostra nas faces que sairiam com o dono errado. Devolve quantas eram.
    fn corrigir(
        &mut self,
        cena: &Cena,
        peles: &[Pele],
        rotulos: &Rotulos,
        vale: &dyn Fn(u32) -> bool,
    ) -> usize {
        let achadas = self.rotular(cena, peles, [DVec3::ONE, DVec3::ZERO]).0;
        let antes = self.lista.len();
        for (i, pele) in peles.iter().enumerate() {
            for (f, (&a, &r)) in achadas[i].iter().zip(&rotulos[i]).enumerate() {
                if a != r && (vale(a) || vale(r)) {
                    let f = f as u32;
                    self.por(i, pele.centro(f), pele.normal(f), r);
                }
            }
        }
        self.lista.len() - antes
    }

    /// De quem é cada face de `cena`.
    pub fn achar(&self, cena: &Cena, peles: &[Pele]) -> Achadas {
        let ida = self.acompanhar(cena);
        let (rotulos, saiu) = self.rotular(cena, peles, ida.unwrap_or([DVec3::ONE, DVec3::ZERO]));
        Achadas {
            rotulos,
            saiu,
            escala: ida.map(|i| i[0].to_array()),
        }
    }

    /// As faces de quem tem o rótulo 1, que é como uma área guarda o que é dela.
    pub fn dentro(&self, cena: &Cena, peles: &[Pele]) -> Vec<Vec<bool>> {
        let l = self.achar(cena, peles).rotulos;
        l.iter()
            .map(|r| r.iter().map(|&c| c == 1).collect())
            .collect()
    }

    /// Se a figura inteira mudou de tamanho ou de lugar, a escala e o passo que
    /// levam as amostras junto. Só vale quando encaixa melhor do que ficar parado.
    fn acompanhar(&self, cena: &Cena) -> Option<[DVec3; 2]> {
        const PROVAS: usize = 1000;
        if self.lista.is_empty() {
            return None;
        }
        let [a0, a1] = self.caixa.map(DVec3::from);
        let (b0, b1) = caixa(cena)?;
        let (la, lb) = (a1 - a0, b1 - b0);
        if (b0 - a0).abs().max((b1 - a1).abs()).max_element() <= la.max_element() * 1e-4 {
            return None;
        }
        let escala = lb / la.max(DVec3::splat(1e-9));
        let ida = [escala, b0 - a0 * escala];
        let arvores: Vec<Arvore> = cena.malhas().map(Arvore::nova).collect();
        let longe = |[escala, passo]: [DVec3; 2]| {
            let l = self.lista.par_iter();
            let mut d: Vec<f64> = l
                .step_by(self.lista.len().div_ceil(PROVAS))
                .map(|a| {
                    let p = a.ponto * escala + passo;
                    let perto = arvores.iter().filter_map(|a| a.mais_perto(p, 50.0));
                    perto.map(|p| p.distancia).fold(50.0, f64::min)
                })
                .collect();
            percentil(&mut d, 75.0).unwrap_or(0.0)
        };
        let (parado, junto) = (longe([DVec3::ONE, DVec3::ZERO]), longe(ida));
        (junto < parado * 0.5).then_some(ida)
    }

    fn rotular(
        &self,
        cena: &Cena,
        peles: &[Pele],
        [escala, passo]: [DVec3; 2],
    ) -> (Rotulos, Vec<Vec<bool>>) {
        let pontos: Vec<DVec3> = self
            .lista
            .iter()
            .map(|a| a.ponto * escala + passo)
            .collect();
        // Esticar a figura inclina a superfície ao contrário do que estica o ponto.
        let normais: Vec<DVec3> = self
            .lista
            .iter()
            .map(|a| (a.normal / escala).normalize_or_zero())
            .collect();
        let caixas = pontos.iter().map(|p| {
            let p = p.as_vec3().to_array().into();
            Aabb::new(p, p)
        });
        let bvh = Bvh::from_iter(BvhBuildStrategy::Binned, caixas.enumerate());
        let da_peca: Vec<Option<u16>> = cena
            .objetos
            .iter()
            .map(|o| {
                self.pecas
                    .iter()
                    .position(|n| *n == o.nome)
                    .map(|i| i as u16)
            })
            .collect();
        // Sem amostra por perto, a superfície não estava lá.
        let longe = 5.0 * self.vao() * escala.max_element().max(1.0) + SAIU;
        let achar = |i: usize, f: u32| -> (u32, bool) {
            let (c, n) = (peles[i].centro(f), peles[i].normal(f));
            let q = c.as_vec3().to_array();
            let melhor = bvh.find_best(
                f32::MAX,
                |no, _| no.aabb().distance_to_local_point(q.into(), true),
                |k, _| {
                    let a = &self.lista[k as usize];
                    let reto = c.distance(pontos[k as usize]);
                    let lado = if n == DVec3::ZERO || a.normal == DVec3::ZERO {
                        0.0
                    } else {
                        PESO_DO_LADO * (1.0 - n.dot(normais[k as usize]))
                    };
                    let peca = f64::from(u8::from(da_peca[i] != Some(a.peca))) * PESO_DA_PECA;
                    Some(Custo(reto + lado + peca, lado))
                },
            );
            let Some((k, custo)) = melhor else {
                return (u32::MAX, true);
            };
            let p = pontos[k as usize];
            let fora = (c - p).dot(normais[k as usize]).abs();
            let longe = c.distance(p) > longe;
            let rotulo = self.lista[k as usize].rotulo;
            (rotulo, longe || fora > SAIU || custo.1 > PESO_DO_LADO)
        };
        peles
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let l = (0..p.faces() as u32).into_par_iter();
                l.map(|f| achar(i, f)).unzip()
            })
            .unzip()
    }
}

/// O meio de cada pedaço do triângulo cortado em `n` por lado.
fn espalhar([a, b, c]: [DVec3; 3], n: u32) -> impl Iterator<Item = DVec3> {
    let lugar =
        move |x: f64, y: f64| a + (b - a) * (x / f64::from(n)) + (c - a) * (y / f64::from(n));
    (0..n).flat_map(move |i| {
        (0..n - i).flat_map(move |j| {
            let (x, y) = (f64::from(i), f64::from(j));
            let em_pe = lugar(x + 1.0 / 3.0, y + 1.0 / 3.0);
            let virado = (i + j + 1 < n).then(|| lugar(x + 2.0 / 3.0, y + 2.0 / 3.0));
            std::iter::once(em_pe).chain(virado)
        })
    })
}

/// As amostras num texto curto: 21 bytes cada, espremidos e em letras.
pub(crate) mod compacta {
    use super::{Amostra, DVec3};
    use serde::{Deserialize, Deserializer, Serializer, de::Error as _, ser::Error as _};

    const LETRAS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    const TAMANHO: usize = 21;
    /// O ponto fica em milésimos de mm.
    pub const FINO: f64 = 1000.0;
    pub const LADO: f64 = 127.0;

    pub(super) fn serialize<S: Serializer>(l: &[Amostra], s: S) -> Result<S::Ok, S::Error> {
        let mut b = Vec::with_capacity(l.len() * TAMANHO);
        for a in l {
            for c in a.ponto.to_array() {
                b.extend(((c * FINO).round() as i32).to_le_bytes());
            }
            b.extend(a.normal.to_array().map(|c| (c * LADO).round() as i8 as u8));
            b.extend(a.peca.to_le_bytes());
            b.extend(a.rotulo.to_le_bytes());
        }
        let b = zstd::encode_all(&b[..], 3).map_err(S::Error::custom)?;
        s.serialize_str(&em_letras(&b))
    }

    pub(super) fn deserialize<'d, D: Deserializer<'d>>(d: D) -> Result<Vec<Amostra>, D::Error> {
        let ruim = || D::Error::custom("as amostras da área estão estragadas");
        let b = em_bytes(&String::deserialize(d)?).ok_or_else(ruim)?;
        let b = zstd::decode_all(&b[..]).map_err(|_| ruim())?;
        let (l, sobra) = b.as_chunks::<TAMANHO>();
        if !sobra.is_empty() {
            return Err(ruim());
        }
        let quatro = |a: &[u8; TAMANHO], i: usize| [a[i], a[i + 1], a[i + 2], a[i + 3]];
        let ler = |a: &[u8; TAMANHO]| {
            let c = [0, 4, 8].map(|i| f64::from(i32::from_le_bytes(quatro(a, i))) / FINO);
            let n = [12, 13, 14].map(|i| f64::from(a[i] as i8) / LADO);
            Amostra {
                ponto: DVec3::from(c),
                normal: DVec3::from(n).normalize_or_zero(),
                peca: u16::from_le_bytes([a[15], a[16]]),
                rotulo: u32::from_le_bytes(quatro(a, 17)),
            }
        };
        Ok(l.iter().map(ler).collect())
    }

    pub fn em_letras(b: &[u8]) -> String {
        let mut t = String::with_capacity(b.len() * 4 / 3 + 4);
        for c in b.chunks(3) {
            let n = c.iter().fold(0_u32, |n, x| n << 8 | u32::from(*x)) << (8 * (3 - c.len()));
            for i in 0..=c.len() {
                t.push(char::from(LETRAS[(n >> (18 - 6 * i) & 63) as usize]));
            }
        }
        t
    }

    pub fn em_bytes(t: &str) -> Option<Vec<u8>> {
        let mut b = Vec::with_capacity(t.len() * 3 / 4);
        for c in t.as_bytes().chunks(4) {
            let mut n = 0_u32;
            for l in c {
                n = n << 6 | LETRAS.iter().position(|x| x == l)? as u32;
            }
            n <<= 6 * (4 - c.len());
            b.extend(&n.to_be_bytes()[1..c.len()]);
        }
        Some(b)
    }
}
