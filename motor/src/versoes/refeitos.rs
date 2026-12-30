//! Os passos de umas versões, feitos de novo em cima de outra. Para no primeiro que não couber.

use crate::{plano::Plano, sessao::Sessao, trabalho::Trabalho, verbos::Recusa};
use serde_json::Value;

/// As versões de `de` até `ate`, uma nascida da outra, da mais velha para a mais nova.
fn cadeia(t: &Trabalho, de: &str, ate: &str) -> Result<Vec<String>, String> {
    t.versao(de)?;
    let mut l = vec![ate.to_owned()];
    while l.last().is_some_and(|v| v != de) {
        let v = t.versao(&l[l.len() - 1])?;
        let base = v.base.clone();
        l.push(base.ok_or_else(|| format!("a {ate} não veio da {de}"))?);
    }
    l.reverse();
    Ok(l)
}

/// O pedido de cada tentativa que valeu em cada versão.
fn pedidos(t: &Trabalho, versoes: &[String]) -> Result<Vec<(String, Value)>, String> {
    let mut l = Vec::new();
    for v in versoes {
        let dela = &t.versao(v)?.tentativas;
        if dela.is_empty() {
            return Err(format!(
                "a {v} não veio de um pedido: não há passo para refazer"
            ));
        }
        for n in dela {
            let feita = t.tentativas().find(|x| x.numero == *n);
            let feita =
                feita.ok_or_else(|| format!("a tentativa {n} da {v} sumiu do histórico"))?;
            if feita.plugin.is_some() || feita.pedido["operacoes"].is_null() {
                return Err(format!(
                    "a {v} trouxe uma figura de fora do motor: esse passo não se refaz"
                ));
            }
            l.push((v.clone(), feita.pedido.clone()));
        }
    }
    Ok(l)
}

/// Refaz na sessão, que passa para a versão `sobre`. Diz cada passo que coube. O erro de dentro é
/// a recusa: a sessão volta para onde estava.
pub fn refazer_passos(
    s: &mut Sessao,
    [de, ate, sobre]: [&str; 3],
) -> Result<Result<Vec<String>, Recusa>, String> {
    let versoes = cadeia(&s.trabalho, de, ate)?;
    let l = pedidos(&s.trabalho, &versoes)?;
    let estava = s.trabalho.estado.atual.clone();
    s.ir(sobre)?;
    s.seguindo = true;
    let mut feitos = Vec::new();
    for (i, (v, pedido)) in l.iter().enumerate() {
        let r = Plano::ler_com(pedido, &s.trabalho.config).and_then(|p| s.corrigir(&p));
        let motivo = match &r {
            Ok(r) if r.motivos.is_empty() => {
                feitos.push(format!("{v}: {}", r.nome));
                continue;
            }
            Ok(r) => r.motivos.join("; "),
            Err(e) => e.clone(),
        };
        s.seguindo = false;
        s.largar()?;
        s.ir(&estava)?;
        let mut saidas = vec!["mudar esse passo e pedir os outros um a um".to_owned()];
        // Até o último que coube, quando ele fecha uma versão.
        let antes = (i > 0).then(|| l[i - 1].0.as_str()).filter(|a| a != v);
        if let Some(a) = antes {
            saidas.insert(0, format!("refazer passos de {de} até {a} sobre {sobre}"));
        }
        return Ok(Err(Recusa {
            motivo: format!(
                "couberam {} de {}; parou no passo da {v}: {motivo}",
                feitos.len(),
                l.len()
            ),
            saidas,
        }));
    }
    s.seguindo = false;
    Ok(Ok(feitos))
}
