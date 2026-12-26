//! Data e hora em texto, sem biblioteca. Sempre em UTC.

use std::time::{SystemTime, UNIX_EPOCH};

/// Agora, como `2026-12-26T18:30:00Z`.
pub fn agora() -> String {
    let s = SystemTime::now().duration_since(UNIX_EPOCH);
    em_texto(s.map_or(0, |d| d.as_secs()))
}

/// Segundos desde 1970 para texto.
pub fn em_texto(segundos: u64) -> String {
    let (mut dia, s) = (segundos / 86_400, segundos % 86_400);
    let bissexto = |a: u64| a.is_multiple_of(4) && !a.is_multiple_of(100) || a.is_multiple_of(400);
    let mut ano = 1970;
    while dia >= 365 + u64::from(bissexto(ano)) {
        dia -= 365 + u64::from(bissexto(ano));
        ano += 1;
    }
    let fevereiro = 28 + u64::from(bissexto(ano));
    let mut mes = 1;
    for tamanho in [31, fevereiro, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
        if dia < tamanho {
            break;
        }
        dia -= tamanho;
        mes += 1;
    }
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    format!("{ano}-{mes:02}-{:02}T{h:02}:{m:02}:{s:02}Z", dia + 1)
}
