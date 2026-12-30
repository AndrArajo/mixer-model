//! A pilha de modificadores: operações que valem enquanto estão ligadas, sem mexer na
//! malha guardada.

use super::registro::operacao;
use crate::{
    Cena, Modificador, Objeto,
    contrato::{Dado, Exigencia, Operacao, Registro},
    onde::Onde,
    zona::Zona,
};
use glam::DAffine3;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value};
use std::borrow::Cow;

/// A cena com os modificadores ligados já feitos, na ordem da pilha.
pub fn com_modificadores(cena: &Cena) -> Result<Cow<'_, Cena>, String> {
    let ligados = |i: &usize| cena.objetos[*i].tem_modificador();
    let quais: Vec<usize> = (0..cena.objetos.len()).filter(ligados).collect();
    if quais.is_empty() {
        return Ok(Cow::Borrowed(cena));
    }
    let r = Registro::default();
    let mut nova = cena.clone();
    for i in quais {
        fazer(&r, &mut nova, i, usize::MAX)?;
    }
    Ok(Cow::Owned(nova))
}

/// Onde estão as cópias inteiras que a pilha de uma peça faz, contando as cópias das
/// cópias.
pub fn copias(o: &Objeto) -> Result<Vec<DAffine3>, String> {
    // Mais do que isto só acontece com peça de brinquedo, e a conta deixa de valer a pena.
    const MUITAS: usize = 1000;
    let r = Registro::default();
    let mut todas = vec![DAffine3::IDENTITY];
    for m in o.modificadores.iter().filter(|m| m.ligado) {
        let novas = r.chamar(&m.op, &m.parametros)?.copias();
        let l = todas.clone();
        todas.extend(novas.iter().flat_map(|n| l.iter().map(move |t| *n * *t)));
        todas.truncate(MUITAS);
    }
    Ok(todas.split_off(1))
}

/// Passa para a malha os ligados até a posição `ate`. Os desligados ficam na pilha.
fn fazer(r: &Registro, cena: &mut Cena, i: usize, ate: usize) -> Result<(), String> {
    let pilha = std::mem::take(&mut cena.objetos[i].modificadores);
    let mut ficam = Vec::new();
    for (n, m) in pilha.into_iter().enumerate() {
        if n > ate || !m.ligado {
            ficam.push(m);
            continue;
        }
        let feito = r.chamar(&m.op, &m.parametros).and_then(|c| {
            c.contrato.exigir(cena, &[i], &Zona::Tudo)?;
            c.aplicar_em(cena, &[i], &Onde::tudo())
        });
        let nome = &cena.objetos[i].nome;
        feito.map_err(|e| format!("{nome}, modificador {} ({}): {e}", n + 1, m.op))?;
    }
    cena.objetos[i].modificadores = ficam;
    Ok(())
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Modificar {
    /// O que fazer com a pilha.
    pub acao: Acao,
    /// Qual da pilha, contando de 1. `adicionar` não usa; em `aplicar`, sem ele são todos.
    #[schemars(range(min = 1, max = 100))]
    pub qual: Option<u32>,
    /// A operação que vira modificador, em `adicionar`.
    pub modificador: Option<String>,
    /// Os parâmetros dela, em `adicionar` e `trocar`.
    pub parametros: Option<Map<String, Value>>,
    /// Para que posição da pilha, em `mover`.
    #[schemars(range(min = 1, max = 100))]
    pub para: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Acao {
    Adicionar,
    /// Troca os parâmetros.
    Trocar,
    Ligar,
    Desligar,
    Mover,
    Duplicar,
    Tirar,
    /// Passa para a malha.
    Aplicar,
}

/// Se a operação pode ficar na pilha: mexe só na malha da própria peça.
fn serve(r: &Registro, op: &str, parametros: &Value) -> Result<(), String> {
    let c = r.chamar(op, parametros)?;
    let dentro = |d: &Dado| {
        matches!(
            d,
            Dado::Forma | Dado::Triangulos | Dado::Cor | Dado::Abertura
        )
    };
    if !c.contrato.altera.iter().all(dentro) || c.contrato.exige.contains(&Exigencia::ZonaLocal) {
        return Err(format!(
            "{op} não pode ser modificador: ela não age na peça inteira"
        ));
    }
    Ok(())
}

operacao! {
    Modificar: "modificar",
    "cuida da pilha de modificadores da peça: a malha original fica guardada",
    ["modificador", "pilha", "ligar", "desligar", "não destrutivo", "aplicar modificador"],
    altera [Dado::Arranjo, Dado::Forma, Dado::Triangulos, Dado::Cor, Dado::Abertura], exige [],
    ate 1000.0;

    const JA_DIZ_ONDE: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let r = Registro::default();
        let parametros = || Value::Object(self.parametros.clone().unwrap_or_default());
        for &i in alvo {
            let pilha = &mut cena.objetos[i].modificadores;
            let n = pilha.len();
            let lugar = |q: Option<u32>, campo: &str| -> Result<usize, String> {
                let q = q.ok_or(format!("falta {campo}"))? as usize;
                (1..=n).contains(&q).then(|| q - 1).ok_or_else(|| match n {
                    0 => "a peça não tem modificadores".into(),
                    _ => format!("{campo} = {q}, e a pilha vai de 1 a {n}"),
                })
            };
            match self.acao {
                Acao::Adicionar => {
                    let op = self.modificador.clone();
                    let op = op.ok_or("falta modificador: a operação que vai para a pilha")?;
                    serve(&r, &op, &parametros())?;
                    pilha.push(Modificador { op, parametros: parametros(), ligado: true });
                }
                Acao::Trocar => {
                    let q = lugar(self.qual, "qual")?;
                    serve(&r, &pilha[q].op, &parametros())?;
                    pilha[q].parametros = parametros();
                }
                Acao::Ligar => pilha[lugar(self.qual, "qual")?].ligado = true,
                Acao::Desligar => pilha[lugar(self.qual, "qual")?].ligado = false,
                Acao::Mover => {
                    let (de, para) = (lugar(self.qual, "qual")?, lugar(self.para, "para")?);
                    let m = pilha.remove(de);
                    pilha.insert(para, m);
                }
                Acao::Duplicar => {
                    let q = lugar(self.qual, "qual")?;
                    pilha.insert(q + 1, pilha[q].clone());
                }
                Acao::Tirar => drop(pilha.remove(lugar(self.qual, "qual")?)),
                Acao::Aplicar => {
                    let ate = self.qual.map(|_| lugar(self.qual, "qual")).transpose()?;
                    if !cena.objetos[i].tem_modificador() {
                        return Err("a peça não tem modificador ligado para aplicar".into());
                    }
                    fazer(&r, cena, i, ate.unwrap_or(usize::MAX))?;
                }
            }
        }
        com_modificadores(cena).map(drop)
    }
}
