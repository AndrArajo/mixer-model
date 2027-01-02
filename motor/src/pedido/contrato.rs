//! O contrato: cada operação declara nome, parâmetros, limites, o que altera e o
//! que exige. O manual e a conferência saem daqui, nunca de um texto à parte.

use super::verbos::{Mesa, Montado, Preparar, Pronto, Recusa, Verbo, da_casa, de_fora};
use crate::{
    Cena, Vizinhanca,
    camadas::{Config, parecido},
    encaixe::Encaixes,
    escultura::pinceis::Pinceis,
    esquema,
    formula::apelidos::Ditos,
    medida::Medidas,
    onde::Onde,
    perfil::Perfil,
    plugin::{Plugin, Tipo, listar},
    zona::Zona,
};
use glam::DAffine3;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::{Arc, LazyLock},
};

/// A saída de quem pediu um plug-in que não está aqui.
const INSTALE: &str = "Ponha a pasta dele em plugins/ ou na pasta plugins/ da configuração";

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
    /// Dividir a peça por um corte. A parede é medida dos dois lados dele, também na peça nova.
    Corte,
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
    /// Dá para pedir sem dizer a área: os campos dela já dizem.
    #[serde(default)]
    pub ja_diz_onde: bool,
    /// Ela mexe na peça inteira, e nunca num pedaço: a área só diz quais peças.
    #[serde(default)]
    pub peca_inteira: bool,
    /// Numa área travada ela para na borda e avisa, em vez de ser recusada inteira.
    #[serde(default)]
    pub para_na_trava: bool,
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
        if self.para_na_trava {
            l.push("na área travada: para na borda e avisa quantos pontos ficaram presos".into());
        }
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
    /// As medidas anotadas no trabalho. Fora de um trabalho, nenhuma.
    pub medidas: Medidas,
    /// Os pincéis salvos, para o traço que diz só o nome.
    pub pinceis: Pinceis,
}

