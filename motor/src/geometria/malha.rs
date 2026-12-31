//! A malha de triângulos de uma peça, e a conferência e as medidas básicas dela.

use rayon::prelude::*;

/// Valor de `Malha::regiao` para o triângulo que não está em região nenhuma.
pub const SEM_REGIAO: u16 = u16::MAX;

/// Triângulos por pedaço de conta. É fixo para a soma sair igual com
/// qualquer número de núcleos.
const PEDACO: usize = 1 << 16;

/// Malha de triângulos. Posição guardada em `f32`; as contas são feitas em `f64`.
///
/// As listas opcionais ficam vazias quando a malha não tem aquele dado.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Malha {
    pub posicoes: Vec<[f32; 3]>,
    pub triangulos: Vec<[u32; 3]>,
    /// Um por canto de triângulo, com V = 0 embaixo. Opcional.
    pub uv: Vec<[[f32; 2]; 3]>,
    /// Um por triângulo: posição em `Cena::materiais`. Opcional; vazio vale 0.
    pub material: Vec<u16>,
    /// Uma por vértice, RGBA em sRGB. Opcional.
    pub cor: Vec<[u8; 4]>,
    /// Uma por vértice, de 0 (livre) a 1 (protegido). Opcional.
    pub mascara: Vec<f32>,
    /// Um por triângulo: posição em `regioes`, ou [`SEM_REGIAO`]. Opcional.
    pub regiao: Vec<u16>,
    pub regioes: Vec<String>,
}

/// Medidas básicas, em mm, mm² e mm³.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Medidas {
    pub minimo: [f64; 3],
    pub maximo: [f64; 3],
    pub area: f64,
    /// Só faz sentido em malha fechada.
    pub volume: f64,
}

impl Malha {
    /// Os três cantos do triângulo `t`.
    ///
    /// # Panics
    /// Se `t` ou algum índice do triângulo não existir.
    pub fn cantos(&self, t: usize) -> [[f64; 3]; 3] {
        // É a conta mais chamada do motor: escrita assim, ela não vira chamada de função.
        let [a, b, c] = self.triangulos[t];
        let p = |v: u32| {
            let [x, y, z] = self.posicoes[v as usize];
            [f64::from(x), f64::from(y), f64::from(z)]
        };
        [p(a), p(b), p(c)]
    }

    /// Diz o primeiro defeito que impede a malha de ser usada, se houver.
    pub fn verificar(&self) -> Result<(), String> {
        let (nv, nt) = (self.posicoes.len(), self.triangulos.len());
        if u32::try_from(nv).is_err() || u32::try_from(nt).is_err() {
            return Err("malha com mais de 4 bilhões de vértices ou triângulos".into());
        }
        for (nome, tem, certo) in [
            ("UV", self.uv.len(), nt),
            ("material", self.material.len(), nt),
            ("região", self.regiao.len(), nt),
            ("cor", self.cor.len(), nv),
            ("máscara", self.mascara.len(), nv),
        ] {
            if tem != 0 && tem != certo {
                return Err(format!(
                    "lista de {nome} com {tem} itens, devia ter {certo}"
                ));
            }
        }
        if let Some(v) = achar(&self.posicoes, |p| p.iter().any(|c| !c.is_finite())) {
            return Err(format!("vértice {v} tem posição inválida"));
        }
        if let Some(t) = achar(&self.triangulos, |t| t.iter().any(|&v| v as usize >= nv)) {
            return Err(format!("triângulo {t} usa vértice que não existe"));
        }
        if let Some(t) = achar(&self.uv, |t| {
            t.as_flattened().iter().any(|c| !c.is_finite())
        }) {
            return Err(format!("triângulo {t} tem UV inválido"));
        }
        if let Some(v) = achar(&self.mascara, |m| !(0.0..=1.0).contains(m)) {
            return Err(format!("vértice {v} tem máscara fora de 0 a 1"));
        }
        let n = self.regioes.len();
        match achar(&self.regiao, |&r| r != SEM_REGIAO && usize::from(r) >= n) {
            Some(t) => Err(format!("triângulo {t} usa região que não existe")),
            None => Ok(()),
        }
    }

