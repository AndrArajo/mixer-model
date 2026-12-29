//! Mapas de cor sobre a figura (espessura, diferença, problemas) e mapas da
//! vista para uso fora do motor (profundidade, normal, máscara, área, curvatura).

use crate::{
    Arvore, Camera, Cena, Malha,
    analise::Detalhe,
    defeitos::vertices_ruins,
    grade::Grade,
    impressao::Perfil,
    raster::{NADA, rasterizar},
    superficie::percentil,
    tela::{Cor, gravar_png},
};
use glam::DVec3;
use rayon::prelude::*;
use serde_json::json;
use std::path::{Path, PathBuf};

const NEUTRO: Cor = [205, 208, 212];
const VERMELHO: Cor = [205, 24, 40];
const LARANJA: Cor = [240, 130, 20];
const AMARELO: Cor = [246, 214, 80];
const VERDE: Cor = [126, 190, 130];
const AZUL: Cor = [44, 100, 214];
const ROXO: Cor = [200, 30, 200];

fn mistura(a: Cor, b: Cor, t: f64) -> Cor {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| (f64::from(a[i]) + (f64::from(b[i]) - f64::from(a[i])) * t).round() as u8)
}

/// Um item da legenda.
pub type Legenda = Vec<(Cor, String)>;

/// Vermelho abaixo do mínimo, amarelo até o recomendado, verde logo acima e
/// cinza no que é grosso.
pub fn cores_de_espessura(espessura: &[f32], perfil: &Perfil) -> Vec<Cor> {
    let (min, rec) = (perfil.parede_min_mm, perfil.parede_recomendada_mm);
    espessura
        .iter()
        .map(|&t| {
            let t = f64::from(t);
            if t < min {
                mistura(VERMELHO, LARANJA, (t / min - 0.5) * 2.0)
            } else if t < rec {
                AMARELO
            } else {
                mistura(VERDE, NEUTRO, (t - rec) / (2.0 * rec))
            }
        })
        .collect()
}

pub fn legenda_de_espessura(perfil: &Perfil) -> Legenda {
    let (min, rec) = (perfil.parede_min_mm, perfil.parede_recomendada_mm);
    vec![
        (VERMELHO, format!("menos de {min} mm")),
        (AMARELO, format!("{min} a {rec} mm")),
        (VERDE, format!("mais de {rec} mm")),
        (NEUTRO, format!("mais de {:.1} mm", 3.0 * rec)),
    ]
}

/// Quanto cada vértice de `m` está para fora (positivo) ou para dentro da
/// superfície de `base`, em mm. Infinito quando está a mais de 5 mm.
pub fn diferenca(m: &Malha, base: &Arvore) -> Vec<f32> {
    let b = base.malha();
    let normais = b.normais_dos_vertices();
    m.posicoes
        .par_iter()
        .map(|p| {
            let p = DVec3::from(p.map(f64::from));
            let Some(q) = base.mais_perto(p, 5.0) else {
                return f32::INFINITY;
            };
            // Normal lisa: a de uma face só erra o lado em cima de uma aresta.
            let t = b.triangulos[q.face as usize];
            let n: DVec3 = base
                .cantos(q.face)
                .iter()
                .zip(t)
                .map(|(c, v)| {
                    let n = DVec3::from(normais[v as usize].map(f64::from));
                    n / (c.distance(q.ponto) + 1e-9)
                })
                .sum();
            let lado = if (p - q.ponto).dot(n) < 0.0 {
                -1.0
            } else {
                1.0
            };
            (q.distancia * lado) as f32
        })
        .collect()
}

/// Escala redonda que cobre quase tudo que mudou.
pub fn escala_da_diferenca(diferencas: &[Vec<f32>]) -> f64 {
    let mut v: Vec<f64> = diferencas
        .iter()
        .flatten()
        .filter(|d| d.is_finite() && d.abs() > 1e-4)
        .map(|d| f64::from(d.abs()))
        .collect();
    let p = percentil(&mut v, 98.0).unwrap_or(0.1);
    [0.02, 0.05, 0.1, 0.2, 0.5, 1.0, 2.0]
        .into_iter()
        .find(|e| *e >= p)
        .unwrap_or(5.0)
}

