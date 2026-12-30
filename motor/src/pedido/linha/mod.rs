//! A linha: o pedido escrito curto, como `em "capa" onde parede < 0.8: engrossar ate=1.2`.
//! Ela e o JSON dizem a mesma coisa: um vira o outro sem perder nada.

mod ajuste;
mod completar;
mod condicao;
mod conta;
mod direta;
mod escritor;
mod leitor;
mod letras;
mod opcao;
mod ordem;
mod pergunta;
mod variar;

pub use ajuste::Nomes;
pub use completar::{Completa, Saber, completar, corrigir};
pub use condicao::{CAMPOS, Campo, Condicao, DA_VERSAO, DO_PAR, DO_PROBLEMA, Medida, Sinal};
pub use conta::{Conta, De, Qual};
pub use direta::Direta;
pub use opcao::{areas, pronta};
pub use ordem::{MOLDES, Molde, Ordem, Peca, Que, VISTAS, e_versao, separar};
pub use pergunta::{Coluna, Jeito, Lista, Pergunta, Relacao};
pub use variar::{MAIOR, variantes};
pub(crate) use {
    escritor::{area_escrita, lugar as escrever_lugar},
    leitor::lugar_da_fila,
    letras::Fila,
};

use super::{
    contrato::Registro,
    plano::{aceites, inteiro},
};
use crate::{
    regiao::Forma,
    verbos::{Em, Verbo},
    zona::Zona,
};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// Onde um passo mexe.
#[derive(Clone, Debug, PartialEq)]
pub enum Area {
    Zona(Zona),
    /// As partes da figura que passam na condição.
    Partes,
    /// Um código, um ponto ou um clique, que só a figura de agora diz o que é.
    Direta(Direta),
}

impl Area {
    /// `"tudo"` entre aspas é o mesmo que sem elas.
    fn de(z: Zona) -> Self {
        Self::Zona(match z {
            Zona::Area(t) if t.trim() == "tudo" => Zona::Tudo,
            z => z,
        })
    }

    fn ler(v: &Value) -> Result<Self, String> {
        if v.get("partes") == Some(&json!(true)) {
            return Ok(Self::Partes);
        }
        if let Some(d) = v.as_object().and_then(Direta::de_json) {
            return d;
        }
        Zona::ler(v).map(Self::de)
    }

    fn em_json(&self) -> Value {
        match self {
            Self::Zona(z) => z.em_json(),
            Self::Partes => json!({"partes": true}),
            Self::Direta(d) => d.em_json(),
        }
    }
}

/// A área, a condição e o que se espera delas.
#[derive(Clone, Debug, PartialEq)]
pub struct Lugar {
    pub area: Area,
    pub onde: Option<Condicao>,
    pub espera: Option<String>,
}

/// O que fazer quando a ação não passa na conferência.
#[derive(Clone, Debug, PartialEq)]
pub enum Senao {
    /// A mesma ação, com estes campos trocados.
    Campos(Map<String, Value>),
    /// Outra ação, na mesma área.
    Acao {
        operacao: bool,
        nome: String,
        campos: Map<String, Value>,
    },
    /// Parar e mostrar o que dá: é o que o motor sempre faz no fim.
    Perguntar,
}

impl Senao {
    fn ler(v: Value) -> Result<Self, String> {
        let Value::Object(mut o) = v else {
            return match v.as_str() {
                Some("perguntar") => Ok(Self::Perguntar),
                _ => Err(format!(
                    "senao é uma lista de campos, de ações ou \"perguntar\", e veio {v}"
                )),
            };
        };
        let operacao = o.contains_key("op");
        let nome = o.remove(if operacao { "op" } else { "pedido" });
        Ok(match nome {
            Some(n) => Self::Acao {
                operacao,
                nome: texto("a ação do senao", n)?,
                campos: o,
            },
            None if o.is_empty() => return Err("há um senao vazio".into()),
            None => Self::Campos(o),
        })
    }

