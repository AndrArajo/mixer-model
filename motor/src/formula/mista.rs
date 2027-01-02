//! A peça mista: a casca é malha, e se esculpe; os passos exatos entram por último, por cima
//! dela. É a mesma conta da figura que ganha base, pino ou furo por fórmula.

use super::{
    Faz, Forma, Formula, Num, Passo, Valores,
    gerar::{Bloco, em_obra},
};
use crate::{
    Arvore, Cena, Malha, Material, Objeto,
    obra::Obra,
    solidos::{Conta, combinar},
};
use glam::{DVec3, dvec3};
use rayon::prelude::*;
use std::collections::HashSet;

/// Superfície que andou menos do que isto, em mm, é a mesma.
const PARADA: f64 = 0.002;

/// O nome do passo que mantém a face de apoio plana.
pub const APOIO: &str = "apoio";

/// O passo que corta tudo o que passar para baixo de `z`.
pub(crate) fn apoio(min: DVec3, max: DVec3) -> Passo {
    let meio = min.midpoint(max);
    let l = (max - min) * 2.0 + DVec3::splat(20.0);
    let lado = |v: f64| Num::Valor((v * 1e6).round() / 1e6);
    let caixa = Forma::Caixa {
        lados: [lado(l.x), lado(l.y), lado(l.z)],
        canto: None,
        canto_topo: None,
        canto_base: None,
        chanfro_topo: None,
        chanfro_base: None,
    };
    Passo::novo(APOIO, Faz::Cruzar, caixa).em(lado(meio.x), lado(meio.y), lado(min.z))
}

/// Os sólidos exatos de uma peça, prontos para perguntar quem está perto deles.
struct Exatos(Vec<Malha>);

impl Exatos {
    fn novos(f: &Formula, v: &Valores) -> Result<Self, String> {
        let l = f.passos.iter().filter(|p| p.nome != APOIO).cloned();
        let sem_apoio = Formula {
            passos: l.collect(),
            ..f.clone()
        };
        let l = sem_apoio.blocos(v)?.into_iter();
        // Contorno na pele não é encaixe: ele se deita de novo na pele que houver.
        let l = l.filter_map(|b| match b {
            Bloco::Solido(_, m) => Some(m),
            Bloco::Pele(_) => None,
        });
        let l = l.map(|m| Ok(em_obra(&m, f.lasca())?.malha()));
        Ok(Self(l.collect::<Result<_, String>>()?))
    }
}

/// Os triângulos de `a` que `b` não tem, pelo lugar dos três cantos.
pub(super) fn so_em(a: &Malha, b: &Malha) -> Vec<u32> {
    let chave = |m: &Malha, t: [u32; 3]| {
        let mut l = t.map(|v| m.posicoes[v as usize].map(f32::to_bits));
        l.sort_unstable();
        l
    };
    let tem: HashSet<_> = b.triangulos.par_iter().map(|t| chave(b, *t)).collect();
    let l = a.triangulos.par_iter().enumerate();
    l.filter(|(_, t)| !tem.contains(&chave(a, **t)))
        .map(|(i, _)| i as u32)
        .collect()
}

/// Pontos espalhados num triângulo, a no máximo `passo` mm um do outro.
pub(crate) fn espalhar([a, b, c]: [DVec3; 3], passo: f64) -> impl Iterator<Item = DVec3> {
    let maior = a.distance(b).max(b.distance(c)).max(c.distance(a));
    let n = (maior / passo).ceil().clamp(1.0, 400.0) as u32;
    (0..=n).flat_map(move |i| {
        (0..=n - i).map(move |j| {
            let (u, v) = (f64::from(i) / f64::from(n), f64::from(j) / f64::from(n));
            a + (b - a) * u + (c - a) * v
        })
    })
}

/// O primeiro lugar em que a superfície da casca mudou a menos de `margem` mm da parte exata.
/// Trocar os triângulos sem sair do lugar não é mudança.
pub(crate) fn invadiu(
    f: &Formula,
    v: &Valores,
    [antes, depois]: [&Malha; 2],
    margem: f64,
) -> Result<Option<DVec3>, String> {
    let exatos = Exatos::novos(f, v)?;
    let perto: Vec<(Arvore, DVec3, DVec3)> = (exatos.0.iter())
        .map(|m| {
            let c = m.medir();
            let folga = DVec3::splat(margem);
            (
                Arvore::nova(m),
                DVec3::from(c.minimo) - folga,
                DVec3::from(c.maximo) + folga,
            )
        })
        .collect();
    let na_margem = |p: DVec3| {
        perto.iter().any(|(a, min, max)| {
            p.cmpge(*min).all()
                && p.cmple(*max).all()
                && (a.mais_perto(p, margem).is_some() || a.dentro(p))
        })
    };
    let passo = (margem / 2.0).max(0.1);
    for (a, b) in [(depois, antes), (antes, depois)] {
        let outra = Arvore::nova(b);
        let achou = so_em(a, b).into_par_iter().find_map_first(|t| {
            let c = a.cantos(t as usize).map(DVec3::from);
            let (lo, hi) = (c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]));
            let toca = |x: &(Arvore, DVec3, DVec3)| lo.cmple(x.2).all() && hi.cmpge(x.1).all();
            if !perto.iter().any(toca) {
                return None;
            }
            espalhar(c, passo).find(|p| na_margem(*p) && outra.mais_perto(*p, PARADA).is_none())
        });
        if achou.is_some() {
            return Ok(achou);
        }
    }
    Ok(None)
}