/// Vermelho onde cresceu, azul onde encolheu, cinza onde ficou igual.
pub fn cores_de_diferenca(d: &[f32], escala: f64) -> Vec<Cor> {
    d.iter()
        .map(|&d| {
            let t = f64::from(d) / escala;
            let forte = if t > 0.0 { VERMELHO } else { AZUL };
            // Raiz: diferença pequena já aparece.
            mistura(
                NEUTRO,
                forte,
                t.abs().min(1.0).sqrt() * f64::from(u8::from(t.abs() > 0.02)),
            )
        })
        .collect()
}

/// Azul no menor valor, vermelho no maior; roxo onde não veio número.
pub fn cores_de_valores(l: &[f32], de: f32, ate: f32) -> Vec<Cor> {
    let faixa = f64::from(ate - de).max(1e-12);
    let cor = |&v: &f32| {
        if !v.is_finite() {
            return ROXO;
        }
        let t = f64::from(v - de) / faixa * 4.0;
        let escala = [AZUL, VERDE, AMARELO, LARANJA, VERMELHO];
        let k = (t as usize).min(3);
        mistura(escala[k], escala[k + 1], t - k as f64)
    };
    l.iter().map(cor).collect()
}

pub fn legenda_de_diferenca(escala: f64) -> Legenda {
    vec![
        (VERMELHO, format!("para fora {escala} mm ou mais")),
        (NEUTRO, "igual".into()),
        (AZUL, format!("para dentro {escala} mm ou mais")),
    ]
}

/// Pinta os defeitos da peça, do mais leve para o mais grave.
pub fn cores_de_problemas(m: &Malha, detalhe: &Detalhe, perfil: &Perfil) -> Vec<Cor> {
    /// Defeito de um triângulo só não aparece na imagem: pinta em volta.
    const EM_VOLTA: f64 = 0.8;
    let ponto = |v: u32| DVec3::from(m.posicoes[v as usize].map(f64::from));
    let base = m
        .posicoes
        .iter()
        .map(|p| p[2])
        .fold(f32::INFINITY, f32::min);
    let limite = -perfil.overhang_graus.to_radians().cos();
    // Face grande e fina só tem vértice na quina, onde ele mede a diagonal.
    let mut espessura = detalhe.espessura.clone();
    for x in &detalhe.nas_faces {
        if f64::from(x.mm) < perfil.parede_min_mm {
            for v in m.triangulos[x.face as usize] {
                espessura[v as usize] = espessura[v as usize].min(x.mm);
            }
        }
    }
    let mut cores: Vec<Cor> = m
        .normais_dos_vertices()
        .iter()
        .zip(&m.posicoes)
        .zip(&espessura)
        .map(|((n, p), &t)| {
            if f64::from(t) < perfil.parede_min_mm {
                VERMELHO
            } else if f64::from(n[2]) < limite && f64::from(p[2] - base) > perfil.base_tolerancia_mm
            {
                mistura(NEUTRO, AZUL, 0.45)
            } else {
                NEUTRO
            }
        })
        .collect();
    let cruzam: Vec<DVec3> = detalhe
        .cruzam
        .iter()
        .map(|&f| {
            m.cantos(f as usize)
                .into_iter()
                .map(DVec3::from)
                .sum::<DVec3>()
                / 3.0
        })
        .collect();
    let abertas: Vec<DVec3> = vertices_ruins(&crate::Vizinhanca::nova(m))
        .into_iter()
        .map(ponto)
        .collect();
    for (pontos, cor) in [(cruzam, LARANJA), (abertas, ROXO)] {
        let g = Grade::nova(&pontos, EM_VOLTA);
        cores.par_iter_mut().enumerate().for_each(|(v, c)| {
            if g.perto(ponto(v as u32), EM_VOLTA).next().is_some() {
                *c = cor;
            }
        });
    }
    cores
}

