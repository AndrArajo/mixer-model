//! A linha pronta de uma opção: o que o motor sugere quando recusa vira o próximo pedido, sem
//! ninguém escrever tudo de novo.

use super::{Area, Casa, Linha, leitor, letras::Fila, letras::Tipo};
use crate::contrato::Registro;
use serde_json::Value;
use std::ops::Range;

/// A linha com esta saída no passo que não deu. Só há uma quando a saída diz o que trocar, como
/// em `ate=1.2 passa` ou `consertar quais=seguros antes`; "uma área menor" é com a pessoa.
pub fn pronta(linha: &Linha, passo: usize, saida: &str, registro: &Registro) -> Option<Linha> {
    let casa = Casa { registro };
    let mut nova = linha.clone();
    let alvo = nova.passos.get_mut(passo)?;
    if let Some(antes) = saida.strip_suffix(" antes") {
        // `engrossar "capa" ate=1.2`: a área é a do passo que não deu.
        let mut f = Fila::nova(antes).ok()?;
        let nome = f.escrito(0).to_owned();
        f.i += 1;
        let da_area = f.aspas().is_some();
        let resto = &antes[f.letra(0)?.de..];
        let mut p = leitor::uma_acao(&format!("{nome} {resto}"), &casa).ok()?;
        if da_area {
            let lugar = alvo.lugar.clone()?;
            // Com condição, a área certa é a que ela pegou, e isso só o motor sabe.
            if lugar.onde.is_some() || lugar.area == Area::Partes {
                return None;
            }
            p.lugar = Some(lugar);
        }
        nova.passos.insert(passo, p);
        return Some(nova);
    }
    let mut f = Fila::nova(saida).ok()?;
    let mut trocou = false;
    while f.e_palavra(0) && f.e_sinal(1, "=") {
        let k = f.escrito(0).to_owned();
        f.i += 2;
        // `corte=curvo, que segue a borda`: a vírgula já é a explicação.
        let v = um_valor(&mut f)?;
        alvo.campos.insert(k, v);
        // Quem escolheu um valor já respondeu no lugar do plano B.
        alvo.senao.clear();
        trocou = true;
    }
    trocou.then_some(nova)
}

fn um_valor(f: &mut Fila) -> Option<Value> {
    let l = f.letra(0)?;
    let v = match &l.tipo {
        Tipo::Numero => serde_json::from_str(f.escrito(0)).ok()?,
        Tipo::Palavra => match f.escrito(0) {
            "sim" | "true" => Value::Bool(true),
            "não" | "false" => Value::Bool(false),
            t => t.into(),
        },
        Tipo::Texto(t) => t.as_str().into(),
        Tipo::Json(v) => v.clone(),
        Tipo::Sinal => return None,
    };
    f.i += 1;
    Some(v)
}

/// Cada texto entre aspas da linha e onde ele termina, sem a aspa. É onde se diz a opção de uma
/// área que servia para mais de uma.
pub fn areas(linha: &str) -> Vec<(String, Range<usize>)> {
    let Ok(mut f) = Fila::nova(linha) else {
        return vec![];
    };
    let mut l = Vec::new();
    while let Some(x) = f.letra(0) {
        if let Tipo::Texto(t) = &x.tipo {
            let aspa = |c: Option<char>| c.map_or(1, char::len_utf8);
            let escrito = &linha[x.de..x.ate];
            let dentro = x.de + aspa(escrito.chars().next())..x.ate - aspa(escrito.chars().last());
            l.push((t.clone(), dentro));
        }
        f.i += 1;
    }
    l
}
