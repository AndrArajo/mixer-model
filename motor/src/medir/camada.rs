//! O que muda quando a peça vira camadas: o lado que vai para a mesa, a escada numa face
//! grande quase deitada e o pino em pé que quebra entre uma camada e outra.

use crate::{
    Arvore, Malha, Mesa, Vizinhanca,
    defeitos::Grupos,
    perfil::Perfil,
    superficie::{Secao, secao},
};
use glam::{DAffine3, DQuat, DVec3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Uma face grande e quase deitada, que sai em degraus.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Escada {
    pub inclinacao_graus: f64,
    pub desnivel_mm: f64,
    /// Quantas camadas aparecem.
    pub linhas: f64,
    /// Distância entre uma linha e a outra.
    pub cada_mm: f64,
    pub camada_mm: f64,
    pub area_mm2: f64,
}

impl Escada {
    pub fn em_texto(&self) -> String {
        format!(
            "face de {:.0} mm² inclinada {:.2}°: {:.0} degrau(s) de {} mm, um a cada {:.0} mm",
            self.area_mm2, self.inclinacao_graus, self.linhas, self.camada_mm, self.cada_mm
        )
    }
}

/// Um pino que nasce em pé numa peça.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PinoFraco {
    pub diametro_mm: f64,
    pub altura_mm: f64,
    /// O meio da ponta.
    pub ponta: [f64; 3],
}

impl PinoFraco {
    pub fn em_texto(&self) -> String {
        let [x, y, z] = self.ponta;
        format!(
            "Ø{:.1} × {:.1} mm em {x:.1},{y:.1},{z:.1}",
            self.diametro_mm, self.altura_mm
        )
    }
}

/// O que leva a peça para a mesa: o lado dela para baixo e o ponto mais baixo em Z = 0.
pub fn para_a_mesa(m: &Malha, mesa: Option<&Mesa>) -> DAffine3 {
    let n = mesa.map_or(DVec3::NEG_Z, |x| {
        DVec3::from_array(x.normal).normalize_or(DVec3::NEG_Z)
    });
    let giro = DAffine3::from_quat(DQuat::from_rotation_arc(n, DVec3::NEG_Z));
    let z = |p: &[f32; 3]| giro.transform_point3(DVec3::from(p.map(f64::from))).z;
    let baixo = m.posicoes.iter().map(z).fold(f64::INFINITY, f64::min);
    let baixo = if baixo.is_finite() { baixo } else { 0.0 };
    DAffine3::from_translation(DVec3::Z * -baixo) * giro
}

pub fn levar(m: &Malha, t: &DAffine3) -> Malha {
    let mut m = m.clone();
    for p in &mut m.posicoes {
        let q = t.transform_point3(DVec3::from(p.map(f64::from)));
        *p = q.to_array().map(|c| c as f32);
    }
    m
}

/// A peça deitada como vai ser impressa.
pub fn deitar(m: &Malha, mesa: Option<&Mesa>) -> Malha {
    levar(m, &para_a_mesa(m, mesa))
}

/// Por que o lado guardado não serve de apoio nesta versão. `m` já está deitada.
/// Peça pequena que assenta inteira serve: o contato pequeno dela é aviso, e se resolve com
/// brim. `soltas`: partes avulsas, em que qualquer face plana basta.
pub fn apoio_errado(m: &Malha, perfil: &Perfil, soltas: bool) -> Option<String> {
    let ate = |graus: f64| -graus.to_radians().cos();
    let (quase, plana) = (ate(5.0), ate(1.0));
    let baixo = |f: usize| {
        m.cantos(f)
            .iter()
            .all(|p| p[2] <= perfil.base_tolerancia_mm)
    };
    let l = (0..m.triangulos.len()).filter(|&f| baixo(f));
    let l = l.map(|f| normal_e_area(m, f)).filter(|x| x.0.z < quase);
    let (mut n, mut area, mut plano) = (DVec3::ZERO, 0.0, 0.0);
    for (normal, a) in l {
        n += normal * a;
        area += a;
        // O fundo de uma bola também está perto da mesa, mas não deita nela.
        plano += if normal.z < plana { a } else { 0.0 };
    }
    let pequena = !soltas && area < perfil.area_contato_min_mm2;
    if area <= 0.0 || (pequena && plano < perfil.assenta_min_mm2) {
        return Some(format!("só {area:.1} mm² planos encostam na mesa guardada"));
    }
    let torto = (-n.normalize_or_zero().z).min(1.0).acos().to_degrees();
    (torto > perfil.degrau.inclinacao_min_graus)
        .then(|| format!("o apoio está {torto:.2}° torto em relação à mesa guardada"))
}

fn normal_e_area(m: &Malha, f: usize) -> (DVec3, f64) {
    let [a, b, c] = m.cantos(f).map(DVec3::from);
    let n = (b - a).cross(c - a);
    (n.normalize_or_zero(), n.length() / 2.0)
}

