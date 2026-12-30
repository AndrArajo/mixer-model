//! As formas prontas para começar uma peça: em mm, paradas no chão e com o meio em
//! X = 0 e Y = 0.

use crate::{
    Malha,
    obra::{Obra, lacos},
    poligono::eixos,
};
use glam::{DQuat, DVec3};
use std::{collections::BTreeMap, f64::consts::TAU};

fn malha(p: &[DVec3], t: Vec<[u32; 3]>) -> Malha {
    Malha {
        posicoes: p.iter().map(|p| crate::obra::em_f32(*p)).collect(),
        triangulos: t,
        ..Malha::default()
    }
}

fn faixa(baixo: &[u32], cima: &[u32], t: &mut Vec<[u32; 3]>) {
    let n = baixo.len();
    for i in 0..n {
        let k = (i + 1) % n;
        t.push([baixo[i], baixo[k], cima[k]]);
        t.push([baixo[i], cima[k], cima[i]]);
    }
}

/// Um anel de pontos em volta de Z, começando em +Y.
fn anel(raio: f64, z: f64, lados: u32) -> impl Iterator<Item = DVec3> {
    (0..lados).map(move |i| {
        let (s, c) = (TAU * f64::from(i) / f64::from(lados)).sin_cos();
        DVec3::new(-raio * s, raio * c, z)
    })
}

/// Chapa sem espessura, cortada em `x` por `y` quadros.
pub fn grade(largura: f64, fundo: f64, [x, y]: [u32; 2]) -> Malha {
    let mut p = Vec::new();
    for j in 0..=y {
        for i in 0..=x {
            let f = |k: u32, n: u32, lado: f64| lado * (f64::from(k) / f64::from(n) - 0.5);
            p.push(DVec3::new(f(i, x, largura), f(j, y, fundo), 0.0));
        }
    }
    let v = |i: u32, j: u32| j * (x + 1) + i;
    let t = (0..y).flat_map(|j| {
        (0..x).flat_map(move |i| {
            let [a, b, c, d] = [v(i, j), v(i + 1, j), v(i + 1, j + 1), v(i, j + 1)];
            [[a, b, c], [a, c, d]]
        })
    });
    malha(&p, t.collect())
}

/// Disco sem espessura.
pub fn circulo(raio: f64, lados: u32) -> Malha {
    let mut p: Vec<DVec3> = anel(raio, 0.0, lados).collect();
    p.push(DVec3::ZERO);
    let t = (0..lados).map(|i| [i, (i + 1) % lados, lados]);
    malha(&p, t.collect())
}

/// Tronco de cone fechado. Raio zero em cima ou embaixo faz ponta.
pub fn cone(raio: f64, raio_topo: f64, altura: f64, lados: u32) -> Malha {
    let mut p = Vec::new();
    let mut t = Vec::new();
    let mut tampa = |r: f64, z: f64| -> Vec<u32> {
        let base = p.len() as u32;
        if r > 0.0 {
            p.extend(anel(r, z, lados));
            (base..base + lados).collect()
        } else {
            p.push(DVec3::Z * z);
            vec![base; lados as usize]
        }
    };
    let (baixo, cima) = (tampa(raio, 0.0), tampa(raio_topo, altura));
    faixa(&baixo, &cima, &mut t);
    t.extend((1..lados as usize - 1).map(|i| [baixo[0], baixo[i + 1], baixo[i]]));
    t.extend((1..lados as usize - 1).map(|i| [cima[0], cima[i], cima[i + 1]]));
    t.retain(|t| t[0] != t[1] && t[1] != t[2] && t[2] != t[0]);
    malha(&p, t)
}

/// Esfera de gomos: `lados` em volta e `aneis` de cima a baixo.
pub fn esfera(raio: f64, lados: u32, aneis: u32) -> Malha {
    let mut p = vec![DVec3::ZERO];
    for j in 1..aneis {
        let (s, c) = (TAU / 2.0 * f64::from(j) / f64::from(aneis)).sin_cos();
        p.extend(anel(raio * s, raio - raio * c, lados));
    }
    p.push(DVec3::Z * (raio * 2.0));
    let topo = p.len() as u32 - 1;
    let v = |j: u32| -> Vec<u32> { (0..lados).map(|i| 1 + (j - 1) * lados + i).collect() };
    let mut t = Vec::new();
    faixa(&vec![0; lados as usize], &v(1), &mut t);
    (1..aneis - 1).for_each(|j| faixa(&v(j), &v(j + 1), &mut t));
    faixa(&v(aneis - 1), &vec![topo; lados as usize], &mut t);
    t.retain(|t| t[0] != t[1] && t[1] != t[2] && t[2] != t[0]);
    malha(&p, t)
}

