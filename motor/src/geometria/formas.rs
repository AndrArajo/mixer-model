//! Formas simples de medida conhecida, usadas nos testes. Medidas em mm.
//! Todas saem centradas em X e Y; as que ficam no chão começam em Z = 0.

use crate::Malha;
use std::collections::HashMap;
use std::f64::consts::TAU;

/// Bloco apoiado no chão.
pub fn caixa(largura: f64, fundo: f64, altura: f64) -> Malha {
    let (x, y) = (largura / 2.0, fundo / 2.0);
    let posicoes = (0..8)
        .map(|i| {
            ponto([
                if i & 1 == 0 { -x } else { x },
                if i & 2 == 0 { -y } else { y },
                if i & 4 == 0 { 0.0 } else { altura },
            ])
        })
        .collect();
    let quadros = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];
    Malha {
        posicoes,
        triangulos: quadros.into_iter().flat_map(dividir).collect(),
        ..Malha::default()
    }
}

pub fn cubo(lado: f64) -> Malha {
    caixa(lado, lado, lado)
}

/// Placa quadrada de 40 mm com a espessura pedida.
pub fn chapa_fina(espessura: f64) -> Malha {
    caixa(40.0, 40.0, espessura)
}

/// Esfera de triângulos quase iguais: 20 × 4^`divisoes` triângulos.
pub fn esfera(centro: [f64; 3], raio: f64, divisoes: u32) -> Malha {
    let f = (1.0 + 5.0_f64.sqrt()) / 2.0;
    let mut pontos: Vec<[f64; 3]> = Vec::new();
    for a in [-1.0, 1.0] {
        for b in [-f, f] {
            pontos.extend([[a, b, 0.0], [0.0, a, b], [b, 0.0, a]]);
        }
    }
    for p in &mut pontos {
        *p = unitario(*p);
    }
    let mut triangulos = faces_do_icosaedro(&pontos);
    for _ in 0..divisoes {
        let mut meios = HashMap::new();
        let mut meio = |a: u32, b: u32| {
            *meios.entry((a.min(b), a.max(b))).or_insert_with(|| {
                let (p, q) = (pontos[a as usize], pontos[b as usize]);
                pontos.push(unitario([p[0] + q[0], p[1] + q[1], p[2] + q[2]]));
                indice(pontos.len() - 1)
            })
        };
        triangulos = triangulos
            .iter()
            .flat_map(|&[a, b, c]| {
                let (ab, bc, ca) = (meio(a, b), meio(b, c), meio(c, a));
                [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]
            })
            .collect();
    }
    Malha {
        posicoes: pontos
            .iter()
            .map(|p| ponto([0, 1, 2].map(|i| centro[i] + raio * p[i])))
            .collect(),
        triangulos,
        ..Malha::default()
    }
}

/// Cano em pé no chão, aberto por dentro: a malha é fechada e tem um túnel.
pub fn tubo(raio_fora: f64, raio_dentro: f64, altura: f64, lados: u32) -> Malha {
    let mut posicoes = Vec::new();
    for i in 0..lados {
        let (sen, cos) = (TAU * f64::from(i) / f64::from(lados)).sin_cos();
        for (raio, z) in [
            (raio_fora, 0.0),
            (raio_fora, altura),
            (raio_dentro, altura),
            (raio_dentro, 0.0),
        ] {
            posicoes.push(ponto([raio * cos, raio * sen, z]));
        }
    }
    let mut triangulos = Vec::new();
    for i in 0..lados {
        let (a, b) = (4 * i, 4 * ((i + 1) % lados));
        for k in 0..4 {
            let j = (k + 1) % 4;
            triangulos.extend(dividir([a + k, b + k, b + j, a + j]));
        }
    }
    Malha {
        posicoes,
        triangulos,
        ..Malha::default()
    }
}

/// Duas esferas de raio 10 que se atravessam, ainda sem união.
pub fn duas_esferas() -> Malha {
    juntar(&[
        esfera([-6.0, 0.0, 10.0], 10.0, 3),
        esfera([6.0, 0.0, 10.0], 10.0, 3),
    ])
}