    fn em_json(&self) -> Value {
        match self {
            Self::Perguntar => json!("perguntar"),
            Self::Campos(c) => json!(c),
            Self::Acao {
                operacao,
                nome,
                campos,
            } => {
                let mut o = campos.clone();
                let qual = if *operacao { "op" } else { "pedido" };
                o.insert(qual.into(), json!(nome));
                Value::Object(o)
            }
        }
    }
}

/// Uma ação da linha.
#[derive(Clone, Debug, PartialEq)]
pub struct Passo {
    pub lugar: Option<Lugar>,
    /// Operação do motor, e não um pedido simples.
    pub operacao: bool,
    pub nome: String,
    pub campos: Map<String, Value>,
    /// O plano B, na ordem em que se tenta.
    pub senao: Vec<Senao>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Linha {
    pub simular: bool,
    pub passos: Vec<Passo>,
    /// O que foi aceito por escrito, com o motivo.
    pub aceitar: BTreeMap<String, String>,
    pub perfil: Option<String>,
    pub porque: Option<String>,
    pub imagem: bool,
    /// Na imagem, sem a sombra que uma parte joga na outra.
    pub sem_sombra: bool,
    /// Os outros campos de um plano, como vieram.
    pub resto: Map<String, Value>,
}

/// Campos que a linha escreve com palavras, e que por isso não vão no resto.
const DITOS: [&str; 11] = [
    "simular",
    "imagem",
    "sem_sombra",
    "passos",
    "operacoes",
    "zona",
    "espera",
    "condicao",
    "perfil",
    "aceitar",
    "descricao",
];

impl Linha {
    /// Aceita por escrito o que a conferência recusaria. O que a linha já dizia fica.
    pub fn aceitar(&mut self, o_que: &str, porque: &str) {
        self.aceitar
            .entry(o_que.into())
            .or_insert_with(|| porque.into());
    }
}

/// As áreas em palavras de uma condição.
pub fn da_condicao(c: &Condicao) -> Vec<String> {
    let mut l = Vec::new();
    c.areas(&mut l);
    l
}

/// O lugar de uma ordem: a área em `zona`, a condição sozinha em `condicao`.
fn lugar_em_json(l: &Lugar) -> Map<String, Value> {
    let mut o = Map::new();
    if l.area != Area::Partes {
        o.insert("zona".into(), l.area.em_json());
    }
    if let Some(c) = &l.onde {
        o.insert("condicao".into(), json!(c.to_string()));
    }
    o
}

fn lugar_de_json(
    o: &mut Map<String, Value>,
    campos: &'static [Campo],
) -> Result<Option<Lugar>, String> {
    let zona = o.remove("zona").map(|z| Area::ler(&z)).transpose()?;
    let onde = match o.remove("condicao") {
        Some(t) => Some(Condicao::ler_com(&texto("condicao", t)?, campos)?),
        None => None,
    };
    Ok((zona.is_some() || onde.is_some()).then(|| Lugar {
        area: zona.unwrap_or(Area::Partes),
        onde,
        espera: None,
    }))
}

fn lugar_escrito(l: Option<&Lugar>) -> String {
    l.map_or(String::new(), escritor::lugar)
}

/// O que os nomes de uma linha querem dizer.
struct Casa<'a> {
    registro: &'a Registro,
}

impl Casa<'_> {
    fn pedido(&self, nome: &str) -> Option<Verbo> {
        self.registro.verbo(nome).ok()
    }

    /// O `consertar` escolhe os problemas da área, mesmo sem ter campo para ela.
    fn usa_area(&self, operacao: bool, nome: &str) -> bool {
        let sem = |v: &Verbo| v.parametros["properties"]["em"].is_null() && v.nome != "consertar";
        operacao || !self.pedido(nome).is_some_and(|v| sem(&v))
    }

    /// O campo que recebe o que vem solto: `consertar P1 P3`.
    fn soltos(&self, operacao: bool, nome: &str) -> Option<&'static str> {
        let v = self.pedido(nome).filter(|_| !operacao)?;
        let tem = |k: &&str| !v.parametros["properties"][*k].is_null();
        ["quais", "pecas"].into_iter().find(tem)
    }
}

