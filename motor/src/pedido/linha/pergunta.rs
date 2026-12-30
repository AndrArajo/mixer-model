//! A pergunta de uma linha: `mostrar nome, parede de partes onde parede < 1.2 até 5`. Lê,
//! escreve de volta e vira JSON. Quem responde é o `mostrar`; nada aqui muda a figura.

use super::{
    condicao::{CAMPOS, Campo, Condicao, DA_VERSAO, DO_PAR, DO_PROBLEMA},
    leitor::{conjunto, cruzar},
    letras::Fila,
    texto as em_texto,
};
use crate::frase::limpo;
use serde_json::{Map, Value, json};
use std::fmt;

/// A conta pronta sobre um campo de várias linhas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Jeito {
    Contar,
    Somar,
    Menor,
    Maior,
    Media,
}

const JEITOS: [(&str, Jeito); 5] = [
    ("contar", Jeito::Contar),
    ("somar", Jeito::Somar),
    ("menor", Jeito::Menor),
    ("maior", Jeito::Maior),
    ("média", Jeito::Media),
];

/// Uma coluna da resposta.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coluna {
    pub jeito: Option<Jeito>,
    /// Só o `contar` não tem.
    pub campo: Option<&'static Campo>,
}

impl fmt::Display for Coluna {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let jeito = JEITOS.iter().find(|j| Some(j.1) == self.jeito).map(|j| j.0);
        let l: Vec<&str> = jeito
            .into_iter()
            .chain(self.campo.map(|c| c.nome))
            .collect();
        f.write_str(&l.join(" "))
    }
}

/// O que liga a parte `a` com a parte `b`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Relacao {
    Encosta,
    /// Até estes mm.
    Perto(f64),
    /// A da direita com a da esquerda.
    Par,
    MesmaPeca,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Lista {
    Partes,
    Pecas,
    Problemas,
    Versoes,
    /// Uma área só, medida inteira.
    Area(String),
    /// Duas partes por linha, cada uma com a sua condição.
    Pares {
        a: Option<Condicao>,
        b: Option<Condicao>,
        relacao: Relacao,
    },
}

const LISTAS: [(&str, Lista); 4] = [
    ("partes", Lista::Partes),
    ("peças", Lista::Pecas),
    ("problemas", Lista::Problemas),
    ("versões", Lista::Versoes),
];

impl Pergunta {
    /// As áreas em palavras de que ela depende.
    pub fn areas(&self) -> Vec<String> {
        let mut l = Vec::new();
        let mut da = |c: &Option<Condicao>| c.iter().for_each(|c| c.areas(&mut l));
        da(&self.onde);
        match &self.lista {
            Lista::Pares { a, b, .. } => {
                da(a);
                da(b);
            }
            Lista::Area(a) => l.push(a.clone()),
            _ => {}
        }
        l
    }
}

