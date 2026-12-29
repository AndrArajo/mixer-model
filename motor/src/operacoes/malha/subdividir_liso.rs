//! Subdivisão lisa, de Catmull e Clark: mais triângulos e a forma arredondada.

use crate::operacoes::{
    registro::operacao,
    repetir::{cabe, inteiras},
};
use crate::{
    Cena,
    contrato::{Dado, Operacao},
    obra::{Obra, par},
    onde::Onde,
};
use glam::DVec3;
use schemars::JsonSchema;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SubdividirLiso {
    /// Cada nível multiplica os triângulos: o primeiro por 6, os outros por 4.
    #[serde(default = "um")]
    #[schemars(range(min = 1, max = 5))]
    pub niveis: u32,
}

fn um() -> u32 {
    1
}

/// Uma face de quantos lados for, com o UV de cada canto e o triângulo de onde saiu.
type Face = (Vec<u32>, Vec<[f32; 2]>, u32);

operacao! {
    SubdividirLiso: "subdividir_liso",
    "corta a malha em pedaços menores e arredonda a forma",
    ["subdivisão", "arredondar", "liso", "mais detalhe", "superfície lisa"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 100.0;

    fn folga(&self) -> f64 {
        5.0
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        inteiras(cena, alvo, onde)?;
        for &i in alvo {
            let mut o = Obra::abrir(cena, i);
            cabe(o.t.len().saturating_mul(6 * 4_usize.pow(self.niveis - 1)))?;
            let velhas = o.t.len() as u32;
            let uv = |f: u32| o.uv.get(f as usize).map_or(vec![], |u| u.to_vec());
            let mut faces: Vec<Face> =
                (0..velhas).map(|f| (o.t[f as usize].to_vec(), uv(f), f)).collect();
            for _ in 0..self.niveis {
                faces = catmull(&mut o, &faces);
            }
            for (v, uv, f) in faces {
                for t in [[0, 1, 2], [0, 2, 3]] {
                    let n = o.por(t.map(|k| v[k]), Some(f)) as usize;
                    if let Some(alvo) = o.uv.get_mut(n) {
                        *alvo = t.map(|k| uv[k]);
                    }
                }
            }
            (0..velhas).for_each(|f| o.matar(f));
            o.fechar(cena, i);
        }
        Ok(())
    }
}

/// Um nível da subdivisão de Catmull e Clark: cada face vira um quadro por canto.
fn catmull(o: &mut Obra, faces: &[Face]) -> Vec<Face> {
    let nv = o.p.len();
    let mut meios: BTreeMap<[u32; 2], (Vec<u32>, u32)> = BTreeMap::new();
    let mut centros = Vec::new();
    for (l, ..) in faces {
        let n = l.len() as f64;
        let peso: Vec<(u32, f64)> = l.iter().map(|&v| (v, 1.0 / n)).collect();
        let p = l.iter().map(|&v| o.p[v as usize]).sum::<DVec3>() / n;
        let c = o.novo(p, &peso);
        centros.push(c);
        for k in 0..l.len() {
            meios
                .entry(par(l[k], l[(k + 1) % l.len()]))
                .or_default()
                .0
                .push(c);
        }
    }
    // Cada vértice guarda as somas dos meios das faces e das arestas em volta.
    let mut de_face = vec![(DVec3::ZERO, 0.0); nv];
    let mut de_aresta = vec![(DVec3::ZERO, 0.0); nv];
    let mut de_borda = vec![(DVec3::ZERO, 0.0); nv];
    for ((l, ..), &c) in faces.iter().zip(&centros) {
        for &v in l {
            let s = &mut de_face[v as usize];
            *s = (s.0 + o.p[c as usize], s.1 + 1.0);
        }
    }
    for (&[a, b], m) in &mut meios {
        let meio = o.p[a as usize].midpoint(o.p[b as usize]);
        for v in [a, b] {
            let onde = if m.0.len() == 2 {
                &mut de_aresta
            } else {
                &mut de_borda
            };
            let s = &mut onde[v as usize];
            *s = (s.0 + meio, s.1 + 1.0);
        }
        m.1 = o.entre(a, b, 0.5);
        if let [f, g] = m.0[..] {
            let soma = o.p[f as usize].midpoint(o.p[g as usize]);
            o.p[m.1 as usize] = meio.midpoint(soma);
        }
    }
    for v in 0..nv {
        let p = o.p[v];
        let ((f, n), (r, _), (b, m)) = (de_face[v], de_aresta[v], de_borda[v]);
        if m == 2.0 {
            o.p[v] = (b / 2.0).midpoint(p);
        } else if m == 0.0 && n > 0.0 {
            o.p[v] = (f / n + r / n * 2.0 + p * (n - 3.0)) / n;
        }
    }
    let mut novas = Vec::new();
    for ((l, uv, f), &c) in faces.iter().zip(&centros) {
        let n = l.len();
        let meio = |a: [f32; 2], b: [f32; 2]| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        let soma = uv.iter().fold([0.0; 2], |s, u| [s[0] + u[0], s[1] + u[1]]);
        let centro = soma.map(|c| c / n as f32);
        for k in 0..n {
            let (antes, depois) = ((k + n - 1) % n, (k + 1) % n);
            let quadro = vec![
                l[k],
                meios[&par(l[k], l[depois])].1,
                c,
                meios[&par(l[k], l[antes])].1,
            ];
            let uv = match uv.is_empty() {
                true => vec![],
                false => vec![
                    uv[k],
                    meio(uv[k], uv[depois]),
                    centro,
                    meio(uv[k], uv[antes]),
                ],
            };
            novas.push((quadro, uv, *f));
        }
    }
    novas
}
