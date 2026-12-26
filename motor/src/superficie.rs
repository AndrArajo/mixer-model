//! Medidas de superfície: rugosidade, degrau, frestas e seção.

use crate::{
    Arvore, Malha, Mancha,
    defeitos::{Cascas, Grupos, Papel},
    grade::manchas,
    impressao::contorno_convexo,
};
use glam::DVec3;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Abaixo disto a porcentagem não quer dizer nada.
const MINIMO_DE_ARESTAS: usize = 200;
/// Faixa em volta da área que entra na conta só para não cortar a vizinhança.
const MARGEM_DA_AREA: f64 = 1.5;

/// Valor abaixo do qual ficam `pct`% dos números, com meio-termo entre dois.
pub fn percentil(valores: &mut [f64], pct: f64) -> Option<f64> {
    if valores.is_empty() {
        return None;
    }
    valores.sort_unstable_by(f64::total_cmp);
    let x = (valores.len() - 1) as f64 * pct / 100.0;
    let (i, t) = (x.floor() as usize, x.fract());
    let fim = valores[(i + 1).min(valores.len() - 1)];
    Some(valores[i] + (fim - valores[i]) * t)
}

/// Quanto a superfície é áspera dentro de uma esfera. Ângulos em graus.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rugosidade {
    pub triangulos: usize,
    pub aresta_mediana_mm: Option<f64>,
    /// Dobra nas arestas com menos de 0,35 mm: listras e ruído.
    pub listras_p50: Option<f64>,
    pub listras_p75: Option<f64>,
    pub listras_p95: Option<f64>,
    /// Parte das arestas com 0,4 mm ou mais que dobra acima de 8°.
    pub facetado: Option<f64>,
    /// Altura do relevo fino contra a própria superfície alisada, em mm.
    pub altura_p50_mm: Option<f64>,
    pub altura_p95_mm: Option<f64>,
    pub veredito: Vec<String>,
}

pub fn rugosidade(m: &Malha, centro: DVec3, raio: f64) -> Rugosidade {
    let ponto = |v: u32| DVec3::from(m.posicoes[v as usize].map(f64::from));
    let perto = |raio: f64| -> Vec<[u32; 3]> {
        m.triangulos
            .par_iter()
            .filter(|t| {
                let [a, b, c] = t.map(ponto);
                ((a + b + c) / 3.0).distance(centro) <= raio
            })
            .copied()
            .collect()
    };
    let faces = perto(raio);
    let mut r = Rugosidade {
        triangulos: faces.len(),
        ..Rugosidade::default()
    };
    let normal = |t: [u32; 3]| {
        let [a, b, c] = t.map(ponto);
        let n = (b - a).cross(c - a);
        n / n.length().max(1e-20)
    };
    let mut lados: Vec<(u32, u32, usize)> = faces
        .iter()
        .enumerate()
        .flat_map(|(f, t)| {
            (0..3).map(move |k| {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                (a.min(b), a.max(b), f)
            })
        })
        .collect();
    lados.sort_unstable();
    let (mut comprimentos, mut curtas, mut longas) = (Vec::new(), Vec::new(), Vec::new());
    for g in lados.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)) {
        let [x, y] = g else { continue };
        let dobra = normal(faces[x.2]).dot(normal(faces[y.2])).clamp(-1.0, 1.0);
        let dobra = dobra.acos().to_degrees();
        let l = ponto(x.0).distance(ponto(x.1));
        comprimentos.push(l);
        if l < 0.35 {
            curtas.push(dobra);
        } else if l >= 0.4 {
            longas.push(dobra);
        }
    }
    r.aresta_mediana_mm = percentil(&mut comprimentos, 50.0);
    if curtas.len() >= MINIMO_DE_ARESTAS {
        r.listras_p50 = percentil(&mut curtas, 50.0);
        r.listras_p75 = percentil(&mut curtas, 75.0);
        r.listras_p95 = percentil(&mut curtas, 95.0);
    }
    if longas.len() >= MINIMO_DE_ARESTAS {
        let ruins = longas.iter().filter(|d| **d > 8.0).count();
        r.facetado = Some(ruins as f64 / longas.len() as f64);
    }
    let mut alturas = relevo(m, &perto(raio + MARGEM_DA_AREA), centro, raio);
    if alturas.len() >= MINIMO_DE_ARESTAS {
        r.altura_p50_mm = percentil(&mut alturas, 50.0);
        r.altura_p95_mm = percentil(&mut alturas, 95.0);
    }
    if r.triangulos == 0 {
        r.veredito.push("não há superfície nessa área".into());
    } else if r.facetado.is_some_and(|f| f > 0.10) {
        r.veredito.push("facetado".into());
    } else {
        r.veredito.push("ok".into());
    }
    r
}