impl Lista {
    pub fn campos(&self) -> &'static [Campo] {
        match self {
            Self::Partes | Self::Pecas | Self::Area(_) => &CAMPOS,
            Self::Problemas => &DO_PROBLEMA,
            Self::Versoes => &DA_VERSAO,
            Self::Pares { .. } => &DO_PAR,
        }
    }

    /// As colunas de quem não disse quais quer.
    fn padrao(&self) -> &'static [&'static str] {
        match self {
            Self::Partes => &["parte", "nome", "parede", "area"],
            Self::Pecas => &["peca", "parede", "area", "altura"],
            Self::Problemas => &["codigo", "tipo", "peca", "texto", "lugar"],
            Self::Versoes => &["versao", "base", "rotulo", "descricao"],
            Self::Area(_) => &[
                "parede",
                "menor_parede",
                "area",
                "largura",
                "fundo",
                "altura",
            ],
            Self::Pares { .. } => &["a.parte", "a.nome", "b.parte", "b.nome", "folga"],
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pergunta {
    pub colunas: Vec<Coluna>,
    pub lista: Lista,
    pub onde: Option<Condicao>,
    pub por: Option<&'static Campo>,
    pub ordem: Option<Coluna>,
    pub decrescente: bool,
    pub ate: Option<usize>,
}

/// Uma coluna como foi escrita: só dá para conferir o campo quando se sabe a lista.
type Crua = (Option<Jeito>, Option<String>);

#[derive(Default)]
struct Cru {
    colunas: Vec<Crua>,
    por: Option<String>,
    ordem: Option<Crua>,
    decrescente: bool,
    ate: Option<usize>,
}

fn coluna((jeito, campo): Crua, lista: &Lista) -> Result<Coluna, String> {
    let campo = campo.map(|c| Campo::ler(&c, lista.campos())).transpose()?;
    if let (Some(_), Some(c)) = (jeito, campo)
        && c.texto
    {
        return Err(format!("{} é texto: dele só dá para `contar`", c.nome));
    }
    Ok(Coluna { jeito, campo })
}

impl Pergunta {
    fn montar(c: Cru, lista: Lista, onde: Option<Condicao>) -> Result<Self, String> {
        let por = c.por.map(|p| Campo::ler(&p, lista.campos())).transpose()?;
        let mut colunas = Vec::new();
        for k in c.colunas {
            colunas.push(coluna(k, &lista)?);
        }
        let so = |campo| Coluna { jeito: None, campo };
        if colunas.is_empty() {
            colunas = match por {
                Some(_) => vec![so(por), coluna((Some(Jeito::Contar), None), &lista)?],
                None => {
                    let l = lista.padrao().iter();
                    let l = l.map(|n| Campo::ler(n, lista.campos()).map(|c| so(Some(c))));
                    l.collect::<Result<_, _>>()?
                }
            };
        }
        let junta = por.is_some() || colunas.iter().any(|c| c.jeito.is_some());
        if por.is_some() && colunas.iter().all(|c| c.jeito.is_none()) {
            return Err(
                "`por` junta as linhas: peça também contar, somar, menor, maior ou média".into(),
            );
        }
        let ordem = c.ordem.map(|o| coluna(o, &lista)).transpose()?;
        for k in colunas.iter().chain(&ordem) {
            match k.jeito {
                None if junta && k.campo != por => {
                    return Err(format!(
                        "{k} muda de linha para linha, e a conta junta várias: use `por {k}`, ou \
                         menor, maior, média ou somar {k}"
                    ));
                }
                Some(_) if !junta => {
                    return Err(format!(
                        "sem juntar as linhas, a ordem é por um campo, e não {k}"
                    ));
                }
                _ => {}
            }
        }
        // Junto com a conta por grupo, a linha precisa dizer de que grupo é.
        if por.is_some() && !colunas.contains(&so(por)) {
            colunas.insert(0, so(por));
        }
        if c.ate == Some(0) {
            return Err("`até 0` não mostra nada".into());
        }
        Ok(Self {
            colunas,
            lista,
            onde,
            por,
            ordem,
            decrescente: c.decrescente,
            ate: c.ate,
        })
    }

    /// Se a linha é uma pergunta, e não um pedido.
    pub fn e_uma(texto: &str) -> bool {
        texto
            .split_whitespace()
            .next()
            .is_some_and(|p| limpo(p) == "mostrar")
    }

    pub fn ler(texto: &str) -> Result<Self, String> {
        let mut f = Fila::nova(texto)?;
        if !f.come("mostrar") {
            return Err(format!(
                "a pergunta começa com `mostrar`, e veio {}",
                f.aqui()
            ));
        }
        let f = &mut f;
        let mut c = Cru::default();
        if !vem_lista(f) {
            loop {
                c.colunas.push(ler_coluna(f)?);
                if !f.sinal(",") {
                    break;
                }
            }
            if !f.come("de") {
                return Err(format!(
                    "depois das colunas vai `de` e a lista (partes, peças, problemas ou versões), e veio {}",
                    f.aqui()
                ));
            }
        }
        let (lista, dentro) = ler_lista(f)?;
        let onde = if let Lista::Pares { .. } = lista {
            f.come("e")
        } else {
            f.come("onde")
        };
        let onde = onde
            .then(|| Condicao::da_fila(f, lista.campos()))
            .transpose()?;
        let onde = cruzar(dentro, onde);
        if f.come("por") {
            c.por = Some(palavra(f, "depois de `por` vai uma coluna")?);
        }
        if f.vem("em") {
            f.i += 1;
            if !(f.come("ordem") && f.come("de")) {
                return Err(format!(
                    "aqui vai `em ordem de COLUNA`, e veio {}",
                    f.aqui()
                ));
            }
            c.ordem = Some(ler_coluna(f)?);
            c.decrescente = f.come("decrescente");
            f.come("crescente");
        }
        if f.come("ate") {
            let n = f.numero()?;
            if n.fract() != 0.0 || n < 1.0 {
                return Err(format!("`até` diz quantas linhas, e veio {n}"));
            }
            c.ate = Some(n as usize);
        }
        if !f.acabou() {
            return Err(format!(
                "não entendi {}. A ordem é: mostrar COLUNAS de LISTA onde CONDIÇÃO por COLUNA em \
                 ordem de COLUNA até N",
                f.aqui()
            ));
        }
        Self::montar(c, lista, onde)
    }

    /// A linha que pergunta o mesmo.
    pub fn escrever(&self) -> String {
        let l: Vec<String> = self.colunas.iter().map(Coluna::to_string).collect();
        let mut t = format!("mostrar {} de ", l.join(", "));
        let mut liga = "onde";
        match &self.lista {
            Lista::Area(a) => t += &json!(a).to_string(),
            Lista::Pares { a, b, relacao } => {
                let uma = |c: &Option<Condicao>| match c {
                    Some(c) => format!("(partes onde {c})"),
                    None => "partes".into(),
                };
                t += &format!("{} a com {} b onde a ", uma(a), uma(b));
                t += &match relacao {
                    Relacao::Encosta => "encosta em b".into(),
                    Relacao::Perto(mm) => format!("perto de b até {mm} mm"),
                    Relacao::Par => "par de b".to_owned(),
                    Relacao::MesmaPeca => "na mesma peça de b".into(),
                };
                liga = "e";
            }
            l => t += LISTAS.iter().find(|x| x.1 == *l).map_or("", |x| x.0),
        }
        if let Some(c) = &self.onde {
            // Depois de `e`, um `ou` solto mudaria de sentido.
            t += &match c {
                Condicao::Ou(_) if liga == "e" => format!(" e ({c})"),
                c => format!(" {liga} {c}"),
            };
        }
        if let Some(p) = self.por {
            t += &format!(" por {}", p.nome);
        }
        if let Some(o) = &self.ordem {
            t += &format!(" em ordem de {o}");
            if self.decrescente {
                t += " decrescente";
            }
        }
        if let Some(n) = self.ate {
            t += &format!(" até {n}");
        }
        t
    }

    pub fn em_json(&self) -> Value {
        let mut o = Map::new();
        let mut por = |k: &str, v: Value| o.insert(k.into(), v);
        let l: Vec<String> = self.colunas.iter().map(Coluna::to_string).collect();
        por("mostrar", json!(l));
        match &self.lista {
            Lista::Area(a) => {
                por("area", json!(a));
            }
            Lista::Pares { a, b, relacao } => {
                por("de", json!("pares"));
                for (k, c) in [("a", a), ("b", b)] {
                    if let Some(c) = c {
                        por(k, json!(c.to_string()));
                    }
                }
                let nome = match relacao {
                    Relacao::Encosta => "encosta",
                    Relacao::Perto(mm) => {
                        por("ate_mm", json!(mm));
                        "perto"
                    }
                    Relacao::Par => "par",
                    Relacao::MesmaPeca => "mesma_peca",
                };
                por("relacao", json!(nome));
            }
            l => {
                let nome = LISTAS.iter().find(|x| x.1 == *l).map_or("", |x| x.0);
                por("de", json!(limpo(nome)));
            }
        }
        if let Some(c) = &self.onde {
            por("condicao", json!(c.to_string()));
        }
        if let Some(p) = self.por {
            por("por", json!(p.nome));
        }
        if let Some(c) = &self.ordem {
            por("ordem", json!(c.to_string()));
        }
        if self.decrescente {
            por("decrescente", json!(true));
        }
        if let Some(n) = self.ate {
            por("ate", json!(n));
        }
        Value::Object(o)
    }

    pub fn de_json(v: &Value) -> Result<Self, String> {
        let mut o = v
            .as_object()
            .cloned()
            .ok_or("a pergunta em JSON é um grupo de campos")?;
        let mut c = Cru::default();
        let crua = |v: Value| {
            let t = em_texto("coluna", v)?;
            let mut f = Fila::nova(&t)?;
            let k = ler_coluna(&mut f)?;
            if f.acabou() {
                Ok(k)
            } else {
                Err(format!("não entendi a coluna {t}"))
            }
        };
        match o.remove("mostrar") {
            Some(Value::Array(l)) => {
                for v in l {
                    c.colunas.push(crua(v)?);
                }
            }
            v => {
                return Err(format!(
                    "mostrar é a lista das colunas, e veio {}",
                    json!(v)
                ));
            }
        }
        let mut tira = |k: &str| o.remove(k).map(|v| em_texto(k, v)).transpose();
        let da_parte = |t: Option<String>| t.map(|t| Condicao::ler(&t)).transpose();
        let (de, area) = (tira("de")?, tira("area")?);
        let (a, b, relacao) = (tira("a")?, tira("b")?, tira("relacao")?);
        let onde = tira("condicao")?;
        c.por = tira("por")?;
        c.ordem = tira("ordem")?.map(|t| crua(json!(t))).transpose()?;
        let lista = match (de.as_deref(), area) {
            (None, Some(a)) => Lista::Area(a),
            (Some("pares"), None) => Lista::Pares {
                a: da_parte(a)?,
                b: da_parte(b)?,
                relacao: match relacao.as_deref() {
                    Some("encosta") => Relacao::Encosta,
                    Some("perto") => {
                        let mm = o.remove("ate_mm").and_then(|v| v.as_f64());
                        Relacao::Perto(mm.ok_or("perto pede ate_mm")?)
                    }
                    Some("par") => Relacao::Par,
                    Some("mesma_peca") => Relacao::MesmaPeca,
                    r => return Err(format!("não conheço a relação {}", r.unwrap_or("vazia"))),
                },
            },
            (de, None) => {
                let de = de.unwrap_or("partes");
                let l = LISTAS.iter().find(|l| limpo(l.0) == limpo(de));
                l.ok_or(format!("não conheço a lista {de}"))?.1.clone()
            }
            _ => return Err("diga `de` ou `area`, e não os dois".into()),
        };
        let campos = lista.campos();
        let onde = onde.map(|t| Condicao::ler_com(&t, campos)).transpose()?;
        c.decrescente = o.remove("decrescente") == Some(json!(true));
        c.ate = o.remove("ate").and_then(|v| v.as_u64()).map(|n| n as usize);
        if let Some(k) = o.keys().next() {
            return Err(format!("a pergunta não tem o campo {k}"));
        }
        Self::montar(c, lista, onde)
    }
}

fn palavra(f: &mut Fila, falta: &str) -> Result<String, String> {
    if !f.e_palavra(0) {
        return Err(format!("{falta}, e veio {}", f.aqui()));
    }
    f.i += 1;
    Ok(f.escrito_antes())
}

fn ler_coluna(f: &mut Fila) -> Result<Crua, String> {
    let nome = limpo(f.escrito(0));
    let jeito = JEITOS.iter().find(|j| limpo(j.0) == nome).map(|j| j.1);
    f.i += usize::from(jeito.is_some());
    if jeito == Some(Jeito::Contar) {
        return Ok((jeito, None));
    }
    Ok((
        jeito,
        Some(palavra(f, "esperava uma coluna, como `parede`")?),
    ))
}

/// Se vem a lista direto, sem dizer as colunas.
fn vem_lista(f: &Fila) -> bool {
    let nome = limpo(f.escrito(0));
    f.e_sinal(0, "(")
        || matches!(
            f.letra(0).map(|l| &l.tipo),
            Some(super::letras::Tipo::Texto(_))
        )
        || LISTAS.iter().any(|l| limpo(l.0) == nome)
}

fn ler_lista(f: &mut Fila) -> Result<(Lista, Option<Condicao>), String> {
    if let Some(a) = f.aspas() {
        if a.trim().is_empty() {
            return Err("a área está vazia".into());
        }
        return Ok((Lista::Area(a), None));
    }
    if f.vem("partes") || f.e_sinal(0, "(") {
        let a = conjunto(f)?;
        if !f.vem("a") {
            return Ok((Lista::Partes, a));
        }
        f.i += 1;
        if !f.come("com") {
            return Err(format!(
                "para cruzar: partes a com partes b onde a encosta em b; e veio {}",
                f.aqui()
            ));
        }
        let b = conjunto(f)?;
        if !(f.come("b") && f.come("onde") && f.come("a")) {
            return Err(format!(
                "para cruzar: partes a com partes b onde a encosta em b; e veio {}",
                f.aqui()
            ));
        }
        let relacao = ler_relacao(f)?;
        return Ok((Lista::Pares { a, b, relacao }, None));
    }
    let nome = limpo(f.escrito(0));
    let l = LISTAS.iter().find(|l| limpo(l.0) == nome);
    let l = l.ok_or_else(|| {
        format!(
            "a lista é partes, peças, problemas, versões ou uma área entre aspas, e veio {}",
            f.aqui()
        )
    })?;
    f.i += 1;
    Ok((l.1.clone(), None))
}

fn ler_relacao(f: &mut Fila) -> Result<Relacao, String> {
    f.come("e");
    let (r, fim) = if f.come("encosta") {
        (Relacao::Encosta, "em")
    } else if f.come("perto") {
        (Relacao::Perto(0.0), "de")
    } else if f.come("par") {
        (Relacao::Par, "de")
    } else {
        f.come("na");
        if !(f.come("mesma") && f.come("peca")) {
            return Err(format!(
                "a relação é `encosta em b`, `perto de b até X mm`, `par de b` ou `na mesma peça \
                 de b`, e veio {}",
                f.aqui()
            ));
        }
        (Relacao::MesmaPeca, "de")
    };
    if !(f.come(fim) && f.come("b")) {
        return Err(format!(
            "a relação termina em `{fim} b`, e veio {}",
            f.aqui()
        ));
    }
    if let Relacao::Perto(_) = r {
        if !f.come("ate") {
            return Err("perto até quanto? `a perto de b até 0.5 mm`".into());
        }
        let mm = f.numero()?;
        f.come("mm");
        if mm <= 0.0 {
            return Err("a distância precisa ser maior que zero".into());
        }
        return Ok(Relacao::Perto(mm));
    }
    Ok(r)
}
