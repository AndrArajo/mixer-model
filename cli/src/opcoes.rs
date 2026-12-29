//! Separa o que veio na linha de comando.

use std::str::FromStr;

/// Argumentos soltos e opções com `--`.
pub struct Opcoes<'a> {
    pub livres: Vec<&'a str>,
    pares: Vec<(&'a str, &'a str)>,
    chaves: Vec<&'a str>,
}

impl<'a> Opcoes<'a> {
    /// `com_valor` e `sem_valor` são as opções aceitas. Outra é erro, para um
    /// nome errado não passar em silêncio.
    pub fn ler(args: &[&'a str], com_valor: &[&str], sem_valor: &[&str]) -> Result<Self, String> {
        let mut o = Self {
            livres: Vec::new(),
            pares: Vec::new(),
            chaves: Vec::new(),
        };
        let mut resto = args.iter();
        while let Some(&a) = resto.next() {
            let Some(nome) = a.strip_prefix("--") else {
                o.livres.push(a);
                continue;
            };
            // O valor vem depois ou colado: `--z -2,2` e `--z=-2,2`.
            let (nome, colado) = match nome.split_once('=') {
                Some((n, v)) => (n, Some(v)),
                None => (nome, None),
            };
            if sem_valor.contains(&nome) {
                if colado.is_some() {
                    return Err(format!("--{nome} não leva valor"));
                }
                o.chaves.push(nome);
            } else if com_valor.contains(&nome) {
                let v = colado.or_else(|| resto.next().copied());
                let v = v.ok_or(format!("falta o valor de --{nome}"))?;
                o.pares.push((nome, v));
            } else {
                let aceitas: Vec<String> = com_valor
                    .iter()
                    .chain(sem_valor)
                    .map(|n| format!("--{n}"))
                    .collect();
                return Err(format!(
                    "não conheço --{nome}. Aceito: {}",
                    aceitas.join(" ")
                ));
            }
        }
        Ok(o)
    }

    pub fn tem(&self, nome: &str) -> bool {
        self.chaves.contains(&nome)
    }

    pub fn valor(&self, nome: &str) -> Option<&'a str> {
        self.pares.iter().rev().find(|p| p.0 == nome).map(|p| p.1)
    }

    /// Todos os valores de uma opção que pode se repetir.
    pub fn valores(&self, nome: &str) -> Vec<&'a str> {
        let mesmos = self.pares.iter().filter(|p| p.0 == nome);
        mesmos.map(|p| p.1).collect()
    }

    pub fn numero<T: FromStr>(&self, nome: &str) -> Result<Option<T>, String> {
        self.valor(nome)
            .map(|v| {
                v.parse()
                    .map_err(|_| format!("--{nome}: {v} não é um número válido"))
            })
            .transpose()
    }

    /// Lista de `N` números separados por vírgula.
    pub fn numeros<const N: usize>(&self, nome: &str) -> Result<Option<[f64; N]>, String> {
        self.valor(nome)
            .map(|v| numeros(v).map_err(|e| format!("--{nome}: {e}")))
            .transpose()
    }
}

pub fn numeros<const N: usize>(texto: &str) -> Result<[f64; N], String> {
    let l: Vec<f64> = texto
        .split(',')
        .filter_map(|n| n.trim().parse().ok().filter(|n: &f64| n.is_finite()))
        .collect();
    let quantos = texto.split(',').count();
    match <[f64; N]>::try_from(l) {
        Ok(l) if quantos == N => Ok(l),
        _ => Err(format!(
            "esperava {N} número(s) separados por vírgula, veio {texto}"
        )),
    }
}
