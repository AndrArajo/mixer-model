//! Escolhe as partes da figura que passam na condição de uma linha, como `parede < 0.8`, e
//! devolve a área delas em palavras, que qualquer pedido entende.

use super::uma::{Uma, mapa, separar};
use crate::{
    Cena,
    guia::Guia,
    linha::{self, CAMPOS, Condicao, Lugar, Medida, Nomes},
    terreno::Terreno,
    verbos::Recusa,
    zona::Zona,
};
use std::cell::RefCell;

/// O que a condição pegou.
#[derive(Clone, Debug, PartialEq)]
pub struct Escolha {
    pub zona: Zona,
    /// Para a resposta: a condição, quantas passaram e quais.
    pub nota: String,
}

/// De quanto a quanto vai cada número da condição, para quem errou o limite.
fn faixas(c: &Condicao, l: &[Uma]) -> Result<Vec<String>, String> {
    let mut sai = Vec::new();
    for campo in CAMPOS.iter().filter(|k| !k.texto && c.usa(k.nome)) {
        let (mut a, mut b) = (f64::INFINITY, f64::NEG_INFINITY);
        for u in l {
            let n = u.numero(campo)?;
            if n.is_finite() {
                (a, b) = (a.min(n), b.max(n));
            }
        }
        if a <= b {
            let t = format!("{} vai de {a:.2} a {b:.2} {}", campo.nome, campo.unidade);
            sai.push(t.trim_end().into());
        }
    }
    Ok(sai)
}

/// `posta` é a figura com as peças no lugar. `lugar` precisa ter condição.
pub fn escolher(
    lugar: &Lugar,
    condicao: &Condicao,
    posta: &Cena,
    guia: &Guia,
    nomes: &Nomes,
) -> Result<Escolha, Recusa> {
    let mapa = mapa(guia)?;
    let t = Terreno::novo(posta);
    let achadas = mapa.achar(&t);
    let dentro = match &lugar.area {
        linha::Area::Partes => t.tudo(),
        linha::Area::Zona(z) => guia.faces(z, posta)?,
        linha::Area::Direta(_) => {
            return Err("um código, ponto ou clique não vai com `onde`: use um ou o outro".into());
        }
    };
    let areas = RefCell::default();
    let partes = separar(&achadas, &dentro);
    let mut inteiras = true;
    let (mut boas, mut todas) = (Vec::new(), Vec::new());
    for (codigo, (faces, inteira)) in partes {
        let u = Uma {
            t: &t,
            guia,
            nome: mapa.chamar(codigo),
            codigo: Some(codigo),
            faces,
            areas: &areas,
            medidas: RefCell::default(),
        };
        if condicao.vale(&u, &|n| nomes.valor(n))? {
            boas.push((codigo, u.mm2(|_, _| true)));
            inteiras &= inteira;
        }
        todas.push(u);
    }
    if boas.is_empty() {
        return Err(Recusa {
            motivo: format!("nenhuma das {} partes passa em `{condicao}`", todas.len()),
            saidas: faixas(condicao, &todas)?,
        });
    }
    let l: Vec<String> = boas.iter().map(|b| format!("parte {}", b.0)).collect();
    let l = l.join(" + ");
    let palavras = match &lugar.area {
        _ if inteiras => l,
        linha::Area::Zona(Zona::Area(a) | Zona::Nome(a)) => format!("({a}) & ({l})"),
        _ => {
            return Err(Recusa {
                motivo: "a condição escolhe partes inteiras, e a área em números corta uma no meio"
                    .into(),
                saidas: vec!["dizer a área em palavras, ou `em partes onde ...`".into()],
            });
        }
    };
    boas.sort_by(|a, b| b.1.total_cmp(&a.1));
    const CABEM: usize = 5;
    let mut quais: Vec<String> = boas
        .iter()
        .take(CABEM)
        .map(|&(c, mm)| match mapa.nome_de(c) {
            Some(n) => format!("{n} (parte {c}, {mm:.0} mm²)"),
            None => format!("parte {c} ({mm:.0} mm²)"),
        })
        .collect();
    if boas.len() > CABEM {
        quais.push(format!("e mais {}", boas.len() - CABEM));
    }
    Ok(Escolha {
        zona: Zona::Area(palavras),
        nota: format!(
            "{condicao}: {} de {} partes: {}",
            boas.len(),
            todas.len(),
            quais.join(", ")
        ),
    })
}