pub fn legenda_de_problemas(perfil: &Perfil) -> Legenda {
    vec![
        (ROXO, "furo ou aresta ruim".into()),
        (LARANJA, "faces que se cruzam".into()),
        (VERMELHO, format!("parede < {} mm", perfil.parede_min_mm)),
        (
            mistura(NEUTRO, AZUL, 0.45),
            format!("balanço > {}°", perfil.overhang_graus),
        ),
    ]
}

/// Curvatura média em cada vértice, em 1/mm: positiva no que é saliente (uma
/// esfera de raio 10 dá 0,1), negativa no que é fundo.
pub fn curvatura(m: &Malha) -> Vec<f32> {
    let mut soma = vec![(DVec3::ZERO, 0.0_f64); m.posicoes.len()];
    for (f, t) in m.triangulos.iter().enumerate() {
        let p = m.cantos(f).map(DVec3::from);
        let area = (p[1] - p[0]).cross(p[2] - p[0]).length();
        if area < 1e-9 {
            continue;
        }
        let cot = [0, 1, 2].map(|k| {
            let (a, b) = (p[(k + 1) % 3] - p[k], p[(k + 2) % 3] - p[k]);
            a.dot(b) / area
        });
        let aberto = cot.iter().position(|c| *c < 0.0);
        for k in 0..3 {
            let (i, j) = ((k + 1) % 3, (k + 2) % 3);
            // O ângulo em `k` pesa o lado que fica na frente dele.
            let lado = (p[j] - p[i]) * cot[k];
            soma[t[i] as usize].0 += lado;
            soma[t[j] as usize].0 -= lado;
            // Cada vértice fica com a parte do triângulo mais perto dele.
            soma[t[k] as usize].1 += match aberto {
                None => {
                    let (a, b) = (p[j] - p[k], p[i] - p[k]);
                    (a.length_squared() * cot[i] + b.length_squared() * cot[j]) / 8.0
                }
                Some(o) if o == k => area / 4.0,
                Some(_) => area / 8.0,
            };
        }
    }
    soma.iter()
        .zip(m.normais_dos_vertices())
        .map(|((l, area), n)| {
            let n = DVec3::from(n.map(f64::from));
            if *area > 0.0 {
                (-l.dot(n) / (4.0 * area)) as f32
            } else {
                0.0
            }
        })
        .collect()
}

