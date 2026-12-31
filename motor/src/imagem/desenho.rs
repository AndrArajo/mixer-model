//! Imagem da figura sem placa de vídeo: cinza, textura, arame, mapa de cor e corte.

use crate::{
    Camera, Cena, Corte, Sombra,
    raster::{MIOLO, NADA, Quadro, inicios, rasterizar},
    sombra::normais_dos_cantos,
    tela::{Cor, Janela, Tela},
    textura::{Textura, abrir_todas, em_srgb},
};
use glam::{DVec3, Vec3};
use rayon::prelude::*;

/// Cada ponto da imagem é a média de 2 × 2.
const MULTIPLO: usize = 2;
const FUNDO: Cor = [246, 247, 249];
const CINZA: Vec3 = Vec3::splat(0.80);
const TRACO: Vec3 = Vec3::new(0.10, 0.11, 0.14);
const COR_DO_MIOLO: Vec3 = Vec3::new(0.93, 0.62, 0.42);
const COR_DO_AVESSO: Vec3 = Vec3::new(0.75, 0.42, 0.55);

#[derive(Clone, Debug, PartialEq)]
pub enum Pintura {
    Cinza,
    /// Cor de verdade, com luz neutra.
    Textura,
    /// Uma cor por vértice, para cada peça.
    Mapa(Vec<Vec<Cor>>),
    /// Uma cor por face, para cada peça: a troca de cor fica nítida.
    Faces(Vec<Vec<Cor>>),
}

/// O que desenhar.
#[derive(Clone, Debug, PartialEq)]
pub struct Pedido {
    pub pintura: Pintura,
    /// Mostra os lados dos triângulos.
    pub arame: bool,
    pub corte: Option<Corte>,
    /// Imagem ao fundo; a figura fica meio transparente por cima.
    pub referencia: Option<Referencia>,
    pub grade: bool,
    /// Sem a sombra que uma parte joga na outra.
    pub sem_sombra: bool,
    pub miolo: Miolo,
}

/// A cor de onde o corte abriu a peça.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Miolo {
    /// Uma só para todas.
    #[default]
    Igual,
    /// A da própria peça, com um traço entre uma e outra.
    DaPeca,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Referencia {
    pub imagem: Tela,
    /// Altura da imagem em mm. Sem isso ela fica da altura da figura.
    pub altura_mm: Option<f64>,
    /// Quanto o meio dela sai do meio da figura, em mm: para a direita e para cima.
    pub desvio: [f64; 2],
}

impl Default for Pedido {
    fn default() -> Self {
        Self {
            pintura: Pintura::Cinza,
            arame: false,
            corte: None,
            referencia: None,
            grade: true,
            sem_sombra: false,
            miolo: Miolo::Igual,
        }
    }
}

/// Prepara a figura uma vez para desenhar várias vistas.
pub struct Desenhista<'a> {
    cena: &'a Cena,
    inicio: Vec<u32>,
    normais: Vec<Vec<[f32; 3]>>,
    /// Só das peças com sombreado ou aresta viva pedidos: a normal de cada canto.
    cantos: Vec<Option<Vec<[DVec3; 3]>>>,
    texturas: Vec<Option<Textura>>,
    /// Vistas de fora em volta da figura toda, para escurecer os cantos fechados.
    ceu: Vec<Luz>,
    corte: Option<Corte>,
}

/// O que uma luz enxerga da figura. A câmera dela é sempre reta, e a conta de onde o ponto cai
/// fica pronta aqui: cada ponto da imagem pergunta a dezenas de luzes.
struct Luz {
    camera: Camera,
    quadro: Quadro,
    centro: DVec3,
    direita: DVec3,
    cima: DVec3,
    frente: DVec3,
    /// Pontos por mm.
    escala: f64,
    /// Meia largura e meia altura.
    meio: [f64; 2],
}

impl Luz {
    fn nova(
        cena: &Cena,
        para_a_luz: DVec3,
        centro: DVec3,
        raio: f64,
        lado: usize,
        corte: Option<&Corte>,
    ) -> Result<Self, String> {
        let mut camera = Camera::nova("luz", -para_a_luz, centro)?;
        (camera.largura, camera.altura) = (lado, lado);
        camera.mm_por_ponto = 2.0 * raio / lado as f64;
        Ok(Self {
            quadro: rasterizar(cena, &camera, corte),
            centro: camera.centro.into(),
            direita: camera.direita.into(),
            cima: camera.cima.into(),
            frente: camera.frente.into(),
            escala: 1.0 / camera.mm_por_ponto,
            meio: [lado as f64 / 2.0; 2],
            camera,
        })
    }

