//! Medidas de impressão: parede, saliência fina, balanço, apoio e equilíbrio.

use crate::{
    Arvore, Malha, Mancha, Vizinhanca,
    defeitos::{Cascas, Papel},
    grade::{Grade, manchas},
    montagem::na_face,
    regras::{NaArea, REGIAO},
};
use glam::DVec3;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

pub use crate::perfil::Perfil;

/// O raio de espessura começa um pouco para dentro da superfície.
const RECUO: f64 = 1e-3;
/// Parede mais grossa do que isto não interessa.
pub const ESPESSURA_MAXIMA: f64 = 25.0;
/// Superfícies atravessadas antes de desistir.
const TRAVESSIAS: usize = 8;
/// Distância entre os pontos medidos dentro de uma face. Face menor do que isto tem um só.
const PASSO: f64 = 0.5;
/// Numa peça enorme o passo cresce, para os pontos não passarem mais ou menos disto.
const PONTOS: f64 = 5e5;
/// Quanto o ponto do canto de uma face fica para dentro dela.
const DO_CANTO: f64 = 0.01;
/// Duas faces mais juntas do que isto são uma dobra da malha, e não plástico.
const DOBRA: f64 = 0.01;
/// Face mais estreita do que isto não tem direção em que se confie.
const LASCA: f64 = 5e-3;
/// Duas faces que se olham com o cosseno das normais acima disto fazem um canto de mais de
/// 70°, e não uma parede nem uma ponta.
const CANTO: f64 = -0.34;
/// Abaixo disto, menos de 20° entre elas, são os dois lados de uma chapa.
const CHAPA: f64 = -0.94;

/// A parede medida num ponto de dentro de uma face, pela normal dela.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NaFace {
    pub face: u32,
    pub ponto: [f32; 3],
    /// Infinito quando não há outro lado até [`ESPESSURA_MAXIMA`].
    pub mm: f32,
    /// A área que o ponto representa. Zero nos pontos que só procuram o canto mais fino.
    pub area: f32,
    /// O vértice da face que fala por este ponto. `None`: o ponto conta sozinho.
    pub vertice: Option<u32>,
    /// O outro lado está quase paralelo.
    pub chapa: bool,
}

