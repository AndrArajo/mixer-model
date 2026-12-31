//! Pinta os triângulos na tela e guarda, em cada ponto, qual ficou na frente.

use crate::{Camera, Cena};
use glam::DVec3;
use rayon::prelude::*;

pub(crate) const NADA: u32 = u32::MAX;
/// O ponto mostra o miolo da peça, aberto pelo corte.
pub(crate) const MIOLO: u32 = u32::MAX - 1;
const PEDACO: usize = 1 << 16;
const FAIXA: usize = 32;

/// Plano que abre a figura: some o que está do lado para onde `normal` aponta.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Corte {
    pub ponto: [f64; 3],
    pub normal: [f64; 3],
}

impl Corte {
    /// Positivo do lado que some.
    fn lado(&self, p: DVec3) -> f64 {
        (p - DVec3::from(self.ponto)).dot(self.normal.into())
    }

    pub fn some(&self, p: DVec3) -> bool {
        self.lado(p) > 0.0
    }

    /// Profundidade em que o raio da câmera cruza o plano.
    fn profundidade(&self, camera: &Camera, x: f64, y: f64) -> Option<f64> {
        let (a, b) = (camera.ponto(x, y, 0.0), camera.ponto(x, y, 1.0));
        let (la, lb) = (self.lado(a), self.lado(b));
        // Só o plano que está de frente para a câmera mostra o miolo.
        (la - lb > 1e-9).then(|| la / (la - lb))
    }
}

pub(crate) struct Quadro {
    pub largura: usize,
    pub altura: usize,
    /// Número da face contando todas as peças em sequência, [`NADA`] ou [`MIOLO`].
    pub face: Vec<u32>,
    /// Em mm a partir do centro da câmera. Infinita onde não há nada.
    pub fundo: Vec<f32>,
    /// De que peça é o miolo em cada ponto. Vazio sem corte. Onde duas se cruzam, a primeira.
    pub miolo: Vec<u16>,
}

/// Número da face, vértices e peça.
type Face = (u32, [u32; 3], u16);

/// Onde começa cada peça na contagem de faces.
pub(crate) fn inicios(cena: &Cena) -> Vec<u32> {
    let mut soma = 0;
    let mut v: Vec<u32> = cena
        .objetos
        .iter()
        .map(|o| {
            let i = soma;
            soma += o.malha.triangulos.len() as u32;
            i
        })
        .collect();
    v.push(soma);
    v
}