impl Uso {
    pub fn novo(config: &Config, perfil: &str) -> Result<Self, String> {
        Ok(Self {
            perfil: config.perfil(perfil)?,
            encaixes: config.encaixes()?,
            medidas: Medidas::new(),
            pinceis: config.pinceis(),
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
    /// Os campos dela já dizem em que mexe: `apagar_peca objeto="base"` não precisa de área.
    const JA_DIZ_ONDE: bool = false;
    /// Ela vale para a peça inteira, como apagar e renomear. A área tem de ser o nome de uma
    /// peça ou uma soma delas, e aí é o mesmo que dizer `objeto`.
    const PECA_INTEIRA: bool = false;
    /// Ela mesma respeita as travas de [`Onde::travas`] e avisa o que ficou preso. A conferência
    /// continua valendo por cima.
    const PARA_NA_TRAVA: bool = false;

    /// Preenche com a configuração o que o pedido não disse.
    fn configurar(&mut self, _uso: &Uso) -> Result<(), String> {
        Ok(())
    }

    /// A área que os próprios parâmetros já dizem, se disserem.
    fn zona(&self) -> Option<Zona> {
        None
    }

    /// Outra área que a operação só olha, e de onde tira a forma nova.
    fn modelo(&self) -> Option<Zona> {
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

    /// Como [`Operacao::aplicar_em`], e devolve o que quem pediu precisa saber.
    fn aplicar_avisando(
        &self,
        cena: &mut Cena,
        alvo: &[usize],
        onde: &Onde,
    ) -> Result<Vec<String>, String> {
        self.aplicar_em(cena, alvo, onde).map(|()| vec![])
    }

    /// A mesma operação com menos força, da mais forte à mais fraca: é por aqui que se acha
    /// até onde dá. Cada uma traz só os campos que mudam.
    fn menores(&self) -> Vec<Value> {
        vec![]
    }
}

/// Uma operação com os parâmetros já conferidos.
trait Pronta {
    fn zona(&self) -> Option<Zona>;
    fn modelo(&self) -> Option<Zona>;
    fn folga(&self) -> f64;
    fn copias(&self) -> Vec<DAffine3>;
    fn aplicar_avisando(
        &self,
        cena: &mut Cena,
        alvo: &[usize],
        onde: &Onde,
    ) -> Result<Vec<String>, String>;
    fn menores(&self) -> Vec<Value>;
}

impl<O: Operacao> Pronta for O {
    fn zona(&self) -> Option<Zona> {
        Operacao::zona(self)
    }

    fn modelo(&self) -> Option<Zona> {
        Operacao::modelo(self)
    }

    fn folga(&self) -> f64 {
        Operacao::folga(self)
    }

    fn copias(&self) -> Vec<DAffine3> {
        Operacao::copias(self)
    }

    fn aplicar_avisando(
        &self,
        cena: &mut Cena,
        alvo: &[usize],
        onde: &Onde,
    ) -> Result<Vec<String>, String> {
        Operacao::aplicar_avisando(self, cena, alvo, onde)
    }

    fn menores(&self) -> Vec<Value> {
        Operacao::menores(self)
    }
}

/// `v` a cada passo mais perto de `parado`, com duas casas.
pub(crate) fn mais_perto_de(parado: f64, v: f64) -> Vec<f64> {
    let l = [0.75, 0.5, 0.25].map(|parte| {
        let v = parado + (v - parado) * parte;
        (v * 100.0).round() / 100.0
    });
    let mut l: Vec<f64> = l.into_iter().filter(|x| *x != v && *x != parado).collect();
    l.dedup();
    l
}

type Montar = fn(&Value, &Uso) -> Result<Box<dyn Pronta>, String>;

/// Quem faz: o próprio motor ou um programa de fora.
#[derive(Clone)]
enum Quem {
    Casa(Montar),
    Fora(Box<Plugin>),
}

/// Tudo o que um plano pode usar, da casa e de fora, na ordem em que foi registrado.
#[derive(Clone)]
pub struct Registro {
    operacoes: Vec<(Arc<Contrato>, Quem)>,
    /// Os pedidos simples do motor.
    pedidos: Arc<Vec<(Verbo, Preparar)>>,
    /// O que os plug-ins oferecem e não é operação.
    ofertas: Vec<Plugin>,
    /// Plug-in que está na pasta mas não dá para usar, e por quê.
    defeitos: Vec<(String, String)>,
}

/// Um pedido que já passou pelo contrato e só falta aplicar.
pub struct Chamada<'a> {
    pub contrato: &'a Contrato,
    feita: Feita<'a>,
    /// Os nomes da linha que vieram nos passos de uma fórmula.
    ditos: Ditos,
}

enum Feita<'a> {
    Casa(Box<dyn Pronta>),
    Fora(&'a Plugin, Value),
}

impl Chamada<'_> {
    pub fn zona(&self) -> Option<Zona> {
        match &self.feita {
            Feita::Casa(o) => o.zona(),
            Feita::Fora(..) => None,
        }
    }

    pub fn modelo(&self) -> Option<Zona> {
        match &self.feita {
            Feita::Casa(o) => o.modelo(),
            Feita::Fora(..) => None,
        }
    }

    /// O plug-in não diz por pedido: vale o que a ficha dele promete não passar.
    pub fn folga(&self) -> f64 {
        let maior = self.contrato.mudanca_max_mm;
        match &self.feita {
            Feita::Casa(o) => o.folga().min(maior),
            Feita::Fora(..) => maior,
        }
    }

    pub fn copias(&self) -> Vec<DAffine3> {
        match &self.feita {
            Feita::Casa(o) => o.copias(),
            Feita::Fora(..) => vec![],
        }
    }

    /// O mesmo pedido mais fraco. O plug-in não diz por onde afrouxar.
    pub fn menores(&self) -> Vec<Value> {
        match &self.feita {
            Feita::Casa(o) => o.menores(),
            Feita::Fora(..) => vec![],
        }
    }

    /// O plug-in e os parâmetros dele, quando é um que faz.
    pub fn de_fora(&self) -> Option<(&Plugin, &Value)> {
        match &self.feita {
            Feita::Casa(_) => None,
            Feita::Fora(p, v) => Some((p, v)),
        }
    }

    pub fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        self.aplicar_em(cena, alvo, &Onde::tudo())
    }

    pub fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        self.aplicar_avisando(cena, alvo, onde).map(|_| ())
    }