    /// Caixa, área e volume. Malha sem vértices devolve tudo zero.
    pub fn medir(&self) -> Medidas {
        if self.posicoes.is_empty() {
            return Medidas {
                minimo: [0.0; 3],
                maximo: [0.0; 3],
                area: 0.0,
                volume: 0.0,
            };
        }
        let (mut minimo, mut maximo) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for p in &self.posicoes {
            for (i, &c) in p.iter().enumerate() {
                minimo[i] = minimo[i].min(f64::from(c));
                maximo[i] = maximo[i].max(f64::from(c));
            }
        }
        let somas: Vec<(f64, f64)> = self
            .triangulos
            .par_chunks(PEDACO)
            .map(|pedaco| {
                let (mut area, mut volume) = (0.0, 0.0);
                for t in pedaco {
                    let [a, b, c] = t.map(|v| self.posicoes[v as usize].map(f64::from));
                    area += tamanho(vetorial(menos(b, a), menos(c, a)));
                    volume += escalar(a, vetorial(b, c));
                }
                (area, volume)
            })
            .collect();
        let (area, volume) = somas.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0, s.1 + p.1));
        // Dividir só no fim perde menos casas.
        Medidas {
            minimo,
            maximo,
            area: area / 2.0,
            volume: volume / 6.0,
        }
    }

    /// Normal de cada triângulo, com tamanho 1. Triângulo sem área fica com zero.
    pub fn normais_das_faces(&self) -> Vec<[f32; 3]> {
        (0..self.triangulos.len())
            .into_par_iter()
            .map(|t| {
                let [a, b, c] = self.cantos(t);
                em_f32(unitario(vetorial(menos(b, a), menos(c, a))))
            })
            .collect()
    }

    /// Normal de cada vértice, com tamanho 1: média das faces em volta, pesada
    /// pelo ângulo de cada uma. Assim o corte dos triângulos não muda o resultado.
    pub fn normais_dos_vertices(&self) -> Vec<[f32; 3]> {
        let partes: Vec<[[f64; 3]; 3]> = (0..self.triangulos.len())
            .into_par_iter()
            .map(|t| {
                let p = self.cantos(t);
                let n = unitario(vetorial(menos(p[1], p[0]), menos(p[2], p[0])));
                [0, 1, 2].map(|i| {
                    let u = menos(p[(i + 1) % 3], p[i]);
                    let v = menos(p[(i + 2) % 3], p[i]);
                    let angulo = tamanho(vetorial(u, v)).atan2(escalar(u, v));
                    n.map(|c| c * angulo)
                })
            })
            .collect();
        let mut somas = vec![[0.0; 3]; self.posicoes.len()];
        for (t, parte) in self.triangulos.iter().zip(&partes) {
            for (&v, n) in t.iter().zip(parte) {
                for (s, c) in somas[v as usize].iter_mut().zip(n) {
                    *s += c;
                }
            }
        }
        somas.into_iter().map(|s| em_f32(unitario(s))).collect()
    }
}

fn achar<T: Sync>(lista: &[T], ruim: impl Fn(&T) -> bool + Sync + Send) -> Option<usize> {
    lista.par_iter().position_first(ruim)
}

fn menos(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn escalar(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn vetorial(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn tamanho(a: [f64; 3]) -> f64 {
    escalar(a, a).sqrt()
}

fn unitario(a: [f64; 3]) -> [f64; 3] {
    let n = tamanho(a);
    if n > 0.0 { a.map(|c| c / n) } else { [0.0; 3] }
}

#[allow(clippy::cast_possible_truncation)]
fn em_f32(a: [f64; 3]) -> [f32; 3] {
    a.map(|c| c as f32)
}