/// Põe os passos exatos por cima da casca. Longe deles, nenhuma face muda, nem a pintura.
pub(crate) fn montar(
    casca: &Objeto,
    f: &Formula,
    v: &Valores,
    materiais: &mut Vec<Material>,
) -> Result<Objeto, String> {
    let mut cena = Cena {
        objetos: vec![Objeto {
            arestas_vivas: casca.arestas_vivas.clone(),
            ..Objeto::novo("casca", casca.malha.clone())
        }],
        ..Cena::default()
    };
    let mut o = Obra::abrir(&cena, 0);
    for b in f.blocos(v)? {
        let (faz, m) = match b {
            Bloco::Solido(faz, m) => (faz, m),
            Bloco::Pele(marca) => {
                let cor = marca.material(materiais)?;
                marca.marcar(&mut o, cor)?;
                o.compactar();
                continue;
            }
        };
        let b = em_obra(&m, f.lasca())?;
        let conta = match faz {
            Faz::Unir => Conta::Unir,
            Faz::Tirar => Conta::Subtrair,
            Faz::Cruzar => Conta::Intersectar,
        };
        o = combinar(&o, &b, conta)?.obra;
        o.compactar();
    }
    o.fechar(&mut cena, 0);
    cena.objetos.pop().ok_or_else(|| "a peça sumiu".into())
}

impl Formula {
    /// Se há casca: algum passo não se refaz pela fórmula, e sim pela malha guardada.
    pub fn e_mista(&self) -> bool {
        !self.exatos.is_empty()
    }

    /// Só a parte que vira casca. `None` quando a casca não veio de fórmula, como na figura.
    pub(crate) fn da_casca(&self, v: &Valores) -> Result<Option<Malha>, String> {
        let serve = |p: &Passo| !self.exatos.contains(&p.nome);
        if !self.passos.iter().any(serve) {
            return Ok(None);
        }
        let m = self.solido(v, &serve)?;
        Ok(Some(em_obra(&m, self.lasca())?.malha()))
    }

    /// Escolhe o que fica exato: nomes de passos, ou `apoio` para a face de baixo.
    pub(crate) fn escolher(&mut self, exato: &[String], casca: &Malha) -> Result<(), String> {
        let nomes: Vec<&str> = self.passos.iter().map(|p| p.nome.as_str()).collect();
        let nomes: Vec<&str> = nomes.into_iter().filter(|n| !n.is_empty()).collect();
        for n in exato {
            if n != APOIO && !nomes.contains(&n.as_str()) {
                return Err(format!(
                    "não há a parte {n} na fórmula. Há: {}, {APOIO}",
                    nomes.join(", ")
                ));
            }
        }
        let primeiro = self.passos.first().map(|p| p.nome.clone());
        if primeiro.is_some_and(|p| exato.contains(&p)) {
            return Err(
                "a primeira parte é o corpo da peça: ela é a casca, e não fica exata".into(),
            );
        }
        if exato.iter().any(|n| n == APOIO) && !nomes.contains(&APOIO) {
            let c = casca.medir();
            // Entra logo depois da casca, para não cortar um pino que sai por baixo.
            self.passos
                .insert(1, apoio(c.minimo.into(), c.maximo.into()));
        }
        self.exatos = exato.to_vec();
        Ok(())
    }

    /// Os nomes que o motor propõe deixar exatos: tudo o que encaixa, e não o corpo.
    pub fn propor_exatos(&self) -> Vec<String> {
        let l = self.passos.iter().skip(1).filter(|p| !p.nome.is_empty());
        let mut l: Vec<String> = l.map(|p| p.nome.clone()).collect();
        l.dedup();
        l
    }
}

/// A malha com mais triângulos, para o pincel ter o que mexer.
pub(crate) fn refinar(m: &Malha, aresta_mm: f64) -> Result<Malha, String> {
    let p: Vec<f64> = (m.posicoes.iter().flatten())
        .map(|c| f64::from(*c))
        .collect();
    let t: Vec<u64> = (m.triangulos.iter().flatten())
        .map(|v| u64::from(*v))
        .collect();
    let g = manifold3d::MeshGL64::new(&p, 3, &t).map_err(|e| e.to_string())?;
    let s = manifold3d::Manifold::from_meshgl64(&g).map_err(|e| e.to_string())?;
    Ok(em_obra(&s.refine_to_length(aresta_mm), 1e-4)?.malha())
}

/// Em palavras, onde é.
pub(crate) fn em_texto(p: DVec3) -> String {
    let p = dvec3(p.x, p.y, p.z);
    format!("{:.2},{:.2},{:.2}", p.x, p.y, p.z)
}
