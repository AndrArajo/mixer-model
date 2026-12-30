//! Vários valores numa linha só: `simular em "capa": engrossar ate={1.2 | 1.6}` vira uma linha
//! para cada valor. A troca é no texto, e por isso serve em qualquer lugar da linha.

/// Quantas linhas saem de uma só, no máximo.
pub const MAIOR: usize = 12;

/// Onde estão as chaves de uma escolha e o que há entre elas. Um JSON também usa chaves, mas
/// tem aspas ou dois-pontos dentro.
fn escolha(t: &str) -> Option<(usize, usize, Vec<&str>)> {
    let mut de = None;
    for (i, c) in t.char_indices() {
        match (c, de) {
            ('{', _) => de = Some(i),
            ('}', Some(d)) => {
                let dentro = &t[d + 1..i];
                if dentro.contains('|') && !dentro.contains(['"', ':', '[']) {
                    let l = dentro.split('|').map(str::trim).collect();
                    return Some((d, i + 1, l));
                }
                de = None;
            }
            _ => {}
        }
    }
    None
}

/// Cada linha que esta quer dizer, com os valores que a distinguem. Vazio: não há escolha.
pub fn variantes(texto: &str) -> Result<Vec<(String, String)>, String> {
    let mut l = vec![(Vec::<String>::new(), texto.trim().to_owned())];
    while escolha(&l[0].1).is_some() {
        let mut nova = Vec::new();
        for (ditos, t) in &l {
            let Some((de, ate, valores)) = escolha(t) else {
                continue;
            };
            for v in valores {
                if v.is_empty() {
                    return Err("há um valor vazio entre as chaves: escreva {1.2 | 1.6}".into());
                }
                let mut ditos = ditos.clone();
                ditos.push(v.into());
                nova.push((ditos, format!("{}{v}{}", &t[..de], &t[ate..])));
            }
        }
        if nova.len() > MAIOR {
            return Err(format!(
                "são {} opções, e cabem {MAIOR}: cada uma leva o tempo de um pedido inteiro",
                nova.len()
            ));
        }
        l = nova;
    }
    if l[0].0.is_empty() {
        return Ok(vec![]);
    }
    Ok(l.into_iter().map(|(d, t)| (d.join(", "), t)).collect())
}
