//! O objeto real em que uma peça encaixa, a contraparte dela, guardado no mesmo trabalho: usa as
//! medidas da peça pelo nome, muda e anda junto com ela, e nunca vai para a impressora.

use super::{Cota, Formula, Num, Valores, guarda::Guarda};
use crate::{Cena, Material, Objeto, contrato::Uso};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// De que peça este é o objeto real.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Real {
    /// O nome da peça.
    pub de: String,
    /// As medidas que vêm dela. Na fórmula fica o valor de agora, que ninguém troca por aqui.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub herda: Vec<String>,
}

impl Formula {
    /// Usa as medidas de `dela`, a peça, pelo nome. Medida própria com o nome de uma dela é
    /// recusada: seriam dois valores para a mesma coisa.
    pub(crate) fn herdar(&mut self, de: &str, dela: &BTreeMap<String, f64>) -> Result<(), String> {
        let mut real = self.real.take().unwrap_or_default();
        real.de = de.into();
        for (n, v) in dela {
            let c = Cota::So(Num::Valor(*v));
            if !real.herda.contains(n) {
                if self.medidas.get(n).is_some_and(|x| *x != c) {
                    return Err(format!(
                        "{n} já é medida de {de}: use o nome dela, sem dar outro valor, ou escolha \
                         outro nome"
                    ));
                }
                real.herda.push(n.clone());
            }
            self.medidas.insert(n.clone(), c);
        }
        real.herda.sort();
        self.real = Some(real);
        Ok(())
    }

    /// Larga as medidas da peça que nenhuma conta usa.
    pub(crate) fn so_o_que_usa(&mut self) {
        let usa = self.usa();
        if let Some(r) = &mut self.real {
            let (ficam, saem) = r.herda.drain(..).partition(|n| usa.contains(n));
            r.herda = ficam;
            let saem: Vec<String> = saem;
            saem.iter().for_each(|n| drop(self.medidas.remove(n)));
        }
    }

    /// Se a medida é da peça de que este é o objeto real, o nome dela.
    pub fn dona_de(&self, medida: &str) -> Option<&str> {
        let r = self.real.as_ref()?;
        r.herda.iter().any(|n| n == medida).then_some(&r.de)
    }

    /// Se a medida é desta peça: a que vem de outra se troca na outra.
    pub(crate) fn tem_propria(&self, medida: &str) -> bool {
        self.medidas.contains_key(medida) && self.dona_de(medida).is_none()
    }
}

impl Objeto {
    /// De que peça este é o objeto real, se for.
    pub fn real_de(&self) -> Option<&str> {
        let r = self.formula.as_ref()?.real.as_ref()?;
        Some(&r.de)
    }

    /// Se é um objeto real, que não se imprime.
    pub fn e_real(&self) -> bool {
        self.real || self.real_de().is_some()
    }

    /// Fica no mesmo lugar de `outro`.
    pub(crate) fn no_lugar_de(&mut self, outro: &Self) {
        self.posicao = outro.posicao;
        self.rotacao = outro.rotacao;
        self.escala = outro.escala;
        self.pai = outro.pai;
    }

    fn mesmo_lugar(&self, outro: &Self) -> bool {
        let em = |o: &Self| o.formula.as_ref().and_then(|f| f.lugar);
        (self.posicao, self.rotacao, self.escala) == (outro.posicao, outro.rotacao, outro.escala)
            && em(self) == em(outro)
    }
}

impl Cena {
    /// Só o que se imprime.
    #[must_use]
    pub fn sem_reais(&self) -> Self {
        let mut c = self.clone();
        c.largar_reais();
        c
    }

