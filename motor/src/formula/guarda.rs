//! O que acontece com a peça por fórmula quando uma operação de malha passa por ela: levada de
//! lugar, a fórmula vai junto; esculpida, só na casca da peça mista. O resto é recusado.

use super::{
    Valores, mista,
    mudar::{mudancas, rigido},
};
use crate::{Cena, Material, Objeto};

/// As operações que já cuidam da fórmula sozinhas.
const DA_FORMULA: [&str; 5] = [
    "peca_formula",
    "juntar_formula",
    "trocar_medida",
    "esculpir_casca",
    "virar_malha",
];

pub(crate) fn cuida(op: &str) -> bool {
    DA_FORMULA.contains(&op)
}

/// As peças por fórmula de antes da operação.
pub(crate) struct Guarda {
    pub(super) antes: Vec<Objeto>,
    /// As mistas que estão com a casca no lugar da malha.
    abertas: Vec<String>,
}

impl Guarda {
    pub fn nova(cena: &Cena) -> Self {
        let l = cena.objetos.iter().filter(|o| o.formula.is_some());
        Self {
            antes: l.cloned().collect(),
            abertas: vec![],
        }
    }

    /// Se algum dos alvos é peça mista: aí a operação age na casca.
    pub fn abrir(&mut self, cena: &mut Cena, alvo: &[usize]) -> bool {
        for &i in alvo {
            let o = &mut cena.objetos[i];
            if let Some(c) = &o.casca {
                o.malha = c.malha.clone();
                o.arestas_vivas = c.arestas_vivas.clone();
                self.abertas.push(o.nome.clone());
            }
        }
        !self.abertas.is_empty()
    }

    /// O que mudou nas medidas de cada peça, em mm.
    pub fn contar(&self, cena: &Cena) -> Vec<String> {
        let mut l = Vec::new();
        for o in &cena.objetos {
            let a = self.antes.iter().find(|a| a.nome == o.nome);
            let Some((a, (f, g))) =
                a.and_then(|a| Some((a, (a.formula.as_ref()?, o.formula.as_ref()?))))
            else {
                continue;
            };
            if let (Ok(x), Ok(y)) = (Valores::novos(f), Valores::novos(g)) {
                let m = mudancas([&x, &y], [&a.malha, &o.malha]);
                l.extend(m.into_iter().map(|t| format!("{}: {t}", o.nome)));
            }
        }
        l
    }

    /// Depois da operação: refaz o que dá e recusa o resto. Devolve os avisos.
    pub fn fechar(&self, cena: &mut Cena) -> Result<Vec<String>, String> {
        let mut avisos = Vec::new();
        let materiais = &mut cena.materiais;
        // Peça que volta sem a fórmula e com outra malha: ninguém disse para largar.
        let largou = |a: &&Objeto| {
            let o = cena.objetos.iter().find(|o| o.nome == a.nome);
            o.is_some_and(|o| o.formula.is_none() && o.malha != a.malha)
        };
        if let Some(a) = self.antes.iter().find(largou) {
            return Err(sem_formula(&a.nome, "a malha nova veio sem ela"));
        }
        for o in cena.objetos.iter_mut().filter(|o| o.formula.is_some()) {
            let mesma = self.antes.iter().find(|a| a.nome == o.nome);
            // Peça copiada ou renomeada traz a fórmula de outra; pedaço dela, não.
            let igual = |a: &&Objeto| a.formula == o.formula && a.malha == o.malha;
            let Some(a) = mesma.or_else(|| self.antes.iter().find(igual)) else {
                o.formula = None;
                o.casca = None;
                avisos.push(format!(
                    "{}: saiu de uma peça por fórmula e virou malha",
                    o.nome
                ));
                continue;
            };
            if a.escala != o.escala {
                return Err(sem_formula(
                    &o.nome,
                    "mudar a escala tira as medidas do que a fórmula diz",
                ));
            }
            if let (Some(f), Some(g)) = (&a.formula, &o.formula)
                && f != g
            {
                // Um plug-in devolveu outra fórmula, e a peça já saiu dela.
                let (x, y) = (Valores::novos(f)?, Valores::novos(g)?);
                let l = mudancas([&x, &y], [&a.malha, &o.malha]);
                avisos.extend(l.into_iter().map(|t| format!("{}: {t}", o.nome)));
            } else if self.abertas.contains(&o.nome) {
                na_casca(a, o, materiais, &mut avisos)?;
            } else if a.malha != o.malha {
                let m = rigido(&a.malha, &o.malha).filter(|_| mesma_pintura(a, o));
                let Some(m) = m else {
                    return Err(sem_formula(&o.nome, "esta operação mexe nos triângulos"));
                };
                o.levar(&m);
                o.refazer(materiais)?;
            }
        }
        Ok(avisos)
    }
}

fn mesma_pintura(a: &Objeto, b: &Objeto) -> bool {
    let (a, b) = (&a.malha, &b.malha);
    a.uv == b.uv && a.material == b.material && a.cor == b.cor && a.mascara == b.mascara
}

fn sem_formula(nome: &str, porque: &str) -> String {
    format!(
        "{nome} é uma peça por fórmula, e {porque}. Use trocar_medida para mudar uma medida, \
         esculpir_casca para esculpir e manter o encaixe exato, ou virar_malha para largar a \
         fórmula (ela continua na versão anterior)"
    )
}

/// `o` está com a casca nova na malha.
fn na_casca(
    a: &Objeto,
    o: &mut Objeto,
    materiais: &mut Vec<Material>,
    avisos: &mut Vec<String>,
) -> Result<(), String> {
    let (Some(f), Some(casca)) = (o.formula.clone(), o.casca.clone()) else {
        return Err(format!("{}: a casca da peça se perdeu", o.nome));
    };
    if casca.malha == o.malha {
        o.malha = a.malha.clone();
        o.arestas_vivas = a.arestas_vivas.clone();
        return Ok(());
    }
    if let Some(m) = rigido(&casca.malha, &o.malha).filter(|_| {
        let nova = Objeto::novo("", o.malha.clone());
        mesma_pintura(&casca, &nova)
    }) {
        o.levar(&m);
    } else {
        let v = Valores::novos(&f)?;
        let margem = f.margem_mm.unwrap_or(0.0);
        if let Some(p) = mista::invadiu(&f, &v, [&casca.malha, &o.malha], margem)? {
            let p = a_na_cena(o, p);
            return Err(format!(
                "{}: a escultura entra na parte exata ({}) ou a menos de {margem} mm dela, em \
                 {p}. Diminua a área, ou trave essa parte",
                o.nome,
                f.exatos.join(", ")
            ));
        }
        o.casca = Some(Box::new(Objeto {
            arestas_vivas: std::mem::take(&mut o.arestas_vivas),
            ..Objeto::novo(casca.nome.clone(), std::mem::take(&mut o.malha))
        }));
    }
    o.refazer(materiais)
        .map_err(|e| format!("{}: a parte exata não fecha com a casca nova: {e}", o.nome))?;
    avisos.push(format!(
        "{}: esculpida só a casca; continua exato: {}",
        o.nome,
        f.exatos.join(", ")
    ));
    Ok(())
}

/// Em palavras, onde é. O lugar é o da própria peça.
fn a_na_cena(o: &Objeto, p: glam::DVec3) -> String {
    let em = if o.posicao == [0.0; 3] {
        ""
    } else {
        " (nas medidas da peça)"
    };
    format!("{}{em}", mista::em_texto(p))
}