    /// Um pouco acima da superfície, para ela não fazer sombra nela mesma.
    fn acima(&self, p: DVec3, normal: DVec3) -> DVec3 {
        p + normal * (1.5 * self.camera.mm_por_ponto)
    }

    /// De 0 (na sombra) a 1 (iluminado), num ponto já [`Luz::acima`]. A conta é a de
    /// [`Camera::projetar`].
    fn chega(&self, p: DVec3) -> f32 {
        let v = p - self.centro;
        let z = v.dot(self.frente) - self.camera.mm_por_ponto * 0.5;
        let x = v.dot(self.direita) * self.escala + self.meio[0] - 0.5;
        let y = self.meio[1] - v.dot(self.cima) * self.escala - 0.5;
        let (l, a) = (self.quadro.largura, self.quadro.altura);
        let livre = |i: usize| f64::from(u8::from(z <= f64::from(self.quadro.fundo[i])));
        // Quase sempre os quatro vizinhos estão dentro, e cortar a fração já é o `floor`, que
        // sem isso é uma chamada de função.
        let dentro = x >= 0.0 && y >= 0.0 && x < (l - 1) as f64 && y < (a - 1) as f64;
        let (tx, ty, [p, q, r, s]) = if dentro {
            let (x0, y0) = (x as u32, y as u32);
            let i = y0 as usize * l + x0 as usize;
            let quatro = [livre(i), livre(i + 1), livre(i + l), livre(i + l + 1)];
            (x - f64::from(x0), y - f64::from(y0), quatro)
        } else {
            let (x0, y0) = (x.floor(), y.floor());
            let em = |dx: f64, dy: f64| {
                let (x, y) = (x0 + dx, y0 + dy);
                if x < 0.0 || y < 0.0 || x >= l as f64 || y >= a as f64 {
                    return 1.0;
                }
                livre(y as usize * l + x as usize)
            };
            let quatro = [em(0.0, 0.0), em(1.0, 0.0), em(0.0, 1.0), em(1.0, 1.0)];
            (x - x0, y - y0, quatro)
        };
        let cima = p * (1.0 - tx) + q * tx;
        let baixo = r * (1.0 - tx) + s * tx;
        (cima * (1.0 - ty) + baixo * ty) as f32
    }
}

/// Direções espalhadas por igual numa esfera.
fn espalhadas(n: u32) -> impl Iterator<Item = DVec3> {
    (0..n).map(move |i| {
        let z = 1.0 - (2.0 * f64::from(i) + 1.0) / f64::from(n);
        let a = f64::from(i) * 2.399_963_229_728_653;
        let r = (1.0 - z * z).sqrt();
        DVec3::new(r * a.cos(), r * a.sin(), z)
    })
}

/// Sem nada pedido, o desenho faz quina a partir de uns 40 graus.
fn cantos(o: &crate::Objeto) -> Option<Vec<[DVec3; 3]>> {
    let pedido = o.sombra.is_some() || !o.arestas_vivas.is_empty();
    let sombra = o.sombra.unwrap_or(Sombra::Angulo(40.0));
    pedido.then(|| normais_dos_cantos(&o.malha, sombra, &o.arestas_vivas))
}

impl<'a> Desenhista<'a> {
    /// `cena` precisa estar com as peças no lugar ([`Cena::no_lugar`]).
    pub fn novo(cena: &'a Cena, pedido: &Pedido) -> Result<Self, String> {
        let (min, max) = caixa(cena).ok_or("não há nada para desenhar")?;
        let texturas = if pedido.pintura == Pintura::Textura {
            abrir_todas(cena)?
        } else {
            Vec::new()
        };
        let ceu = espalhadas(40)
            .map(|d| {
                let raio = (max - min).length() / 2.0;
                Luz::nova(cena, d, (min + max) / 2.0, raio, 640, pedido.corte.as_ref())
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            cena,
            inicio: inicios(cena),
            normais: cena
                .objetos
                .iter()
                .map(|o| o.malha.normais_dos_vertices())
                .collect(),
            cantos: cena.objetos.iter().map(cantos).collect(),
            texturas,
            ceu,
            corte: pedido.corte,
        })
    }

    /// Peça e triângulo de uma face contada em sequência.
    fn dona(&self, face: u32) -> (usize, usize) {
        let o = self.inicio.partition_point(|&i| i <= face) - 1;
        (o, (face - self.inicio[o]) as usize)
    }