/// Esfera de triângulos quase iguais, a partir de 20 faces. Cada divisão corta os lados
/// das 20 em partes iguais e leva os pontos até a esfera.
pub fn icosfera(raio: f64, divisoes: u32) -> Malha {
    let (z, r) = (0.2_f64.sqrt(), 0.8_f64.sqrt());
    let ponta = |graus: f64, z: f64| {
        let (s, c) = graus.to_radians().sin_cos();
        DVec3::new(r * c, r * s, z)
    };
    let mut base = vec![DVec3::NEG_Z];
    base.extend((0..5).map(|k| ponta(36.0 + 72.0 * f64::from(k), -z)));
    base.extend((0..5).map(|k| ponta(72.0 * f64::from(k), z)));
    base.push(DVec3::Z);
    let mut faces = Vec::new();
    for k in 0..5 {
        let (b, b2) = (1 + k, 1 + (k + 1) % 5);
        let (c, c2) = (6 + k, 6 + (k + 1) % 5);
        faces.extend([[0, b2, b], [b, c2, c], [b, b2, c2], [11, c, c2]]);
    }
    let n = 1_u32 << (divisoes - 1);
    let mut cantos: Vec<[f32; 3]> = Vec::new();
    for f in faces {
        let [a, b, c] = f.map(|i: usize| base[i]);
        let em = |i: u32, j: u32| {
            let (x, y) = (f64::from(i) / f64::from(n), f64::from(j) / f64::from(n));
            let p = (a + (b - a) * x + (c - a) * y).normalize();
            // Os vizinhos calculam o mesmo ponto por outro caminho: a mesma casa junta.
            let p = (p * 1e9).round() / 1e9;
            crate::obra::em_f32(p * raio + DVec3::Z * raio)
        };
        for i in 0..n {
            for j in 0..n - i {
                cantos.extend([em(i, j), em(i + 1, j), em(i, j + 1)]);
                if i + j + 1 < n {
                    cantos.extend([em(i + 1, j), em(i + 1, j + 1), em(i, j + 1)]);
                }
            }
        }
    }
    let (posicoes, l) = crate::soldar(&cantos);
    Malha {
        posicoes,
        triangulos: l.as_chunks::<3>().0.to_vec(),
        ..Malha::default()
    }
}

/// Rosca: `raio` até o meio do tubo e `tubo` de raio dele.
pub fn rosca(raio: f64, tubo: f64, lados: u32, lados_do_tubo: u32) -> Malha {
    let angulo = |i: u32, n: u32| TAU * f64::from(i) / f64::from(n);
    let mut p = Vec::new();
    for i in 0..lados {
        let (s, c) = angulo(i, lados).sin_cos();
        for j in 0..lados_do_tubo {
            let (sj, cj) = angulo(j, lados_do_tubo).sin_cos();
            let r = raio + tubo * cj;
            p.push(DVec3::new(r * c, r * s, tubo + tubo * sj));
        }
    }
    let v = |i: u32| -> Vec<u32> {
        (0..lados_do_tubo)
            .map(|j| (i % lados) * lados_do_tubo + j)
            .collect()
    };
    let mut t = Vec::new();
    // Cada anel do tubo gira para o lado que deixa a faixa olhando para fora.
    (0..lados).for_each(|i| faixa(&v(i + 1), &v(i), &mut t));
    malha(&p, t)
}

/// Tira pontos repetidos seguidos.
fn sem_repetir(pontos: &[DVec3]) -> Vec<DVec3> {
    let mut l: Vec<DVec3> = Vec::new();
    for &p in pontos {
        if l.last().is_none_or(|q| q.distance(p) > 1e-6) {
            l.push(p);
        }
    }
    l
}

/// Tubo cheio que segue a linha, com a grossura certa nas dobras. Com `volta`, a ponta
/// emenda no começo.
pub fn tubo_na_linha(
    pontos: &[DVec3],
    raio: f64,
    lados: u32,
    volta: bool,
) -> Result<Malha, String> {
    let (p, t) = linha_em_tubo(pontos, raio, lados, volta)?;
    Ok(malha(&p, t))
}

