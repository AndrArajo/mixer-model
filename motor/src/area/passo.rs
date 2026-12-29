//! A seleção em texto: `caixa:10,10,80,60`, `-borda` ou `crescer:2` viram um passo dela.

use super::selecao::{Defeito, Escolha, Gesto, Mesa, Parecido, cruzar, inverter, somar, tirar};
use crate::{regiao::Regiao, tela::Tela};
use glam::DVec3;
use std::collections::BTreeMap;

/// Quem acha os vértices de uma área em palavras.
pub type PorPalavras<'a> = &'a dyn Fn(&str) -> Result<Vec<Vec<bool>>, String>;

/// O que vem de fora da mesa: a imagem do gesto e as áreas com nome.
pub struct Fora<'a> {
    pub tela: Option<&'a Tela>,
    pub atravessar: bool,
    pub regioes: &'a BTreeMap<String, Regiao>,
    pub area: PorPalavras<'a>,
}

/// Os passos que o texto aceita, para a ajuda e para o erro.
pub const PASSOS: &str = "clique:X,Y caixa:X,Y,X,Y circulo:X,Y,RAIO laco:X,Y;X,Y;X,Y (com --na) \
     ponto:X,Y,Z tudo peca:NOME borda viva:GRAUS material:NOME cor:#RRGGBB \
     defeito:ramificada|virada|sem_area area:PEDIDO grupo:NOME; em cima da escolha: ligados \
     parecidos:normal|tamanho|vizinhos|material espelho:X inverter crescer:N encolher:N. \
     Um - na frente tira, um & cruza";

impl Mesa<'_> {
    /// Faz um passo escrito, como `caixa:10,10,80,60`, `-borda` ou `crescer:2`.
    pub fn passo(&self, agora: &Escolha, texto: &str, fora: &Fora) -> Result<Escolha, String> {
        let (junta, resto): (fn(&Escolha, &Escolha) -> Escolha, _) = match texto.trim() {
            t if t.starts_with('-') => (tirar, &t[1..]),
            t if t.starts_with('&') => (cruzar, &t[1..]),
            t => (somar, t.strip_prefix('+').unwrap_or(t)),
        };
        let (nome, valor) = resto.split_once(':').unwrap_or((resto, ""));
        let numeros = |de: &str| -> Result<Vec<f64>, String> {
            let l = de
                .split(',')
                .map(|n| n.trim().parse::<f64>().ok().filter(|n| n.is_finite()));
            let l: Option<Vec<f64>> = l.collect();
            l.ok_or_else(|| format!("{nome}: esperava números separados por vírgula, veio {de}"))
        };
        let um = |padrao: Option<f64>| -> Result<f64, String> {
            match (valor, padrao) {
                ("", Some(p)) => Ok(p),
                _ => match numeros(valor)?[..] {
                    [n] => Ok(n),
                    _ => Err(format!("{nome}: esperava um número só, veio {valor}")),
                },
            }
        };
        let vezes = |f: &dyn Fn(&Escolha) -> Escolha| -> Result<Escolha, String> {
            let n = um(Some(1.0))?;
            if !(1.0..=1000.0).contains(&n) || n.fract() != 0.0 {
                return Err(format!("{nome}: de 1 a 1000 voltas, veio {n}"));
            }
            Ok((0..n as usize).fold(agora.clone(), |e, _| f(&e)))
        };
        // Estes trocam a escolha inteira; os outros se juntam a ela.
        match nome {
            "inverter" => return Ok(inverter(agora)),
            "crescer" => return vezes(&|e| self.crescer(e)),
            "encolher" => return vezes(&|e| self.encolher(e)),
            _ => {}
        }
        let gesto = match (nome, valor) {
            ("clique", v) => Some(match numeros(v)?[..] {
                [x, y] => Gesto::Clique([x, y]),
                _ => return Err("clique:X,Y".into()),
            }),
            ("caixa", v) => Some(match numeros(v)?[..] {
                [a, b, c, d] => Gesto::Caixa([[a, b], [c, d]]),
                _ => return Err("caixa:X,Y,X,Y".into()),
            }),
            ("circulo", v) => Some(match numeros(v)?[..] {
                [x, y, r] if r > 0.0 => Gesto::Circulo([x, y], r),
                _ => return Err("circulo:X,Y,RAIO".into()),
            }),
            ("laco", v) => {
                let l = v.split(';').map(|p| match numeros(p)?[..] {
                    [x, y] => Ok([x, y]),
                    _ => Err("laco:X,Y;X,Y;X,Y".to_owned()),
                });
                Some(Gesto::Laco(l.collect::<Result<_, _>>()?))
            }
            _ => None,
        };
        if let Some(g) = gesto {
            let t = fora
                .tela
                .ok_or(format!("{nome} precisa de --na IMAGEM.png"))?;
            let (j, g) = g.na_janela(t)?;
            let novo = self.na_tela(&j.camera, &j.pecas, &g, fora.atravessar)?;
            return Ok(junta(agora, &novo));
        }
        let novo = match nome {
            "tudo" => self.tudo(),
            "peca" => {
                let qual = self.cena.peca(valor)?;
                self.quem(|i, _| i == qual)
            }
            "ponto" => match numeros(valor)?[..] {
                [x, y, z] => self.no_ponto(DVec3::new(x, y, z))?,
                _ => return Err("ponto:X,Y,Z".into()),
            },
            "borda" => self.bordas(),
            "viva" => self.vivas(um(Some(30.0))?),
            "ligados" => self.ligados(agora),
            "espelho" => self.espelhados(agora, um(Some(0.0))?),
            "material" => self.do_material(valor)?,
            "cor" => {
                let (c, t) = valor.split_once(',').unwrap_or((valor, "0.06"));
                self.da_cor(cor(c)?, numeros(t)?[0])?
            }
            "defeito" => self.com_defeito(match valor {
                "ramificada" => Defeito::Ramificada,
                "virada" => Defeito::Virada,
                "sem_area" => Defeito::SemArea,
                _ => return Err("defeito: use ramificada, virada ou sem_area".into()),
            }),
            "parecidos" => {
                let (em, t) = valor.split_once(',').unwrap_or((valor, ""));
                let (em, padrao) = match em {
                    "normal" => (Parecido::Normal, 1.0),
                    "tamanho" => (Parecido::Tamanho, 0.05),
                    "vizinhos" => (Parecido::Vizinhos, 0.0),
                    "material" => (Parecido::Material, 0.0),
                    _ => return Err("parecidos: use normal, tamanho, vizinhos ou material".into()),
                };
                let folga = if t.is_empty() { padrao } else { numeros(t)?[0] };
                self.parecidos(agora, em, folga)?
            }
            "area" => self.dos_vertices(&(fora.area)(valor)?),
            "grupo" => {
                let r = fora.regioes.get(valor).ok_or_else(|| {
                    let l: Vec<&str> = fora.regioes.keys().map(String::as_str).collect();
                    format!("não há o grupo {valor}. Existem: {}", l.join(", "))
                })?;
                self.do_grupo(r)?
            }
            _ => return Err(format!("não conheço o passo {nome}. Use: {PASSOS}")),
        };
        Ok(junta(agora, &novo))
    }
}

/// `#RRGGBB`.
fn cor(t: &str) -> Result<[u8; 3], String> {
    let n = t.trim().strip_prefix('#').filter(|n| n.len() == 6);
    let n = n.and_then(|n| u32::from_str_radix(n, 16).ok());
    let [_, r, g, b] = n.ok_or(format!("a cor é #RRGGBB, veio {t}"))?.to_be_bytes();
    Ok([r, g, b])
}
