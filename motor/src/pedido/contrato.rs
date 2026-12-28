//! O contrato: cada operação declara nome, parâmetros, limites, o que altera e o
//! que exige. O manual e a conferência saem daqui, nunca de um texto à parte.

use crate::{
    Cena, Vizinhanca, camadas::Config, encaixe::Encaixes, esquema, onde::Onde, perfil::Perfil,
    zona::Zona,
};
use glam::DAffine3;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;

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
    /// Pai, grupo, origem, visível, travada, sombreado e modificadores da peça.
    Arranjo,
    /// Deixar a malha aberta de propósito. Sem isto, furo novo é recusado.
    Abertura,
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

/// Os números de impressão que valem para um pedido. Vêm da configuração, nunca da operação.
#[derive(Clone, Debug)]
pub struct Uso {
    pub perfil: Perfil,
    pub encaixes: Encaixes,
}

impl Uso {
    pub fn novo(config: &Config, perfil: &str) -> Result<Self, String> {
        Ok(Self {
            perfil: config.perfil(perfil)?,
            encaixes: config.encaixes()?,
        })
    }

    /// Os de fábrica.
    pub fn padrao() -> Result<Self, String> {
        let c = Config::padrao();
        Self::novo(&c, &c.perfil_padrao())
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

    /// Preenche com a configuração o que o pedido não disse.
    fn configurar(&mut self, _uso: &Uso) -> Result<(), String> {
        Ok(())
    }

    /// A área que os próprios parâmetros já dizem, se disserem.
    fn zona(&self) -> Option<Zona> {
        None
    }

    /// Quantos mm a superfície da área pode sair de onde estava só por causa deste
    /// pedido. A conferência aceita o lugar novo até aí; o resto da figura, nunca.
    fn folga(&self) -> f64 {
        0.0
    }

    /// Muda as peças `alvo` da cena. Cada operação escreve esta ou
    /// [`Operacao::aplicar_em`], que também recebe a área.
    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        self.aplicar_em(cena, alvo, &Onde::tudo())
    }

    /// Para onde a operação leva cópias inteiras da peça. A parede de uma cópia é
    /// comparada com a do original, e não com o que havia no lugar dela.
    fn copias(&self) -> Vec<DAffine3> {
        vec![]
    }

    /// Muda só o que está em `onde` nas peças `alvo`.
    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], _onde: &Onde) -> Result<(), String> {
        self.aplicar(cena, alvo)
    }
}

/// Uma operação com os parâmetros já conferidos.
trait Pronta {
    fn zona(&self) -> Option<Zona>;
    fn folga(&self) -> f64;
    fn copias(&self) -> Vec<DAffine3>;
    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String>;
}

impl<O: Operacao> Pronta for O {
    fn zona(&self) -> Option<Zona> {
        Operacao::zona(self)
    }

    fn folga(&self) -> f64 {
        Operacao::folga(self)
    }

    fn copias(&self) -> Vec<DAffine3> {
        Operacao::copias(self)
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        Operacao::aplicar_em(self, cena, alvo, onde)
    }
}

type Montar = fn(&Value, &Uso) -> Result<Box<dyn Pronta>, String>;

/// As operações que um plano pode usar, na ordem em que foram registradas.
pub struct Registro(Vec<(Contrato, Montar)>);

/// Um pedido que já passou pelo contrato e só falta aplicar.
pub struct Chamada<'a> {
    pub contrato: &'a Contrato,
    operacao: Box<dyn Pronta>,
}

impl Chamada<'_> {
    pub fn zona(&self) -> Option<Zona> {
        self.operacao.zona()
    }

    pub fn folga(&self) -> f64 {
        self.operacao.folga().min(self.contrato.mudanca_max_mm)
    }

    pub fn copias(&self) -> Vec<DAffine3> {
        self.operacao.copias()
    }

    pub fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        self.aplicar_em(cena, alvo, &Onde::tudo())
    }

    pub fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        self.operacao.aplicar_em(cena, alvo, onde)
    }
}

impl Default for Registro {
    fn default() -> Self {
        let mut r = Self(Vec::new());
        crate::operacoes::registrar(&mut r);
        r
    }
}

impl Registro {
    pub fn registrar<O: Operacao>(&mut self) {
        let mut parametros = schemars::schema_for!(O).to_value();
        if parametros["properties"].is_null() {
            parametros["properties"] = Value::Object(serde_json::Map::new());
        }
        let contrato = Contrato {
            nome: O::NOME.into(),
            descricao: O::DESCRICAO.into(),
            serve_para: O::SERVE_PARA.iter().map(|t| (*t).into()).collect(),
            altera: O::ALTERA.into(),
            exige: O::EXIGE.into(),
            mudanca_max_mm: O::MUDANCA_MAX_MM,
            parametros,
        };
        let montar: Montar = |v, uso| {
            let mut o: O = serde_json::from_value(v.clone()).map_err(|e| e.to_string())?;
            o.configurar(uso)?;
            Ok(Box::new(o))
        };
        self.0.retain(|o| o.0.nome != O::NOME);
        self.0.push((contrato, montar));
    }

    pub fn contratos(&self) -> impl Iterator<Item = &Contrato> {
        self.0.iter().map(|o| &o.0)
    }

    fn achar(&self, nome: &str) -> Result<&(Contrato, Montar), String> {
        self.0.iter().find(|o| o.0.nome == nome).ok_or_else(|| {
            let l: Vec<&str> = self.contratos().map(|c| c.nome.as_str()).collect();
            format!("não conheço a operação {nome}. Existem: {}", l.join(", "))
        })
    }

    pub fn contrato(&self, nome: &str) -> Result<&Contrato, String> {
        self.achar(nome).map(|o| &o.0)
    }

    /// Confere os parâmetros contra o contrato, com os números de fábrica.
    pub fn chamar(&self, nome: &str, parametros: &Value) -> Result<Chamada<'_>, String> {
        self.chamar_com(nome, parametros, &Uso::padrao()?)
    }

    /// Confere os parâmetros contra o contrato, com os números de quem configurou.
    pub fn chamar_com(
        &self,
        nome: &str,
        parametros: &Value,
        uso: &Uso,
    ) -> Result<Chamada<'_>, String> {
        let (contrato, montar) = self.achar(nome)?;
        let erro = |e: String| format!("{nome}: {e}");
        esquema::conferir(parametros, &contrato.parametros).map_err(erro)?;
        let operacao = montar(parametros, uso).map_err(erro)?;
        Ok(Chamada { contrato, operacao })
    }
}