    /// Aplica, e devolve os avisos da própria operação.
    pub fn aplicar_avisando(
        &self,
        cena: &mut Cena,
        alvo: &[usize],
        onde: &Onde,
    ) -> Result<Vec<String>, String> {
        match &self.feita {
            Feita::Casa(o) => {
                let r = o.aplicar_avisando(cena, alvo, onde);
                r.map_err(|e| self.ditos.no_erro(e))
            }
            Feita::Fora(..) => Err("é de um plug-in, e só roda dentro de um trabalho".into()),
        }
    }
}

/// O que o motor tem de fábrica. Os esquemas não mudam enquanto o programa roda e custam
/// caro de montar, então saem uma vez só.
static DA_CASA: LazyLock<Registro> = LazyLock::new(|| {
    let mut r = Registro {
        operacoes: vec![],
        pedidos: Arc::new(da_casa()),
        ofertas: vec![],
        defeitos: vec![],
    };
    crate::operacoes::registrar(&mut r);
    r
});

impl Default for Registro {
    fn default() -> Self {
        DA_CASA.clone()
    }
}

/// O nome da pasta do plug-in, que é o começo do nome composto.
fn dono(nome: &str) -> &str {
    nome.split_once('.').map_or(nome, |n| n.0)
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
            ja_diz_onde: O::JA_DIZ_ONDE,
            peca_inteira: O::PECA_INTEIRA,
            para_na_trava: O::PARA_NA_TRAVA,
            parametros,
        };
        let montar: Montar = |v, uso| {
            let mut o: O = serde_json::from_value(v.clone()).map_err(|e| e.to_string())?;
            o.configurar(uso)?;
            Ok(Box::new(o))
        };
        self.operacoes.retain(|o| o.0.nome != O::NOME);
        self.operacoes
            .push((Arc::new(contrato), Quem::Casa(montar)));
    }

    /// As operações do motor e tudo o que há nas pastas de plug-in da configuração.
    pub fn de(config: &Config) -> Self {
        let mut r = Self::default();
        let pastas: Vec<PathBuf> = config.plugins().map(Path::to_path_buf).collect();
        r.de_fora(&pastas);
        r
    }

    /// Acrescenta o que há nas pastas. Dois plug-ins com o mesmo nome: nenhum vale, porque o
    /// motor não adivinha qual dos dois a pessoa quis.
    fn de_fora(&mut self, pastas: &[PathBuf]) {
        let achados = pastas.iter().flat_map(|p| listar(p));
        let mut donos: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
        let mut bons = Vec::new();
        for (nome, p) in achados {
            match p {
                Err(e) => self.defeitos.push((dono(&nome).into(), e)),
                Ok(p) => {
                    let l = donos.entry(p.ficha.nome.clone()).or_default();
                    if !l.contains(&p.pasta) {
                        l.push(p.pasta.clone());
                    }
                    bons.push(p);
                }
            }
        }
        for (nome, l) in donos.iter().filter(|d| d.1.len() > 1) {
            let l: Vec<String> = l.iter().map(|p| p.display().to_string()).collect();
            let diz = format!(
                "há mais de um plug-in {nome}: {}. Tire ou renomeie os outros",
                l.join(" e ")
            );
            self.defeitos.push((nome.clone(), diz));
        }
        bons.retain(|p| donos[&p.ficha.nome].len() == 1);
        for p in bons {
            if p.ficha.tipo == Tipo::Operacao {
                let c = Arc::new(p.contrato());
                self.operacoes.push((c, Quem::Fora(Box::new(p))));
            } else {
                self.ofertas.push(p);
            }
        }
    }

    /// O que os plug-ins oferecem de um tipo.
    pub fn ofertas(&self, tipo: Tipo) -> impl Iterator<Item = &Plugin> {
        let operacoes = self.operacoes.iter().filter_map(|o| match &o.1 {
            Quem::Fora(p) => Some(&**p),
            Quem::Casa(_) => None,
        });
        operacoes
            .chain(&self.ofertas)
            .filter(move |p| p.ficha.tipo == tipo)
    }

    /// Os plug-ins à mão, pelo nome da pasta, com os que têm defeito.
    pub fn plugins(&self) -> Vec<String> {
        let feitos = self.operacoes.iter().filter_map(|o| match &o.1 {
            Quem::Fora(p) => Some(&p.ficha.nome),
            Quem::Casa(_) => None,
        });
        let l = feitos.chain(self.ofertas.iter().map(|p| &p.ficha.nome));
        let l = l.chain(self.defeitos.iter().map(|d| &d.0)).cloned();
        l.collect::<BTreeSet<_>>().into_iter().collect()
    }

    /// Plug-in que está na pasta e não dá para usar, e por quê.
    pub fn defeitos(&self) -> &[(String, String)] {
        &self.defeitos
    }

    /// Os pedidos simples, os do motor e os de fora.
    pub fn verbos(&self) -> Vec<Verbo> {
        let casa = self.pedidos.iter().map(|v| v.0.clone());
        casa.chain(self.ofertas(Tipo::Pedido).map(de_fora))
            .collect()
    }

    /// O pedido simples com este nome, se houver.
    pub fn pedido(&self, nome: &str) -> Option<Verbo> {
        let casa = self.pedidos.iter().find(|v| v.0.nome == nome);
        casa.map(|v| v.0.clone())
            .or_else(|| self.verbo_de_fora(nome).map(de_fora))
    }

    /// O mesmo. Sem ele, o erro diz o que fazer.
    pub fn verbo(&self, nome: &str) -> Result<Verbo, String> {
        if let Some(v) = self.pedido(nome) {
            return Ok(v);
        }
        let l = self.verbos();
        if let Some(e) = self.falta(nome) {
            return Err(e);
        }
        if nome.contains('.') {
            return Err(self.oferta(Tipo::Pedido, nome).err().unwrap_or_default());
        }
        let perto = parecido(nome, l.iter().map(|v| v.nome.as_str()));
        let desce = match self.achar(nome) {
            Ok(_) => format!(" {nome} é uma operação: use corrigir"),
            Err(_) => String::new(),
        };
        Err(format!("não conheço o pedido {nome}. {perto}{desce}"))
    }

    /// O plug-in que monta o plano deste pedido, quando é de fora.
    pub fn verbo_de_fora(&self, nome: &str) -> Option<&Plugin> {
        self.ofertas(Tipo::Pedido).find(|p| p.composto() == nome)
    }

    fn preparar(&self, nome: &str, campos: &Value) -> Result<Pronto, String> {
        let v = self.pedidos.iter().find(|v| v.0.nome == nome);
        v.ok_or(format!("{nome} não é um pedido do motor"))?.1(campos)
    }

    /// Um pedido do motor, já conferido, vira operações.
    pub(crate) fn montar(&self, nome: &str, campos: &Value, m: &Mesa) -> Result<Montado, Recusa> {
        (self.preparar(nome, campos)?.montar)(m)
    }

    /// O mesmo pedido com menos força, do mais forte ao mais fraco.
    pub(crate) fn menores(
        &self,
        nome: &str,
        campos: &Value,
        u: &Uso,
    ) -> Result<Vec<Value>, String> {
        Ok((self.preparar(nome, campos)?.menores)(u))
    }

    /// O plug-in pelo nome composto ou, se ele só oferece uma coisa, pelo da pasta.
    pub fn oferta(&self, tipo: Tipo, nome: &str) -> Result<&Plugin, String> {
        let certo = |p: &&Plugin| p.composto() == nome || p.nome() == nome;
        self.ofertas(tipo).find(certo).ok_or_else(|| {
            let l: Vec<String> = self.ofertas(tipo).map(Plugin::nome).collect();
            let l: Vec<&str> = l.iter().map(String::as_str).collect();
            let tipo = tipo.em_texto();
            self.falta(nome).unwrap_or_else(|| {
                if l.is_empty() {
                    format!("não há plug-in {nome} do tipo {tipo}. {INSTALE}")
                } else {
                    let perto = parecido(nome, l.into_iter());
                    format!("não há plug-in {nome} do tipo {tipo}. {perto}")
                }
            })
        })
    }

    /// Por que o plug-in dono do nome não serve, se ele estiver com defeito.
    fn falta(&self, nome: &str) -> Option<String> {
        let d = self.defeitos.iter().find(|d| d.0 == dono(nome))?;
        Some(format!("{nome} não dá para usar: {}", d.1))
    }

    /// Nome e versão dos plug-ins que estas operações usam.
    pub fn versoes<'a>(&self, ops: impl Iterator<Item = &'a str>) -> BTreeMap<String, String> {
        let mut l = BTreeMap::new();
        for op in ops {
            if let Ok((_, Quem::Fora(p))) = self.achar(op) {
                l.insert(p.ficha.nome.clone(), p.ficha.versao.clone());
            }
        }
        l
    }

    pub fn contratos(&self) -> impl Iterator<Item = &Contrato> {
        self.operacoes.iter().map(|o| &*o.0)
    }

    fn achar(&self, nome: &str) -> Result<&(Arc<Contrato>, Quem), String> {
        let achada = self.operacoes.iter().find(|o| o.0.nome == nome);
        achada.ok_or_else(|| self.sem(nome))
    }

    /// O erro de uma operação que não existe, com o que fazer.
    fn sem(&self, nome: &str) -> String {
        if let Some(e) = self.falta(nome) {
            return e;
        }
        let dele = format!("{}.", dono(nome));
        let l: Vec<&str> = self.contratos().map(|c| c.nome.as_str()).collect();
        let perto: Vec<&str> = l.iter().copied().filter(|n| n.starts_with(&dele)).collect();
        if !perto.is_empty() {
            return format!(
                "não conheço a operação {nome}. Esse plug-in tem: {}",
                perto.join(", ")
            );
        }
        if nome.contains('.') {
            return format!(
                "não conheço a operação {nome}: não há o plug-in {}. {INSTALE} ou tire essa \
                 operação do plano",
                dono(nome)
            );
        }
        let perto = parecido(nome, l.into_iter());
        format!("não conheço a operação {nome}. {perto}")
    }

    pub fn contrato(&self, nome: &str) -> Result<&Contrato, String> {
        self.achar(nome).map(|o| &*o.0)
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
        let (contrato, quem) = self.achar(nome)?;
        let mut parametros = parametros.clone();
        let ditos = Ditos::trocar(nome, &mut parametros).map_err(|e| format!("{nome}: {e}"))?;
        let erro = |e: String| format!("{nome}: {}", ditos.no_erro(e));
        esquema::conferir(&parametros, &contrato.parametros).map_err(erro)?;
        let feita = match quem {
            Quem::Casa(montar) => Feita::Casa(montar(&parametros, uso).map_err(erro)?),
            Quem::Fora(p) => Feita::Fora(p, parametros),
        };
        Ok(Chamada {
            contrato,
            feita,
            ditos,
        })
    }
}