fn texto(nome: &str, v: Value) -> Result<String, String> {
    match v {
        Value::String(t) => Ok(t),
        v => Err(format!("{nome} precisa ser um texto, e veio {v}")),
    }
}

fn sim(nome: &str, v: Option<Value>) -> Result<bool, String> {
    match v {
        None => Ok(false),
        Some(Value::Bool(b)) => Ok(b),
        Some(v) => Err(format!("{nome} é true ou false, e veio {v}")),
    }
}

impl Passo {
    /// `padrao` é a zona e a espera do plano inteiro.
    fn ler(v: Value, padrao: &Option<Lugar>) -> Result<Self, String> {
        let Value::Object(mut o) = v else {
            return Err(format!("cada passo é um grupo de campos, e veio {v}"));
        };
        let operacao = o.contains_key("op");
        let (qual, area) = if operacao {
            ("op", "zona")
        } else {
            ("pedido", "em")
        };
        let nome = o.remove(qual).ok_or("há passo sem o campo op nem pedido")?;
        let onde = o
            .remove("condicao")
            .map(|t| Condicao::ler(&texto("condicao", t)?));
        let onde = onde.transpose()?;
        let espera = o.remove("espera").map(|t| texto("espera", t)).transpose()?;
        let senao = match o.remove("senao") {
            None => vec![],
            Some(Value::Array(l)) => l.into_iter().map(Senao::ler).collect::<Result<_, _>>()?,
            Some(v) => vec![Senao::ler(v)?],
        };
        let area = match o.remove(area) {
            None => None,
            Some(Value::Object(z)) if z.contains_key("partes") || Direta::de_json(&z).is_some() => {
                Some(Area::ler(&Value::Object(z))?)
            }
            Some(z) if operacao => Some(Area::ler(&z)?),
            Some(z) => {
                let em: Em = serde_json::from_value(z).map_err(|_| "não entendi a área")?;
                Some(Area::de(em.zona()?))
            }
        };
        // A espera do plano vale junto com a do passo.
        let geral = padrao.as_ref();
        let espera = match (geral.and_then(|p| p.espera.clone()), espera) {
            (Some(a), Some(b)) => Some(format!("{a}, {b}")),
            (a, b) => a.or(b),
        };
        let lugar = match area.or_else(|| geral.map(|p| p.area.clone())) {
            Some(area) => Some(Lugar { area, onde, espera }),
            None if onde.is_some() || espera.is_some() => {
                return Err(
                    "condicao e espera falam de uma área, e o passo não tem nenhuma".into(),
                );
            }
            None => None,
        };
        Ok(Self {
            lugar,
            operacao,
            nome: texto(qual, nome)?,
            campos: o,
            senao,
        })
    }

    /// O passo e cada plano B dele, já como passos inteiros, na ordem de tentar.
    pub fn tentativas(&self) -> Vec<Self> {
        let so = Self {
            senao: vec![],
            ..self.clone()
        };
        let mut l = vec![so.clone()];
        // Os campos trocam os da última ação dita.
        let mut base = so;
        for s in &self.senao {
            match s {
                Senao::Perguntar => break,
                Senao::Campos(c) => {
                    let mut p = base.clone();
                    p.campos.extend(c.clone());
                    l.push(p);
                }
                Senao::Acao {
                    operacao,
                    nome,
                    campos,
                } => {
                    base.operacao = *operacao;
                    base.nome.clone_from(nome);
                    base.campos.clone_from(campos);
                    l.push(base.clone());
                }
            }
        }
        l
    }