impl NaFace {
    fn ponto(&self) -> DVec3 {
        DVec3::from(self.ponto.map(f64::from))
    }
}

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
        Some(self.outro_lado(ponto, normal, casca)?.0)
    }

    /// A espessura e o cosseno entre a normal daqui e a do outro lado: -1 é uma chapa.
    fn outro_lado(&self, ponto: DVec3, normal: DVec3, casca: u32) -> Option<(f64, f64)> {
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
                return Some((andado, fora.dot(normal)));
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

    /// O que os vértices das faces grandes não veem: em cada um, o mais fino que há dentro das
    /// faces dele. Face pequena fica de fora, que nela o vértice basta.
    pub fn das_faces_grandes(&self) -> Vec<f64> {
        let m = self.arvore.malha();
        let fino = |f: u32| {
            let face = Face::nova(self, f).filter(|x| x.lado > PASSO)?;
            let mut pontos = Vec::new();
            na_face(face.cantos, PASSO, &mut pontos);
            let l = pontos.iter().map(|a| face.medir(self, a.p, 0.0, None));
            let l = l.filter(|x| x.chapa).map(|x| f64::from(x.mm));
            Some((f, l.reduce(f64::min)?))
        };
        let faces = (0..m.triangulos.len() as u32).into_par_iter();
        let finas: Vec<(u32, f64)> = faces.filter_map(fino).collect();
        let mut l = vec![f64::INFINITY; m.posicoes.len()];
        for (f, mm) in finas {
            for v in m.triangulos[f as usize] {
                l[v as usize] = l[v as usize].min(mm);
            }
        }
        l
    }

    /// Dentro de todas as faces, pela normal de cada uma. O vértice sozinho não basta: numa
    /// quina ele mede a diagonal. `espessura` é o resultado de [`Espessura::em_todos`]. Onde
    /// pode haver menos do que `limite` mm, ou o mais fino da peça, também se olham os cantos:
    /// numa face inclinada é num deles que está o ponto mais fino.
    pub fn nas_faces(&self, espessura: &[f32], limite: f64) -> Vec<NaFace> {
        let m = self.arvore.malha();
        let passo = PASSO.max((m.medir().area / PONTOS).sqrt());
        let n = m.triangulos.len() as u32;
        // Face pequena de parede bem mais grossa do que o limite, com os três vértices olhando
        // para onde ela olha: eles já dizem que ali não há nada fino.
        let grossa = |face: &Face, v: [u32; 3]| -> Option<f32> {
            let t = v.map(|v| espessura[v as usize]);
            let menor = t.into_iter().fold(f32::INFINITY, f32::min);
            let junto = |v: u32| {
                let n = self.normais[v as usize].map(f64::from);
                DVec3::from(n).normalize_or_zero().dot(face.normal).abs() > 0.98
            };
            (limite > 0.0
                && t.iter().all(|t| t.is_finite())
                && f64::from(menor) > limite * 2.0
                && v.into_iter().all(junto))
            .then_some(menor)
        };
        let dentro = |mut l: Vec<NaFace>, f: u32| {
            let Some(face) = Face::nova(self, f) else {
                return l;
            };
            if face.lado > passo {
                let mut pontos = Vec::new();
                na_face(face.cantos, passo, &mut pontos);
                l.extend(pontos.iter().map(|a| face.medir(self, a.p, a.area, None)));
            } else {
                let fino = |v: &u32| espessura[*v as usize];
                let tres = m.triangulos[f as usize];
                if let Some(mm) = grossa(&face, tres) {
                    l.push(NaFace {
                        face: f,
                        ponto: face.centro.as_vec3().to_array(),
                        mm,
                        area: face.area as f32,
                        vertice: Some(tres[0]),
                        chapa: false,
                    });
                    return l;
                }
                let v = tres.into_iter();
                let v = v.min_by(|a, b| fino(a).total_cmp(&fino(b)));
                l.push(face.medir(self, face.centro, face.area, v));
            }
            l
        };
        let faces = (0..n).into_par_iter().with_min_len(1024);
        let partes: Vec<Vec<NaFace>> = faces.fold(Vec::new, dentro).collect();
        let mut l = partes.concat();
        let mut na: Vec<f32> = vec![f32::INFINITY; n as usize];
        let mut menor = f32::INFINITY;
        for x in &l {
            let da_face = &mut na[x.face as usize];
            *da_face = da_face.min(x.mm);
            menor = menor.min(if x.chapa { x.mm } else { f32::INFINITY });
        }
        let limite = if menor.is_finite() {
            limite.max(f64::from(menor))
        } else {
            limite
        };
        let cantos = |f: u32| {
            let fina = f64::from(na[f as usize]);
            let face = Face::nova(self, f).filter(|x| fina - x.lado < limite)?;
            let v = m.triangulos[f as usize];
            Some([0, 1, 2].map(|i| {
                let c = face.cantos[i];
                let p = c + (face.centro - c).clamp_length_max(DO_CANTO);
                face.medir(self, p, 0.0, Some(v[i]))
            }))
        };
        let cantos: Vec<[NaFace; 3]> = (0..n).into_par_iter().filter_map(cantos).collect();
        l.extend(cantos.into_flattened());
        l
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

/// Uma face pronta para se medir dentro dela.
struct Face {
    qual: u32,
    cantos: [DVec3; 3],
    centro: DVec3,
    /// Para fora do material.
    normal: DVec3,
    casca: u32,
    area: f64,
    /// O lado maior.
    lado: f64,
}

impl Face {
    /// `None` na face sem área e na estreita demais, cuja normal não quer dizer nada.
    fn nova(e: &Espessura, qual: u32) -> Option<Self> {
        let cantos @ [a, b, c] = e.arvore.cantos(qual);
        let n = (b - a).cross(c - a);
        let lado = a.distance(b).max(b.distance(c)).max(c.distance(a));
        if n.length() <= lado * LASCA {
            return None;
        }
        let avesso = e.cascas.papel_da_face(qual) == Papel::Avesso;
        Some(Self {
            qual,
            cantos,
            centro: (a + b + c) / 3.0,
            normal: n.normalize() * if avesso { -1.0 } else { 1.0 },
            casca: e.cascas.da_face[qual as usize],
            area: n.length() / 2.0,
            lado,
        })
    }

    fn medir(&self, e: &Espessura, p: DVec3, area: f64, vertice: Option<u32>) -> NaFace {
        let outro = e.outro_lado(p, self.normal, self.casca);
        let outro = outro.filter(|x| x.1 <= CANTO && x.0 >= DOBRA);
        NaFace {
            face: self.qual,
            ponto: p.as_vec3().to_array(),
            mm: outro.map_or(f32::INFINITY, |x| x.0 as f32),
            area: area as f32,
            vertice,
            chapa: outro.is_some_and(|x| x.1 <= CHAPA),
        }
    }
}

/// Resumo da parede de uma peça.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Parede {
    pub vertices: usize,
    /// Nos vértices e dentro das faces, sem contar o fio de uma ponta afiada.
    pub minima_mm: Option<f64>,
    /// Dos vértices.
    pub abaixo_do_minimo_pct: f64,
    pub abaixo_do_recomendado_pct: f64,
    /// Da área da peça: não muda com o tamanho dos triângulos.
    #[serde(default)]
    pub area_abaixo_do_minimo_pct: f64,
    #[serde(default)]
    pub area_abaixo_do_recomendado_pct: f64,
    /// As duas de cima sem a volta das roscas, quando se sabe onde elas estão: a crista do
    /// filete é fina por ser rosca, e não por defeito.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fora_da_rosca: Option<ForaDaRosca>,
    /// Parede fina de verdade.
    pub regioes_finas: Vec<Mancha>,
    /// Fina só por ser quina afiada: imprime, mas pode lascar.
    pub quinas: Vec<Mancha>,
    /// Fios e pontas com diâmetro abaixo do limite.
    pub saliencias_finas: Vec<Mancha>,
}

/// Parte da área com parede fina, longe das roscas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ForaDaRosca {
    pub abaixo_do_minimo_pct: f64,
    pub abaixo_do_recomendado_pct: f64,
}

