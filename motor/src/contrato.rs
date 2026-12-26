//! O contrato: cada operação declara nome, parâmetros, limites, o que altera e o
//! que exige. O manual e a conferência saem daqui, nunca de um texto à parte.

use crate::{Cena, Vizinhanca, esquema, zona::Zona};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::collections::BTreeMap;

/// O que uma operação pode mudar. O que mudar sem estar declarado é recusado.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dado {
    /// Lugar dos vértices.
    Forma,
    /// Quantidade e ligação dos triângulos.
    Triangulos,
    /// Cor, textura, UV e material.
    Cor,
    /// Criar, apagar ou renomear peças.
    Pecas,
}

/// O que precisa ser verdade antes de a operação começar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Exigencia {
    /// Uma área de verdade, e não `"zona": "tudo"`.
    ZonaLocal,
    /// Sem borda aberta nas peças em que mexe.
    MalhaFechada,
    /// Peças com textura.
    Textura,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Contrato {
    pub nome: String,
    pub descricao: String,
    /// Palavras de quem pede, para o comando `decidir` achar a operação.
    pub serve_para: Vec<String>,
    pub altera: Vec<Dado>,
    pub exige: Vec<Exigencia>,
    /// Nenhum ponto pode andar mais do que isto.
    pub mudanca_max_mm: f64,
    /// Esquema JSON dos parâmetros, com os limites de cada um.
    pub parametros: Value,
}

impl Contrato {
    /// O manual da operação, tirado do próprio contrato.
    pub fn manual(&self) -> String {
        let nomes = |v: Value| -> String {
            let l = v.as_array().cloned().unwrap_or_default();
            let l: Vec<&str> = l.iter().filter_map(Value::as_str).collect();
            if l.is_empty() {
                "nada".into()
            } else {
                l.join(", ")
            }
        };
        let mut l = vec![format!("{}: {}", self.nome, self.descricao)];
        l.extend(esquema::explicar(&self.parametros));
        l.push(format!(
            "altera: {} · exige: {} · nenhum ponto anda mais de {} mm",
            nomes(serde_json::json!(self.altera)),
            nomes(serde_json::json!(self.exige)),
            self.mudanca_max_mm
        ));
        l.join("\n")
    }

    /// Recusa antes de começar, se faltar algo que a operação exige.
    pub fn exigir(&self, cena: &Cena, alvo: &[usize], zona: &Zona) -> Result<(), String> {
        for e in &self.exige {
            let falta = match e {
                Exigencia::ZonaLocal => (*zona == Zona::Tudo)
                    .then(|| "uma zona de verdade, e não a figura inteira".to_owned()),
                Exigencia::MalhaFechada => alvo.iter().find_map(|&i| {
                    let v = Vizinhanca::nova(&cena.objetos[i].malha);
                    let n = v.arestas().iter().filter(|a| a.e_borda()).count();
                    let nome = &cena.objetos[i].nome;
                    (n > 0).then(|| format!("malha fechada, e {nome} tem {n} arestas de borda"))
                }),
                Exigencia::Textura => alvo
                    .iter()
                    .find(|&&i| cena.objetos[i].malha.uv.is_empty())
                    .map(|&i| format!("textura, e {} não tem", cena.objetos[i].nome)),
            };
            if let Some(f) = falta {
                return Err(format!("{} exige {f}", self.nome));
            }
        }
        Ok(())
    }
}

/// Uma operação do motor. Os campos dela são os parâmetros do plano.
pub trait Operacao: DeserializeOwned + JsonSchema + 'static {
    const NOME: &'static str;
    const DESCRICAO: &'static str;
    const SERVE_PARA: &'static [&'static str];
    const ALTERA: &'static [Dado];
    const EXIGE: &'static [Exigencia];
    const MUDANCA_MAX_MM: f64;

    /// A área que os próprios parâmetros já dizem, se disserem.
    fn zona(&self) -> Option<Zona> {
        None
    }

    /// Muda as peças `alvo` da cena.
    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String>;
}

/// Uma operação com os parâmetros já conferidos.
trait Pronta {
    fn zona(&self) -> Option<Zona>;
    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String>;
}

impl<O: Operacao> Pronta for O {
    fn zona(&self) -> Option<Zona> {
        Operacao::zona(self)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        Operacao::aplicar(self, cena, alvo)
    }
}

type Montar = fn(&Value) -> Result<Box<dyn Pronta>, String>;

/// As operações que um plano pode usar.
pub struct Registro(BTreeMap<String, (Contrato, Montar)>);

/// Um pedido que já passou pelo contrato e só falta aplicar.
pub struct Chamada<'a> {
    pub contrato: &'a Contrato,
    operacao: Box<dyn Pronta>,
}

impl Chamada<'_> {
    pub fn zona(&self) -> Option<Zona> {
        self.operacao.zona()
    }

    pub fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        self.operacao.aplicar(cena, alvo)
    }
}

impl Default for Registro {
    fn default() -> Self {
        let mut r = Self(BTreeMap::new());
        r.registrar::<crate::operacoes::Escalar>();
        r
    }
}

impl Registro {
    pub fn registrar<O: Operacao>(&mut self) {
        let contrato = Contrato {
            nome: O::NOME.into(),
            descricao: O::DESCRICAO.into(),
            serve_para: O::SERVE_PARA.iter().map(|t| (*t).into()).collect(),
            altera: O::ALTERA.into(),
            exige: O::EXIGE.into(),
            mudanca_max_mm: O::MUDANCA_MAX_MM,
            parametros: schemars::schema_for!(O).to_value(),
        };
        let montar: Montar = |v| match serde_json::from_value::<O>(v.clone()) {
            Ok(o) => Ok(Box::new(o)),
            Err(e) => Err(e.to_string()),
        };
        self.0.insert(O::NOME.into(), (contrato, montar));
    }

    pub fn contratos(&self) -> impl Iterator<Item = &Contrato> {
        self.0.values().map(|o| &o.0)
    }

    pub fn contrato(&self, nome: &str) -> Result<&Contrato, String> {
        self.0.get(nome).map(|o| &o.0).ok_or_else(|| {
            let l: Vec<&str> = self.0.keys().map(String::as_str).collect();
            format!("não conheço a operação {nome}. Existem: {}", l.join(", "))
        })
    }

    /// Confere os parâmetros contra o contrato.
    pub fn chamar(&self, nome: &str, parametros: &Value) -> Result<Chamada<'_>, String> {
        let contrato = self.contrato(nome)?;
        let erro = |e: String| format!("{nome}: {e}");
        esquema::conferir(parametros, &contrato.parametros).map_err(erro)?;
        let operacao = self.0[nome].1(parametros).map_err(erro)?;
        Ok(Chamada { contrato, operacao })
    }
}