/// Distância de cada vértice até a superfície alisada, medida pela normal.
fn relevo(m: &Malha, faces: &[[u32; 3]], centro: DVec3, raio: f64) -> Vec<f64> {
    let mut usados: Vec<u32> = faces.iter().flatten().copied().collect();
    usados.sort_unstable();
    usados.dedup();
    let novo = |v: u32| usados.binary_search(&v).unwrap_or(0);
    let faces: Vec<[usize; 3]> = faces.iter().map(|t| t.map(novo)).collect();
    let p: Vec<DVec3> = usados
        .iter()
        .map(|&v| DVec3::from(m.posicoes[v as usize].map(f64::from)))
        .collect();
    let mut ligados: Vec<(usize, usize)> = faces
        .iter()
        .flat_map(|t| (0..3).flat_map(move |k| [(t[k], t[(k + 1) % 3]), (t[(k + 1) % 3], t[k])]))
        .collect();
    ligados.sort_unstable();
    ligados.dedup();
    // Alisar e depois inchar um pouco tira o relevo fino sem encolher a forma.
    let passo = |q: &mut Vec<DVec3>, forca: f64| {
        let mut soma = vec![(DVec3::ZERO, 0.0); q.len()];
        for &(a, b) in &ligados {
            soma[a].0 += q[b];
            soma[a].1 += 1.0;
        }
        for (q, (s, n)) in q.iter_mut().zip(soma) {
            if n > 0.0 {
                *q += (s / n - *q) * forca;
            }
        }
    };
    let mut q = p.clone();
    for _ in 0..3 {
        passo(&mut q, 0.5);
        passo(&mut q, -0.53);
    }
    let mut normais = vec![DVec3::ZERO; p.len()];
    for t in &faces {
        let n = (p[t[1]] - p[t[0]]).cross(p[t[2]] - p[t[0]]);
        for &v in t {
            normais[v] += n;
        }
    }
    (0..p.len())
        .filter(|&i| p[i].distance(centro) <= raio - MARGEM_DA_AREA)
        .map(|i| (q[i] - p[i]).dot(normais[i].normalize_or_zero()).abs())
        .collect()
}

/// Vão estreito entre superfícies que se olham, como roupa e corpo.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frestas {
    pub vertices: usize,
    pub menor_mm: Option<f64>,
    pub mediana_mm: Option<f64>,
    pub regioes: Vec<Mancha>,
    /// Largura em cada vértice, infinita onde não há fresta.
    #[serde(skip)]
    pub largura: Vec<f32>,
}

/// Procura vãos entre `minimo` e `maximo` mm.
pub fn frestas(arvore: &Arvore, cascas: &Cascas, minimo: f64, maximo: f64) -> Frestas {
    const RECUO: f64 = 1e-3;
    let m = arvore.malha();
    let casca = cascas.dos_vertices(m);
    let normais = m.normais_dos_vertices();
    let sinal = |p: Papel| if p == Papel::Avesso { -1.0 } else { 1.0 };
    let ponto = |v: usize| DVec3::from(m.posicoes[v].map(f64::from));
    let largura: Vec<f32> = (0..m.posicoes.len())
        .into_par_iter()
        .map(|v| {
            let n = DVec3::from(normais[v].map(f64::from));
            let Some(c) = cascas.lista.get(casca[v] as usize) else {
                return f32::INFINITY;
            };
            let n = n * sinal(c.papel);
            if n == DVec3::ZERO {
                return f32::INFINITY;
            }
            match arvore.raio(ponto(v) + n * RECUO, n, maximo) {
                Some(b)
                    if b.distancia >= minimo
                        && b.normal.dot(n) * sinal(cascas.papel_da_face(b.face)) < -0.3 =>
                {
                    (b.distancia + RECUO) as f32
                }
                _ => f32::INFINITY,
            }
        })
        .collect();
    let achados: Vec<usize> = (0..largura.len())
        .filter(|&v| largura[v].is_finite())
        .collect();
    let pontos: Vec<DVec3> = achados.iter().map(|&v| ponto(v)).collect();
    let mut valores: Vec<f64> = achados.iter().map(|&v| f64::from(largura[v])).collect();
    let regioes = manchas(&pontos, &valores, 3.0, 1);
    Frestas {
        vertices: achados.len(),
        mediana_mm: percentil(&mut valores, 50.0),
        menor_mm: valores.first().copied(),
        regioes,
        largura,
    }
}

