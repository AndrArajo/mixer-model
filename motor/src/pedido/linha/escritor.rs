//! Escreve a linha a partir do pedido. O que não cabe em palavra simples vai entre aspas ou em
//! JSON, e por isso nada se perde.

use super::{
    Area, Casa, Condicao, DO_PROBLEMA, Linha, Lugar, Passo, Senao, esfera,
    leitor::valor,
    letras::{Fila, Tipo},
    ordem::e_versao,
};
use crate::{regiao::Forma, zona::Zona};
use serde_json::{Map, Value, json};

pub(super) fn escrever(l: &Linha, casa: &Casa) -> String {
    let mut passos = Vec::new();
    let mut atual: Option<&Lugar> = None;
    for p in &l.passos {
        let mut t = String::new();
        if casa.usa_area(p.operacao, &p.nome) && p.lugar.as_ref() != atual {
            t = p.lugar.as_ref().map_or("sem área: ".into(), lugar);
            atual = p.lugar.as_ref();
        }
        passos.push(t + &acao(p, casa));
    }
    let mut t = passos.join("; ");
    if l.simular {
        t.insert_str(0, "simular ");
    }
    for (k, m) in &l.aceitar {
        t += &format!(" aceitando {k} {}", json!(m));
    }
    if let Some(p) = &l.perfil {
        t += &format!(" usando perfil={}", um(&json!(p)));
    }
    if let Some(p) = &l.porque {
        t += &format!(" porque {}", json!(p));
    }
    if l.imagem {
        t += " com imagem";
        if l.sem_sombra {
            t += " sem sombra";
        }
    }
    if !l.resto.is_empty() {
        t += &format!(" guardando {}", json!(l.resto));
    }
    t
}

/// A área, como se escreve depois de `em`.
pub(crate) fn area_escrita(z: &Zona) -> String {
    let ponto = |p: &[f64; 3]| p.map(|c| c.to_string()).join(",");
    match z {
        Zona::Tudo => "tudo".into(),
        Zona::Area(t) => json!(t).to_string(),
        Zona::Nome(n) => format!("região {}", json!(n)),
        Zona::Forma(Forma::Caixa { min, max }) => {
            format!("caixa {} até {}", ponto(min), ponto(max))
        }
        z => match esfera(z) {
            Some((c, r)) => format!("bola {} raio {r}", ponto(&c)),
            None => z.em_json().to_string(),
        },
    }
}

pub(crate) fn lugar(l: &Lugar) -> String {
    let mut t = match &l.area {
        Area::Partes => "em partes".into(),
        Area::Direta(d) => format!("em {}", d.escrever()),
        Area::Zona(z) => format!("em {}", area_escrita(z)),
    };
    if let Some(c) = &l.onde {
        t += &format!(" onde {c}");
    }
    if let Some(e) = &l.espera {
        // Espera com parêntese ou aspas no meio não se separa sozinha.
        let limpa = e.trim() == e && !e.is_empty() && !e.contains(['(', ')', '"', '“', '{', '[']);
        t += &if limpa {
            format!(" ({e})")
        } else {
            format!(" ({})", json!(e))
        };
    }
    t + ": "
}

fn acao(p: &Passo, casa: &Casa) -> String {
    let mut t = uma(p.operacao, &p.nome, &p.campos, casa);
    for s in &p.senao {
        t += &match s {
            Senao::Perguntar => " senão perguntar".into(),
            Senao::Campos(c) => format!(" senão{}", campos(c, None)),
            Senao::Acao {
                operacao,
                nome,
                campos,
            } => format!(" senão {}", uma(*operacao, nome, campos, casa)),
        };
    }
    t
}

/// A ação sozinha, sem área nem plano B.
pub(super) fn uma_acao(p: &Passo) -> String {
    match frase(&p.nome, &p.campos).filter(|_| !p.operacao) {
        Some((t, _)) => t,
        None => p.nome.clone() + &campos(&p.campos, None),
    }
}

