//! A condição de uma linha, como `parede < 0.8 e não em "rosto"`: lê, escreve de volta e diz
//! se uma parte passa. `não` vale antes de `e`, e `e` antes de `ou`.

use super::{
    conta::{Conta, De},
    letras::Fila,
};
use crate::frase::limpo;
use serde_json::json;
use std::{fmt, sync::LazyLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sinal {
    Menor,
    MenorIgual,
    Maior,
    MaiorIgual,
    Igual,
    Diferente,
}

const SINAIS: [(&str, Sinal); 6] = [
    ("<=", Sinal::MenorIgual),
    (">=", Sinal::MaiorIgual),
    ("!=", Sinal::Diferente),
    ("<", Sinal::Menor),
    (">", Sinal::Maior),
    ("=", Sinal::Igual),
];

impl Sinal {
    pub(crate) fn escrito(self) -> &'static str {
        SINAIS.iter().find(|s| s.1 == self).map_or("=", |s| s.0)
    }

    /// O sinal que vem na fila, já passando por ele.
    pub(crate) fn da_fila(f: &mut Fila) -> Option<Self> {
        let s = SINAIS.iter().find(|s| f.e_sinal(0, s.0))?;
        f.i += 1;
        Some(s.1)
    }

    pub fn vale(self, a: f64, b: f64) -> bool {
        /// Duas medidas mais perto do que isto são iguais.
        const IGUAIS: f64 = 1e-6;
        let igual = (a - b).abs() <= IGUAIS;
        match self {
            Self::Menor => a < b && !igual,
            Self::MenorIgual => a < b || igual,
            Self::Maior => a > b && !igual,
            Self::MaiorIgual => a > b || igual,
            Self::Igual => igual,
            Self::Diferente => !igual,
        }
    }
}

/// Uma coisa que se pode perguntar de uma parte.
#[derive(Debug, PartialEq, Eq)]
pub struct Campo {
    pub nome: &'static str,
    /// Vazia em contagem.
    pub unidade: &'static str,
    /// Comparado com palavras, e não com número.
    pub texto: bool,
    pub para: &'static str,
}

const fn campo(
    nome: &'static str,
    unidade: &'static str,
    texto: bool,
    para: &'static str,
) -> Campo {
    Campo {
        nome,
        unidade,
        texto,
        para,
    }
}

/// Os campos de uma parte da figura.
pub static CAMPOS: [Campo; 16] = [
    campo("parede", "mm", false, "a parede comum da parte"),
    campo(
        "menor_parede",
        "mm",
        false,
        "a parede dos 5% mais finos dela",
    ),
    campo("area", "mm²", false, "o tamanho da superfície"),
    campo("largura", "mm", false, "da esquerda à direita"),
    campo("fundo", "mm", false, "da frente às costas"),
    campo("altura", "mm", false, "de baixo a cima"),
    campo("furos", "", false, "quantas bordas abertas"),
    campo("pedacos", "", false, "em quantos pedaços separados está"),
    campo(
        "nome",
        "",
        true,
        "o nome dela, inteiro ou a última parte dele",
    ),
    campo("peca", "", true, "a peça em que está"),
    campo("lado", "", true, "direita, esquerda ou meio"),
    campo("parte", "", false, "o número dela no mapa"),
    campo("diametro", "mm", false, "só quando ela é redonda"),
    campo("x", "mm", false, "o centro dela, da direita à esquerda"),
    campo("y", "mm", false, "o centro dela, da frente às costas"),
    campo("z", "mm", false, "o centro dela, na altura"),
];

/// Os campos de um problema da lista.
pub static DO_PROBLEMA: [Campo; 10] = [
    campo("codigo", "", true, "P1, P2..."),
    campo("tipo", "", true, "a regra que não passou"),
    campo("peca", "", true, "a peça em que está"),
    campo("texto", "", true, "o que se mediu, em palavras"),
    campo("lugar", "", true, "onde fica, em palavras"),
    campo("como", "", true, "o que resolve"),
    campo("impede", "", true, "sim ou não"),
    campo(
        "seguro",
        "",
        true,
        "se o motor conserta sozinho: sim ou não",
    ),
    campo("valor", "", false, "o que se mediu"),
    campo("limite", "", false, "o que a regra pede"),
];

