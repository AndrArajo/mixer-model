//! Para onde as faces olham: consertar o lado de cada casca ou inverter a área.

use crate::operacoes::{registro::operacao, selecao::vizinhas};
use crate::{
    Arvore, Cena, SEM_ARESTA,
    contrato::{Dado, Operacao},
    obra::Obra,
    onde::Onde,
};
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Normais {
    /// `consertar` põe todas para fora; `inverter` vira as da área.
    #[serde(default)]
    pub acao: AcaoNasNormais,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AcaoNasNormais {
    #[default]
    Consertar,
    Inverter,
}

operacao! {
    Normais: "normais",
    "conserta ou inverte para onde as faces olham",
    ["normais", "do avesso", "virar faces", "faces invertidas", "face preta"],
    altera [Dado::Triangulos], exige [], ate 0.01;

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let mut n = 0;
        for (i, area) in onde.pedacos(cena, alvo)? {
            let mut o = Obra::abrir(cena, i);
            if self.acao == AcaoNasNormais::Consertar {
                if area.faces.contains(&false) {
                    return Err("consertar vale para a peça inteira: diga a zona tudo".into());
                }
                n += consertar_normais(&mut o);
            } else {
                for f in (0..o.t.len()).filter(|&f| area.faces[f]) {
                    virar_face(&mut o, f);
                    n += 1;
                }
            }
            o.fechar(cena, i);
        }
        if n == 0 {
            return Err("todas as faces já olham para fora".into());
        }
        Ok(())
    }
}

fn virar_face(o: &mut Obra, f: usize) {
    o.t[f].swap(1, 2);
    if let Some(uv) = o.uv.get_mut(f) {
        uv.swap(1, 2);
    }
}

/// Deixa cada casca com um lado só e virada para fora; a que está dentro de outra é um
/// vão, e olha para dentro. Devolve quantas faces virou.
pub(in crate::operacoes) fn consertar_normais(o: &mut Obra) -> usize {
    let viz = o.vizinhanca();
    let mut casca = vec![u32::MAX; o.t.len()];
    let mut virada = vec![false; o.t.len()];
    let mut cascas: Vec<Vec<u32>> = Vec::new();
    for inicio in 0..o.t.len() as u32 {
        if o.mortas[inicio as usize] || casca[inicio as usize] != u32::MAX {
            continue;
        }
        let n = cascas.len() as u32;
        casca[inicio as usize] = n;
        let mut l = vec![inicio];
        let mut i = 0;
        while let Some(&f) = l.get(i) {
            i += 1;
            for (k, a) in viz.arestas_da_face(f).into_iter().enumerate() {
                if a == SEM_ARESTA || viz.faces_da_aresta(a).len() != 2 {
                    continue;
                }
                let t = o.t[f as usize];
                let (p, q) = (t[k], t[(k + 1) % 3]);
                for &g in viz.faces_da_aresta(a).iter().filter(|&&g| g != f) {
                    if casca[g as usize] != u32::MAX {
                        continue;
                    }
                    let u = o.t[g as usize];
                    let mesmo = (0..3).any(|k| u[k] == p && u[(k + 1) % 3] == q);
                    virada[g as usize] = virada[f as usize] != mesmo;
                    casca[g as usize] = n;
                    l.push(g);
                }
            }
        }
        cascas.push(l);
    }
    let m = o.malha();
    let arvore = Arvore::nova(&m);
    for (n, l) in cascas.iter().enumerate() {
        let sinal = |f: u32| if virada[f as usize] { -1.0 } else { 1.0 };
        let fechada = l.iter().all(|&f| vizinhas(&viz, f).count() >= 3);
        let certa = if fechada {
            let volume = l.iter().map(|&f| {
                let [a, b, c] = o.cantos(f);
                a.dot(b.cross(c)) * sinal(f)
            });
            let volume: f64 = volume.sum();
            let p = o.p[o.t[l[0] as usize][0] as usize];
            // Dentro de quantas outras cascas ela está, não importa como elas olham.
            let em_volta = (0..cascas.len()).filter(|&c| c != n);
            let em_volta = em_volta
                .filter(|&c| arvore.voltas_de(p, |f| casca[f as usize] == c as u32) % 2 != 0);
            (volume > 0.0) == (em_volta.count() % 2 == 0)
        } else {
            // Superfície aberta não tem dentro: vale o lado para onde a maior parte olha.
            l.iter()
                .map(|&f| o.vetor(f).length() * sinal(f))
                .sum::<f64>()
                >= 0.0
        };
        if !certa {
            l.iter()
                .for_each(|&f| virada[f as usize] = !virada[f as usize]);
        }
    }
    let l: Vec<usize> = (0..virada.len()).filter(|&f| virada[f]).collect();
    l.iter().for_each(|&f| virar_face(o, f));
    l.len()
}
