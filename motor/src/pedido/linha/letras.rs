//! Corta a linha em palavras, números, textos entre aspas, JSON e sinais, e anda por eles.
//! Cada pedaço lembra onde estava, para o erro mostrar o lugar.

use crate::frase::limpo;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Tipo {
    Palavra,
    Numero,
    /// O que estava entre aspas, já sem elas.
    Texto(String),
    Json(Value),
    Sinal,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Letra {
    pub tipo: Tipo,
    pub de: usize,
    pub ate: usize,
}

/// O fim do número que começa em `t`, sem sinal na frente.
fn numero(t: &str) -> usize {
    let b = t.as_bytes();
    let digitos = |mut i: usize| {
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        i
    };
    let mut i = digitos(0);
    if b.get(i) == Some(&b'.') && digitos(i + 1) > i + 1 {
        i = digitos(i + 1);
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        let j = i + 1 + usize::from(matches!(b.get(i + 1), Some(b'+' | b'-')));
        if digitos(j) > j {
            i = digitos(j);
        }
    }
    i
}

/// O fim da palavra que começa em `t`. Ponto, barra e hífen só entram no meio dela.
fn palavra(t: &str) -> usize {
    let mut fim = 0;
    for (k, c) in t.char_indices() {
        let meio = "./-".contains(c) && t[k + 1..].starts_with(|c: char| c.is_alphanumeric());
        if !(c.is_alphanumeric() || c == '_' || meio) {
            break;
        }
        fim = k + c.len_utf8();
    }
    fim
}

/// O fim do texto entre aspas que começa em `t`, com as duas aspas.
fn aspas(t: &str) -> Option<usize> {
    let mut escapa = false;
    for (k, c) in t.char_indices().skip(1) {
        match c {
            _ if escapa => escapa = false,
            '\\' => escapa = true,
            '"' => return Some(k + 1),
            _ => {}
        }
    }
    None
}

fn cortar(t: &str) -> Result<Vec<Letra>, String> {
    let mut l: Vec<Letra> = Vec::new();
    let mut i = 0;
    while let Some(c) = t[i..].chars().next() {
        let resto = &t[i..];
        if c.is_whitespace() {
            i += c.len_utf8();
            continue;
        }
        // Depois de um valor, `-` é conta; no começo de um, é o sinal do número.
        let depois_de_valor = l.last().is_some_and(|x| match &x.tipo {
            Tipo::Sinal => t[x.de..x.ate] == *")",
            _ => true,
        });
        let menos = usize::from(c == '-' && !depois_de_valor);
        let (tipo, usou) = if resto[menos..].starts_with(|c: char| c.is_ascii_digit()) {
            let n = menos + numero(&resto[menos..]);
            // `1.6mm` e `3x` são palavras: quem lê o campo sabe o que fazer com elas.
            match palavra(&resto[n..]) {
                0 => (Tipo::Numero, n),
                m => (Tipo::Palavra, n + m),
            }
        } else if c.is_alphabetic() || c == '_' {
            (Tipo::Palavra, palavra(resto))
        } else if c == '"' {
            let n = aspas(resto).ok_or("faltou fechar as aspas")?;
            let s = serde_json::from_str(&resto[..n])
                .map_err(|_| format!("não entendi o texto {}", &resto[..n]))?;
            (Tipo::Texto(s), n)
        } else if c == '“' {
            let n = resto.find('”').ok_or("faltou fechar as aspas")?;
            (
                Tipo::Texto(resto[c.len_utf8()..n].into()),
                n + '”'.len_utf8(),
            )
        } else if c == '{' || c == '[' {
            let mut lidos = serde_json::Deserializer::from_str(resto).into_iter::<Value>();
            let v = lidos.next().and_then(Result::ok);
            let v =
                v.ok_or_else(|| format!("não entendi o JSON que começa em {}", trecho(resto)))?;
            (Tipo::Json(v), lidos.byte_offset())
        } else {
            let dois = ["<=", ">=", "!="].iter().any(|s| resto.starts_with(s));
            (Tipo::Sinal, if dois { 2 } else { c.len_utf8() })
        };
        l.push(Letra {
            tipo,
            de: i,
            ate: i + usou,
        });
        i += usou;
    }
    Ok(l)
}

/// Um pedaço curto, para o erro.
fn trecho(t: &str) -> String {
    const CABEM: usize = 40;
    if t.chars().count() <= CABEM {
        return format!("`{t}`");
    }
    format!("`{}...`", t.chars().take(CABEM).collect::<String>())
}

/// A linha cortada e o ponto em que a leitura está.
pub(crate) struct Fila<'a> {
    pub texto: &'a str,
    l: Vec<Letra>,
    pub i: usize,
}