    /// Tira os objetos reais e o material neutro que só eles usavam: sem isso, um arquivo com
    /// materiais sairia diferente. Ninguém é filho de um deles.
    pub(crate) fn largar_reais(&mut self) {
        if !self.tem_real() {
            return;
        }
        let antes = |i: usize| self.objetos[..i].iter().filter(|o| !o.e_real()).count();
        let novo: Vec<usize> = (0..self.objetos.len()).map(antes).collect();
        self.objetos.retain(|o| !o.e_real());
        for o in &mut self.objetos {
            o.pai = o.pai.map(|p| novo[p]);
        }
        let fim = self.materiais.len().wrapping_sub(1);
        let usa = |o: &Objeto| o.malha.material.iter().any(|m| usize::from(*m) == fim);
        let algum = |o: &Objeto| usa(o) || o.casca.as_deref().is_some_and(usa);
        if fim > 0
            && self.materiais.last() == Some(&Material::novo("neutro"))
            && !self.objetos.iter().any(algum)
        {
            self.materiais.pop();
        }
    }

    pub fn tem_real(&self) -> bool {
        self.objetos.iter().any(Objeto::e_real)
    }

    /// As medidas da peça `nome` e o número dela, para o objeto real que a acompanha.
    pub(crate) fn dona(&self, nome: &str) -> Result<(usize, BTreeMap<String, f64>), String> {
        let i = self.peca(nome)?;
        let o = &self.objetos[i];
        let Some(f) = &o.formula else {
            return Err(format!(
                "{} é malha, sem medidas com nome: o objeto real acompanha uma peça por fórmula",
                o.nome
            ));
        };
        if let Some(r) = &f.real {
            return Err(format!(
                "{} também é um objeto real, de {}: diga a peça que se imprime",
                o.nome, r.de
            ));
        }
        Ok((i, Valores::novos(f)?.medidas))
    }
}

/// Depois de uma operação: cada objeto real pega da peça dele as medidas e o lugar de agora. O
/// que o deixaria sem a peça, ou longe dela, é recusado. Devolve os avisos.
pub(crate) fn acompanhar(
    antes: &Guarda,
    cena: &mut Cena,
    uso: &Uso,
) -> Result<Vec<String>, String> {
    let mut avisos = Vec::new();
    let preso = |o: &&Objeto| o.pai.is_some_and(|p| cena.objetos[p].e_real());
    if let Some(o) = cena.objetos.iter().find(preso) {
        return Err(format!("{} não pode ficar presa a um objeto real", o.nome));
    }
    for i in 0..cena.objetos.len() {
        let o = &cena.objetos[i];
        let (Some(f), Some(de)) = (&o.formula, o.real_de()) else {
            continue;
        };
        let nome = o.nome.clone();
        let e_de = format!("{nome} é o objeto real de {de}");
        let dona = cena.objetos.iter().find(|x| x.nome == de);
        let Some(dona) = dona.filter(|d| d.formula.is_some()).cloned() else {
            return Err(format!(
                "{e_de}, que sumiria ou deixaria de ter medidas: apague {nome} antes"
            ));
        };
        let Some(dela) = &dona.formula else { continue };
        let era = |n: &str| antes.antes.iter().find(|a| a.nome == n);
        if let (Some(a), Some(d)) = (era(&nome), era(de))
            && !a.mesmo_lugar(o)
            && d.mesmo_lugar(&dona)
        {
            return Err(format!(
                "{e_de} e fica onde ela está: mova {de}, ou troque as medidas de {nome}"
            ));
        }
        let valem = Valores::novos(dela)?.medidas;
        let mut nova = f.clone();
        let mut trocou = false;
        for n in f.real.iter().flat_map(|r| &r.herda) {
            let v = valem
                .get(n)
                .ok_or_else(|| format!("{e_de} e usa a medida {n} dela, que sumiria"))?;
            let c = Cota::So(Num::Valor(*v));
            if nova.medidas.get(n) != Some(&c) {
                nova.medidas.insert(n.clone(), c);
                trocou = true;
            }
        }
        let andou = nova.lugar != dela.lugar;
        nova.lugar = dela.lugar;
        let o = &mut cena.objetos[i];
        if trocou {
            o.com_formula(*nova, uso, &mut cena.materiais)
                .map_err(|e| format!("{e_de}, e não deu para mudar junto: {e}"))?;
        } else if andou {
            o.formula = Some(nova);
            o.refazer(&mut cena.materiais)?;
            avisos.push(format!(
                "{nome}, o objeto real, foi junto com {}",
                dona.nome
            ));
        }
        o.no_lugar_de(&dona);
    }
    Ok(avisos)
}