/// Corte de um membro: braço, pescoço, tornozelo.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Secao {
    /// Área de material, sem os vazios de dentro.
    pub area_mm2: f64,
    pub diametro_min_mm: f64,
    pub diametro_max_mm: f64,
    pub centro: [f64; 3],
}

/// Recusa de [`secao`] quando o ponto está na peça, mas ela tem furo bem no corte.
pub const CORTE_ABERTO: &str = "a malha está aberta nesse corte; feche os furos antes de medir";

/// Corta a malha no plano de `eixo` e mede só o contorno em volta de `ponto`.
pub fn secao(m: &Malha, ponto: DVec3, eixo: DVec3) -> Result<Secao, String> {
    let n = eixo
        .try_normalize()
        .ok_or("o eixo da seção não pode ser zero")?;
    let (x, y) = n.any_orthonormal_pair();
    let p = |v: u32| DVec3::from(m.posicoes[v as usize].map(f64::from));
    // Vértice bem no plano conta como acima, para o contorno nunca ficar aberto.
    let acima = |v: u32| (p(v) - ponto).dot(n) >= 0.0;
    let trechos: Vec<[(u32, u32); 2]> = m
        .triangulos
        .par_iter()
        .filter_map(|t| {
            let l = t.map(acima);
            let k = (0..3).find(|&k| l[k] != l[(k + 1) % 3] && l[k] != l[(k + 2) % 3])?;
            // O vértice sozinho de um lado; sai pela aresta seguinte, volta pela outra.
            let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
            let lado = |a: u32, b: u32| (a.min(b), a.max(b));
            Some(if l[k] {
                [lado(a, b), lado(c, a)]
            } else {
                [lado(c, a), lado(a, b)]
            })
        })
        .collect();
    if trechos.is_empty() {
        return Err("o plano não corta a peça".into());
    }
    let mut numero: HashMap<(u32, u32), u32> = HashMap::new();
    let mut nos: Vec<[f64; 2]> = Vec::new();
    let mut ligar = |l: (u32, u32)| {
        *numero.entry(l).or_insert_with(|| {
            let (a, b) = (p(l.0), p(l.1));
            let (sa, sb) = ((a - ponto).dot(n), (b - ponto).dot(n));
            let q = a + (b - a) * (sa / (sa - sb)) - ponto;
            nos.push([q.dot(x), q.dot(y)]);
            nos.len() as u32 - 1
        })
    };
    let trechos: Vec<[u32; 2]> = trechos.iter().map(|t| t.map(&mut ligar)).collect();
    let mut g = Grupos::novo(nos.len());
    for t in &trechos {
        g.unir(t[0], t[1]);
    }
    let mut lacos: HashMap<u32, Vec<[u32; 2]>> = HashMap::new();
    for t in &trechos {
        lacos.entry(g.raiz(t[0])).or_default().push(*t);
    }
    let mut lacos: Vec<(u32, Vec<[u32; 2]>)> = lacos.into_iter().collect();
    lacos.sort_unstable_by_key(|l| l.0);
    let area = |l: &[[u32; 2]]| {
        l.iter()
            .map(|t| {
                let (a, b) = (nos[t[0] as usize], nos[t[1] as usize]);
                (a[0] * b[1] - a[1] * b[0]) / 2.0
            })
            .sum::<f64>()
    };
    let contem = |l: &[[u32; 2]], q: [f64; 2]| {
        l.iter()
            .filter(|t| {
                let (a, b) = (nos[t[0] as usize], nos[t[1] as usize]);
                (a[1] > q[1]) != (b[1] > q[1])
                    && q[0] < a[0] + (b[0] - a[0]) * (q[1] - a[1]) / (b[1] - a[1])
            })
            .count()
            % 2
            == 1
    };
    let (_, fora) = lacos
        .iter()
        .filter(|l| contem(&l.1, [0.0; 2]))
        .max_by(|a, b| {
            // O contorno de material mais justo em volta do ponto.
            let v = |l: &[[u32; 2]]| {
                if area(l) > 0.0 {
                    -area(l)
                } else {
                    f64::NEG_INFINITY
                }
            };
            v(&a.1).total_cmp(&v(&b.1))
        })
        .filter(|l| area(&l.1) > 0.0)
        .ok_or("o ponto não está dentro da peça nesse corte")?;
    // Num contorno aberto a área seria chute: melhor recusar.
    let mut pontas = vec![false; nos.len()];
    for &i in fora.as_flattened() {
        pontas[i as usize] ^= true;
    }
    if pontas.contains(&true) {
        return Err(CORTE_ABERTO.into());
    }
    let vazios: f64 = lacos
        .iter()
        .filter(|l| area(&l.1) < 0.0 && contem(fora, nos[l.1[0][0] as usize]))
        .map(|l| area(&l.1))
        .sum();
    let contorno = contorno_convexo(fora.iter().map(|t| nos[t[0] as usize]).collect());
    let larguras: Vec<f64> = (0..180)
        .map(|i| {
            let (s, c) = f64::from(i).to_radians().sin_cos();
            let (a, b) = contorno
                .iter()
                .map(|q| q[0] * c + q[1] * s)
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
                    (a.min(v), b.max(v))
                });
            b - a
        })
        .collect();
    let caixa = |i: usize| {
        let (a, b) = contorno
            .iter()
            .map(|q| q[i])
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
                (a.min(v), b.max(v))
            });
        (a + b) / 2.0
    };
    Ok(Secao {
        area_mm2: area(fora) + vazios,
        diametro_min_mm: larguras.iter().copied().fold(f64::INFINITY, f64::min),
        diametro_max_mm: larguras.iter().copied().fold(0.0, f64::max),
        centro: (ponto + x * caixa(0) + y * caixa(1)).to_array(),
    })
}

