//! A peça com cada rosca trocada por um cilindro liso, só para medir a parede: a ponta do fio
//! acaba em nada, e não é a parede da peça. No furo fica o fundo do fio; na barra, o núcleo.

use super::{Forma, Formula, Passo, Valores, guarda::Guarda, levadas::levadas};
use crate::{
    Cena, Malha, Material, Objeto,
    conferencia::{Levada, Lisa, Lisas},
    geometria::cena::levar_malha,
};
use glam::DAffine3;
use std::sync::Arc;

fn tem_rosca(l: &[Passo]) -> bool {
    l.iter().any(|p| match &p.forma {
        Forma::Rosca { .. } => true,
        Forma::Conjunto { passos } => tem_rosca(passos),
        _ => false,
    })
}

/// A malha da peça sem os fios, nas medidas dela. `None` quando ela não tem rosca, ou quando não
/// dá para fazer: aí se mede com o fio, que só recusa mais.
fn lisa(o: &Objeto, cena: &Cena) -> Option<Malha> {
    let f = o.formula.as_ref()?;
    if !tem_rosca(&f.passos) || o.tem_modificador() {
        return None;
    }
    refeita(f, o.casca.as_deref(), &cena.materiais)
}

fn refeita(f: &Formula, casca: Option<&Objeto>, materiais: &[Material]) -> Option<Malha> {
    let mut x = Objeto {
        formula: Some(Box::new(f.clone())),
        casca: casca.cloned().map(Box::new),
        ..Objeto::novo(String::new(), Malha::default())
    };
    let v = Valores::novos(f).ok()?.sem_fio();
    x.refazer_com(&v, &mut materiais.to_vec()).ok()?;
    Some(x.malha)
}

/// O que uma peça com rosca leva para a cena já no lugar, em que a fórmula não vai.
#[derive(Clone, Debug, PartialEq)]
pub struct ComFio {
    formula: Box<Formula>,
    casca: Option<Box<Objeto>>,
    lugar: DAffine3,
}

impl ComFio {
    /// Tira a fórmula da peça, que não vai mais precisar dela. `None` se não há rosca.
    pub(crate) fn tirar(o: &mut Objeto, lugar: DAffine3) -> Option<Arc<Self>> {
        if !tem_rosca(&o.formula.as_ref()?.passos) {
            return None;
        }
        Some(Arc::new(Self {
            formula: o.formula.take()?,
            casca: o.casca.take(),
            lugar,
        }))
    }

    /// A malha da peça sem os fios, no lugar dela. `None` quando a conta falha.
    pub(crate) fn lisa(&self, materiais: &[Material]) -> Option<Malha> {
        let mut m = refeita(&self.formula, self.casca.as_deref(), materiais)?;
        levar_malha(&self.lugar, &mut m);
        Some(m)
    }
}

/// O que a troca só levou de lugar. Se a conta falhar, nada: aí toda parede fina é nova.
fn so_andaram(antes: &Objeto, o: &Objeto, i: usize, cena: &Cena) -> Vec<Levada> {
    let conta = || {
        let (f, g) = (antes.formula.as_ref()?, o.formula.as_ref()?);
        let v = [
            Valores::novos(f).ok()?.sem_fio(),
            Valores::novos(g).ok()?.sem_fio(),
        ];
        let par = [(&**f, &v[0]), (&**g, &v[1])];
        levadas(par, &cena.matriz(i), &|m| cena.levar_ao_lugar(i, m)).ok()
    };
    conta().unwrap_or_default()
}

impl Guarda {
    /// Com que malha se mede a parede de cada peça por fórmula que mudou, antes e depois.
    pub fn lisas(&self, cena: &Cena) -> Lisas {
        let mut l = Lisas::new();
        for (i, o) in cena.objetos.iter().enumerate() {
            let antes = self.antes.iter().find(|a| a.nome == o.nome);
            if o.formula.is_none() || o.e_real() || antes.is_some_and(|a| a.formula == o.formula) {
                continue;
            }
            let posta = |x: &Objeto| Some(cena.levar_ao_lugar(i, lisa(x, cena)?));
            let lisa = Lisa {
                malhas: [antes.and_then(posta), posta(o)],
                inteira: o.casca.is_none(),
                levadas: antes.map_or(vec![], |a| so_andaram(a, o, i, cena)),
            };
            l.insert(o.nome.clone(), lisa);
        }
        l
    }
}
