//! As letras de um arquivo de fonte viram contornos, guardados na própria fórmula: a peça se
//! refaz igual em outra máquina, sem o arquivo.

use super::{
    Forma, Formula, Passo,
    contorno::{Laco, dobro_da_area},
};
use crate::prontas;
use glam::DVec2;
use manifold3d::CrossSection;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ttf_parser::{Face, OutlineBuilder};

/// Uma letra com o corpo da fonte valendo 1.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Letra {
    /// Quanto ela anda para a letra seguinte.
    pub anda: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lacos: Vec<Vec<[f64; 2]>>,
}

/// Quanto o lado reto pode se afastar da curva da fonte, em partes do corpo. Numa letra de
/// 100 mm dá 0,002 mm.
const FINO: f64 = 2e-5;

struct Desenho {
    escala: f64,
    lacos: Vec<Vec<[f64; 2]>>,
}

impl Desenho {
    fn p(&self, x: f32, y: f32) -> DVec2 {
        DVec2::new(f64::from(x), f64::from(y)) * self.escala
    }

    fn ultimo(&self) -> DVec2 {
        let l = self.lacos.last().and_then(|l| l.last());
        l.copied().map_or(DVec2::ZERO, DVec2::from)
    }

    fn por(&mut self, p: DVec2) {
        // Seis casas de um corpo de 1 bastam, e o arquivo fica pequeno.
        let p = p.to_array().map(|c| (c * 1e6).round() / 1e6);
        if let Some(l) = self.lacos.last_mut()
            && l.last() != Some(&p)
        {
            l.push(p);
        }
    }

    /// A curva em lados retos: `dobra` é o tamanho da segunda diferença dela.
    fn curva(&mut self, dobra: f64, em: impl Fn(f64) -> DVec2) {
        let n = (dobra / (8.0 * FINO)).sqrt().ceil().max(1.0) as u32;
        for k in 1..=n {
            self.por(em(f64::from(k) / f64::from(n)));
        }
    }
}

impl OutlineBuilder for Desenho {
    fn move_to(&mut self, x: f32, y: f32) {
        self.lacos.push(vec![]);
        self.por(self.p(x, y));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.por(self.p(x, y));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (a, b, c) = (self.ultimo(), self.p(x1, y1), self.p(x, y));
        let dobra = 2.0 * (a - 2.0 * b + c).length();
        self.curva(dobra, |t| a.lerp(b, t).lerp(b.lerp(c, t), t));
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (a, b) = (self.ultimo(), self.p(x1, y1));
        let (c, d) = (self.p(x2, y2), self.p(x, y));
        let dobra = 6.0 * (a - 2.0 * b + c).length().max((b - 2.0 * c + d).length());
        self.curva(dobra, |t| {
            let (ab, bc, cd) = (a.lerp(b, t), b.lerp(c, t), c.lerp(d, t));
            ab.lerp(bc, t).lerp(bc.lerp(cd, t), t)
        });
    }

    fn close(&mut self) {
        if let Some(l) = self.lacos.last_mut()
            && l.len() > 1
            && l.first() == l.last()
        {
            l.pop();
        }
    }
}

/// Lê as letras pedidas de um arquivo de fonte.
pub fn ler(dados: &[u8], quais: &str) -> Result<BTreeMap<char, Letra>, String> {
    let f = Face::parse(dados, 0).map_err(|e| format!("não é uma fonte que eu leia: {e}"))?;
    let escala = 1.0 / f64::from(f.units_per_em());
    let mut l = BTreeMap::new();
    for c in quais.chars() {
        let g = f.glyph_index(c).ok_or(format!("a fonte não tem {c:?}"))?;
        let mut d = Desenho {
            escala,
            lacos: vec![],
        };
        f.outline_glyph(g, &mut d);
        d.lacos.retain(|l| l.len() > 2);
        l.insert(
            c,
            Letra {
                anda: f64::from(f.glyph_hor_advance(g).unwrap_or_default()) * escala,
                lacos: d.lacos,
            },
        );
    }
    Ok(l)
}

/// Os laços do texto, com o meio dele em 0,0. A fonte traz as letras já lidas.
pub(crate) fn lacos(
    texto: &str,
    altura: f64,
    fonte: Option<(&str, Option<&BTreeMap<char, Letra>>)>,
    erro: f64,
) -> Result<Vec<Laco>, String> {
    let mut l: Vec<Vec<[f64; 2]>> = Vec::new();
    if let Some((nome, letras)) = fonte {
        let mut x = 0.0;
        for c in texto.chars() {
            let g = letras.and_then(|l| l.get(&c));
            let g = g.ok_or(format!("falta ler a letra {c:?} de {nome}"))?;
            let l2 = g.lacos.iter();
            l.extend(l2.map(|l| {
                l.iter()
                    .map(|p| [(p[0] + x) * altura, p[1] * altura])
                    .collect()
            }));
            x += g.anda;
        }
    } else {
        l = prontas::contornos_do_texto(texto, altura)?;
    }
    // Letra com traços por cima um do outro, ou letra que toca a vizinha, vira uma coisa só.
    let s = CrossSection::from_polygons_with_fill_rule(&l, manifold3d::FillRule::NonZero);
    let s = s.simplify(erro / 4.0);
    let mut l: Vec<Laco> = (s.to_polygons().into_iter())
        .map(|l| l.into_iter().map(DVec2::from).collect::<Laco>())
        .filter(|l| dobro_da_area(l).abs() > 1e-6)
        .collect();
    if l.is_empty() {
        return Err("o texto está vazio".into());
    }
    let (mut a, mut b) = (DVec2::INFINITY, DVec2::NEG_INFINITY);
    for p in l.iter().flatten() {
        a = a.min(*p);
        b = b.max(*p);
    }
    let meio = a.midpoint(b);
    l.iter_mut().flatten().for_each(|p| *p -= meio);
    Ok(l)
}

impl Formula {
    /// Lê dos arquivos de fonte as letras que ainda faltam. Quem já tem todas não procura o
    /// arquivo.
    pub fn ler_letras(&mut self) -> Result<(), String> {
        fn textos<'a>(l: &'a [Passo], fim: &mut Vec<(&'a str, &'a str)>) {
            for p in l {
                match &p.forma {
                    Forma::Texto {
                        texto,
                        fonte: Some(f),
                        ..
                    } => fim.push((f, texto)),
                    Forma::Conjunto { passos } => textos(passos, fim),
                    _ => {}
                }
            }
        }
        let mut l = Vec::new();
        textos(&self.passos, &mut l);
        let l: Vec<(String, String)> = l.into_iter().map(|(a, b)| (a.into(), b.into())).collect();
        self.letras.retain(|f, _| l.iter().any(|x| x.0 == *f));
        for (fonte, texto) in l {
            let tem = self.letras.entry(fonte.clone()).or_default();
            let faltam: String = texto.chars().filter(|c| !tem.contains_key(c)).collect();
            if faltam.is_empty() {
                continue;
            }
            let dados = std::fs::read(&fonte).map_err(|e| format!("fonte {fonte}: {e}"))?;
            tem.extend(ler(&dados, &faltam).map_err(|e| format!("fonte {fonte}: {e}"))?);
        }
        Ok(())
    }
}