    /// O passo em JSON. Sem `area`, o lugar já foi dito para o plano inteiro.
    pub fn em_json(&self, area: bool) -> Value {
        let mut o = self.campos.clone();
        let (qual, onde) = if self.operacao {
            ("op", "zona")
        } else {
            ("pedido", "em")
        };
        o.insert(qual.into(), json!(self.nome));
        if let Some(l) = self.lugar.as_ref().filter(|_| area) {
            let v = match &l.area {
                Area::Zona(Zona::Area(t)) if !self.operacao => json!(t),
                a => a.em_json(),
            };
            o.insert(onde.into(), v);
            if let Some(c) = &l.onde {
                // `onde` já é campo de operações antigas, com outro sentido.
                o.insert("condicao".into(), json!(c.to_string()));
            }
            if let Some(e) = &l.espera {
                o.insert("espera".into(), json!(e));
            }
        }
        if !self.senao.is_empty() {
            let l = self.senao.iter().map(Senao::em_json);
            o.insert("senao".into(), l.collect());
        }
        Value::Object(o)
    }

    /// A ação e os campos, como se escrevem, para contar qual valeu.
    pub fn dito(&self) -> String {
        escritor::uma_acao(self)
    }

    /// Se ele cabe num plano de operações, como os de sempre.
    fn de_plano(&self) -> bool {
        let simples = |l: &Lugar| l.onde.is_none() && matches!(l.area, Area::Zona(_));
        self.operacao && self.senao.is_empty() && self.lugar.as_ref().is_none_or(simples)
    }
}

impl Linha {
    /// Lê a linha escrita. Só confere a escrita; os campos, quem confere é [`Linha::ajustar`].
    pub fn ler(texto: &str, registro: &Registro) -> Result<Self, String> {
        leitor::ler(texto, &Casa { registro })
    }

    /// A linha que diz o mesmo que esta.
    pub fn escrever(&self, registro: &Registro) -> String {
        escritor::escrever(self, &Casa { registro })
    }

    /// Lê o JSON de um pedido simples, de um plano ou de vários `passos`.
    pub fn de_json(v: &Value) -> Result<Self, String> {
        let Value::Object(mut o) = inteiro(v) else {
            return Err("o pedido em JSON é um grupo de campos".into());
        };
        let varios = ["passos", "operacoes"]
            .into_iter()
            .find(|k| o.contains_key(*k));
        let Some(varios) = varios else {
            // Um passo só pode trazer junto o que é da linha inteira.
            let mut tira = |k: &str| {
                let e = o.get(k).is_some_and(Value::is_boolean);
                e.then(|| o.remove(k)).flatten() == Some(json!(true))
            };
            return Ok(Self {
                simular: tira("simular"),
                imagem: tira("imagem"),
                sem_sombra: tira("sem_sombra"),
                passos: vec![Passo::ler(Value::Object(o), &None)?],
                ..Self::default()
            });
        };
        let Some(Value::Array(l)) = o.remove(varios) else {
            return Err(format!("{varios} precisa ser uma lista"));
        };
        if l.is_empty() {
            return Err("o pedido não tem nenhum passo".into());
        }
        let espera = o.remove("espera").map(|t| texto("espera", t)).transpose()?;
        let padrao = match o.remove("zona") {
            Some(z) => Some(Lugar {
                area: Area::ler(&z)?,
                onde: None,
                espera,
            }),
            None if espera.is_some() => {
                return Err("há espera para o plano inteiro, mas não a zona dele".into());
            }
            None => None,
        };
        let aceitar = o.remove("aceitar").map(|a| aceites(&a)).transpose()?;
        Ok(Self {
            simular: sim("simular", o.remove("simular"))?,
            passos: l
                .into_iter()
                .map(|p| Passo::ler(p, &padrao))
                .collect::<Result<_, _>>()?,
            aceitar: aceitar.unwrap_or_default(),
            perfil: o.remove("perfil").map(|t| texto("perfil", t)).transpose()?,
            porque: o
                .remove("descricao")
                .map(|t| texto("descricao", t))
                .transpose()?,
            imagem: sim("imagem", o.remove("imagem"))?,
            sem_sombra: sim("sem_sombra", o.remove("sem_sombra"))?,
            resto: o,
        })
    }