impl<'a> Fila<'a> {
    pub fn nova(texto: &'a str) -> Result<Self, String> {
        Ok(Self {
            texto,
            l: cortar(texto)?,
            i: 0,
        })
    }

    pub fn letra(&self, mais: usize) -> Option<&Letra> {
        self.l.get(self.i + mais)
    }

    /// Como está escrito o pedaço que vem daqui a `mais`.
    pub fn escrito(&self, mais: usize) -> &'a str {
        self.letra(mais).map_or("", |x| &self.texto[x.de..x.ate])
    }

    /// Como estava escrito o pedaço que acabou de passar.
    pub fn escrito_antes(&self) -> String {
        let x = self.i.checked_sub(1).and_then(|i| self.l.get(i));
        x.map_or(String::new(), |x| self.texto[x.de..x.ate].into())
    }

    pub fn acabou(&self) -> bool {
        self.i >= self.l.len()
    }

    /// O que vem, para o erro.
    pub fn aqui(&self) -> String {
        self.letra(0)
            .map_or("o fim da linha".into(), |x| trecho(&self.texto[x.de..]))
    }

    pub fn e_palavra(&self, mais: usize) -> bool {
        matches!(self.letra(mais), Some(x) if x.tipo == Tipo::Palavra)
    }

    /// Se vem esta palavra, sem olhar acento nem maiúscula. `campo=` nunca é palavra da linha.
    pub fn vem(&self, p: &str) -> bool {
        self.e_palavra(0) && limpo(self.escrito(0)) == p && !self.e_sinal(1, "=")
    }

    pub fn come(&mut self, p: &str) -> bool {
        let tem = self.vem(p);
        self.i += usize::from(tem);
        tem
    }

    pub fn e_sinal(&self, mais: usize, s: &str) -> bool {
        matches!(self.letra(mais), Some(x) if x.tipo == Tipo::Sinal) && self.escrito(mais) == s
    }

    pub fn sinal(&mut self, s: &str) -> bool {
        let tem = self.e_sinal(0, s);
        self.i += usize::from(tem);
        tem
    }

    pub fn exige(&mut self, s: &str, onde: &str) -> Result<(), String> {
        if self.sinal(s) {
            return Ok(());
        }
        Err(format!("faltou `{s}` {onde}, antes de {}", self.aqui()))
    }

    /// O próximo texto entre aspas, se for um.
    pub fn aspas(&mut self) -> Option<String> {
        let Some(Tipo::Texto(t)) = self.letra(0).map(|x| &x.tipo) else {
            return None;
        };
        let t = t.clone();
        self.i += 1;
        Some(t)
    }

    /// O número que vem, com ponto nos decimais.
    pub fn numero(&mut self) -> Result<f64, String> {
        // Depois de uma palavra, como em `caixa -2,0,1`, o menos vem separado.
        let menos = usize::from(self.e_sinal(0, "-"));
        let certo = matches!(self.letra(menos), Some(x) if x.tipo == Tipo::Numero);
        let n = self.escrito(menos).parse::<f64>().ok();
        let n = n.filter(|n| certo && n.is_finite());
        let n = n.ok_or_else(|| format!("esperava um número, e veio {}", self.aqui()))?;
        self.i += menos + 1;
        Ok(if menos == 1 { -n } else { n })
    }

    /// `10,5,30`: um ponto na figura.
    pub fn ponto(&mut self) -> Result<[f64; 3], String> {
        let mut p = [0.0; 3];
        for (k, c) in p.iter_mut().enumerate() {
            if k > 0 {
                self.exige(",", "entre os três números do ponto")?;
            }
            *c = self.numero()?;
        }
        Ok(p)
    }
}
