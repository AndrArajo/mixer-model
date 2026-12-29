//! A primeira camada antes de imprimir: onde ela encosta na mesa e quanto dos furos e
//! rebaixos dela continua aberto depois do brim.

use crate::{Malha, perfil::Perfil};
use glam::DVec3;
use serde::{Deserialize, Serialize};

/// Mais pontos do que isto num lado do desenho só gasta tempo.
const MAIOR_LADO: f64 = 2000.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Primeira {
    /// Área de plástico.
    pub cheia_mm2: f64,
    /// Área de furo e de rebaixo cercada de plástico.
    pub rebaixo_mm2: f64,
    /// Quanto desse rebaixo o brim deixa aberto. Sem rebaixo, 100.
    pub aberto_pct: f64,
}

/// O que há em cada ponto do desenho.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ponto {
    Fora,
    Cheio,
    Aberto,
    /// Rebaixo que o brim tapa.
    Tapado,
    /// Brim em volta da peça.
    Brim,
}

pub struct Desenho {
    pub largura: usize,
    pub altura: usize,
    /// Lado de cada ponto, em mm.
    pub lado_mm: f64,
    /// Por linhas, com Y crescendo.
    pub pontos: Vec<Ponto>,
}

/// Distância ao quadrado, em pontos, até o ponto marcado mais perto na mesma linha ou
/// coluna, somada ao que já havia: feita nas duas direções, dá a distância exata.
fn aproximar(f: &[f64], sai: &mut [f64], v: &mut Vec<usize>, z: &mut Vec<f64>) {
    v.clear();
    z.clear();
    for q in 0..f.len() {
        if f[q].is_infinite() {
            continue;
        }
        loop {
            let Some(&p) = v.last() else {
                z.push(f64::NEG_INFINITY);
                break;
            };
            let s = (f[q] + (q * q) as f64 - f[p] - (p * p) as f64) / (2.0 * (q - p) as f64);
            if s <= z[v.len() - 1] {
                v.pop();
                z.pop();
            } else {
                z.push(s);
                break;
            }
        }
        v.push(q);
    }
    let mut k = 0;
    for (q, s) in sai.iter_mut().enumerate() {
        if v.is_empty() {
            *s = f64::INFINITY;
            continue;
        }
        while k + 1 < v.len() && z[k + 1] < q as f64 {
            k += 1;
        }
        let d = q as f64 - v[k] as f64;
        *s = d * d + f[v[k]];
    }
}

/// De cada ponto até o mais perto em que `cheio` vale, em pontos.
pub(crate) fn distancias(cheio: &[bool], largura: usize, altura: usize) -> Vec<f64> {
    let marca = |c: &bool| if *c { 0.0 } else { f64::INFINITY };
    let mut d: Vec<f64> = cheio.iter().map(marca).collect();
    let (mut v, mut z) = (Vec::new(), Vec::new());
    let (mut de, mut para) = (vec![0.0; altura], vec![0.0; altura]);
    for x in 0..largura {
        (0..altura).for_each(|y| de[y] = d[y * largura + x]);
        aproximar(&de, &mut para, &mut v, &mut z);
        (0..altura).for_each(|y| d[y * largura + x] = para[y]);
    }
    let mut linha = vec![0.0; largura];
    for l in d.chunks_mut(largura) {
        linha.copy_from_slice(l);
        aproximar(&linha, l, &mut v, &mut z);
    }
    d.into_iter().map(f64::sqrt).collect()
}

