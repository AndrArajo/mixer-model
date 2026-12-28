//! Medidas de impressão: parede, saliência fina, balanço, apoio e equilíbrio.

use crate::{
    Arvore, Malha, Mancha, Vizinhanca,
    defeitos::{Cascas, Papel},
    grade::{Grade, manchas},
    regras::NaArea,
};
use glam::DVec3;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub use crate::perfil::Perfil;

/// O raio de espessura começa um pouco para dentro da superfície.
const RECUO: f64 = 1e-3;
/// Parede mais grossa do que isto não interessa.
pub const ESPESSURA_MAXIMA: f64 = 25.0;
/// Superfícies atravessadas antes de desistir.
const TRAVESSIAS: usize = 8;

/// Mede a parede: do vértice para dentro, até sair pelo outro lado.
///
/// Só conta a saída pela mesma casca, porque cascas que se atravessam viram uma
/// peça só no fatiador. Vazio por dentro da peça conta como outro lado.
pub struct Espessura<'a> {
    arvore: &'a Arvore<'a>,
    cascas: &'a Cascas,
    normais: Vec<[f32; 3]>,
    casca_do_vertice: Vec<u32>,
}

impl<'a> Espessura<'a> {
    pub fn nova(arvore: &'a Arvore<'a>, cascas: &'a Cascas) -> Self {
        Self {
            arvore,
            cascas,
            normais: arvore.malha().normais_dos_vertices(),
            casca_do_vertice: cascas.dos_vertices(arvore.malha()),
        }
    }

    /// Normal do vértice apontando para fora do material.
    pub fn normal(&self, vertice: u32) -> Option<DVec3> {
        let casca = self.casca_do_vertice[vertice as usize];
        let c = self.cascas.lista.get(casca as usize)?;
        let n = DVec3::from(self.normais[vertice as usize].map(f64::from));
        (n != DVec3::ZERO).then_some(if c.papel == Papel::Avesso { -n } else { n })
    }

    /// A casca a que o vértice pertence.
    pub fn casca(&self, vertice: u32) -> u32 {
        self.casca_do_vertice[vertice as usize]
    }

    /// Em mm, ou `None` se não achou o outro lado até [`ESPESSURA_MAXIMA`].
    pub fn no_vertice(&self, vertice: u32) -> Option<f64> {
        let n = self.normal(vertice)?;
        let p = DVec3::from(self.arvore.malha().posicoes[vertice as usize].map(f64::from));
        self.em(p, n, self.casca_do_vertice[vertice as usize])
    }

    /// Espessura num ponto da superfície, com a normal para fora e a casca dele.
    pub fn em(&self, ponto: DVec3, normal: DVec3, casca: u32) -> Option<f64> {
        let papel = |c: u32| self.cascas.lista[c as usize].papel;
        let mut andado = RECUO;
        for _ in 0..TRAVESSIAS {
            let b =
                self.arvore
                    .raio(ponto - normal * andado, -normal, ESPESSURA_MAXIMA - andado)?;
            andado += b.distancia;
            let outra = self.cascas.da_face[b.face as usize];
            let fora = if papel(outra) == Papel::Avesso {
                -b.normal
            } else {
                b.normal
            };
            let mesma =
                outra == casca || (papel(outra) == Papel::Vazio) != (papel(casca) == Papel::Vazio);
            if fora.dot(normal) < 0.0 && mesma {
                return Some(andado);
            }
            andado += RECUO;
        }
        None
    }

    /// De todos os vértices. Sem medida fica infinito.
    pub fn em_todos(&self) -> Vec<f32> {
        (0..self.normais.len() as u32)
            .into_par_iter()
            .map(|v| self.no_vertice(v).map_or(f32::INFINITY, |t| t as f32))
            .collect()
    }

    /// Diâmetro da parte fina em volta do vértice, para achar fio e ponta: a
    /// maior das duas medidas da seção mais estreita. Chapa não conta, porque
    /// numa das direções ela é larga.
    fn diametro(&self, vertice: u32, espessura: f64, limite: f64) -> Option<f64> {
        const LADOS: u32 = 6;
        let n = self.normal(vertice)?;
        let p = DVec3::from(self.arvore.malha().posicoes[vertice as usize].map(f64::from));
        let meio = p - n * (espessura / 2.0);
        let (x, y) = n.any_orthonormal_pair();
        let largura = (0..LADOS)
            .map(|k| {
                let (s, c) = (f64::from(k) * std::f64::consts::PI / f64::from(LADOS)).sin_cos();
                let d = x * c + y * s;
                let ate = |d: DVec3| {
                    self.arvore
                        .raio(meio, d, limite)
                        .map_or(limite, |b| b.distancia)
                };
                ate(d) + ate(-d)
            })
            .fold(f64::INFINITY, f64::min);
        Some(largura.max(espessura)).filter(|d| *d < limite)
    }
}

