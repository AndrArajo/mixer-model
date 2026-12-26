//! Imagem pronta: texto, colagem e arquivo PNG com os dados da câmera dentro.

use crate::{Camera, Corte};
use font8x8::{BASIC_FONTS, LATIN_FONTS, UnicodeFonts};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{BufReader, BufWriter},
    path::Path,
};

pub type Cor = [u8; 3];

/// Nome do texto escondido no PNG.
const CHAVE: &str = "mixer";

/// Um pedaço da imagem que mostra a figura por uma câmera.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Janela {
    /// Canto do pedaço na imagem, tamanho dele e o que ele mostra da câmera.
    pub x: f64,
    pub y: f64,
    pub largura: f64,
    pub altura: f64,
    /// Ponto da câmera que cai no canto do pedaço.
    pub dentro: [f64; 2],
    /// Pontos da imagem para cada ponto da câmera.
    pub escala: f64,
    pub camera: Camera,
    /// Arquivo desenhado, para o `ponto` achar a figura.
    pub arquivo: String,
    /// Peças desenhadas, quando não são todas.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pecas: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corte: Option<Corte>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tela {
    pub largura: usize,
    pub altura: usize,
    pub pontos: Vec<Cor>,
    pub janelas: Vec<Janela>,
}

impl Tela {
    pub fn nova(largura: usize, altura: usize, cor: Cor) -> Self {
        Self {
            largura,
            altura,
            pontos: vec![cor; largura * altura],
            janelas: Vec::new(),
        }
    }

    /// Lê PNG ou JPEG. Num PNG do motor vêm junto os dados das câmeras.
    pub fn ler(arquivo: &Path) -> Result<Self, String> {
        let erro = |e: String| format!("{}: {e}", arquivo.display());
        let dados = fs::read(arquivo).map_err(|e| erro(e.to_string()))?;
        let img = image::load_from_memory(&dados)
            .map_err(|e| erro(format!("não abri a imagem: {e}")))?
            .into_rgb8();
        Ok(Self {
            largura: img.width() as usize,
            altura: img.height() as usize,
            pontos: img.into_raw().as_chunks::<3>().0.to_vec(),
            janelas: janelas(arquivo).unwrap_or_default(),
        })
    }

    pub fn gravar(&self, arquivo: &Path) -> Result<(), String> {
        let texto = serde_json::to_string(&self.janelas).map_err(|e| e.to_string())?;
        gravar_png(
            arquivo,
            [self.largura, self.altura],
            png::ColorType::Rgb,
            png::BitDepth::Eight,
            self.pontos.as_flattened(),
            (!self.janelas.is_empty()).then_some(&texto),
        )
    }

    /// Ponto da câmera em que cai o ponto da imagem, com a janela dele.
    pub fn janela_em(&self, x: f64, y: f64) -> Option<(&Janela, f64, f64)> {
        self.janelas.iter().find_map(|j| {
            let (dx, dy) = (x - j.x, y - j.y);
            let dentro = (0.0..j.largura).contains(&dx) && (0.0..j.altura).contains(&dy);
            dentro.then(|| (j, j.dentro[0] + dx / j.escala, j.dentro[1] + dy / j.escala))
        })
    }

    pub fn por(&mut self, x: i64, y: i64, cor: Cor) {
        if (0..self.largura as i64).contains(&x) && (0..self.altura as i64).contains(&y) {
            self.pontos[y as usize * self.largura + x as usize] = cor;
        }
    }

    pub fn retangulo(&mut self, x: i64, y: i64, largura: i64, altura: i64, cor: Cor) {
        for j in y..y + altura {
            for i in x..x + largura {
                self.por(i, j, cor);
            }
        }
    }

