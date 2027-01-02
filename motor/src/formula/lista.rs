//! As medidas das peças por fórmula de uma figura, uma a uma: quanto valem, de que conta saem,
//! de onde vieram e se alguém confirmou.

use super::{Cota, Num, Valores, mudar::unidade};
use crate::{
    Cena,
    medida::{Fonte, Medidas},
};

/// Uma medida de uma peça por fórmula.
#[derive(Clone, Debug, PartialEq)]
pub struct DaPeca {
    pub peca: String,
    pub nome: String,
    pub valor: f64,
    /// A conta de que o valor sai. Sem ela, é um número escrito.
    pub conta: Option<String>,
    /// Sem ela, ninguém disse de onde o número veio.
    pub fonte: Option<Fonte>,
    pub encaixe: bool,
    /// Na peça ou, com o mesmo valor, no trabalho.
    pub confirmada: bool,
}

impl DaPeca {
    pub fn em_texto(&self) -> String {
        let valor = (self.valor * 1000.0).round() / 1000.0;
        let mut t = format!(
            "{}: {}: {valor}{}",
            self.peca,
            self.nome,
            unidade(&self.nome)
        );
        if let Some(c) = &self.conta {
            t += &format!(" = {c}");
        }
        let Some(f) = self.fonte else {
            return t + if self.conta.is_some() {
                ""
            } else {
                ", sem origem"
            };
        };
        let certa = if self.confirmada {
            "confirmada"
        } else {
            "sem confirmar"
        };
        t += &format!(", {}, {certa}", f.em_texto());
        t + if self.encaixe { ", de encaixe" } else { "" }
    }

    /// O que dizer a quem quer confirmar esta medida pelo trabalho, onde ela não está.
    pub fn como_confirmar(&self) -> String {
        let (nome, peca) = (&self.nome, &self.peca);
        if self.fonte.is_none() {
            return format!(
                "a medida {nome} é da peça {peca} e não tem origem: não há o que confirmar"
            );
        }
        format!(
            "a medida {nome} é da peça {peca}, e não do trabalho. Confirme com o pedido \
             `trocar peca={peca:?} confirmar={nome}`"
        )
    }
}

impl Cena {
    /// As medidas de todas as peças por fórmula, na ordem das peças. `do_trabalho` também
    /// confirma, como na hora de exportar.
    pub fn medidas_das_pecas(&self, do_trabalho: &Medidas) -> Result<Vec<DaPeca>, String> {
        let mut l = Vec::new();
        for o in &self.objetos {
            let Some(f) = &o.formula else { continue };
            let valores = Valores::novos(f).map_err(|e| format!("{}: {e}", o.nome))?;
            // A que vem de outra peça já está na lista, na peça dela.
            for (nome, cota) in f.medidas.iter().filter(|m| f.tem_propria(m.0)) {
                let valor = valores.medidas[nome];
                let origem = match cota {
                    Cota::So(_) => None,
                    Cota::Com(c) => Some(c),
                };
                let conta = match cota.num() {
                    Num::Valor(_) => None,
                    Num::Conta(t) => Some(t.clone()),
                };
                let la = do_trabalho.get(nome);
                let la = la.is_some_and(|m| m.confirmada && (m.valor_mm - valor).abs() < 1e-9);
                l.push(DaPeca {
                    peca: o.nome.clone(),
                    nome: nome.clone(),
                    valor,
                    fonte: origem.map(|c| c.fonte),
                    encaixe: origem.is_some_and(|c| c.encaixe),
                    confirmada: origem.is_some_and(|c| c.confirmada || (la && conta.is_none())),
                    conta,
                });
            }
        }
        Ok(l)
    }
}