/// Esfera com três furos: dois de um triângulo e um maior, em volta de um vértice.
pub fn malha_furada() -> Malha {
    let mut m = esfera([0.0, 0.0, 10.0], 10.0, 3);
    let centro = m.triangulos[0][0];
    let mut n = 0;
    m.triangulos.retain(|t| {
        n += 1;
        !t.contains(&centro) && n != 400 && n != 800
    });
    // O vértice do meio do furo grande fica sem uso: sai da malha.
    let sai = centro as usize;
    m.posicoes.remove(sai);
    for v in m.triangulos.iter_mut().flatten() {
        if *v > centro {
            *v -= 1;
        }
    }
    m
}

/// Cubo de 20 mm com uma bolinha solta ao lado, como sobra de malha gerada.
pub fn casca_solta() -> Malha {
    juntar(&[cubo(20.0), esfera([14.0, 0.0, 10.0], 0.5, 1)])
}

/// Esfera com triângulos de tamanhos muito diferentes, incluindo agulhas.
/// Os pontos novos caem dentro dos triângulos: a forma é a mesma da esfera lisa.
pub fn malha_irregular() -> Malha {
    let mut m = esfera([0.0, 0.0, 10.0], 10.0, 2);
    let mut sorte = 1_u32;
    for _ in 0..600 {
        // Sequência fixa: a malha sai igual em toda execução.
        sorte = sorte.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let t = (sorte >> 8) as usize % m.triangulos.len();
        let [a, b, c] = m.triangulos[t];
        let p = m.cantos(t);
        let peso = [0.9, 0.07, 0.03];
        let novo = indice(m.posicoes.len());
        m.posicoes.push(ponto(
            [0, 1, 2].map(|i| (0..3).map(|k| peso[k] * p[k][i]).sum()),
        ));
        m.triangulos[t] = [a, b, novo];
        m.triangulos.extend([[b, c, novo], [c, a, novo]]);
    }
    m
}

/// Põe várias malhas numa só, sem unir as superfícies.
pub fn juntar(partes: &[Malha]) -> Malha {
    let mut m = Malha::default();
    for p in partes {
        let base = indice(m.posicoes.len());
        m.posicoes.extend(&p.posicoes);
        m.triangulos
            .extend(p.triangulos.iter().map(|t| t.map(|v| v + base)));
    }
    m
}

fn faces_do_icosaedro(p: &[[f64; 3]]) -> Vec<[u32; 3]> {
    let vizinhos = |a: usize, b: usize| {
        let d: f64 = (0..3).map(|i| (p[a][i] - p[b][i]).powi(2)).sum();
        d < 1.2
    };
    let mut faces = Vec::new();
    for a in 0..12 {
        for b in a + 1..12 {
            for c in b + 1..12 {
                if vizinhos(a, b) && vizinhos(b, c) && vizinhos(a, c) {
                    let det = p[a][0] * (p[b][1] * p[c][2] - p[b][2] * p[c][1])
                        - p[a][1] * (p[b][0] * p[c][2] - p[b][2] * p[c][0])
                        + p[a][2] * (p[b][0] * p[c][1] - p[b][1] * p[c][0]);
                    let (b, c) = if det > 0.0 { (b, c) } else { (c, b) };
                    faces.push([indice(a), indice(b), indice(c)]);
                }
            }
        }
    }
    faces
}

fn dividir([a, b, c, d]: [u32; 4]) -> [[u32; 3]; 2] {
    [[a, b, c], [a, c, d]]
}

fn unitario(p: [f64; 3]) -> [f64; 3] {
    let n = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
    p.map(|c| c / n)
}

#[allow(clippy::cast_possible_truncation)]
fn ponto(p: [f64; 3]) -> [f32; 3] {
    p.map(|c| c as f32)
}

fn indice(i: usize) -> u32 {
    u32::try_from(i).expect("malha com mais de 4 bilhões de vértices")
}