/// Resumo da parede de uma peça.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Parede {
    pub vertices: usize,
    pub minima_mm: Option<f64>,
    pub abaixo_do_minimo_pct: f64,
    pub abaixo_do_recomendado_pct: f64,
    /// Parede fina de verdade.
    pub regioes_finas: Vec<Mancha>,
    /// Fina só por ser quina afiada: imprime, mas pode lascar.
    pub quinas: Vec<Mancha>,
    /// Fios e pontas com diâmetro abaixo do limite.
    pub saliencias_finas: Vec<Mancha>,
}

impl Parede {
    /// `espessura` é o resultado de [`Espessura::em_todos`].
    pub fn medir(e: &Espessura, espessura: &[f32], v: &Vizinhanca, perfil: &Perfil) -> Self {
        let m = e.arvore.malha();
        let ponto = |v: u32| DVec3::from(m.posicoes[v as usize].map(f64::from));
        let usados = e
            .casca_do_vertice
            .iter()
            .filter(|c| **c != u32::MAX)
            .count();
        let abaixo = |limite: f64| -> Vec<u32> {
            (0..espessura.len() as u32)
                .filter(|&v| f64::from(espessura[v as usize]) < limite)
                .collect()
        };
        let pct = |n: usize| 100.0 * n as f64 / usados.max(1) as f64;
        let finos = abaixo(perfil.parede_min_mm);
        let minima = espessura.iter().copied().fold(f32::INFINITY, f32::min);

        let perto = perfil.parede_min_mm * 1.5;
        let vivas = quinas_vivas(m, v)
            .into_iter()
            .map(ponto)
            .collect::<Vec<_>>();
        let grade = Grade::nova(&vivas, perto);
        let (quina, parede): (Vec<u32>, Vec<u32>) = finos
            .iter()
            .partition(|&&v| grade.perto(ponto(v), perto).next().is_some());
        let juntar = |l: &[u32], lado: f64, valor: &dyn Fn(u32) -> f64| {
            let p: Vec<DVec3> = l.iter().map(|&v| ponto(v)).collect();
            let valores: Vec<f64> = l.iter().map(|&v| valor(v)).collect();
            manchas(&p, &valores, lado, 4)
        };
        let esp = |v: u32| f64::from(espessura[v as usize]);

        let limite = perfil.saliencia_min_diametro_mm;
        let fios: BTreeMap<u32, f64> = abaixo(limite)
            .into_par_iter()
            .filter_map(|v| Some((v, e.diametro(v, esp(v), limite)?)))
            .collect::<Vec<_>>()
            .into_iter()
            .collect();
        let vertices_dos_fios: Vec<u32> = fios.keys().copied().collect();
        Self {
            vertices: usados,
            minima_mm: minima.is_finite().then_some(f64::from(minima)),
            abaixo_do_minimo_pct: pct(finos.len()),
            abaixo_do_recomendado_pct: pct(abaixo(perfil.parede_recomendada_mm).len()),
            regioes_finas: juntar(&parede, 2.0, &esp),
            quinas: juntar(&quina, 3.0, &esp),
            saliencias_finas: juntar(&vertices_dos_fios, limite, &|v| fios[&v]),
        }
    }
}

/// O ponto mais fino dos vértices de `dentro`: a parede, sem contar quina viva, ou, com
/// `fio`, o diâmetro de fio e ponta até esse limite. O que não se acha vale
/// [`ESPESSURA_MAXIMA`].
pub fn menor_na_area(
    m: &Malha,
    espessura: &[f32],
    dentro: &[bool],
    perfil: &Perfil,
    fio: Option<f64>,
) -> NaArea {
    let ponto = |v: u32| DVec3::from(m.posicoes[v as usize].map(f64::from));
    let l = (0..espessura.len() as u32).filter(|&v| dentro[v as usize]);
    let l = l.map(|v| (v, f64::from(espessura[v as usize])));
    let valores: Vec<(u32, f64)> = if let Some(limite) = fio {
        let arvore = Arvore::nova(m);
        let cascas = Cascas::nova(&arvore);
        let e = Espessura::nova(&arvore, &cascas);
        let l: Vec<_> = l.filter(|x| x.1 < limite).collect();
        l.into_par_iter()
            .filter_map(|(v, t)| Some((v, e.diametro(v, t, limite)?)))
            .collect()
    } else {
        let perto = perfil.parede_min_mm * 1.5;
        let vivas = quinas_vivas(m, &Vizinhanca::nova(m)).into_iter().map(ponto);
        let vivas: Vec<_> = vivas.collect();
        let grade = Grade::nova(&vivas, perto.max(0.01));
        l.filter(|x| x.1.is_finite() && grade.perto(ponto(x.0), perto).next().is_none())
            .collect()
    };
    let menor = valores
        .into_iter()
        .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    menor.map_or(
        NaArea {
            valor: ESPESSURA_MAXIMA,
            onde: None,
        },
        |(v, valor)| NaArea {
            valor,
            onde: Some(ponto(v).to_array()),
        },
    )
}