    /// `arquivo` vai junto na imagem, para o `ponto` achar a figura depois.
    pub fn desenhar(
        &self,
        camera: &Camera,
        pedido: &Pedido,
        arquivo: &str,
    ) -> Result<Tela, String> {
        let mut grande = camera.clone();
        grande.largura *= MULTIPLO;
        grande.altura *= MULTIPLO;
        grande.mm_por_ponto /= MULTIPLO as f64;
        let q = rasterizar(self.cena, &grande, self.corte.as_ref());
        let eixo = |v: [f64; 3]| DVec3::from(v);
        let (r, u, f) = (eixo(camera.direita), eixo(camera.cima), eixo(camera.frente));
        let para_a_luz = (u * 0.75 - r * 0.55 - f * 0.65).normalize();
        let meio = camera.mm_por_ponto * camera.largura.max(camera.altura) as f64 * 0.75;
        let luz = Luz::nova(
            self.cena,
            para_a_luz,
            camera.centro.into(),
            meio,
            2048,
            self.corte.as_ref(),
        )?;
        let fundo = self.fundo(&grande, pedido);
        let opaco = if pedido.referencia.is_some() {
            0.62
        } else {
            1.0
        };
        let cores: Vec<Vec3> = (0..q.face.len())
            .into_par_iter()
            .map(|i| {
                let f = q.face[i];
                if f == NADA {
                    return fundo[i];
                }
                let cor = self.ponto(&grande, &q, i, pedido, &luz);
                let cor = cor.lerp(
                    TRACO,
                    contorno(
                        &grande,
                        &q,
                        i,
                        |f| self.normal(f),
                        |f| self.dona(f).0,
                        pedido.miolo,
                    ),
                );
                fundo[i].lerp(cor, opaco)
            })
            .collect();
        let mut t = Tela::nova(camera.largura, camera.altura, FUNDO);
        t.pontos.par_iter_mut().enumerate().for_each(|(i, p)| {
            let (x, y) = (i % camera.largura * MULTIPLO, i / camera.largura * MULTIPLO);
            let mut s = Vec3::ZERO;
            for j in 0..MULTIPLO {
                for k in 0..MULTIPLO {
                    s += cores[(y + j) * grande.largura + x + k];
                }
            }
            *p = (s / (MULTIPLO * MULTIPLO) as f32 * 255.0)
                .round()
                .to_array()
                .map(|c| c.clamp(0.0, 255.0) as u8);
        });
        if pedido.grade {
            numeros(&mut t, camera);
        }
        t.janelas.push(Janela {
            x: 0.0,
            y: 0.0,
            largura: camera.largura as f64,
            altura: camera.altura as f64,
            dentro: [0.0; 2],
            escala: 1.0,
            camera: camera.clone(),
            arquivo: arquivo.into(),
            pecas: Vec::new(),
            corte: self.corte,
        });
        Ok(t)
    }

    fn normal(&self, face: u32) -> DVec3 {
        let (o, f) = self.dona(face);
        let [a, b, c] = self.cena.objetos[o].malha.cantos(f).map(DVec3::from);
        (b - a).cross(c - a).normalize_or_zero()
    }