/// Grava os mapas da vista em `pasta`, com o nome dela na frente, e devolve os
/// arquivos. `areas` são regiões já achadas; sem elas, cada peça é uma área.
pub fn gravar_mapas(
    cena: &Cena,
    camera: &Camera,
    areas: &[(String, Vec<Vec<bool>>)],
    pasta: &Path,
) -> Result<Vec<PathBuf>, String> {
    const CURVA: f64 = 2.0; // 1/mm nas pontas da escala
    let q = rasterizar(cena, camera, None);
    let inicio = crate::raster::inicios(cena);
    let normais: Vec<_> = cena
        .objetos
        .iter()
        .map(|o| o.malha.normais_dos_vertices())
        .collect();
    let curvas: Vec<_> = cena.objetos.iter().map(|o| curvatura(&o.malha)).collect();
    let (min, max) = q
        .fundo
        .iter()
        .filter(|z| z.is_finite())
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), &z| {
            (a.min(z), b.max(z))
        });
    if min > max {
        return Err("a figura não aparece nesta vista".into());
    }
    let (min, passo) = (f64::from(min), f64::from(max - min).max(1e-6) / 65534.0);
    let (r, u, f) = (
        DVec3::from(camera.direita),
        DVec3::from(camera.cima),
        DVec3::from(camera.frente),
    );
    struct Ponto {
        profundidade: u16,
        normal: [u16; 3],
        area: u16,
        curva: u16,
    }
    let pontos: Vec<Option<Ponto>> = (0..q.face.len())
        .into_par_iter()
        .map(|i| {
            if q.face[i] == NADA {
                return None;
            }
            let o = inicio.partition_point(|&x| x <= q.face[i]) - 1;
            let m = &cena.objetos[o].malha;
            let face = (q.face[i] - inicio[o]) as usize;
            let z = f64::from(q.fundo[i]);
            let (x, y) = ((i % q.largura) as f64 + 0.5, (i / q.largura) as f64 + 0.5);
            let peso =
                crate::desenho::pesos(camera.ponto(x, y, z), m.cantos(face).map(DVec3::from));
            let t = m.triangulos[face].map(|v| v as usize);
            let n = (0..3)
                .map(|k| DVec3::from(normais[o][t[k]].map(f64::from)) * peso[k])
                .sum::<DVec3>()
                .normalize_or_zero();
            let em_16 = |v: f64| ((v.clamp(-1.0, 1.0) + 1.0) / 2.0 * 65535.0).round() as u16;
            let curva: f64 = (0..3).map(|k| f64::from(curvas[o][t[k]]) * peso[k]).sum();
            let perto = (0..3)
                .max_by(|&a, &b| peso[a].total_cmp(&peso[b]))
                .unwrap_or(0);
            let area = if areas.is_empty() {
                o + 1
            } else {
                areas
                    .iter()
                    .rposition(|a| a.1[o][t[perto]])
                    .map_or(0, |a| a + 1)
            };
            Some(Ponto {
                profundidade: ((z - min) / passo).round() as u16 + 1,
                normal: [em_16(n.dot(r)), em_16(n.dot(u)), em_16(-n.dot(f))],
                area: area as u16,
                curva: em_16(curva / CURVA),
            })
        })
        .collect();
    let bytes = |f: &dyn Fn(&Option<Ponto>) -> Vec<u16>| -> Vec<u8> {
        pontos
            .iter()
            .flat_map(f)
            .flat_map(u16::to_be_bytes)
            .collect()
    };
    let um = |f: fn(&Ponto) -> u16| bytes(&move |p| vec![p.as_ref().map_or(0, f)]);
    let normal = bytes(&|p| p.as_ref().map_or([0; 3], |p| p.normal).to_vec());
    let mascara = pontos
        .iter()
        .map(|p| if p.is_some() { 255 } else { 0 })
        .collect();
    use png::{
        BitDepth::{Eight, Sixteen},
        ColorType::{Grayscale, Rgb},
    };
    let mapas = [
        ("profundidade", Grayscale, Sixteen, um(|p| p.profundidade)),
        ("normal", Rgb, Sixteen, normal),
        ("mascara", Grayscale, Eight, mascara),
        ("area", Grayscale, Sixteen, um(|p| p.area)),
        ("curvatura", Grayscale, Sixteen, um(|p| p.curva)),
    ];
    let mut arquivos = Vec::new();
    for (nome, tipo, bits, dados) in mapas {
        let a = pasta.join(format!("{}_{nome}.png", camera.vista));
        gravar_png(&a, [q.largura, q.altura], tipo, bits, &dados, None)?;
        arquivos.push(a);
    }
    let nomes: Vec<&str> = if areas.is_empty() {
        cena.objetos.iter().map(|o| o.nome.as_str()).collect()
    } else {
        areas.iter().map(|a| a.0.as_str()).collect()
    };
    let dados = json!({
        "camera": camera,
        "profundidade": {
            "conta": "mm = minimo + (valor - 1) * passo, a partir do centro, na direção de `frente`; 0 é fundo",
            "minimo": min, "passo": passo,
        },
        "normal": "valor / 65535 * 2 - 1; vermelho para a direita, verde para cima, azul para a câmera",
        "area": { "nomes": nomes, "conta": "valor 1 é o primeiro nome; 0 é nenhum" },
        "curvatura": {
            "conta": "1/mm = (valor / 65535 * 2 - 1) * escala; positiva no que é saliente; 0 no fundo",
            "escala": CURVA,
        },
    });
    let a = pasta.join(format!("{}_camera.json", camera.vista));
    let texto = serde_json::to_string_pretty(&dados).map_err(|e| e.to_string())?;
    std::fs::write(&a, texto).map_err(|e| format!("{}: {e}", a.display()))?;
    arquivos.push(a);
    Ok(arquivos)
}
