//! Leitura das imagens de cor.

use crate::Cena;
use image::{ImageReader, Limits};
use rayon::prelude::*;
use std::io::Cursor;

/// Imagem aberta, com cópias cada vez menores para olhar de longe sem chiado.
pub(crate) struct Textura(Vec<Nivel>);

struct Nivel {
    largura: usize,
    altura: usize,
    pontos: Vec<[u8; 3]>,
}

impl Textura {
    pub fn abrir(dados: &[u8]) -> Result<Self, String> {
        let mut leitor = ImageReader::new(Cursor::new(dados))
            .with_guessed_format()
            .map_err(|e| e.to_string())?;
        // O limite padrão recusa textura de 16 mil pontos de lado.
        let mut limites = Limits::default();
        limites.max_alloc = Some(1 << 30);
        leitor.limits(limites);
        let img = leitor
            .decode()
            .map_err(|e| format!("não abri a imagem: {e}"))?
            .into_rgb8();
        let (largura, altura) = (img.width() as usize, img.height() as usize);
        let pontos = img.into_raw().as_chunks::<3>().0.to_vec();
        let mut niveis = vec![Nivel {
            largura,
            altura,
            pontos,
        }];
        while let Some(menor) = niveis[niveis.len() - 1].metade() {
            niveis.push(menor);
        }
        Ok(Self(niveis))
    }

    /// Cor em `uv`, com V = 0 embaixo. `texels` é quantos pontos da imagem cabem
    /// num ponto da tela, de lado.
    pub fn cor(&self, uv: [f64; 2], texels: f64) -> [f32; 3] {
        let i = texels.max(1.0).log2().round() as usize;
        self.0[i.min(self.0.len() - 1)].cor(uv)
    }

    pub fn lado(&self) -> [usize; 2] {
        [self.0[0].largura, self.0[0].altura]
    }
}

impl Nivel {
    fn metade(&self) -> Option<Self> {
        if self.largura < 2 || self.altura < 2 {
            return None;
        }
        let (largura, altura) = (self.largura / 2, self.altura / 2);
        let mut pontos = vec![[0; 3]; largura * altura];
        pontos
            .par_chunks_mut(largura)
            .enumerate()
            .for_each(|(y, linha)| {
                for (x, p) in linha.iter_mut().enumerate() {
                    let q = |dx: usize, dy: usize| {
                        self.pontos[(2 * y + dy) * self.largura + 2 * x + dx]
                    };
                    let l = [q(0, 0), q(1, 0), q(0, 1), q(1, 1)];
                    *p = [0, 1, 2]
                        .map(|c| (l.iter().map(|q| u16::from(q[c])).sum::<u16>() / 4) as u8);
                }
            });
        Some(Self {
            largura,
            altura,
            pontos,
        })
    }

    fn cor(&self, uv: [f64; 2]) -> [f32; 3] {
        let x = uv[0].rem_euclid(1.0) * self.largura as f64 - 0.5;
        let y = (1.0 - uv[1]).rem_euclid(1.0) * self.altura as f64 - 0.5;
        let (x0, y0) = (x.floor(), y.floor());
        let (tx, ty) = ((x - x0) as f32, (y - y0) as f32);
        let em = |dx: i64, dy: i64| {
            let x = (x0 as i64 + dx).rem_euclid(self.largura as i64) as usize;
            let y = (y0 as i64 + dy).rem_euclid(self.altura as i64) as usize;
            self.pontos[y * self.largura + x].map(f32::from)
        };
        let (a, b, c, d) = (em(0, 0), em(1, 0), em(0, 1), em(1, 1));
        [0, 1, 2].map(|i| {
            let cima = a[i] + (b[i] - a[i]) * tx;
            let baixo = c[i] + (d[i] - c[i]) * tx;
            (cima + (baixo - cima) * ty) / 255.0
        })
    }
}

/// As imagens de cor usadas pelos materiais, na ordem de `Cena::imagens`.
pub(crate) fn abrir_todas(cena: &Cena) -> Result<Vec<Option<Textura>>, String> {
    let mut usadas = vec![false; cena.imagens.len()];
    for o in &cena.objetos {
        if o.malha.uv.is_empty() {
            continue;
        }
        let mut usa = |m: u16| {
            if let Some(i) = cena.materiais.get(usize::from(m)).and_then(|m| m.imagem) {
                usadas[i] = true;
            }
        };
        if o.malha.material.is_empty() {
            usa(0);
        }
        o.malha.material.iter().for_each(|&m| usa(m));
    }
    // Uma por vez: duas de 8 mil pontos abertas juntas já pesam na memória.
    cena.imagens
        .iter()
        .zip(usadas)
        .map(|(i, usada)| {
            usada
                .then(|| Textura::abrir(&i.dados).map_err(|e| format!("{}: {e}", i.nome)))
                .transpose()
        })
        .collect()
}

/// Cor linear para a que vai na tela.
pub(crate) fn em_srgb(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Cor de cada vértice em sRGB: da imagem, da pintura por vértice ou do material.
pub(crate) fn cores_dos_vertices(
    cena: &Cena,
    peca: usize,
    texturas: &[Option<Textura>],
) -> Vec<[f32; 3]> {
    let m = &cena.objetos[peca].malha;
    if m.uv.is_empty() && !m.cor.is_empty() {
        let c = |c: &[u8; 4]| [0, 1, 2].map(|i| f32::from(c[i]) / 255.0);
        return m.cor.iter().map(c).collect();
    }
    let mut soma = vec![([0.0_f32; 3], 0.0_f32); m.posicoes.len()];
    for (f, t) in m.triangulos.iter().enumerate() {
        for k in 0..3 {
            let c = cor_do_canto(cena, m, f, k, texturas);
            let s = &mut soma[t[k] as usize];
            (0..3).for_each(|i| s.0[i] += c[i]);
            s.1 += 1.0;
        }
    }
    soma.into_iter()
        .map(|(c, n)| c.map(|c| c / n.max(1.0)))
        .collect()
}

fn cor_do_canto(
    cena: &Cena,
    m: &crate::Malha,
    face: usize,
    canto: usize,
    texturas: &[Option<Textura>],
) -> [f32; 3] {
    let i = m.material.get(face).copied().unwrap_or(0);
    let material = cena.materiais.get(usize::from(i));
    let imagem = material
        .and_then(|m| m.imagem)
        .and_then(|i| texturas[i].as_ref());
    match (imagem, m.uv.get(face)) {
        (Some(t), Some(uv)) => t.cor(uv[canto].map(f64::from), 1.0),
        _ => material.map_or([0.8; 3], |m| [0, 1, 2].map(|i| em_srgb(m.cor[i]))),
    }
}