/// A contraparte de uma rosca, para não contar o filete como parede fina.
pub struct DeRosca<'a> {
    pub contraparte: &'a Arvore<'a>,
    /// Até onde, em volta dela, a parede não conta.
    pub raio_mm: f64,
}

impl ForaDaRosca {
    /// `nas_faces` é o resultado de [`Espessura::nas_faces`].
    pub fn medir(nas_faces: &[NaFace], roscas: &[DeRosca], perfil: &Perfil) -> Self {
        let longe = |x: &&NaFace| {
            let p = x.ponto();
            let mut l = roscas.iter();
            l.all(|r| r.contraparte.mais_perto(p, r.raio_mm).is_none())
        };
        let l: Vec<&NaFace> = nas_faces.par_iter().filter(longe).collect();
        let area = |ate: f64| {
            let l = l.iter().filter(|x| f64::from(x.mm) < ate);
            l.fold(0.0, |s, x| s + f64::from(x.area))
        };
        let toda = l.iter().fold(0.0, |s, x| s + f64::from(x.area));
        let pct = |ate: f64| 100.0 * area(ate) / f64::max(toda, 1e-9);
        Self {
            abaixo_do_minimo_pct: pct(perfil.parede_min_mm),
            abaixo_do_recomendado_pct: pct(perfil.parede_recomendada_mm),
        }
    }
}