pub(crate) fn rasterizar(cena: &Cena, camera: &Camera, corte: Option<&Corte>) -> Quadro {
    let (largura, altura) = (camera.largura, camera.altura);
    let inicio = inicios(cena);
    let telas: Vec<Vec<[f32; 3]>> = cena
        .objetos
        .iter()
        .map(|o| {
            o.malha
                .posicoes
                .par_iter()
                .map(|p| {
                    camera
                        .projetar(DVec3::from(p.map(f64::from)))
                        .map_or([f32::NAN; 3], |q| q.as_vec3().to_array())
                })
                .collect()
        })
        .collect();

    // Cada pedaço separa as faces por faixa da imagem; cada faixa pinta sozinha.
    let faixas = altura.div_ceil(FAIXA);
    let mut pedacos = Vec::new();
    for (o, m) in cena.objetos.iter().enumerate() {
        for i in (0..m.malha.triangulos.len()).step_by(PEDACO) {
            pedacos.push((o, i));
        }
    }
    let separadas: Vec<Vec<Vec<Face>>> = pedacos
        .par_iter()
        .map(|&(o, i)| {
            let mut por_faixa = vec![Vec::new(); faixas];
            let t = &cena.objetos[o].malha.triangulos;
            for (f, t) in t.iter().enumerate().skip(i).take(PEDACO) {
                let p = t.map(|v| telas[o][v as usize]);
                let Some((_, [y0, y1])) = caixa(p, largura, [0, altura]) else {
                    continue;
                };
                for faixa in &mut por_faixa[y0 / FAIXA..=y1 / FAIXA] {
                    faixa.push((inicio[o] + f as u32, *t, o as u16));
                }
            }
            por_faixa
        })
        .collect();

    let mut face = vec![NADA; largura * altura];
    let mut fundo = vec![f32::INFINITY; largura * altura];
    let mut miolo = vec![0_u16; if corte.is_some() { face.len() } else { 0 }];
    let mut miolos: Vec<&mut [u16]> = miolo.chunks_mut(largura * FAIXA).collect();
    miolos.resize_with(altura.div_ceil(FAIXA), Default::default);
    face.par_chunks_mut(largura * FAIXA)
        .zip(fundo.par_chunks_mut(largura * FAIXA))
        .zip(miolos)
        .enumerate()
        .for_each(|(n, ((face, fundo), miolo))| {
            let y_inicio = n * FAIXA;
            let y_fim = (y_inicio + FAIXA).min(altura);
            // Quantas vezes o raio sai menos quantas entra, depois do corte: se
            // sobra saída, o plano passou por dentro do material.
            let mut saidas = vec![0_i32; if corte.is_some() { face.len() } else { 0 }];
            // A mesma conta, peça por peça.
            let mut de_cada = vec![0_i32; saidas.len() * cena.objetos.len()];
            for pedaco in &separadas {
                for &(f, t, o) in &pedaco[n] {
                    let p = t.map(|v| telas[usize::from(o)][v as usize]);
                    pintar(
                        p,
                        largura,
                        [y_inicio, y_fim],
                        camera,
                        |x, y, z, de_frente| {
                            let i = (y - y_inicio) * largura + x;
                            if let Some(c) = corte {
                                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                                if c.some(camera.ponto(px, py, f64::from(z))) {
                                    return;
                                }
                                let lado = if de_frente { -1 } else { 1 };
                                saidas[i] += lado;
                                de_cada[usize::from(o) * saidas.len() + i] += lado;
                            }
                            if z < fundo[i] {
                                fundo[i] = z;
                                face[i] = f;
                            }
                        },
                    );
                }
            }
            let Some(c) = corte else { return };
            for (i, _) in saidas.iter().enumerate().filter(|s| *s.1 > 0) {
                let (x, y) = (i % largura, y_inicio + i / largura);
                if let Some(z) = c.profundidade(camera, x as f64 + 0.5, y as f64 + 0.5) {
                    let aberta = de_cada.iter().skip(i).step_by(saidas.len());
                    miolo[i] = aberta.take_while(|s| **s <= 0).count() as u16;
                    face[i] = MIOLO;
                    fundo[i] = z as f32;
                }
            }
        });
    Quadro {
        largura,
        altura,
        face,
        fundo,
        miolo,
    }
}

/// Pontos da tela que podem estar no triângulo, ou `None` se ele não pega nenhum.
fn caixa(
    p: [[f32; 3]; 3],
    largura: usize,
    [y0, y1]: [usize; 2],
) -> Option<([usize; 2], [usize; 2])> {
    let lado = |i: usize, de: usize, ate: usize| {
        let (a, b) = (
            p[0][i].min(p[1][i]).min(p[2][i]),
            p[0][i].max(p[1][i]).max(p[2][i]),
        );
        // NaN (atrás do olho) também cai fora aqui.
        if !(b >= de as f32 && a <= ate as f32) || p.iter().any(|q| q[i].is_nan()) {
            return None;
        }
        let a = (a - 0.5).ceil().max(de as f32) as usize;
        let b = (b - 0.5).floor().min(ate as f32 - 1.0);
        (b >= a as f32).then_some([a, b as usize])
    };
    Some((lado(0, 0, largura)?, lado(1, y0, y1)?))
}