    fn ponto(&self, camera: &Camera, q: &Quadro, i: usize, pedido: &Pedido, luz: &Luz) -> Vec3 {
        let (x, y) = ((i % q.largura) as f64 + 0.5, (i / q.largura) as f64 + 0.5);
        let p = camera.ponto(x, y, f64::from(q.fundo[i]));
        let olhar = (p - camera.raio(x, y).0).normalize();
        if q.face[i] == MIOLO {
            // Riscado, para não confundir com a superfície.
            let risco = (i % q.largura + i / q.largura) % 16 < 3;
            let cor = match pedido.miolo {
                Miolo::Igual => COR_DO_MIOLO,
                Miolo::DaPeca => self.cor_da_peca(usize::from(q.miolo[i])),
            };
            return cor * if risco { 0.86 } else { 1.0 };
        }
        let (o, f) = self.dona(q.face[i]);
        let m = &self.cena.objetos[o].malha;
        let cantos = m.cantos(f).map(DVec3::from);
        let peso = pesos(p, cantos);
        let plana = (cantos[1] - cantos[0])
            .cross(cantos[2] - cantos[0])
            .normalize_or_zero();
        // Quina de verdade fica com a normal da face; curva fica lisa.
        let mut n: DVec3 = (0..3)
            .map(|k| {
                if let Some(l) = &self.cantos[o] {
                    return l[f][k] * peso[k];
                }
                let v = DVec3::from(self.normais[o][m.triangulos[f][k] as usize].map(f64::from));
                (if v.dot(plana) > 0.77 { v } else { plana }) * peso[k]
            })
            .sum::<DVec3>()
            .normalize_or(plana);
        let avesso = plana.dot(olhar) > 0.0;
        if avesso {
            n = -n;
        }
        let base = match &pedido.pintura {
            _ if avesso => COR_DO_AVESSO,
            Pintura::Cinza => CINZA,
            Pintura::Textura => self.cor(o, f, peso, camera, cantos, plana.dot(olhar)),
            Pintura::Mapa(cores) => (0..3)
                .map(|k| {
                    let c = cores[o][m.triangulos[f][k] as usize];
                    Vec3::from(c.map(|c| f32::from(c) / 255.0)) * peso[k] as f32
                })
                .sum(),
            Pintura::Faces(cores) => Vec3::from(cores[o][f].map(|c| f32::from(c) / 255.0)),
        };
        let mut claro = (0.0, 0.0);
        // As luzes do céu têm todas o mesmo tamanho: o ponto acima da superfície é um só.
        let acima = self.ceu[0].acima(p, n);
        for l in &self.ceu {
            let peso = -(n.dot(l.frente)) as f32;
            if peso > 0.0 {
                claro.0 += peso * l.chega(acima);
                claro.1 += peso;
            }
        }
        let aberto = claro.0 / claro.1.max(1e-6);
        let direta = n.dot(-luz.frente).max(0.0) as f32;
        let direta = if direta > 0.0 && !pedido.sem_sombra {
            direta * luz.chega(luz.acima(p, n))
        } else {
            direta
        };
        let de_frente = (-n.dot(olhar)).max(0.0) as f32;
        let brilho = match pedido.pintura {
            Pintura::Cinza => 0.10 + 0.50 * aberto + 0.52 * direta + 0.10 * de_frente,
            // Aqui a cor é o que importa: a luz só ajuda a ler a forma.
            _ => 0.32 + 0.42 * aberto + 0.24 * direta + 0.10 * de_frente,
        };
        let cor = (base * brilho).min(Vec3::ONE);
        if pedido.arame {
            cor.lerp(TRACO, arame(camera, p, cantos, plana.dot(olhar)))
        } else {
            cor
        }
    }

    /// A cor do material da primeira face.
    fn cor_da_peca(&self, o: usize) -> Vec3 {
        let m = self.cena.objetos.get(o).map(|o| o.malha.material.first());
        let m = m.and_then(|m| self.cena.materiais.get(usize::from(*m.unwrap_or(&0))));
        m.map_or(CINZA, |m| {
            Vec3::new(em_srgb(m.cor[0]), em_srgb(m.cor[1]), em_srgb(m.cor[2]))
        })
    }

    fn cor(
        &self,
        o: usize,
        f: usize,
        peso: [f64; 3],
        camera: &Camera,
        cantos: [DVec3; 3],
        inclinacao: f64,
    ) -> Vec3 {
        let m = &self.cena.objetos[o].malha;
        let material = m.material.get(f).copied().unwrap_or(0);
        let material = self.cena.materiais.get(usize::from(material));
        let imagem = material
            .and_then(|m| m.imagem)
            .and_then(|i| self.texturas[i].as_ref());
        if let (Some(t), Some(uv)) = (imagem, m.uv.get(f)) {
            let uv = uv.map(|c| c.map(f64::from));
            let em = [0, 1].map(|i| (0..3).map(|k| uv[k][i] * peso[k]).sum());
            let [l, a] = t.lado().map(|l| l as f64);
            let area_uv = ((uv[1][0] - uv[0][0]) * (uv[2][1] - uv[0][1])
                - (uv[1][1] - uv[0][1]) * (uv[2][0] - uv[0][0]))
                .abs()
                * l
                * a;
            let area = (cantos[1] - cantos[0])
                .cross(cantos[2] - cantos[0])
                .length();
            let na_tela = area * inclinacao.abs().max(0.1) / camera.mm_por_ponto.powi(2);
            return t.cor(em, (area_uv / na_tela.max(1e-12)).sqrt()).into();
        }
        if !m.cor.is_empty() {
            return (0..3)
                .map(|k| {
                    let c = m.cor[m.triangulos[f][k] as usize];
                    Vec3::new(f32::from(c[0]), f32::from(c[1]), f32::from(c[2])) / 255.0
                        * peso[k] as f32
                })
                .sum();
        }
        material.map_or(CINZA, |m| {
            Vec3::new(em_srgb(m.cor[0]), em_srgb(m.cor[1]), em_srgb(m.cor[2]))
        })
    }