/// As ações que se escrevem como uma frase, com o campo que ela já diz. O contrário fica em
/// `leitor::frase`.
fn frase(nome: &str, dela: &Map<String, Value>) -> Option<(String, Vec<&'static str>)> {
    let texto = |k: &str| dela.get(k).and_then(Value::as_str);
    Some(match nome {
        "igualar" => {
            let com = dela.get("cor") == Some(&json!(true));
            let cor = if com { " com cor" } else { "" };
            (
                format!("igual a {}{cor}", json!(texto("de")?)),
                if com { vec!["de", "cor"] } else { vec!["de"] },
            )
        }
        "ir_para" => {
            let l: Option<Vec<String>> = (dela.get("ponto")?.as_array()?.iter())
                .map(|v| v.as_f64().map(|n| n.to_string()))
                .collect();
            let l = l.filter(|l| l.len() == 3)?;
            (format!("ir para {}", l.join(",")), vec!["ponto"])
        }
        "como" => {
            let v = texto("versao").filter(|v| e_versao(v))?;
            (format!("como em {v}"), vec!["versao"])
        }
        "deitar" => {
            let com = texto("face").map(|f| format!(" com {}", json!(f)));
            let t = format!(
                "deitar {}{} na mesa",
                json!(texto("peca")?),
                com.unwrap_or_default()
            );
            (t, vec!["peca", "face"])
        }
        "consertar" => {
            let c = Condicao::ler_com(texto("onde")?, &DO_PROBLEMA).ok()?;
            (format!("consertar problemas onde {c}"), vec!["onde"])
        }
        "aumentar" => match (dela.get("porcento"), dela.get("mm")) {
            (Some(Value::Number(n)), _) => (format!("aumentar {n}%"), vec!["porcento"]),
            (_, Some(Value::Number(n))) => (format!("aumentar {n} mm"), vec!["mm"]),
            _ => return None,
        },
        _ => return None,
    })
}

fn uma(operacao: bool, nome: &str, dela: &Map<String, Value>, casa: &Casa) -> String {
    if !operacao && let Some((t, ditos)) = frase(nome, dela) {
        let mut resto = dela.clone();
        resto.retain(|k, _| !ditos.contains(&k.as_str()));
        return t + &campos(&resto, None);
    }
    let mut t = nome.to_owned();
    if operacao && casa.pedido(nome).is_some() {
        t.insert_str(0, "operação ");
    }
    let solto = casa.soltos(operacao, nome);
    let palavras = |v: &Value| {
        let l: Option<Vec<&str>> = v.as_array()?.iter().map(Value::as_str).collect();
        let l = l.filter(|l| !l.is_empty() && l.iter().all(|t| palavra(t) && !e_final(t)))?;
        Some(l.join(" "))
    };
    let solto = solto.and_then(|k| Some((k, palavras(dela.get(k)?)?)));
    if let Some((_, l)) = &solto {
        t += &format!(" {l}");
    }
    t + &campos(dela, solto.map(|s| s.0))
}

/// Os campos, menos o que já foi escrito solto.
fn campos(dela: &Map<String, Value>, solto: Option<&str>) -> String {
    let mut t = String::new();
    let mut estranhos = Map::new();
    for (k, v) in dela {
        if solto == Some(k) {
            continue;
        }
        if palavra(k) {
            t += &format!(" {k}={}", escrever_valor(v));
        } else {
            estranhos.insert(k.clone(), v.clone());
        }
    }
    if !estranhos.is_empty() {
        t += &format!(" {}", json!(estranhos));
    }
    t
}

fn e_final(t: &str) -> bool {
    [
        "aceitando",
        "usando",
        "porque",
        "com",
        "guardando",
        "senão",
        "senao",
    ]
    .contains(&t.to_lowercase().as_str())
}

/// Se o texto é uma palavra só, das que não precisam de aspas.
fn palavra(t: &str) -> bool {
    Fila::nova(t).is_ok_and(|f| {
        matches!(f.letra(0), Some(l) if l.tipo == Tipo::Palavra && l.de == 0 && l.ate == t.len())
    })
}

/// O valor que a linha lê neste texto, se ele for inteiro um valor.
fn lido(t: &str) -> Option<Value> {
    let mut f = Fila::nova(t).ok()?;
    let v = valor(&mut f).ok()?;
    f.acabou().then_some(v)
}

/// O jeito mais simples de escrever que volta igual.
pub(super) fn um(v: &Value) -> String {
    let simples = match v {
        Value::Bool(true) => "sim".into(),
        Value::Bool(false) => "não".into(),
        Value::Null => "nulo".into(),
        Value::String(t) => t.clone(),
        v => return v.to_string(),
    };
    if lido(&simples).as_ref() == Some(v) {
        simples
    } else {
        v.to_string()
    }
}

pub(super) fn escrever_valor(v: &Value) -> String {
    let Value::Array(l) = v else { return um(v) };
    let t = l.iter().map(um).collect::<Vec<_>>().join(",");
    if lido(&t).as_ref() == Some(v) {
        t
    } else {
        v.to_string()
    }
}