/// Vértices de arestas em que as duas faces formam uma ponta de menos de 70°.
fn quinas_vivas(m: &Malha, v: &Vizinhanca) -> Vec<u32> {
    let n = m.normais_das_faces();
    let n = |f: u32| DVec3::from(n[f as usize].map(f64::from));
    let mut l: Vec<u32> = (0..v.arestas().len() as u32)
        .into_par_iter()
        .filter(|&a| matches!(*v.faces_da_aresta(a), [f, g] if n(f).dot(n(g)) < -0.34))
        .flat_map_iter(|a| v.arestas()[a as usize].vertices)
        .collect();
    l.par_sort_unstable();
    l.dedup();
    l
}

/// Área que fica no ar, virada para baixo além do ângulo do perfil.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Balanco {
    pub area_mm2: f64,
    pub pct: f64,
    /// `soma` é a área da mancha.
    pub regioes: Vec<Mancha>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Apoio {
    /// Altura em que a peça encosta na mesa.
    pub z_mm: f64,
    pub area_mm2: f64,
    /// Em mm³, com sinal.
    pub volume_mm3: f64,
    pub centro_de_massa: [f64; 3],
    /// Do centro de massa até a borda do apoio. Negativa: a peça tomba.
    pub margem_mm: f64,
    pub estavel: bool,
    /// Área de uma ponta que desce abaixo do apoio e levanta a peça.
    pub ponta_abaixo_mm2: f64,
    pub massa_g: f64,
}

struct Faces {
    normal: Vec<DVec3>,
    centro: Vec<DVec3>,
    area: Vec<f64>,
}

impl Faces {
    /// Com as normais para fora: casca virada do avesso é desvirada na conta.
    fn nova(m: &Malha, cascas: &Cascas) -> Self {
        let partes: Vec<(DVec3, DVec3, f64)> = (0..m.triangulos.len())
            .into_par_iter()
            .map(|f| {
                let [a, b, c] = m.cantos(f).map(DVec3::from);
                let n = (b - a).cross(c - a);
                let s = if cascas.papel_da_face(f as u32) == Papel::Avesso {
                    -1.0
                } else {
                    1.0
                };
                (
                    n.normalize_or_zero() * s,
                    (a + b + c) / 3.0,
                    n.length() / 2.0,
                )
            })
            .collect();
        Self {
            normal: partes.iter().map(|p| p.0).collect(),
            centro: partes.iter().map(|p| p.1).collect(),
            area: partes.iter().map(|p| p.2).collect(),
        }
    }

    fn soma(&self, vale: impl Fn(usize) -> bool) -> f64 {
        (0..self.area.len())
            .filter(|&f| vale(f))
            .map(|f| self.area[f])
            .sum()
    }
}