impl Parede {
    /// `espessura` é o resultado de [`Espessura::em_todos`].
    pub fn medir(e: &Espessura, espessura: &[f32], v: &Vizinhanca, perfil: &Perfil) -> Self {
        let nas_faces = e.nas_faces(espessura, perfil.parede_recomendada_mm);
        Self::medir_com(e, espessura, &nas_faces, v, perfil)
    }

    /// O mesmo, para quem já tem o resultado de [`Espessura::nas_faces`].
    pub fn medir_com(
        e: &Espessura,
        espessura: &[f32],
        nas_faces: &[NaFace],
        v: &Vizinhanca,
        perfil: &Perfil,
    ) -> Self {
        let m = e.arvore.malha();
        let ponto = |v: u32| DVec3::from(m.posicoes[v as usize].map(f64::from));
        let usados = e
            .casca_do_vertice
            .iter()
            .filter(|c| **c != u32::MAX)
            .count();
        let normal = |f: u32| {
            let [a, b, c] = e.arvore.cantos(f);
            (b - a).cross(c - a).normalize_or_zero()
        };
        let abaixo = |limite: f64| -> Vec<u32> {
            (0..espessura.len() as u32)
                .filter(|&v| f64::from(espessura[v as usize]) < limite)
                .collect()
        };
        let pct = |n: usize| 100.0 * n as f64 / usados.max(1) as f64;
        let area = |vale: &dyn Fn(f64) -> bool| -> f64 {
            let l = nas_faces.iter().filter(|x| vale(f64::from(x.mm)));
            l.fold(0.0, |s, x| s + f64::from(x.area))
        };
        let toda = area(&|_| true).max(1e-9);
        let area_pct = |limite: f64| 100.0 * area(&|mm| mm < limite) / toda;

        let vivas = quinas_vivas(m, v, perfil.parede_min_mm);
        let afiada = Afiada::nova(&vivas, perfil.parede_min_mm);
        // O ponto de uma face pequena fala pelo vértice dela, e o de uma grande conta sozinho:
        // assim uma malha miúda tem tantos pontos finos quanto vértices, como sempre teve.
        let mut dos_vertices = espessura.to_vec();
        let mut finos: Vec<(DVec3, f64, bool)> = Vec::new();
        for x in nas_faces {
            if let Some(v) = x.vertice {
                let t = &mut dos_vertices[v as usize];
                *t = t.min(x.mm);
            } else if f64::from(x.mm) < perfil.parede_min_mm {
                finos.push((x.ponto(), x.mm.into(), afiada.e(x)));
            }
        }
        let dos_vertices = dos_vertices.iter().enumerate();
        let dos_vertices = dos_vertices.filter(|x| f64::from(*x.1) < perfil.parede_min_mm);
        finos.extend(dos_vertices.map(|(v, t)| {
            let p = ponto(v as u32);
            (p, f64::from(*t), afiada.perto(p))
        }));
        let (quina, parede): (Vec<_>, Vec<_>) = finos.into_iter().partition(|x| x.2);
        let juntar = |l: &[(DVec3, f64, bool)], lado: f64| {
            let p: Vec<DVec3> = l.iter().map(|x| x.0).collect();
            let valores: Vec<f64> = l.iter().map(|x| x.1).collect();
            manchas(&p, &valores, lado, 4)
        };
        // Letra e enfeite baixos, mais largos do que altos, não são parede. Só no que apareceu
        // dentro das faces: a região que os vértices já mediam fina continua contando.
        let mut regioes_finas = juntar(&parede, 2.0);
        regioes_finas.retain(|r| {
            let perto = |p: DVec3| {
                let d = (p - DVec3::from(r.centro)).abs();
                d.cmple(DVec3::from(r.tamanho) + 1e-3).all()
            };
            let eixo = DVec3::from(r.tamanho).min_position();
            let baixo = r.tamanho[eixo] < r.soma / r.pontos as f64;
            let fino = |v: &u32| perto(ponto(*v));
            let de_lado = |x: &NaFace| {
                let fina = f64::from(x.mm) < perfil.parede_min_mm && perto(x.ponto());
                !fina || normal(x.face)[eixo].abs() < 0.5
            };
            !(baixo
                && abaixo(perfil.parede_min_mm)
                    .iter()
                    .filter(|v| fino(v))
                    .count()
                    < REGIAO
                && nas_faces.iter().all(de_lado))
        });
        let menor = espessura.iter().copied().fold(f32::INFINITY, f32::min);
        let chapas = nas_faces.iter().filter(|x| x.chapa).map(|x| x.mm);
        let menor = chapas.fold(menor, f32::min);
        let tortas = nas_faces.iter().filter(|x| x.mm < menor && !afiada.e(x));
        let minima = tortas.map(|x| x.mm).fold(menor, f32::min);

        let limite = perfil.saliencia_min_diametro_mm;
        let esp = |v: u32| f64::from(espessura[v as usize]);
        let (fios, diametros): (Vec<DVec3>, Vec<f64>) = abaixo(limite)
            .into_par_iter()
            .filter_map(|v| Some((ponto(v), e.diametro(v, esp(v), limite)?)))
            .collect::<Vec<_>>()
            .into_iter()
            .unzip();
        Self {
            vertices: usados,
            minima_mm: minima.is_finite().then_some(f64::from(minima)),
            abaixo_do_minimo_pct: pct(abaixo(perfil.parede_min_mm).len()),
            abaixo_do_recomendado_pct: pct(abaixo(perfil.parede_recomendada_mm).len()),
            area_abaixo_do_minimo_pct: area_pct(perfil.parede_min_mm),
            area_abaixo_do_recomendado_pct: area_pct(perfil.parede_recomendada_mm),
            fora_da_rosca: None,
            regioes_finas,
            quinas: juntar(&quina, 3.0),
            saliencias_finas: manchas(&fios, &diametros, limite, 4),
        }
    }
}