/// Os campos de uma versão.
pub static DA_VERSAO: [Campo; 5] = [
    campo("versao", "", true, "v00, v01..."),
    campo("rotulo", "", true, "o nome curto dela"),
    campo("base", "", true, "de qual ela veio"),
    campo("descricao", "", true, "o motivo"),
    campo("atual", "", true, "sim ou não"),
];

/// Os campos de duas partes, `a` e `b`, e a folga entre elas.
pub static DO_PAR: LazyLock<Vec<Campo>> = LazyLock::new(|| {
    let de = |q: &str, c: &Campo| Campo {
        // Vive até o fim do programa, como os outros nomes: são poucos e feitos uma vez só.
        nome: Box::leak(format!("{q}.{}", c.nome).into_boxed_str()),
        ..*c
    };
    let mut l: Vec<Campo> = ["a", "b"]
        .iter()
        .flat_map(|q| CAMPOS.iter().map(move |c| de(q, c)))
        .collect();
    l.push(campo(
        "folga",
        "mm",
        false,
        "a menor distância entre as duas",
    ));
    l
});

impl Campo {
    /// O campo com este nome, ou a lista dos que existem.
    pub fn ler(nome: &str, campos: &'static [Self]) -> Result<&'static Self, String> {
        let l = limpo(nome);
        campos.iter().find(|c| c.nome == l).ok_or_else(|| {
            let l: Vec<&str> = campos.iter().map(|c| c.nome).collect();
            format!(
                "não conheço {nome}. Existem: {}; na condição vale também em \"ÁREA\"",
                l.join(", ")
            )
        })
    }
}

/// Quem responde pelos valores de uma parte.
pub trait Medida {
    fn numero(&self, campo: &Campo) -> Result<f64, String>;
    fn texto(&self, campo: &Campo) -> String;
    /// Se ela fica nesta área.
    fn em(&self, area: &str) -> Result<bool, String>;
}

#[derive(Clone, Debug, PartialEq)]
pub enum Condicao {
    Ou(Vec<Condicao>),
    E(Vec<Condicao>),
    Nao(Box<Condicao>),
    Compara(&'static Campo, Sinal, Conta),
    Entre(&'static Campo, Conta, Conta),
    /// O campo é um destes textos. `false`: não é nenhum.
    UmDe(&'static Campo, Vec<String>, bool),
    Em(String),
}

impl Condicao {
    /// O texto inteiro tem de ser a condição.
    pub fn ler(texto: &str) -> Result<Self, String> {
        Self::ler_com(texto, &CAMPOS)
    }

    /// Uma condição sobre outra lista, com os campos dela.
    pub fn ler_com(texto: &str, campos: &'static [Campo]) -> Result<Self, String> {
        let mut f = Fila::nova(texto)?;
        let c = Self::da_fila(&mut f, campos)?;
        if f.acabou() {
            Ok(c)
        } else {
            Err(format!("sobrou {} na condição", f.aqui()))
        }
    }

    pub(super) fn da_fila(f: &mut Fila, campos: &'static [Campo]) -> Result<Self, String> {
        let mut l = vec![Self::e(f, campos)?];
        while f.come("ou") {
            l.push(Self::e(f, campos)?);
        }
        Ok(so_uma(l, Self::Ou))
    }

    fn e(f: &mut Fila, campos: &'static [Campo]) -> Result<Self, String> {
        let mut l = vec![Self::uma(f, campos)?];
        while f.come("e") {
            l.push(Self::uma(f, campos)?);
        }
        Ok(so_uma(l, Self::E))
    }

    fn uma(f: &mut Fila, campos: &'static [Campo]) -> Result<Self, String> {
        if f.come("nao") {
            return Ok(Self::Nao(Box::new(Self::uma(f, campos)?)));
        }
        if f.sinal("(") {
            let c = Self::da_fila(f, campos)?;
            f.exige(")", "para fechar a condição")?;
            return Ok(c);
        }
        if f.come("em") {
            let t = f.aspas().filter(|t| !t.trim().is_empty());
            let t = t.ok_or("depois de `em`, na condição, vai uma área entre aspas")?;
            return Ok(Self::Em(t));
        }
        if !f.e_palavra(0) {
            return Err(format!("esperava uma condição, e veio {}", f.aqui()));
        }
        let c = Campo::ler(f.escrito(0), campos)?;
        f.i += 1;
        Self::do_campo(c, f)
    }

    fn do_campo(c: &'static Campo, f: &mut Fila) -> Result<Self, String> {
        // Logo depois do nome do campo, `e` sem acento só pode ser o verbo.
        if f.come("e") {
            let _ = f.come("um") || f.come("uma");
            f.come("de");
            return Self::textos(c, f, true);
        }
        if f.come("entre") {
            let a = Self::conta(c, f)?;
            if !f.come("e") {
                return Err(format!(
                    "depois de `{} entre {a}` falta `e` e o outro valor",
                    c.nome
                ));
            }
            return Ok(Self::Entre(c, a, Self::conta(c, f)?));
        }
        let Some((_, s)) = SINAIS.iter().find(|s| f.e_sinal(0, s.0)) else {
            return Err(format!(
                "depois de {} vai <, <=, >, >=, =, !=, `entre` ou `é um de`, e veio {}",
                c.nome,
                f.aqui()
            ));
        };
        f.i += 1;
        match s {
            Sinal::Igual | Sinal::Diferente if c.texto => {
                let t = Self::textos(c, f, *s == Sinal::Igual)?;
                match &t {
                    Self::UmDe(_, l, _) if l.len() > 1 => Err(format!(
                        "para comparar com vários, use `{} é um de`",
                        c.nome
                    )),
                    _ => Ok(t),
                }
            }
            _ => Ok(Self::Compara(c, *s, Self::conta(c, f)?)),
        }
    }

    fn textos(c: &'static Campo, f: &mut Fila, sim: bool) -> Result<Self, String> {
        if !c.texto {
            return Err(format!("{} é um número: compare com <, > ou =", c.nome));
        }
        let mut l = Vec::new();
        loop {
            let t = f.aspas();
            l.push(t.ok_or_else(|| {
                format!(
                    "{} se compara com texto entre aspas, e veio {}",
                    c.nome,
                    f.aqui()
                )
            })?);
            if !f.sinal(",") {
                return Ok(Self::UmDe(c, l, sim));
            }
        }
    }

    /// Um valor, na unidade do campo.
    pub(crate) fn conta(c: &'static Campo, f: &mut Fila) -> Result<Conta, String> {
        if c.texto {
            return Err(format!("{} se compara com = ou `é um de`", c.nome));
        }
        // `0.8mm` colado: a unidade vai junto da palavra.
        let junto = f.escrito(0);
        let solta = junto.trim_start_matches(|c: char| c.is_ascii_digit() || ".-".contains(c));
        let colada = f.e_palavra(0) && solta.len() < junto.len();
        let conta = if colada {
            let n = junto[..junto.len() - solta.len()].parse::<f64>();
            f.i += 1;
            Conta::Numero(n.map_err(|_| format!("não entendi o número {junto}"))?)
        } else {
            Conta::da_fila(f)?
        };
        let unidade = if colada {
            solta.to_owned()
        } else if ["mm", "mm²", "mm2", "cm", "cm2", "cm²", "graus", "m"].contains(&f.escrito(0)) {
            let u = f.escrito(0).to_owned();
            f.i += 1;
            u
        } else {
            String::new()
        };
        let unidade = unidade.replace('2', "²");
        if !unidade.is_empty() && unidade != c.unidade {
            return Err(match c.unidade {
                "" => format!("{} é uma contagem, sem unidade, e veio {unidade}", c.nome),
                u => format!("{} é em {u}, e veio {unidade}", c.nome),
            });
        }
        if f.e_sinal(0, ",") && f.escrito(1).starts_with(|c: char| c.is_ascii_digit()) {
            return Err(format!(
                "decimal vai com ponto, como 0.8: não entendi a vírgula depois de {conta}"
            ));
        }
        Ok(conta)
    }

    /// Todos os campos que ela usa, para só medir o que faz falta.
    pub fn usa(&self, nome: &str) -> bool {
        match self {
            Self::Ou(l) | Self::E(l) => l.iter().any(|c| c.usa(nome)),
            Self::Nao(c) => c.usa(nome),
            Self::Compara(c, ..) | Self::Entre(c, ..) | Self::UmDe(c, ..) => c.nome == nome,
            Self::Em(_) => false,
        }
    }

    /// As áreas em palavras de que ela depende.
    pub fn areas(&self, l: &mut Vec<String>) {
        match self {
            Self::Ou(c) | Self::E(c) => c.iter().for_each(|c| c.areas(l)),
            Self::Nao(c) => c.areas(l),
            Self::Em(a) => l.push(a.clone()),
            Self::Compara(..) | Self::Entre(..) => {
                let mut m = Vec::new();
                self.medidas(&mut m);
                l.extend(m.into_iter().map(|d| d.area));
            }
            Self::UmDe(..) => {}
        }
    }

    /// As medidas de outras áreas que as contas dela usam.
    pub fn medidas(&self, l: &mut Vec<De>) {
        match self {
            Self::Ou(c) | Self::E(c) => c.iter().for_each(|c| c.medidas(l)),
            Self::Nao(c) => c.medidas(l),
            Self::Compara(_, _, v) => v.medidas(l),
            Self::Entre(_, a, b) => {
                a.medidas(l);
                b.medidas(l);
            }
            Self::UmDe(..) | Self::Em(_) => {}
        }
    }

    /// Se a parte passa. `de` diz quanto vale cada nome numa conta.
    pub fn vale(
        &self,
        m: &dyn Medida,
        de: &dyn Fn(&str) -> Result<f64, String>,
    ) -> Result<bool, String> {
        Ok(match self {
            Self::Ou(l) => {
                for c in l {
                    if c.vale(m, de)? {
                        return Ok(true);
                    }
                }
                false
            }
            Self::E(l) => {
                for c in l {
                    if !c.vale(m, de)? {
                        return Ok(false);
                    }
                }
                true
            }
            Self::Nao(c) => !c.vale(m, de)?,
            Self::Compara(c, s, v) => s.vale(m.numero(c)?, v.valor(de)?),
            Self::Entre(c, a, b) => {
                let n = m.numero(c)?;
                let (a, b) = (a.valor(de)?, b.valor(de)?);
                if a > b {
                    return Err(format!("em `{self}` o primeiro valor é o menor"));
                }
                Sinal::MaiorIgual.vale(n, a) && Sinal::MenorIgual.vale(n, b)
            }
            Self::UmDe(c, l, sim) => {
                let t = limpo(&m.texto(c));
                let ultima = t.rsplit('>').next().map_or("", str::trim);
                let tem = l.iter().map(|x| limpo(x)).any(|x| x == t || x == ultima);
                tem == *sim
            }
            Self::Em(a) => m.em(a)?,
        })
    }

    fn forca(&self) -> u8 {
        match self {
            Self::Ou(_) => 0,
            Self::E(_) => 1,
            _ => 2,
        }
    }
}

fn so_uma(mut l: Vec<Condicao>, junta: fn(Vec<Condicao>) -> Condicao) -> Condicao {
    match l.pop() {
        Some(c) if l.is_empty() => c,
        c => {
            l.extend(c);
            junta(l)
        }
    }
}

impl fmt::Display for Condicao {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let junta = |l: &[Self], com: &str| {
            let l = l.iter().map(|c| {
                if c.forca() <= self.forca() {
                    format!("({c})")
                } else {
                    c.to_string()
                }
            });
            l.collect::<Vec<_>>().join(com)
        };
        match self {
            Self::Ou(l) => f.write_str(&junta(l, " ou ")),
            Self::E(l) => f.write_str(&junta(l, " e ")),
            Self::Nao(c) if c.forca() < 2 => write!(f, "não ({c})"),
            Self::Nao(c) => write!(f, "não {c}"),
            Self::Compara(c, s, v) => write!(f, "{} {} {v}", c.nome, s.escrito()),
            Self::Entre(c, a, b) => write!(f, "{} entre {a} e {b}", c.nome),
            Self::UmDe(c, l, sim) => {
                let t: Vec<String> = l.iter().map(|t| json!(t).to_string()).collect();
                match (t.len(), sim) {
                    (1, true) => write!(f, "{} = {}", c.nome, t[0]),
                    (1, false) => write!(f, "{} != {}", c.nome, t[0]),
                    _ => write!(f, "{} é um de {}", c.nome, t.join(", ")),
                }
            }
            Self::Em(a) => write!(f, "em {}", json!(a)),
        }
    }
}