/// Grupos de faces vizinhas em que `serve` vale e que olham quase para o mesmo lado.
fn grupos(
    v: &Vizinhanca,
    normais: &[(DVec3, f64)],
    serve: impl Fn(usize) -> bool,
    juntas: f64,
) -> Vec<Vec<usize>> {
    let mut g = Grupos::novo(normais.len());
    for a in 0..v.arestas().len() as u32 {
        if let [f, h] = *v.faces_da_aresta(a)
            && serve(f as usize)
            && serve(h as usize)
            && normais[f as usize].0.dot(normais[h as usize].0) >= juntas
        {
            g.unir(f, h);
        }
    }
    let mut l: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for f in (0..normais.len()).filter(|&f| serve(f)) {
        l.entry(g.raiz(f as u32)).or_default().push(f);
    }
    l.into_values().collect()
}

/// Faces planas grandes que não ficam paralelas às camadas. `m` já está deitada.
pub fn escadas(m: &Malha, v: &Vizinhanca, perfil: &Perfil) -> Vec<Escada> {
    let d = perfil.degrau;
    let normais: Vec<_> = (0..m.triangulos.len())
        .map(|f| normal_e_area(m, f))
        .collect();
    let (menos, mais) = (
        d.inclinacao_max_graus.to_radians().cos(),
        d.inclinacao_min_graus.to_radians().cos(),
    );
    let quase = |f: usize| (menos..mais).contains(&normais[f].0.z.abs());
    let meio_grau = 0.5_f64.to_radians().cos();
    let mut l = Vec::new();
    for faces in grupos(v, &normais, quase, meio_grau) {
        let area: f64 = faces.iter().map(|&f| normais[f].1).sum();
        if area < d.area_min_mm2 {
            continue;
        }
        let soma = |g: &dyn Fn(usize) -> DVec3| -> DVec3 { faces.iter().map(|&f| g(f)).sum() };
        let n = soma(&|f| normais[f].0 * normais[f].1).normalize_or_zero();
        let meio = |f: usize| m.cantos(f).map(DVec3::from).iter().sum::<DVec3>() / 3.0;
        let centro = soma(&|f| meio(f) * normais[f].1) / area;
        let cantos = || faces.iter().flat_map(|&f| m.cantos(f).map(DVec3::from));
        let longe = cantos()
            .map(|p| (p - centro).dot(n).abs())
            .fold(0.0, f64::max);
        // Superfície curva tem camada à vista em qualquer posição: só a plana se conserta.
        if longe > perfil.camada_mm / 2.0 {
            continue;
        }
        let (a, b) = cantos().fold((f64::INFINITY, f64::NEG_INFINITY), |s, p| {
            (s.0.min(p.z), s.1.max(p.z))
        });
        let graus = n.z.abs().min(1.0).acos();
        let linhas = ((b - a) / perfil.camada_mm).round();
        if linhas < d.camadas_min.max(1.0) {
            continue;
        }
        l.push(Escada {
            inclinacao_graus: graus.to_degrees(),
            desnivel_mm: b - a,
            linhas,
            cada_mm: perfil.camada_mm / graus.tan(),
            camada_mm: perfil.camada_mm,
            area_mm2: area,
        });
    }
    l.sort_by(|a, b| b.area_mm2.total_cmp(&a.area_mm2));
    l
}

/// Um topo plano numa altura que não fecha em camadas: o fatiador arredonda, e o furo ou a
/// tampa sai mais raso ou mais fundo do que o desenho.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ForaDaCamada {
    pub altura_mm: f64,
    pub area_mm2: f64,
    /// As alturas mais perto que fecham, para baixo e para cima.
    pub fecham_mm: [f64; 2],
}

impl ForaDaCamada {
    pub fn em_texto(&self) -> String {
        let [a, b] = self.fecham_mm;
        format!(
            "face de {:.0} mm² a {:.2} mm da mesa não fecha em camada: use {a:.2} ou {b:.2}",
            self.area_mm2, self.altura_mm
        )
    }
}

/// As duas alturas mais perto que fecham com a camada, contando a primeira. Iguais quando a
/// própria altura já fecha.
pub fn alturas_que_fecham(altura: f64, perfil: &Perfil) -> [f64; 2] {
    let (p, c) = (perfil.primeira_camada.altura_mm, perfil.camada_mm);
    let n = (altura - p) / c;
    // Um vigésimo de camada não se vê.
    let certa = (n.round() - n).abs() < 0.05;
    let l = if certa {
        [n.round(); 2]
    } else {
        [n.floor(), n.ceil()]
    };
    // Arredondado ao centésimo de milésimo: 48 × 0,16 + 0,2 é 7,88, e não 7,880000000000001.
    l.map(|n| ((p + n.max(0.0) * c) * 1e5).round() / 1e5)
}