/// Como [`tubo_na_linha`], com os pontos na conta inteira.
pub(crate) fn linha_em_tubo(
    pontos: &[DVec3],
    raio: f64,
    lados: u32,
    volta: bool,
) -> Result<(Vec<DVec3>, Vec<[u32; 3]>), String> {
    let mut l = sem_repetir(pontos);
    if volta && l.len() > 1 && l[0].distance(l[l.len() - 1]) <= 1e-6 {
        l.pop();
    }
    let n = l.len();
    if n < 2 || (volta && n < 3) {
        return Err(
            "o tubo precisa de uma linha com pontos diferentes: dois, ou três na volta \
                    fechada"
                .into(),
        );
    }
    let anda = |i: usize| (l[(i + 1) % n] - l[i]).normalize();
    let trechos = if volta { n } else { n - 1 };
    let d: Vec<DVec3> = (0..trechos).map(anda).collect();
    let mut lado = eixos(d[0])[0];
    let mut p = Vec::new();
    for i in 0..n {
        let chega = if i > 0 {
            d[i - 1]
        } else {
            d[if volta { trechos - 1 } else { 0 }]
        };
        let sai = *d.get(i).unwrap_or(&chega);
        let Some(meio) = (chega + sai).try_normalize().filter(|m| m.dot(sai) > 0.1) else {
            return Err(format!("a linha volta sobre si mesma no ponto {}", i + 1));
        };
        // O lado acompanha a dobra sem torcer.
        if i > 0 {
            lado = DQuat::from_rotation_arc(chega, sai) * lado;
        }
        for k in 0..lados {
            let a = TAU * f64::from(k) / f64::from(lados);
            let r = DQuat::from_axis_angle(sai, a) * lado * raio;
            // Na dobra, o corte fica no plano que divide o ângulo ao meio.
            p.push(l[i] + r - sai * (r.dot(meio) / sai.dot(meio)));
        }
    }
    let v = |i: usize| -> Vec<u32> { (0..lados).map(|k| (i % n) as u32 * lados + k).collect() };
    let mut t = Vec::new();
    (0..n - 1).for_each(|i| faixa(&v(i), &v(i + 1), &mut t));
    if volta {
        // Emenda no giro que torce menos.
        let (ultimo, primeiro) = (v(n - 1), v(0));
        let longe = |g: usize| -> f64 {
            let l = (0..lados as usize).map(|k| {
                let a = p[ultimo[k] as usize];
                a.distance_squared(p[primeiro[(k + g) % lados as usize] as usize])
            });
            l.sum()
        };
        let g = (0..lados as usize).min_by(|&a, &b| longe(a).total_cmp(&longe(b)));
        let mut primeiro = primeiro;
        primeiro.rotate_left(g.unwrap_or(0));
        faixa(&ultimo, &primeiro, &mut t);
    } else {
        let (a, b) = (v(0), v(n - 1));
        t.extend((1..lados as usize - 1).map(|i| [a[0], a[i + 1], a[i]]));
        t.extend((1..lados as usize - 1).map(|i| [b[0], b[i], b[i + 1]]));
    }
    Ok((p, t))
}

/// As quinas que ligam os meios dos lados do desenho das letras, no sentido anti-horário.
fn contorno(cheio: &dyn Fn(i32, i32) -> bool, largura: i32, altura: i32) -> Vec<Vec<[i32; 2]>> {
    // Em volta de cada pixel aceso anda um quadrado; lado com lado se anula.
    let mut lados = Vec::new();
    let numero = |x: i32, y: i32| (y * (largura + 1) + x) as u32;
    for y in 0..altura {
        for x in 0..largura {
            if !cheio(x, y) {
                continue;
            }
            for (dx, dy, a, b) in [
                (0, -1, (0, 0), (1, 0)),
                (1, 0, (1, 0), (1, 1)),
                (0, 1, (1, 1), (0, 1)),
                (-1, 0, (0, 1), (0, 0)),
            ] {
                if !cheio(x + dx, y + dy) {
                    lados.push([numero(x + a.0, y + a.1), numero(x + b.0, y + b.1)]);
                }
            }
        }
    }
    let ponto = |v: u32| [v as i32 % (largura + 1), v as i32 / (largura + 1)];
    let l = lacos(lados.into_iter()).into_iter();
    l.map(|l| l.into_iter().map(ponto).collect()).collect()
}

