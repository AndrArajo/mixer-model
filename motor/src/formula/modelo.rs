//! O texto com medidas dentro: `{aro:.1f}` vira 25.5, e trocar a medida refaz as letras.

use super::{Forma, Formula, Passo, Valores};
use crate::linha::Conta;

/// Quantas letras cabem num texto, já com os números no lugar.
const LETRAS: usize = 60;
/// O que um número pode precisar: com isto guardado, a medida se troca sem o arquivo da fonte.
pub(super) const DOS_NUMEROS: &str = "0123456789.-";
/// Casas guardadas por uma conta.
const CASAS: u32 = 9;
/// Maior número que se escreve sem perder casas.
const MAIOR: f64 = 1e9;

const EXEMPLO: &str = "Escreva como {aro}, {aro:.1f} ou {aro + 2 * folga(pino):.2f}; para a \
                       chave de verdade, {{ e }}";

enum Pedaco {
    Letras(String),
    /// A conta, como foi escrita, e quantas casas ela mostra.
    Medida(String, Conta, Option<u32>),
}

fn errado(porque: &str) -> String {
    let ponto = if porque.ends_with(['.', '?']) {
        ""
    } else {
        "."
    };
    format!("{porque}{ponto} {EXEMPLO}")
}

fn medida(dentro: &str) -> Result<Pedaco, String> {
    let (conta, casas) = match dentro.split_once(':') {
        None => (dentro, None),
        Some((c, f)) => {
            let n = f.strip_prefix('.').and_then(|f| f.strip_suffix('f'));
            let n = n.filter(|n| n.len() == 1).and_then(|n| n.parse().ok());
            let n = n.filter(|n| *n <= 6);
            let n = n.ok_or_else(|| {
                errado(&format!(
                    "não entendi o formato {f:?} em {{{dentro}}}: use de .0f a .6f"
                ))
            })?;
            (c, Some(n))
        }
    };
    let c = Conta::ler(conta).map_err(|e| errado(&format!("em {{{dentro}}}: {e}")))?;
    Ok(Pedaco::Medida(conta.trim().into(), c, casas))
}

fn ler(texto: &str) -> Result<Vec<Pedaco>, String> {
    let mut l = Vec::new();
    let mut solto = String::new();
    let mut resto = texto;
    while let Some(i) = resto.find(['{', '}']) {
        solto.push_str(&resto[..i]);
        let (chave, depois) = resto[i..].split_at(1);
        if let Some(r) = depois.strip_prefix(chave) {
            solto.push_str(chave);
            resto = r;
        } else if chave == "}" {
            return Err(errado("há uma } sem a { dela"));
        } else {
            let (dentro, r) = depois
                .split_once('}')
                .ok_or_else(|| errado("há uma { que não fecha"))?;
            l.push(Pedaco::Letras(std::mem::take(&mut solto)));
            l.push(medida(dentro)?);
            resto = r;
        }
    }
    solto.push_str(resto);
    l.push(Pedaco::Letras(solto));
    Ok(l)
}

/// O número com ponto. A metade sobe, como numa conta à mão: 0.15 com uma casa é 0.2.
fn em_letras(v: f64, casas: Option<u32>) -> String {
    let n = casas.unwrap_or(CASAS);
    let passo = 10_u64.pow(CASAS - n);
    let inteiro = ((v.abs() * 1e9).round() as u64 + passo / 2) / passo;
    let um = 10_u64.pow(n);
    let mut t = (inteiro / um).to_string();
    if n > 0 {
        t = format!("{t}.{:0c$}", inteiro % um, c = n as usize);
    }
    if casas.is_none() {
        t.truncate(t.trim_end_matches('0').trim_end_matches('.').len());
    }
    if v < 0.0 && inteiro > 0 {
        t.insert(0, '-');
    }
    t
}

fn cabe(texto: &str) -> Result<(), String> {
    let n = texto.chars().count();
    if n > LETRAS {
        return Err(format!("o texto tem {n} letras, e cabem até {LETRAS}"));
    }
    Ok(())
}

/// O texto com cada medida no lugar.
pub(super) fn preencher(texto: &str, v: &Valores) -> Result<String, String> {
    let mut fim = String::new();
    for p in ler(texto)? {
        match p {
            Pedaco::Letras(t) => fim.push_str(&t),
            Pedaco::Medida(escrita, c, casas) => {
                let n = v
                    .conta(&c)
                    .map_err(|e| errado(&format!("em {{{escrita}}}: {e}")))?;
                if n.abs() >= MAIOR {
                    return Err(format!(
                        "{{{escrita}}} dá {n}: é grande demais para escrever"
                    ));
                }
                fim.push_str(&em_letras(n, casas));
            }
        }
    }
    cabe(&fim)?;
    Ok(fim)
}

/// As contas que o texto usa.
pub(super) fn contas(texto: &str) -> Vec<String> {
    let l = ler(texto).unwrap_or_default().into_iter();
    l.filter_map(|p| match p {
        Pedaco::Medida(c, ..) => Some(c),
        Pedaco::Letras(_) => None,
    })
    .collect()
}

/// Chama `f` em cada texto, também nos de dentro de um conjunto.
fn cada_texto(
    l: &mut [Passo],
    f: &mut impl FnMut(&str, &mut bool) -> Result<(), String>,
) -> Result<(), String> {
    for p in l {
        match &mut p.forma {
            Forma::Texto {
                texto, preenche, ..
            } => f(texto, preenche)?,
            Forma::Conjunto { passos } => cada_texto(passos, f)?,
            _ => {}
        }
    }
    Ok(())
}

impl Formula {
    /// Marca os textos com chaves de uma fórmula que alguém acabou de escrever. A guardada
    /// antes disso existir não passa por aqui: nela a chave continua sendo só uma letra. `antes`
    /// é a que a peça já tinha: o texto que era literal nela continua literal.
    pub fn marcar_textos(&mut self, antes: Option<&Self>) -> Result<(), String> {
        let mut literais: Vec<String> = Vec::new();
        if let Some(a) = antes {
            cada_texto(&mut a.passos.clone(), &mut |t, preenche| {
                if !*preenche {
                    literais.push(t.into());
                }
                Ok(())
            })?;
        }
        cada_texto(&mut self.passos, &mut |t, preenche| {
            if !*preenche && literais.iter().any(|l| l == t) {
                return Ok(());
            }
            *preenche = t.contains(['{', '}']);
            if *preenche {
                ler(t).map(|_| ())
            } else {
                cabe(t)
            }
            .map_err(|e| format!("texto {t:?}: {e}"))
        })
    }
}
