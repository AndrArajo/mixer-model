//! Pinta pedaços de uma imagem de cor. O ponto que outra face também usa fica como está: mudar
//! ali mudaria a cor de quem ninguém pediu.

use super::textura::{Quadros, decodificar};
use crate::{obra::baricentro, ponto_no_triangulo};
use glam::DVec3;
use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};
use std::ops::RangeInclusive;

pub(crate) struct Pincel {
    lado: [usize; 2],
    pontos: Vec<[u8; 3]>,
    /// De faces que não se pintam.
    alheio: Vec<bool>,
    /// Por onde as faces que se pintam passam: o resto da imagem nem se olha.
    perto: Quadros,
}

/// Um ponto da imagem que uma face usa: qual é, e onde fica nela.
pub(crate) type Usado = (usize, [f64; 3]);

impl Pincel {
    pub fn abrir(dados: &[u8]) -> Result<Self, String> {
        let (largura, altura, pontos) = decodificar(dados)?;
        Ok(Self {
            lado: [largura, altura],
            alheio: vec![false; pontos.len()],
            perto: Quadros::novo([largura, altura]),
            pontos,
        })
    }

    /// O triângulo em pontos da imagem, e o retângulo em volta dele com `folga` pontos.
    fn na_imagem(&self, uv: [[f32; 2]; 3], folga: f64) -> ([DVec3; 3], [RangeInclusive<i64>; 2]) {
        let [l, a] = self.lado;
        let t = uv.map(|p| {
            DVec3::new(
                f64::from(p[0]) * l as f64,
                (1.0 - f64::from(p[1])) * a as f64,
                0.0,
            )
        });
        let (min, max) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
        // Uma volta inteira na imagem já passa por todos os pontos.
        let faixa = |i: usize| {
            let de = (min[i] - folga).floor() as i64;
            de..=((max[i] + folga).ceil() as i64).min(de + self.lado[i] as i64 - 1)
        };
        (t, [faixa(0), faixa(1)])
    }

    /// Os pontos da imagem até `folga` pontos do triângulo, perto do que se pinta.
    fn em_volta(&self, uv: [[f32; 2]; 3], folga: f64, mut f: impl FnMut(Usado)) {
        let (t, faixas) = self.na_imagem(uv, folga);
        self.perto.algum(faixas, |[x, y], i| {
            let p = DVec3::new(x as f64 + 0.5, y as f64 + 0.5, 0.0);
            let q = ponto_no_triangulo(p, t);
            if q.distance(p) <= folga {
                f((i, baricentro(q, t)));
            }
            false
        });
    }

    /// Esta face vai ser pintada. Diga todas antes de guardar as outras.
    pub fn querer(&mut self, uv: [[f32; 2]; 3]) {
        let faixas = self.na_imagem(uv, 1.0).1;
        self.perto.marcar_todos(faixas);
    }

    /// Os pontos desta face não se mudam.
    pub fn guardar(&mut self, uv: [[f32; 2]; 3]) {
        // A cor mistura os pontos vizinhos, por isso a folga.
        const FOLGA: f64 = 1.5;
        let mut l = Vec::new();
        self.em_volta(uv, FOLGA, |u| l.push(u.0));
        l.into_iter().for_each(|i| self.alheio[i] = true);
    }

    /// Os pontos que dá para pintar nesta face.
    pub fn usados(&self, uv: [[f32; 2]; 3], l: &mut Vec<Usado>) {
        self.em_volta(uv, 1.0, |u| {
            if !self.alheio[u.0] {
                l.push(u);
            }
        });
    }

    pub fn pintar(&mut self, i: usize, cor: [f32; 3]) {
        self.pontos[i] = cor.map(|c| (c * 255.0).round() as u8);
    }

    /// A imagem pronta, em PNG.
    pub fn dados(&self) -> Result<Vec<u8>, String> {
        let mut sai = Vec::new();
        let [l, a] = self.lado.map(|n| n as u32);
        PngEncoder::new(&mut sai)
            .write_image(self.pontos.as_flattened(), l, a, ExtendedColorType::Rgb8)
            .map_err(|e| format!("não gravei a imagem: {e}"))?;
        Ok(sai)
    }
}