/// Do trecho `[x0, x1]` da linha, o que pode estar no triângulo, com um ponto de sobra em cada
/// ponta: quem decide é a conta de [`pintar`], ponto a ponto. `uv` são as duas primeiras partes
/// do triângulo, ainda sem dividir pela área, que variam reto com o X.
fn na_linha([x0, x1]: [usize; 2], area: f64, uv: impl Fn(f64) -> [f64; 2]) -> [usize; 2] {
    // Num trecho curto não compensa, e num triângulo quase sem área a conta não é firme.
    if x1 - x0 < 8 || area.abs() < 1.0 {
        return [x0, x1];
    }
    let (p0, p1) = (x0 as f64 + 0.5, x1 as f64 + 0.5);
    let partes = |p: f64| {
        let [u, v] = uv(p).map(|n| n / area);
        [u, v, 1.0 - u - v]
    };
    let (a, b) = (partes(p0), partes(p1));
    let (mut de, mut ate) = (p0, p1);
    for (a, b) in a.into_iter().zip(b) {
        // Onde esta parte passa pelo zero. Só vale quando ela muda de sinal de verdade.
        let zero = p0 + (p1 - p0) * (a / (a - b));
        if a < -1e-6 && b < -1e-6 {
            return [1, 0];
        } else if a < -1e-6 && b > 1e-6 {
            de = de.max(zero);
        } else if a > 1e-6 && b < -1e-6 {
            ate = ate.min(zero);
        }
    }
    if ate + 2.0 < de {
        return [1, 0];
    }
    let de = (de - 1.5).max(x0 as f64) as usize;
    [de, ((ate + 1.5) as usize).min(x1)]
}

/// Chama `ponto(x, y, profundidade, de_frente)` em cada ponto coberto.
fn pintar(
    p: [[f32; 3]; 3],
    largura: usize,
    linhas: [usize; 2],
    camera: &Camera,
    mut ponto: impl FnMut(usize, usize, f32, bool),
) {
    let Some(([x0, x1], [y0, y1])) = caixa(p, largura, linhas) else {
        return;
    };
    let [a, b, c] = p.map(|q| q.map(f64::from));
    let gira = |p: [f64; 3], q: [f64; 3], x: f64, y: f64| {
        (q[0] - p[0]) * (y - p[1]) - (q[1] - p[1]) * (x - p[0])
    };
    let area = gira(a, b, c[0], c[1]);
    if area == 0.0 {
        return;
    }
    // Com perspectiva, quem varia reto na tela é o inverso da distância ao olho.
    let ida = |z: f64| camera.distancia.map_or(z, |d| -1.0 / (z + d));
    let volta = |w: f64| camera.distancia.map_or(w, |d| -1.0 / w - d);
    let w = [ida(a[2]), ida(b[2]), ida(c[2])];
    // Y cresce para baixo na tela: quem está de frente gira ao contrário.
    let de_frente = area < 0.0;
    // `u` é `gira(b, c, ..) / area` e `v`, `gira(c, a, ..) / area`. A primeira parcela de cada um
    // vale para a linha toda.
    let (bc, ca) = ([c[0] - b[0], c[1] - b[1]], [a[0] - c[0], a[1] - c[1]]);
    for y in y0..=y1 {
        let py = y as f64 + 0.5;
        let (na_linha_u, na_linha_v) = (bc[0] * (py - b[1]), ca[0] * (py - c[1]));
        let [x0, x1] = na_linha([x0, x1], area, |px| {
            [
                na_linha_u - bc[1] * (px - b[0]),
                na_linha_v - ca[1] * (px - c[0]),
            ]
        });
        for x in x0..=x1 {
            let px = x as f64 + 0.5;
            let u = (na_linha_u - bc[1] * (px - b[0])) / area;
            let v = (na_linha_v - ca[1] * (px - c[0])) / area;
            let t = 1.0 - u - v;
            if u >= 0.0 && v >= 0.0 && t >= 0.0 {
                let z = volta(w[0] * u + w[1] * v + w[2] * t);
                ponto(x, y, z as f32, de_frente);
            }
        }
    }
}