/// Balanço e apoio da peça, com a mesa no ponto mais baixo dela.
pub fn balanco_e_apoio(m: &Malha, cascas: &Cascas, perfil: &Perfil) -> (Balanco, Apoio) {
    let f = Faces::nova(m, cascas);
    let n = f.area.len();
    let area_total = f.soma(|_| true);
    let folga = perfil.base_tolerancia_mm;
    let base = m
        .posicoes
        .iter()
        .map(|p| f64::from(p[2]))
        .fold(f64::INFINITY, f64::min);

    let limite = -perfil.overhang_graus.to_radians().cos();
    let no_ar: Vec<usize> = (0..n)
        .filter(|&i| f.normal[i].z < limite && f.centro[i].z > base + folga)
        .collect();
    let area_no_ar: f64 = no_ar.iter().map(|&i| f.area[i]).sum();
    let balanco = Balanco {
        area_mm2: area_no_ar,
        pct: 100.0 * area_no_ar / area_total.max(1e-9),
        regioes: manchas(
            &no_ar.iter().map(|&i| f.centro[i]).collect::<Vec<_>>(),
            &no_ar.iter().map(|&i| f.area[i]).collect::<Vec<_>>(),
            4.0,
            3,
        ),
    };

    // O apoio é a primeira faixa com área de verdade virada para a mesa. Sem
    // isso, um respingo embaixo da peça passaria por chão.
    let mut baixo: Vec<usize> = (0..n).filter(|&i| f.normal[i].z < -0.85).collect();
    baixo.sort_by(|&a, &b| f.centro[a].z.total_cmp(&f.centro[b].z).then(a.cmp(&b)));
    let alvo = (baixo.iter().map(|&i| f.area[i]).sum::<f64>() / 2.0).min(5.0);
    let mut soma = 0.0;
    let z_apoio = baixo
        .iter()
        .find(|&&i| {
            soma += f.area[i];
            soma >= alvo
        })
        .map_or(base, |&i| f.centro[i].z);
    let z = if z_apoio - base > folga {
        z_apoio
    } else {
        base
    };
    let ponta = if z > base {
        f.soma(|i| f.centro[i].z < z - folga)
    } else {
        0.0
    };

    let (mut volume, mut momento) = (0.0, DVec3::ZERO);
    for i in 0..n {
        let [a, b, c] = m.cantos(i).map(DVec3::from);
        let s = if cascas.papel_da_face(i as u32) == Papel::Avesso {
            -1.0
        } else {
            1.0
        };
        let v = s * a.dot(b.cross(c)) / 6.0;
        volume += v;
        momento += (a + b + c) / 4.0 * v;
    }
    let centro = if volume.abs() > 1e-9 {
        momento / volume
    } else {
        let d = m.medir();
        (DVec3::from(d.minimo) + DVec3::from(d.maximo)) / 2.0
    };
    let pontos = m
        .posicoes
        .iter()
        .filter(|p| (f64::from(p[2]) - z).abs() <= folga)
        .map(|p| [f64::from(p[0]), f64::from(p[1])])
        .collect();
    let margem = margem(&contorno_convexo(pontos), [centro.x, centro.y]);
    let cheio = volume.abs() / 1000.0;
    let parede = (volume.abs().min(area_total * perfil.parede_fatiador_mm)) / 1000.0;
    let apoio = Apoio {
        z_mm: z,
        area_mm2: f.soma(|i| f.centro[i].z <= z + folga && f.normal[i].z < -0.85),
        volume_mm3: volume,
        centro_de_massa: centro.to_array(),
        margem_mm: margem,
        estavel: margem > perfil.tombo_margem_mm,
        ponta_abaixo_mm2: ponta,
        massa_g: (parede + (cheio - parede) * perfil.infill) * perfil.densidade_g_cm3,
    };
    (balanco, apoio)
}

fn giro(o: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

/// O menor contorno sem reentrância em volta dos pontos, no sentido anti-horário.
pub(crate) fn contorno_convexo(mut p: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup();
    if p.len() < 3 {
        return p;
    }
    let meia = |pontos: &mut dyn Iterator<Item = &[f64; 2]>| {
        let mut l: Vec<[f64; 2]> = Vec::new();
        for &q in pontos {
            while l.len() >= 2 && giro(l[l.len() - 2], l[l.len() - 1], q) <= 0.0 {
                l.pop();
            }
            l.push(q);
        }
        l.pop();
        l
    };
    let mut c = meia(&mut p.iter());
    c.extend(meia(&mut p.iter().rev()));
    c
}

/// Distância de `q` até a borda do contorno, negativa se estiver fora.
fn margem(c: &[[f64; 2]], q: [f64; 2]) -> f64 {
    if c.len() < 3 {
        return -1.0;
    }
    let (mut menor, mut dentro) = (f64::INFINITY, true);
    for i in 0..c.len() {
        let (a, b) = (c[i], c[(i + 1) % c.len()]);
        dentro &= giro(a, b, q) >= 0.0;
        let l = [b[0] - a[0], b[1] - a[1]];
        let t =
            ((q[0] - a[0]) * l[0] + (q[1] - a[1]) * l[1]) / (l[0] * l[0] + l[1] * l[1]).max(1e-12);
        let t = t.clamp(0.0, 1.0);
        menor = menor.min((a[0] + l[0] * t - q[0]).hypot(a[1] + l[1] * t - q[1]));
    }
    if dentro { menor } else { -menor }
}