/// Os topos planos de uma peça deitada que caem no meio de uma camada, do maior para o
/// menor. Vale a mesma área mínima do aviso de degrau.
pub fn fora_da_camada(m: &Malha, perfil: &Perfil) -> Vec<ForaDaCamada> {
    let mut niveis: BTreeMap<i64, (f64, f64)> = BTreeMap::new();
    let reta = perfil.degrau.inclinacao_min_graus.to_radians().cos();
    for f in 0..m.triangulos.len() {
        let (n, area) = normal_e_area(m, f);
        if n.z < reta {
            continue;
        }
        let z = m.cantos(f).iter().map(|p| p[2]).sum::<f64>() / 3.0;
        let nivel = niveis.entry((z * 100.0).round() as i64).or_default();
        *nivel = (nivel.0 + area, nivel.1 + area * z);
    }
    let mut l: Vec<ForaDaCamada> = (niveis.into_values())
        .filter(|x| x.0 >= perfil.degrau.area_min_mm2)
        .map(|(area_mm2, soma)| {
            let altura_mm = soma / area_mm2;
            ForaDaCamada {
                altura_mm,
                area_mm2,
                fecham_mm: alturas_que_fecham(altura_mm, perfil),
            }
        })
        .filter(|x| x.fecham_mm[0] != x.fecham_mm[1])
        .collect();
    l.sort_by(|a, b| b.area_mm2.total_cmp(&a.area_mm2));
    l
}

/// Só estas faces, com os vértices que elas usam.
fn pedaco(m: &Malha, faces: &[u32]) -> Malha {
    let mut novo = BTreeMap::new();
    let mut p = Malha::default();
    for &f in faces {
        p.triangulos.push(m.triangulos[f as usize].map(|v| {
            *novo.entry(v).or_insert_with(|| {
                p.posicoes.push(m.posicoes[v as usize]);
                p.posicoes.len() as u32 - 1
            })
        }));
    }
    p
}

/// Pinos redondos em pé mais finos do que `menor_mm`: a força de quem encaixa puxa uma
/// camada da outra. `m` já está deitada.
pub fn pinos_em_pe(arvore: &Arvore, v: &Vizinhanca, menor_mm: f64) -> Vec<PinoFraco> {
    /// De quanto em quanto se corta o pino, e o mais comprido que se procura.
    const PASSO: f64 = 0.25;
    const COMPRIDO: f64 = 60.0;
    let m = arvore.malha();
    if menor_mm <= 0.0 {
        return vec![];
    }
    let normais: Vec<_> = (0..m.triangulos.len())
        .map(|f| normal_e_area(m, f))
        .collect();
    let deitada = |f: usize| normais[f].0.z > 0.985;
    let cabe = std::f64::consts::FRAC_PI_4 * menor_mm * menor_mm;
    let mut l = Vec::new();
    for faces in grupos(v, &normais, deitada, 0.95) {
        let area: f64 = faces.iter().map(|&f| normais[f].1).sum();
        if !(0.2..cabe).contains(&area) {
            continue;
        }
        let meio = |f: usize| m.cantos(f).map(DVec3::from).iter().sum::<DVec3>() / 3.0;
        let c = faces.iter().map(|&f| meio(f) * normais[f].1).sum::<DVec3>() / area;
        // A ponta do pino é mais alta do que tudo em volta dela.
        let desce = faces.iter().all(|&f| {
            let mut l = v.faces_vizinhas(f as u32).into_iter();
            l.all(|g| deitada(g as usize) || meio(g as usize).z < c.z)
        });
        if !desce {
            continue;
        }
        let r = DVec3::new(menor_mm, menor_mm, 0.0);
        let mut perto: Vec<u32> = arvore
            .na_caixa(c - r - DVec3::Z * COMPRIDO, c + r)
            .collect();
        perto.sort_unstable();
        let pedaco = pedaco(m, &perto);
        let cortes: Vec<Secao> = (1..)
            .map(|k| f64::from(k) * PASSO)
            .take_while(|t| *t < COMPRIDO)
            .map_while(|t| secao(&pedaco, c - DVec3::Z * t, DVec3::Z).ok())
            .take_while(|s| {
                s.diametro_max_mm < menor_mm && s.diametro_min_mm > 0.75 * s.diametro_max_mm
            })
            .collect();
        let altura = cortes.len() as f64 * PASSO;
        // Tirando o chanfro, a grossura é sempre a mesma. Ponta de cabelo afina.
        let reto = &cortes[cortes.len() / 4..];
        let (fina, grossa) = reto.iter().fold((f64::INFINITY, 0.0_f64), |s, c| {
            (s.0.min(c.area_mm2), s.1.max(c.area_mm2))
        });
        let diametro = reto.iter().map(|c| c.diametro_max_mm).fold(0.0, f64::max);
        if reto.len() >= 2 && fina > 0.8 * grossa && altura >= 0.4 * diametro {
            l.push(PinoFraco {
                diametro_mm: diametro,
                altura_mm: altura,
                ponta: c.to_array(),
            });
        }
    }
    l
}