/// O que é fino só por estar junto de uma quina afiada.
struct Afiada<'a> {
    grade: Grade<'a>,
    ate: f64,
}

impl<'a> Afiada<'a> {
    fn nova(vivas: &'a [DVec3], parede_min_mm: f64) -> Self {
        let ate = parede_min_mm * 1.5;
        Self {
            grade: Grade::nova(vivas, ate.max(0.01)),
            ate,
        }
    }

    fn perto(&self, p: DVec3) -> bool {
        self.grade.perto(p, self.ate).next().is_some()
    }

    /// Os dois lados de uma chapa não são quina, mesmo com uma ponta afiada por perto.
    fn e(&self, x: &NaFace) -> bool {
        !x.chapa && self.perto(x.ponto())
    }
}

/// O ponto mais fino da área: a parede, sem contar quina viva, ou, com `fio`, o diâmetro de
/// fio e ponta até esse limite. `dentro` diz que vértices são dela, e `na_area`, que pontos de
/// dentro das faces. O que não se acha vale [`ESPESSURA_MAXIMA`].
pub fn menor_na_area(
    m: &Malha,
    espessura: &[f32],
    dentro: &[bool],
    na_area: &[&NaFace],
    perfil: &Perfil,
    fio: Option<f64>,
) -> NaArea {
    let ponto = |v: u32| DVec3::from(m.posicoes[v as usize].map(f64::from));
    let l = (0..espessura.len() as u32).filter(|&v| dentro[v as usize]);
    let l = l.map(|v| (v, f64::from(espessura[v as usize])));
    let valores: Vec<(DVec3, f64)> = if let Some(limite) = fio {
        let arvore = Arvore::nova(m);
        let cascas = Cascas::nova(&arvore);
        let e = Espessura::nova(&arvore, &cascas);
        let l: Vec<_> = l.filter(|x| x.1 < limite).collect();
        l.into_par_iter()
            .filter_map(|(v, t)| Some((ponto(v), e.diametro(v, t, limite)?)))
            .collect()
    } else {
        let vivas = quinas_vivas(m, &Vizinhanca::nova(m), perfil.parede_min_mm);
        let afiada = Afiada::nova(&vivas, perfil.parede_min_mm);
        let l = l.map(|(v, t)| (ponto(v), t));
        let l = l.filter(|x| x.1.is_finite() && !afiada.perto(x.0));
        let nas_faces = na_area.iter().filter(|x| x.mm.is_finite() && !afiada.e(x));
        l.chain(nas_faces.map(|x| (x.ponto(), x.mm.into())))
            .collect()
    };
    // O primeiro dos iguais, para a resposta ser sempre a mesma.
    let menor = valores
        .into_iter()
        .reduce(|a, b| if b.1 < a.1 { b } else { a });
    menor.map_or(
        NaArea {
            valor: ESPESSURA_MAXIMA,
            onde: None,
        },
        |(p, valor)| NaArea {
            valor,
            onde: Some(p.to_array()),
        },
    )
}