/// Os contornos das letras do próprio motor, cortadas em chanfros. Os de fora são
/// anti-horários.
fn lacos_do_texto(letras: &str, altura: f64) -> Result<Vec<Vec<DVec3>>, String> {
    use font8x8::UnicodeFonts;
    let mut desenhos = Vec::new();
    for c in letras.chars() {
        let d = font8x8::BASIC_FONTS
            .get(c)
            .or_else(|| font8x8::LATIN_FONTS.get(c));
        desenhos.push(d.ok_or(format!("não tenho a letra {c}"))?);
    }
    let (largura, linhas) = (desenhos.len() as i32 * 8, 8);
    let cheio = |x: i32, y: i32| {
        (0..largura).contains(&x)
            && (0..linhas).contains(&y)
            && desenhos[(x / 8) as usize][(7 - y) as usize] >> (x % 8) & 1 == 1
    };
    let l = contorno(&cheio, largura, linhas);
    if l.is_empty() {
        return Err("o texto está vazio".into());
    }
    let mm = altura / 8.0;
    let meio = f64::from(largura) / 2.0;
    let l = l.into_iter().map(|l| {
        // Cada quina vira um chanfro: o ponto fica no meio de cada lado do pixel.
        let n = l.len();
        (0..n)
            .map(|i| {
                let (a, b) = (l[i], l[(i + 1) % n]);
                let c = |k: usize| f64::from(a[k] + b[k]) / 2.0;
                DVec3::new(
                    (c(0) - meio) * mm,
                    (c(1) - f64::from(linhas) / 2.0) * mm,
                    0.0,
                )
            })
            .collect()
    });
    Ok(l.collect())
}

/// Como [`lacos_do_texto`], só com X e Y.
pub(crate) fn contornos_do_texto(letras: &str, altura: f64) -> Result<Vec<Vec<[f64; 2]>>, String> {
    let l = lacos_do_texto(letras, altura)?.into_iter();
    Ok(l.map(|l| l.iter().map(|p| [p.x, p.y]).collect()).collect())
}

/// Letras em relevo, deitadas: `altura` é a da letra e `espessura` a do relevo. A letra
/// é a do próprio motor, cortada em chanfros.
pub fn texto(letras: &str, altura: f64, espessura: f64) -> Result<Malha, String> {
    let l = lacos_do_texto(letras, altura)?;
    let mut o = Obra::default();
    let mut fora = Vec::new();
    let mut furos: Vec<Vec<DVec3>> = Vec::new();
    for p in l {
        if crate::poligono::normal_do_laco(&p).z > 0.0 {
            fora.push(p);
        } else {
            furos.push(p);
        }
    }
    for f in &fora {
        let meus: Vec<&Vec<DVec3>> = furos.iter().filter(|h| dentro(h[0], f)).collect();
        let mut laco = |l: &[DVec3], z: f64| -> Vec<u32> {
            l.iter().map(|p| o.novo(p.with_z(z), &[])).collect()
        };
        let aneis: Vec<[Vec<u32>; 2]> = std::iter::once(f)
            .chain(meus)
            .map(|l| [laco(l, 0.0), laco(l, espessura)])
            .collect();
        let ruim = || format!("não consegui fechar as letras de \"{letras}\"");
        let cima: Vec<_> = aneis[1..].iter().map(|a| a[1].clone()).collect();
        o.poligono(&aneis[0][1], &cima, None).ok_or_else(ruim)?;
        let nova = o.t.len();
        let de_cima: BTreeMap<u32, u32> = (aneis.iter())
            .flat_map(|[b, c]| c.iter().copied().zip(b.iter().copied()))
            .collect();
        for k in (0..nova).rev() {
            let t = o.t[k];
            let Some(baixo) = t.iter().map(|v| de_cima.get(v)).collect::<Option<Vec<_>>>() else {
                break;
            };
            o.por([*baixo[0], *baixo[2], *baixo[1]], None);
        }
        for [b, c] in &aneis {
            let mut t = Vec::new();
            faixa(b, c, &mut t);
            for t in t {
                o.por(t, None);
            }
        }
    }
    Ok(o.malha())
}

/// Se o ponto está dentro do contorno, visto de cima.
fn dentro(p: DVec3, l: &[DVec3]) -> bool {
    let cruza = |(a, b): (&DVec3, &DVec3)| {
        (a.y > p.y) != (b.y > p.y) && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y)
    };
    let l = l.iter().zip(l.iter().cycle().skip(1));
    l.filter(|x| cruza(*x)).count() % 2 == 1
}