    /// Escreve com letras de 8 pontos vezes `tamanho`.
    pub fn texto(&mut self, x: i64, y: i64, tamanho: i64, texto: &str, cor: Cor) {
        for (n, c) in texto.chars().enumerate() {
            let letra = BASIC_FONTS
                .get(c)
                .or_else(|| LATIN_FONTS.get(c))
                .or_else(|| BASIC_FONTS.get('?'))
                .unwrap_or_default();
            for (j, linha) in letra.iter().enumerate() {
                for i in (0..8).filter(|i| linha >> i & 1 == 1) {
                    let px = x + (n as i64 * 8 + i) * tamanho;
                    self.retangulo(px, y + j as i64 * tamanho, tamanho, tamanho, cor);
                }
            }
        }
    }

    pub fn largura_do_texto(texto: &str, tamanho: i64) -> i64 {
        texto.chars().count() as i64 * 8 * tamanho
    }

    /// Põe outra imagem com o canto em (`x`, `y`).
    pub fn colar(&mut self, outra: &Self, x: usize, y: usize) {
        for j in 0..outra.altura.min(self.altura.saturating_sub(y)) {
            let n = outra.largura.min(self.largura.saturating_sub(x));
            let de = j * outra.largura;
            let para = (y + j) * self.largura + x;
            self.pontos[para..para + n].copy_from_slice(&outra.pontos[de..de + n]);
        }
        self.janelas
            .extend(outra.janelas.iter().cloned().map(|j| Janela {
                x: j.x + x as f64,
                y: j.y + y as f64,
                ..j
            }));
    }

    /// Fica só com um pedaço da imagem.
    #[must_use]
    pub fn recortar(&self, x: usize, y: usize, largura: usize, altura: usize) -> Self {
        let largura = largura.min(self.largura.saturating_sub(x));
        let altura = altura.min(self.altura.saturating_sub(y));
        let pontos = (y..y + altura)
            .flat_map(|j| &self.pontos[j * self.largura + x..][..largura])
            .copied()
            .collect();
        let (fx, fy) = (x as f64, y as f64);
        let janelas = self
            .janelas
            .iter()
            .filter_map(|j| {
                let (x0, y0) = (j.x.max(fx), j.y.max(fy));
                let x1 = (j.x + j.largura).min(fx + largura as f64);
                let y1 = (j.y + j.altura).min(fy + altura as f64);
                (x1 > x0 && y1 > y0).then(|| Janela {
                    x: x0 - fx,
                    y: y0 - fy,
                    largura: x1 - x0,
                    altura: y1 - y0,
                    dentro: [
                        j.dentro[0] + (x0 - j.x) / j.escala,
                        j.dentro[1] + (y0 - j.y) / j.escala,
                    ],
                    ..j.clone()
                })
            })
            .collect();
        Self {
            largura,
            altura,
            pontos,
            janelas,
        }
    }