/// Pontos ao longo das arestas em que as duas faces formam uma ponta de menos de 70°: os
/// vértices delas e, nas compridas, um a cada meia parede.
fn quinas_vivas(m: &Malha, v: &Vizinhanca, parede_min_mm: f64) -> Vec<DVec3> {
    let n = m.normais_das_faces();
    let n = |f: u32| DVec3::from(n[f as usize].map(f64::from));
    let cada = (parede_min_mm / 2.0).max(0.05);
    let pontos = |a: u32| {
        let p = v.arestas()[a as usize].vertices;
        let [p, q] = p.map(|v| DVec3::from(m.posicoes[v as usize].map(f64::from)));
        let partes = (p.distance(q) / cada).ceil().max(1.0);
        (0..=partes as u32).map(move |i| p.lerp(q, f64::from(i) / partes))
    };
    (0..v.arestas().len() as u32)
        .into_par_iter()
        .filter(|&a| matches!(*v.faces_da_aresta(a), [f, g] if n(f).dot(n(g)) < CANTO))
        .flat_map_iter(pontos)
        .collect()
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
    /// A de impressa: já desconta o que o preenchimento deixa vazio.
    pub massa_g: f64,
    /// Se a peça fosse plástico de ponta a ponta.
    #[serde(default)]
    pub massa_macica_g: f64,
    /// O mesmo que `massa_g`, com o nome que diz o que é.
    #[serde(default)]
    pub massa_impressa_g: f64,
}

/// O que se sabe da mesa antes de medir o apoio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chao {
    /// Ninguém disse o lado: um respingo embaixo da peça não pode passar por chão.
    Procurar,
    /// O lado foi escolhido: o plano mais baixo é o apoio, por menor que seja.
    Guardado,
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
    balanco_e_apoio_no(m, cascas, perfil, Chao::Procurar)
}

/// O mesmo, dizendo o que se sabe da mesa.
pub fn balanco_e_apoio_no(
    m: &Malha,
    cascas: &Cascas,
    perfil: &Perfil,
    chao: Chao,
) -> (Balanco, Apoio) {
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

    // O que deita de verdade no ponto mais baixo. O fundo de uma bola não deita.
    let deita = -1.0_f64.to_radians().cos();
    let no_fundo = |i: usize| {
        let cantos = m.cantos(i);
        f.normal[i].z < deita && cantos.iter().all(|p| p[2] <= base + folga)
    };
    let assenta = chao == Chao::Guardado && f.soma(no_fundo) >= perfil.assenta_min_mm2;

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
    let z = if !assenta && z_apoio - base > folga {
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
    let massa_g = (parede + (cheio - parede) * perfil.infill) * perfil.densidade_g_cm3;
    let apoio = Apoio {
        z_mm: z,
        area_mm2: f.soma(|i| f.centro[i].z <= z + folga && f.normal[i].z < -0.85),
        volume_mm3: volume,
        centro_de_massa: centro.to_array(),
        margem_mm: margem,
        estavel: margem > perfil.tombo_margem_mm,
        ponta_abaixo_mm2: ponta,
        massa_g,
        massa_macica_g: cheio * perfil.densidade_g_cm3,
        massa_impressa_g: massa_g,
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
