//! Os cortadores que dividem a figura em peças: cada ponto do espaço fica com a área que
//! está mais perto dele, e a fronteira vira um sólido fechado.

use crate::{
    Arvore, Malha,
    arquivos::npz::{Tabela, da_malha, gravar},
    obra::Obra,
};
use glam::DVec3;
use rayon::prelude::*;
use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
};

/// Lado de um bloco, em cubinhos. Blocos longe da fronteira nem são olhados por dentro.
const BLOCO: i32 = 8;
/// Mais cubinhos perto da fronteira do que isto não cabem na memória.
const CUBINHOS_MAX: usize = 12_000_000;

/// O sólido onde `f` é positiva, dentro da caixa. `f` não pode mudar mais do que 1 mm por
/// mm andado: é assim que se sabe que blocos pular.
pub fn solido(
    f: &(dyn Fn(DVec3) -> f64 + Sync),
    [min, max]: [DVec3; 2],
    passo: f64,
) -> Result<Malha, String> {
    // A caixa também corta, e por isso o sólido sai sempre fechado.
    let g = |p: DVec3| f(p).min((p - min).min(max - p).min_element());
    let folga = passo * 1.5;
    // Fora de número redondo: a fronteira não passa em cima dos cantos da grade.
    let o = min - DVec3::splat(folga) + DVec3::new(0.013, 0.017, 0.011) * passo;
    let n = ((max - min + DVec3::splat(folga * 2.0)) / passo).ceil();
    let blocos = (n / f64::from(BLOCO)).ceil().as_ivec3();
    let lugar = |c: [i32; 3]| o + DVec3::new(c[0].into(), c[1].into(), c[2].into()) * passo;
    let meio_bloco = f64::from(BLOCO) * passo / 2.0;
    let alcance = meio_bloco * 3.0_f64.sqrt() + passo;
    let lista: Vec<[i32; 3]> = (0..blocos.z)
        .flat_map(|z| (0..blocos.y).flat_map(move |y| (0..blocos.x).map(move |x| [x, y, z])))
        .collect();
    let perto: Vec<[i32; 3]> = lista
        .into_par_iter()
        .filter(|b| g(lugar(b.map(|c| c * BLOCO)) + DVec3::splat(meio_bloco)).abs() <= alcance)
        .collect();
    if perto.len() * (BLOCO * BLOCO * BLOCO) as usize > CUBINHOS_MAX {
        return Err(format!(
            "a fronteira é grande demais para {passo} mm: use um passo maior"
        ));
    }
    // Seis tetraedros em volta da diagonal de cada cubinho: cubinhos vizinhos cortam a face
    // comum do mesmo jeito, e a malha fecha.
    const TETRAS: [[usize; 4]; 6] = [
        [0, 1, 3, 7],
        [0, 3, 2, 7],
        [0, 2, 6, 7],
        [0, 6, 4, 7],
        [0, 4, 5, 7],
        [0, 5, 1, 7],
    ];
    type Aresta = [[i32; 3]; 2];
    // Um canto da fronteira: a aresta em que ele fica e o valor em cada ponta dela.
    type Canto = (Aresta, [f64; 2]);
    let pedacos: Vec<Vec<[Canto; 3]>> = perto
        .par_iter()
        .map(|b| {
            let lado = BLOCO + 1;
            let em = |c: [i32; 3]| (c[0] + lado * (c[1] + lado * c[2])) as usize;
            let base = b.map(|c| c * BLOCO);
            let mut valor = Vec::with_capacity((lado * lado * lado) as usize);
            for z in 0..lado {
                for y in 0..lado {
                    for x in 0..lado {
                        let v = g(lugar([base[0] + x, base[1] + y, base[2] + z]));
                        valor.push(if v == 0.0 { -1e-12 } else { v });
                    }
                }
            }
            let mut saida = Vec::new();
            for z in 0..BLOCO {
                for y in 0..BLOCO {
                    for x in 0..BLOCO {
                        let canto = |k: usize| {
                            let k = k as i32;
                            [x + (k & 1), y + (k >> 1 & 1), z + (k >> 2 & 1)]
                        };
                        for t in TETRAS {
                            let c = t.map(canto);
                            let v = c.map(|c| valor[em(c)]);
                            let l = |i: usize, j: usize| -> Canto {
                                let (i, j) = if c[i] < c[j] { (i, j) } else { (j, i) };
                                let na_grade = |k: usize| [0, 1, 2].map(|e| base[e] + c[k][e]);
                                ([na_grade(i), na_grade(j)], [v[i], v[j]])
                            };
                            let dentro: Vec<usize> = (0..4).filter(|&k| v[k] > 0.0).collect();
                            let fora: Vec<usize> = (0..4).filter(|&k| v[k] <= 0.0).collect();
                            let mut por = |x: [(usize, usize); 3]| {
                                // O triângulo olha de dentro para fora.
                                let p = x.map(|(i, j)| {
                                    let (a, b) = (lugar(c[i]), lugar(c[j]));
                                    a + (b - a) * (v[i] / (v[i] - v[j]))
                                });
                                let meio = |l: &[usize]| {
                                    l.iter().map(|&k| lugar(c[k])).sum::<DVec3>() / l.len() as f64
                                };
                                let n = (p[1] - p[0]).cross(p[2] - p[0]);
                                let certo = n.dot(meio(&fora) - meio(&dentro)) >= 0.0;
                                let y = x.map(|(i, j)| l(i, j));
                                saida.push(if certo { y } else { [y[0], y[2], y[1]] });
                            };
                            match (&dentro[..], &fora[..]) {
                                (&[a], &[b, c, d]) | (&[b, c, d], &[a]) => {
                                    let par = |x: usize| if v[a] > 0.0 { (a, x) } else { (x, a) };
                                    por([par(b), par(c), par(d)]);
                                }
                                (&[a, b], &[c, d]) => {
                                    por([(a, c), (a, d), (b, d)]);
                                    por([(a, c), (b, d), (b, c)]);
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
            saida
        })
        .collect();
    let mut numero: HashMap<Aresta, u32> = HashMap::new();
    let mut m = Malha::default();
    for t in pedacos.into_iter().flatten() {
        let t = t.map(|(e, v)| {
            *numero.entry(e).or_insert_with(|| {
                let (a, b) = (lugar(e[0]), lugar(e[1]));
                let p = a + (b - a) * (v[0] / (v[0] - v[1])).clamp(0.02, 0.98);
                m.posicoes.push(crate::obra::em_f32(p));
                m.posicoes.len() as u32 - 1
            })
        });
        m.triangulos.push(t);
    }
    if m.triangulos.is_empty() {
        return Err("a área não tem espaço nenhum perto dela: ela está vazia?".into());
    }
    Ok(m)
}

/// A área sem a tira de `passo` mm que encosta na outra. As duas dividem essa beira, e o
/// ponto do espaço que a tivesse como o lugar mais perto ficaria sem dono.
fn sem_a_beira(area: &Malha, outra: &Malha, passo: f64) -> Malha {
    let outra = Arvore::nova(outra);
    let perto = |p: DVec3, raio: f64| outra.mais_perto(p, raio).is_some();
    let uma = |f: usize| {
        let mut ficam = Vec::new();
        let mut fila = vec![area.cantos(f).map(DVec3::from)];
        while let Some(c) = fila.pop() {
            let meio = (c[0] + c[1] + c[2]) / 3.0;
            let raio = c.iter().map(|p| p.distance(meio)).fold(0.0, f64::max);
            if !perto(meio, passo + raio) {
                ficam.push(c);
            } else if raio * 2.0 > passo {
                let m = [0, 1, 2].map(|k| c[k].midpoint(c[(k + 1) % 3]));
                fila.extend([
                    [c[0], m[0], m[2]],
                    [m[0], c[1], m[1]],
                    [m[2], m[1], c[2]],
                    m,
                ]);
            } else if !perto(meio, passo) {
                ficam.push(c);
            }
        }
        ficam
    };
    let l: Vec<[DVec3; 3]> = (0..area.triangulos.len())
        .into_par_iter()
        .flat_map_iter(uma)
        .collect();
    if l.is_empty() {
        // Área mais estreita do que a tira: vale inteira.
        return area.clone();
    }
    Malha {
        posicoes: l
            .iter()
            .flatten()
            .map(|p| crate::obra::em_f32(*p))
            .collect(),
        triangulos: (0..l.len() as u32)
            .map(|f| [0, 1, 2].map(|k| f * 3 + k))
            .collect(),
        ..Malha::default()
    }
}

/// Os cortadores de uma figura, com os nomes que `separar_pecas` espera.
#[derive(Clone, Debug, Default)]
pub struct Cortadores {
    pub sem: Vec<(&'static str, Malha)>,
    pub folga: f64,
    pub vertices: usize,
}

/// Faz os cortadores: `base` e `proximos` dizem as faces de cada área, e o resto é o
/// personagem. `folga` é o vão entre a base e o resto, somando os dois lados.
pub fn cortadores(
    m: &Malha,
    base: Option<&[bool]>,
    proximos: Option<&[bool]>,
    folga: f64,
    passo: f64,
) -> Result<Cortadores, String> {
    let so = |vale: &dyn Fn(usize) -> bool| {
        let mut o = Obra::de(m);
        o.mortas = (0..m.triangulos.len()).map(|f| !vale(f)).collect();
        o.compactar();
        o.malha()
    };
    let caixa = m.medir();
    let sobra = DVec3::splat(2.0);
    let caixa = [
        DVec3::from(caixa.minimo) - sobra,
        DVec3::from(caixa.maximo) + sobra,
    ];
    let mut sai = Cortadores {
        folga,
        vertices: m.posicoes.len(),
        sem: vec![],
    };
    let longe = (caixa[1] - caixa[0]).length();
    let mut entre = |nomes: &[(&'static str, f64)], a: &Malha, b: &Malha| -> Result<(), String> {
        if a.triangulos.is_empty() || b.triangulos.is_empty() {
            return Err("uma das áreas está vazia".into());
        }
        let (a, b) = (sem_a_beira(a, b, passo), sem_a_beira(b, a, passo));
        let (a, b) = (Arvore::nova(&a), Arvore::nova(&b));
        let d = |x: &Arvore, p: DVec3| x.mais_perto(p, longe).map_or(longe, |q| q.distancia);
        let lado = |p: DVec3| (d(&b, p) - d(&a, p)) / 2.0;
        let meio = solido(&lado, caixa, passo)?;
        // A folga se mede a partir da fronteira já pronta: onde as duas áreas ficam quase à
        // mesma distância, a diferença entre elas não diz quantos mm há até lá.
        let fronteira = Arvore::nova(&meio);
        for &(nome, desvio) in nomes {
            // O lado sai da própria fronteira, que é pequena: as áreas são a figura inteira.
            let sinal = |p: DVec3| if fronteira.dentro(p) { 1.0 } else { -1.0 };
            let f = |p: DVec3| d(&fronteira, p) * sinal(p) + desvio;
            let m = if desvio == 0.0 {
                meio.clone()
            } else {
                solido(&f, caixa, passo)?
            };
            sai.sem.push((nome, m));
        }
        Ok(())
    };
    let na = |l: Option<&[bool]>, f: usize| l.is_some_and(|l| l[f]);
    if base.is_some() {
        // Meia folga para cada lado da fronteira.
        let nomes = [("A_base", -folga / 2.0), ("A_resto", folga / 2.0)];
        entre(&nomes, &so(&|f| na(base, f)), &so(&|f| !na(base, f)))?;
    }
    if proximos.is_some() {
        let dele = |f: usize| na(proximos, f) && !na(base, f);
        entre(
            &[("P", 0.0)],
            &so(&dele),
            &so(&|f| !na(proximos, f) && !na(base, f)),
        )?;
    }
    if sai.sem.is_empty() {
        return Err("diga a área da base ou a dos efeitos próximos".into());
    }
    Ok(sai)
}

impl Cortadores {
    pub fn gravar(&self, arquivo: &Path) -> Result<(), String> {
        let mut t = BTreeMap::new();
        let um = |x: f64| Tabela {
            forma: vec![1],
            numeros: vec![x],
        };
        t.insert("folga".to_owned(), um(self.folga));
        t.insert("nverts".to_owned(), um(self.vertices as f64));
        for (nome, m) in &self.sem {
            t.extend(da_malha(m, &format!("{nome}_v"), &format!("{nome}_f")));
        }
        gravar(arquivo, &t)
    }
}