    /// Muda o tamanho: menor faz média, maior repete os pontos com meio-termo.
    #[must_use]
    pub fn redimensionar(&self, largura: usize, altura: usize) -> Self {
        let (largura, altura) = (largura.max(1), altura.max(1));
        let (ex, ey) = (
            self.largura as f64 / largura as f64,
            self.altura as f64 / altura as f64,
        );
        // Peso de cada ponto antigo na linha ou coluna nova.
        let pesos = |i: usize, e: f64, n: usize| -> Vec<(usize, f64)> {
            let raio = e.max(1.0);
            let meio = (i as f64 + 0.5) * e - 0.5;
            let de = (meio - raio).ceil().max(0.0) as usize;
            let ate = ((meio + raio).floor().max(0.0) as usize).min(n - 1);
            let l: Vec<_> = (de.min(n - 1)..=ate)
                .map(|k| (k, (1.0 - (k as f64 - meio).abs() / raio).max(1e-9)))
                .collect();
            let s: f64 = l.iter().map(|p| p.1).sum();
            l.into_iter().map(|(k, p)| (k, p / s)).collect()
        };
        let colunas: Vec<_> = (0..largura).map(|i| pesos(i, ex, self.largura)).collect();
        let mut pontos = vec![[0; 3]; largura * altura];
        pontos
            .par_chunks_mut(largura)
            .enumerate()
            .for_each(|(j, linha)| {
                let linhas = pesos(j, ey, self.altura);
                for (p, coluna) in linha.iter_mut().zip(&colunas) {
                    let mut s = [0.0; 3];
                    for &(y, py) in &linhas {
                        for &(x, px) in coluna {
                            let q = self.pontos[y * self.largura + x];
                            (0..3).for_each(|c| s[c] += f64::from(q[c]) * px * py);
                        }
                    }
                    *p = s.map(|c| c.round() as u8);
                }
            });
        // Com escalas diferentes em X e Y o `ponto` sairia torto.
        let igual = (ex - ey).abs() < 0.01 * ex;
        let janelas = self.janelas.iter().filter(|_| igual).map(|j| Janela {
            x: j.x / ex,
            y: j.y / ey,
            largura: j.largura / ex,
            altura: j.altura / ey,
            escala: j.escala / ex,
            ..j.clone()
        });
        Self {
            largura,
            altura,
            pontos,
            janelas: janelas.collect(),
        }
    }
}

/// Junta imagens numa só, em linhas de `colunas`. Cada quadro tem o tamanho da
/// maior imagem.
pub fn montar(imagens: &[Tela], colunas: usize) -> Result<Tela, String> {
    const VAO: usize = 6;
    if imagens.is_empty() || colunas == 0 {
        return Err("nada para montar".into());
    }
    let colunas = colunas.min(imagens.len());
    // Cada coluna e cada linha têm só o tamanho da maior imagem delas.
    let mut l = vec![0; colunas];
    let mut a = vec![0; imagens.len().div_ceil(colunas)];
    for (n, i) in imagens.iter().enumerate() {
        l[n % colunas] = i.largura.max(l[n % colunas]);
        a[n / colunas] = i.altura.max(a[n / colunas]);
    }
    let ate = |v: &[usize]| v.iter().map(|t| t + VAO).sum::<usize>();
    let mut t = Tela::nova(ate(&l) - VAO, ate(&a) - VAO, [255; 3]);
    for (n, i) in imagens.iter().enumerate() {
        t.colar(i, ate(&l[..n % colunas]), ate(&a[..n / colunas]));
    }
    Ok(t)
}

pub(crate) fn gravar_png(
    arquivo: &Path,
    [largura, altura]: [usize; 2],
    tipo: png::ColorType,
    bits: png::BitDepth,
    dados: &[u8],
    texto: Option<&str>,
) -> Result<(), String> {
    let erro = |e: String| format!("{}: {e}", arquivo.display());
    if let Some(pasta) = arquivo.parent() {
        fs::create_dir_all(pasta).map_err(|e| erro(e.to_string()))?;
    }
    let f = File::create(arquivo).map_err(|e| erro(e.to_string()))?;
    let mut p = png::Encoder::new(BufWriter::new(f), largura as u32, altura as u32);
    p.set_color(tipo);
    p.set_depth(bits);
    let gravar = || -> Result<(), png::EncodingError> {
        if let Some(t) = texto {
            p.add_itxt_chunk(CHAVE.into(), t.into())?;
        }
        let mut w = p.write_header()?;
        w.write_image_data(dados)?;
        w.finish()
    };
    gravar().map_err(|e| erro(e.to_string()))
}

fn janelas(arquivo: &Path) -> Option<Vec<Janela>> {
    let mut leitor = png::Decoder::new(BufReader::new(File::open(arquivo).ok()?))
        .read_info()
        .ok()?;
    leitor.finish().ok();
    let texto = leitor
        .info()
        .utf8_text
        .iter()
        .find(|t| t.keyword == CHAVE)?
        .get_text()
        .ok()?;
    serde_json::from_str(&texto).ok()
}