/// Salto de altura na emenda entre duas partes, em mm.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Degrau {
    /// Pontos da emenda que puderam ser medidos.
    pub medidos: usize,
    pub p50_mm: f64,
    pub p90_mm: f64,
    pub maior_mm: f64,
    /// Os maiores saltos: ponto e altura.
    pub piores: Vec<([f64; 3], f64)>,
}

/// Mede perfis de altura que cruzam a emenda. `emenda` traz pontos da borda e a
/// direção que vai de uma parte para a outra.
pub fn degrau(arvore: &Arvore, emenda: &[(DVec3, DVec3)]) -> Result<Degrau, String> {
    const MEIO: i32 = 30; // passos de 0,1 mm para cada lado
    const ALTURA: f64 = 4.0;
    const MAXIMO: usize = 900;
    let pulo = emenda.len().div_ceil(MAXIMO).max(1);
    let mut saltos: Vec<(DVec3, f64)> = emenda
        .par_iter()
        .step_by(pulo)
        .filter_map(|&(b, direcao)| {
            let folga = DVec3::splat(2.0);
            let perto: Vec<DVec3> = arvore
                .na_caixa(b - folga, b + folga)
                .map(|f| arvore.cantos(f))
                .filter(|[x, y, z]| ((*x + *y + *z) / 3.0).distance(b) <= 2.0)
                .map(|[x, y, z]| (y - x).cross(z - x))
                .collect();
            let geral = perto.iter().sum::<DVec3>().try_normalize()?;
            // Sem isto a parede do próprio degrau entorta a direção de medir.
            let n = perto
                .iter()
                .filter(|v| v.dot(geral) > 0.7 * v.length())
                .sum::<DVec3>()
                .try_normalize()?;
            let t = direcao.reject_from_normalized(n).try_normalize()?;
            let alturas: Vec<Option<f64>> = (-MEIO..=MEIO)
                .map(|s| {
                    let o = b + t * (f64::from(s) * 0.1) + n * ALTURA;
                    Some(ALTURA - arvore.raio(o, -n, 2.0 * ALTURA)?.distancia)
                })
                .collect();
            // Subida em 0,3 mm além da subida média dos 0,3 mm de cada lado: rampa e
            // curva sobem por igual e dão zero, só o degrau sobra.
            let subida = |i: usize| Some(alturas[i + 3]? - alturas[i]?);
            let lugares = alturas.len() - 9;
            let salto: Vec<f64> = (0..lugares)
                .filter_map(|i| {
                    let dos_lados = subida(i)? + subida(i + 6)?;
                    Some((subida(i + 3)? - dos_lados / 2.0).abs())
                })
                .collect();
            if salto.len() * 10 < lugares * 7 {
                return None;
            }
            Some((b, salto.into_iter().fold(0.0, f64::max)))
        })
        .collect();
    if saltos.is_empty() {
        return Err("nenhum ponto da emenda pôde ser medido".into());
    }
    let mut v: Vec<f64> = saltos.iter().map(|s| s.1).collect();
    let mut pct = |p| percentil(&mut v, p).unwrap_or(0.0);
    let (p50_mm, p90_mm, maior_mm) = (pct(50.0), pct(90.0), pct(100.0));
    let medidos = saltos.len();
    saltos.sort_by(|a, b| b.1.total_cmp(&a.1));
    saltos.truncate(5);
    Ok(Degrau {
        medidos,
        p50_mm,
        p90_mm,
        maior_mm,
        piores: saltos.into_iter().map(|(p, s)| (p.to_array(), s)).collect(),
    })
}