    fn fundo(&self, camera: &Camera, pedido: &Pedido) -> Vec<Vec3> {
        let liso = Vec3::from(FUNDO.map(|c| f32::from(c) / 255.0));
        let (l, a) = (camera.largura, camera.altura);
        let mut v = vec![liso; l * a];
        if pedido.grade && camera.distancia.is_none() {
            let linha = Vec3::new(0.86, 0.88, 0.91);
            for (vertical, onde, _) in marcas(camera) {
                let onde = onde.floor() as usize;
                for k in 0..if vertical { a } else { l } {
                    let i = if vertical { k * l + onde } else { onde * l + k };
                    if let Some(p) = v.get_mut(i) {
                        *p = linha;
                    }
                }
            }
        }
        let Some(r) = &pedido.referencia else {
            return v;
        };
        // Altura e meio da figura nesta vista.
        let (mut min, mut max) = (DVec3::INFINITY, DVec3::NEG_INFINITY);
        for p in self.cena.objetos.iter().flat_map(|o| &o.malha.posicoes) {
            if let Some(q) = camera.projetar(DVec3::from(p.map(f64::from))) {
                min = min.min(q);
                max = max.max(q);
            }
        }
        let alta = r
            .altura_mm
            .map_or(max.y - min.y, |mm| mm / camera.mm_por_ponto);
        let escala = r.imagem.altura as f64 / alta.max(1.0);
        let meio = (min + max) / 2.0;
        let cx = meio.x + r.desvio[0] / camera.mm_por_ponto;
        let cy = meio.y - r.desvio[1] / camera.mm_por_ponto;
        let img = r.imagem.redimensionar(
            (r.imagem.largura as f64 / escala).round() as usize,
            alta.round() as usize,
        );
        let (x0, y0) = (cx - img.largura as f64 / 2.0, cy - img.altura as f64 / 2.0);
        v.par_chunks_mut(l).enumerate().for_each(|(y, linha)| {
            for (x, p) in linha.iter_mut().enumerate() {
                let (i, j) = ((x as f64 - x0).floor(), (y as f64 - y0).floor());
                if i >= 0.0 && j >= 0.0 && i < img.largura as f64 && j < img.altura as f64 {
                    let c = img.pontos[j as usize * img.largura + i as usize];
                    *p = Vec3::from(c.map(|c| f32::from(c) / 255.0));
                }
            }
        });
        v
    }
}

/// Canto mínimo e máximo de todas as peças.
pub fn caixa(cena: &Cena) -> Option<(DVec3, DVec3)> {
    let mut c = (DVec3::INFINITY, DVec3::NEG_INFINITY);
    for p in cena.objetos.iter().flat_map(|o| &o.malha.posicoes) {
        let p = DVec3::from(p.map(f64::from));
        c = (c.0.min(p), c.1.max(p));
    }
    c.0.is_finite().then_some(c)
}

/// Pesos dos três cantos no ponto `p` do triângulo.
pub(crate) fn pesos(p: DVec3, [a, b, c]: [DVec3; 3]) -> [f64; 3] {
    let n = (b - a).cross(c - a);
    let area = n.length_squared();
    if area == 0.0 {
        return [1.0 / 3.0; 3];
    }
    let u = (c - b).cross(p - b).dot(n) / area;
    let v = (a - c).cross(p - c).dot(n) / area;
    // O ponto vem da profundidade em f32 e pode cair um fio para fora.
    let l = [u, v, 1.0 - u - v].map(|x| x.clamp(0.0, 1.0));
    let s: f64 = l.iter().sum();
    l.map(|x| x / s)
}

/// Força do traço no lado do triângulo. Malha miúda demais para ver fica fraca.
fn arame(camera: &Camera, p: DVec3, t: [DVec3; 3], inclinacao: f64) -> f32 {
    let mm = camera.mm_por_ponto;
    let perto = (0..3)
        .map(|k| {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let l = (b - a).length().max(1e-12);
            (b - a).cross(p - a).length() / l
        })
        .fold(f64::INFINITY, f64::min);
    let area = (t[1] - t[0]).cross(t[2] - t[0]).length() * inclinacao.abs();
    let lado = area.sqrt() / mm;
    let traco = (1.6 - perto / mm).clamp(0.0, 1.0);
    (traco * (lado / 12.0).clamp(0.0, 1.0) * 0.8) as f32
}

