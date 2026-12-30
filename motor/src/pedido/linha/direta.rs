//! A área que não vai em palavras: o código curto de uma já conferida (`A3`), um ponto exato da
//! malha ou o clique numa imagem que o motor gravou.

use super::{Area, letras::Fila, ordem::e_versao};
use crate::selecao::Modo;
use serde_json::{Map, Value, json};

#[derive(Clone, Debug, PartialEq)]
pub enum Direta {
    /// A área que o motor já mostrou com este código.
    Curta(u32),
    /// O vértice, a aresta ou a face mais perto deste ponto.
    Ponto {
        modo: Modo,
        em: [f64; 3],
    },
    /// O número de um vértice, aresta ou face, contado na versão `de`.
    Numero {
        modo: Modo,
        qual: usize,
        de: Option<String>,
    },
    Clique {
        em: [f64; 2],
        imagem: String,
    },
}

const MODOS: [(&str, &str, Modo); 3] = [
    ("vertice", "vértice", Modo::Vertice),
    ("aresta", "aresta", Modo::Aresta),
    ("face", "face", Modo::Face),
];

fn nomes(m: Modo) -> (&'static str, &'static str) {
    let l = MODOS.iter().find(|x| x.2 == m);
    l.map_or(("vertice", "vértice"), |x| (x.0, x.1))
}

/// `A3`, com o A maiúsculo ou não.
fn curta(t: &str) -> Option<u32> {
    let n = t.strip_prefix(['a', 'A'])?;
    n.parse()
        .ok()
        .filter(|_| n.bytes().all(|c| c.is_ascii_digit()))
}

impl Direta {
    /// Lê uma, se for o que vem na linha.
    pub(super) fn da_fila(f: &mut Fila) -> Result<Option<Self>, String> {
        if f.e_palavra(0)
            && let Some(n) = curta(f.escrito(0))
        {
            f.i += 1;
            return Ok(Some(Self::Curta(n)));
        }
        if f.come("ponto") {
            let em = f.ponto()?;
            return Ok(Some(Self::Ponto {
                modo: Modo::Vertice,
                em,
            }));
        }
        if f.come("clique") {
            let x = f.numero()?;
            f.exige(",", "entre os dois números do clique")?;
            let em = [x, f.numero()?];
            if !f.come("de") {
                return Err("faltou a imagem: clique 350,420 de \"frente.png\"".into());
            }
            let imagem = f.aspas().filter(|t| !t.trim().is_empty());
            let imagem = imagem.ok_or("a imagem do clique vai entre aspas")?;
            return Ok(Some(Self::Clique { em, imagem }));
        }
        let Some(&(_, nome, modo)) = MODOS.iter().find(|m| f.vem(m.0)) else {
            return Ok(None);
        };
        f.i += 1;
        // `vértice 10,5,30` é por lugar; `vértice 1234 de v03`, pelo número.
        if f.e_sinal(1, ",") || f.e_sinal(0, "-") {
            return Ok(Some(Self::Ponto {
                modo,
                em: f.ponto()?,
            }));
        }
        let n = f.numero()?;
        if n < 0.0 || n.fract() != 0.0 {
            return Err(format!("{nome} vai com o número dela ou com x,y,z"));
        }
        let mut de = None;
        if f.come("de") {
            if !e_versao(f.escrito(0)) {
                return Err(format!(
                    "depois de `de` vai a versão em que o número foi lido, e veio {}",
                    f.aqui()
                ));
            }
            de = Some(f.escrito(0).to_lowercase());
            f.i += 1;
        }
        Ok(Some(Self::Numero {
            modo,
            qual: n as usize,
            de,
        }))
    }

    pub(super) fn escrever(&self) -> String {
        let junto = |l: &[f64]| l.iter().map(f64::to_string).collect::<Vec<_>>().join(",");
        match self {
            Self::Curta(n) => format!("A{n}"),
            Self::Ponto {
                modo: Modo::Vertice,
                em,
            } => format!("ponto {}", junto(em)),
            Self::Ponto { modo, em } => format!("{} {}", nomes(*modo).1, junto(em)),
            Self::Numero { modo, qual, de } => {
                let de = de.as_ref().map_or(String::new(), |v| format!(" de {v}"));
                format!("{} {qual}{de}", nomes(*modo).1)
            }
            Self::Clique { em, imagem } => format!("clique {} de {}", junto(em), json!(imagem)),
        }
    }

    pub(super) fn em_json(&self) -> Value {
        match self {
            Self::Curta(n) => json!({"curta": n}),
            Self::Ponto { modo, em } => json!({"modo": nomes(*modo).0, "ponto": em}),
            Self::Numero { modo, qual, de } => match de {
                Some(v) => json!({"modo": nomes(*modo).0, "numero": qual, "de": v}),
                None => json!({"modo": nomes(*modo).0, "numero": qual}),
            },
            Self::Clique { em, imagem } => json!({"clique": em, "de": imagem}),
        }
    }

    /// O contrário de [`Direta::em_json`]. `None` é uma zona comum.
    pub(super) fn de_json(o: &Map<String, Value>) -> Option<Result<Area, String>> {
        let conhece = ["curta", "ponto", "numero", "clique"];
        if !conhece.iter().any(|k| o.contains_key(*k)) {
            return None;
        }
        let v = |k: &str| o.get(k).cloned().unwrap_or(Value::Null);
        let modo = || match o.get("modo").and_then(Value::as_str) {
            None => Some(Modo::Vertice),
            Some(m) => MODOS.iter().find(|x| x.0 == m).map(|x| x.2),
        };
        let numero = |v: Value| serde_json::from_value(v).ok();
        let de = v("de").as_str().map(str::to_owned);
        let lida = if o.contains_key("curta") {
            v("curta").as_u64().map(|n| Self::Curta(n as u32))
        } else if o.contains_key("ponto") {
            let em = serde_json::from_value(v("ponto")).ok();
            modo().zip(em).map(|(modo, em)| Self::Ponto { modo, em })
        } else if o.contains_key("numero") {
            let l = modo().zip(numero(v("numero")));
            l.map(|(modo, qual)| Self::Numero { modo, qual, de })
        } else {
            let em = serde_json::from_value(v("clique")).ok();
            em.zip(de).map(|(em, imagem)| Self::Clique { em, imagem })
        };
        let erro = || format!("não entendi a área {}", json!(o));
        Some(lida.map(Area::Direta).ok_or_else(erro))
    }
}