/// `m` já está deitada, com o ponto mais baixo em Z = 0.
pub fn desenhar(m: &Malha, perfil: &Perfil) -> Option<Desenho> {
    let z = m.medir().minimo[2] + perfil.primeira_camada.altura_mm / 2.0;
    let mut riscos: Vec<[[f64; 2]; 2]> = Vec::new();
    for f in 0..m.triangulos.len() {
        let c = m.cantos(f).map(DVec3::from);
        let acima = c.map(|p| p.z >= z);
        let Some(k) =
            (0..3).find(|&k| acima[k] != acima[(k + 1) % 3] && acima[k] != acima[(k + 2) % 3])
        else {
            continue;
        };
        let em = |a: DVec3, b: DVec3| {
            let q = a + (b - a) * ((z - a.z) / (b.z - a.z));
            [q.x, q.y]
        };
        let (a, b) = (em(c[k], c[(k + 1) % 3]), em(c[k], c[(k + 2) % 3]));
        riscos.push(if acima[k] { [a, b] } else { [b, a] });
    }
    let pontos = || riscos.iter().flatten();
    let limite = |i: usize| {
        let l = pontos().map(|p| p[i]);
        l.fold((f64::INFINITY, f64::NEG_INFINITY), |s, x| {
            (s.0.min(x), s.1.max(x))
        })
    };
    let ((x0, x1), (y0, y1)) = (limite(0), limite(1));
    if !(x0 < x1 && y0 < y1) {
        return None;
    }
    let maior = (x1 - x0).max(y1 - y0);
    let brim = perfil.brim.distancia_mm + perfil.brim.largura_mm;
    let lado = (perfil.primeira_camada.linha_mm / 8.0).max((maior + 2.0 * brim) / MAIOR_LADO);
    let borda = brim + perfil.compensacao.contorno_mm.max(0.0) + 2.0 * lado;
    let tamanho = |a: f64, b: f64| ((b - a + 2.0 * borda) / lado).ceil() as usize + 1;
    let (largura, altura) = (tamanho(x0, x1), tamanho(y0, y1));
    // Em cada linha do desenho, onde se entra e se sai do plástico.
    let mut linhas: Vec<Vec<(f64, i32)>> = vec![Vec::new(); altura];
    for [a, b] in &riscos {
        let (de, ate, sinal) = if a[1] < b[1] { (a, b, 1) } else { (b, a, -1) };
        let linha = |y: f64| (y - y0 + borda) / lado;
        let mut k = linha(de[1]).ceil().max(0.0) as usize;
        while k < altura && (k as f64) < linha(ate[1]) {
            let y = k as f64 * lado + y0 - borda;
            let x = de[0] + (ate[0] - de[0]) * (y - de[1]) / (ate[1] - de[1]);
            linhas[k].push((x, sinal));
            k += 1;
        }
    }
    let mut cheio = vec![false; largura * altura];
    for (l, cruza) in cheio.chunks_mut(largura).zip(&mut linhas) {
        cruza.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut voltas = 0;
        for j in 0..cruza.len().saturating_sub(1) {
            voltas += cruza[j].1;
            if voltas != 0 {
                let ponto = |x: f64| ((x - x0 + borda) / lado).ceil().max(0.0) as usize;
                let fim = ponto(cruza[j + 1].0).min(largura);
                l[ponto(cruza[j].0).min(fim)..fim].fill(true);
            }
        }
    }
    // Vazio que alcança a beira do desenho é fora; o resto é furo ou rebaixo.
    let mut fora = vec![false; cheio.len()];
    let mut fila = vec![0_usize];
    fora[0] = true;
    while let Some(i) = fila.pop() {
        let (x, y) = (i % largura, i / largura);
        let mut ir = |j: usize| {
            if !cheio[j] && !fora[j] {
                fora[j] = true;
                fila.push(j);
            }
        };
        if x > 0 {
            ir(i - 1);
        }
        if x + 1 < largura {
            ir(i + 1);
        }
        if y > 0 {
            ir(i - largura);
        }
        if y + 1 < altura {
            ir(i + largura);
        }
    }
    let longe = distancias(&cheio, largura, altura);
    let b = perfil.brim;
    // O fatiador muda o contorno antes de imprimir: o plástico anda para fora ou para dentro,
    // e o brim começa na beira nova.
    let c = perfil.compensacao;
    let cresce = c.contorno_mm - c.primeira_camada_mm;
    let abre = c.furo_mm + c.primeira_camada_mm;
    let no_brim = |d: f64| d > b.distancia_mm && d <= brim;
    let pontos = (0..cheio.len()).map(|i| {
        let d = longe[i] * lado;
        match (cheio[i], fora[i]) {
            (true, _) => Ponto::Cheio,
            (_, true) if d <= cresce => Ponto::Cheio,
            (_, true) if b.lugar.sai() && no_brim(d - cresce) => Ponto::Brim,
            (_, true) => Ponto::Fora,
            _ if d <= -abre || b.lugar.entra() && no_brim(d + abre) => Ponto::Tapado,
            _ => Ponto::Aberto,
        }
    });
    Some(Desenho {
        largura,
        altura,
        lado_mm: lado,
        pontos: pontos.collect(),
    })
}

impl Primeira {
    pub fn medir(m: &Malha, perfil: &Perfil) -> Self {
        let Some(d) = desenhar(m, perfil) else {
            return Self {
                aberto_pct: 100.0,
                ..Self::default()
            };
        };
        let area = |p: Ponto| {
            let n = d.pontos.iter().filter(|x| **x == p).count();
            n as f64 * d.lado_mm * d.lado_mm
        };
        let (aberto, tapado) = (area(Ponto::Aberto), area(Ponto::Tapado));
        let rebaixo = aberto + tapado;
        Self {
            cheia_mm2: area(Ponto::Cheio),
            rebaixo_mm2: rebaixo,
            aberto_pct: if rebaixo > 0.0 {
                100.0 * aberto / rebaixo
            } else {
                100.0
            },
        }
    }
}