/// Força do contorno no ponto: borda da figura, salto de profundidade e quina.
fn contorno(
    camera: &Camera,
    q: &Quadro,
    i: usize,
    normal: impl Fn(u32) -> DVec3,
    peca: impl Fn(u32) -> usize,
    miolo: Miolo,
) -> f32 {
    let (x, y) = (i % q.largura, i / q.largura);
    let (f, z) = (q.face[i], f64::from(q.fundo[i]));
    let mm = camera.mm_por_ponto;
    let n = if f == MIOLO { DVec3::ZERO } else { normal(f) };
    let olhar = DVec3::from(camera.frente);
    let de_lado = n.dot(olhar).abs().max(0.05);
    let mut forca: f32 = 0.0;
    for (dx, dy, eixo) in [
        (1, 0, camera.direita),
        (-1, 0, camera.direita),
        (0, 1, camera.cima),
        (0, -1, camera.cima),
    ] {
        let (a, b) = (x as i64 + dx, y as i64 + dy);
        if a < 0 || b < 0 || a >= q.largura as i64 || b >= q.altura as i64 {
            continue;
        }
        let j = b as usize * q.largura + a as usize;
        let g = q.face[j];
        if g == f {
            // Dois miolos encostados: o traço separa uma peça da outra.
            if miolo == Miolo::DaPeca && f == MIOLO && q.miolo[i] != q.miolo[j] {
                return 0.7;
            }
            continue;
        }
        if g == NADA {
            return 0.85;
        }
        if (g == MIOLO) != (f == MIOLO) {
            return 0.7;
        }
        if g == MIOLO {
            continue;
        }
        // Superfície inclinada já muda de profundidade de um ponto para o outro.
        let normal_do_vizinho = normal(g);
        let subida = (n.dot(DVec3::from(eixo)) / de_lado).abs();
        let salto = f64::from(q.fundo[j]) - z;
        if salto > mm * (6.0 + 3.0 * subida) {
            forca = forca.max(0.75);
        } else if peca(f) != peca(g) {
            forca = forca.max(0.45);
        } else if n.dot(normal_do_vizinho) < 0.45 {
            forca = forca.max(0.22);
        }
    }
    forca
}

/// Linhas da grade em mm: se é vertical, onde passa e o número. Só existe nas
/// vistas retas, em que a tela segue dois eixos.
fn marcas(camera: &Camera) -> Vec<(bool, f64, f64)> {
    let eixo = |v: [f64; 3]| {
        (0..3)
            .find(|&i| v[i].abs() > 0.9999)
            .map(|i| (i, v[i].signum()))
    };
    let (Some(h), Some(v)) = (eixo(camera.direita), eixo(camera.cima)) else {
        return Vec::new();
    };
    let mm = camera.mm_por_ponto;
    let vao = camera.largura.min(camera.altura) as f64 * mm / 6.0;
    let base = 10_f64.powf(vao.log10().floor());
    let passo = [1.0, 2.0, 5.0, 10.0]
        .map(|k| k * base)
        .into_iter()
        .find(|p| *p >= vao)
        .unwrap_or(10.0 * base);
    let mut l = Vec::new();
    for (vertical, (i, s), tamanho) in [(true, h, camera.largura), (false, v, camera.altura)] {
        let meio = tamanho as f64 / 2.0;
        let c = camera.centro[i];
        let (de, ate) = (c - meio * mm, c + meio * mm);
        let mut k = (de / passo).ceil();
        while k * passo <= ate {
            let d = (k * passo - c) * s / mm;
            l.push((
                vertical,
                if vertical { meio + d } else { meio - d },
                k * passo,
            ));
            k += 1.0;
        }
    }
    l
}

fn numeros(t: &mut Tela, camera: &Camera) {
    if camera.distancia.is_some() {
        return;
    }
    let cor = [120, 126, 138];
    for (vertical, onde, valor) in marcas(camera) {
        let casas = usize::from(valor.fract() != 0.0);
        let texto = format!("{:.casas$}", valor + 0.0);
        let l = Tela::largura_do_texto(&texto, 1);
        let onde = onde as i64;
        if vertical {
            if onde > 40 && onde + l < t.largura as i64 {
                t.texto(onde + 3, t.altura as i64 - 11, 1, &texto, cor);
            }
        } else if onde > 30 && onde < t.altura as i64 - 20 {
            t.texto(3, onde - 10, 1, &texto, cor);
        }
    }
}