    /// As medidas de outras áreas que cada passo usa, com o campo em que entram.
    pub fn medidas(&self) -> Vec<Vec<(String, De)>> {
        let do_passo = |p: &Passo| {
            let mut sai = Vec::new();
            for (k, v) in &p.campos {
                let mut l = Vec::new();
                if let Some(c) = v.as_str().and_then(|t| Conta::ler(t).ok()) {
                    c.medidas(&mut l);
                }
                sai.extend(l.into_iter().map(|d| (k.clone(), d)));
            }
            let mut l = Vec::new();
            if let Some(c) = p.lugar.as_ref().and_then(|l| l.onde.as_ref()) {
                c.medidas(&mut l);
            }
            sai.extend(l.into_iter().map(|d| ("onde".into(), d)));
            // As do plano B também são lidas antes, mas o recibo é só do primeiro.
            let mut l = Vec::new();
            for s in &p.senao {
                let (Senao::Campos(c) | Senao::Acao { campos: c, .. }) = s else {
                    continue;
                };
                for c in c.values().filter_map(|v| Conta::ler(v.as_str()?).ok()) {
                    c.medidas(&mut l);
                }
            }
            sai.extend(l.into_iter().map(|d| ("senão".into(), d)));
            sai
        };
        self.passos.iter().map(do_passo).collect()
    }

    /// Se é um plano de operações, como os que o `corrigir` recebe.
    pub fn e_plano(&self) -> bool {
        !self.simular && !self.imagem && self.passos.iter().all(Passo::de_plano)
    }

    /// Os campos do plano que valem para a linha inteira.
    pub fn finais(&self) -> Map<String, Value> {
        let mut o = self.resto.clone();
        if !self.aceitar.is_empty() {
            o.insert("aceitar".into(), json!(self.aceitar));
        }
        if let Some(p) = &self.perfil {
            o.insert("perfil".into(), json!(p));
        }
        if let Some(p) = &self.porque {
            o.insert("descricao".into(), json!(p));
        }
        o
    }

    /// O JSON que já existia, sempre que ele basta: o pedido simples ou o plano. Senão, `passos`.
    pub fn em_json(&self) -> Value {
        let mut o = self.finais();
        if let [p] = &self.passos[..]
            && !(p.operacao || self.simular || self.imagem || !p.senao.is_empty())
            && o.is_empty()
        {
            return p.em_json(true);
        }
        if self.e_plano() {
            let primeiro = self.passos.first().and_then(|p| p.lugar.as_ref());
            let um_so = self.passos.iter().all(|p| p.lugar.as_ref() == primeiro);
            if let Some(l) = primeiro.filter(|_| um_so) {
                o.insert("zona".into(), l.area.em_json());
                if let Some(e) = &l.espera {
                    o.insert("espera".into(), json!(e));
                }
            }
            let l = self.passos.iter().map(|p| p.em_json(!um_so));
            o.insert("operacoes".into(), l.collect());
            return Value::Object(o);
        }
        let l = self.passos.iter().map(|p| p.em_json(true));
        o.insert("passos".into(), l.collect());
        for (k, v) in [
            ("simular", self.simular),
            ("imagem", self.imagem),
            ("sem_sombra", self.sem_sombra),
        ] {
            if v {
                o.insert(k.into(), json!(true));
            }
        }
        Value::Object(o)
    }
}

/// Uma bola ou uma caixa de lado reto, que a linha escreve com palavras.
fn esfera(z: &Zona) -> Option<([f64; 3], f64)> {
    match z {
        Zona::Forma(Forma::Esfera { centro, raio }) => Some((*centro, *raio)),
        _ => None,
    }
}
