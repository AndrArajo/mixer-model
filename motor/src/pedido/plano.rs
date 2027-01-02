//! O plano: um pedido em JSON, no mesmo formato do projeto antigo.

use crate::{
    Cena,
    camadas::Config,
    contrato::Registro,
    escultura::pinceis::por_extenso,
    formula::apelidos::Ditos,
    recibo::Expectativa,
    zona::{MARGEM, Zona},
};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// Campos dos planos antigos que só serviam para quem lia ou para o Blender.
const SO_PARA_LER: [&str; 8] = [
    "quadro",
    "modelos",
    "zona_motivo",
    "por_que_agora",
    "sem_ensaio",
    "nota",
    "de",
    "pedido",
];

#[derive(Clone, Debug, PartialEq)]
pub struct Plano {
    pub rotulo: String,
    pub descricao: String,
    pub zona: Option<Zona>,
    pub margem: f64,
    /// O que se sabe da zona antes de começar: "um pedaço, até 15 mm".
    pub espera: Option<Expectativa>,
    /// Nome em `perfis.json`. Sem ele, vale o do trabalho.
    pub perfil: Option<String>,
    /// A camada mais forte da configuração, só para este pedido.
    pub config: Option<Value>,
    /// O que a conferência recusaria e foi aceito por escrito, com o motivo.
    pub aceitar: BTreeMap<String, String>,
    pub operacoes: Vec<Pedido>,
    /// Nome e versão dos plug-ins com que o plano foi feito. Com outra versão, ele não roda.
    pub usa: BTreeMap<String, String>,
    /// O que não foi entendido e não faz falta.
    pub avisos: Vec<String>,
    /// Como veio, para o histórico.
    pub original: Value,
}

/// Uma operação dentro do plano.
#[derive(Clone, Debug, PartialEq)]
pub struct Pedido {
    pub op: String,
    /// Peças em que mexe. Vazio: todas.
    pub objetos: Vec<String>,
    pub zona: Option<Zona>,
    /// Vale junto com a do plano.
    pub espera: Option<Expectativa>,
    pub parametros: Value,
}

impl Plano {
    /// Aceita o plano inteiro, uma lista de operações ou uma operação só.
    pub fn ler(v: &Value) -> Result<Self, String> {
        Self::ler_com(v, &Config::padrao())
    }

    /// Como [`Plano::ler`], com os perfis de quem configurou.
    pub fn ler_com(v: &Value, config: &Config) -> Result<Self, String> {
        let inteiro = inteiro(v);
        let o = inteiro
            .as_object()
            .ok_or("o plano precisa ser um objeto JSON")?;
        let mut p = Self {
            rotulo: String::new(),
            descricao: String::new(),
            zona: None,
            margem: MARGEM,
            espera: None,
            perfil: None,
            config: None,
            aceitar: BTreeMap::new(),
            operacoes: Vec::new(),
            usa: BTreeMap::new(),
            avisos: Vec::new(),
            original: v.clone(),
        };
        for (k, v) in o {
            match k.as_str() {
                "rotulo" => p.rotulo = texto(k, v)?,
                "descricao" => p.descricao = texto(k, v)?,
                "zona" => p.zona = Some(Zona::ler(v)?),
                "zona_margem_mm" => {
                    let m = v.as_f64().filter(|m| (0.0..=10.0).contains(m));
                    p.margem = m.ok_or("zona_margem_mm precisa ser um número de 0 a 10")?;
                }
                "espera" => p.espera = Some(Expectativa::ler(&texto(k, v)?)?),
                "perfil" => p.perfil = Some(texto(k, v)?),
                "config" => p.config = Some(v.clone()),
                "aceitar" => p.aceitar = aceites(v)?,
                "usa" => {
                    p.usa = serde_json::from_value(v.clone())
                        .map_err(|_| "usa é {\"plug-in\": \"versão\"}")?;
                }
                "operacoes" => {
                    let l = v.as_array().ok_or("operacoes precisa ser uma lista")?;
                    p.operacoes = l.iter().map(Pedido::ler).collect::<Result<_, _>>()?;
                }
                _ if SO_PARA_LER.contains(&k.as_str()) => {}
                _ => p.avisos.push(format!("o plano tem {k}, que não uso")),
            }
        }
        let config = p.configurar(config)?;
        if let Some(n) = &p.perfil {
            config.perfil(n)?;
        }
        if p.operacoes.is_empty() {
            return Err("o plano não tem nenhuma operação".into());
        }
        p.pinceis_por_extenso(&config);
        p.nomes_de_sempre();
        Ok(p)
    }

    /// A fórmula se guarda com os nomes de sempre. As operações ficam com os que a pessoa
    /// escreveu, para o erro falar com eles; o que estiver errado se diz ao chamar cada uma.
    fn nomes_de_sempre(&mut self) {
        let mut v = inteiro(&self.original);
        let mut mudou = false;
        for o in v["operacoes"].as_array_mut().into_iter().flatten() {
            let nome = o["op"].as_str().unwrap_or_default().to_owned();
            let mut novo = o.clone();
            if Ditos::trocar(&nome, &mut novo).is_ok_and(|d| !d.nenhum()) {
                *o = novo;
                mudou = true;
            }
        }
        if mudou {
            self.original = v;
        }
    }

    /// O pedido guardado leva o pincel inteiro: mudar depois o pincel salvo não muda o traço já
    /// feito.
    fn pinceis_por_extenso(&mut self, config: &Config) {
        if self.operacoes.iter().all(|o| o.op != "traco") {
            return;
        }
        let salvos = config.pinceis();
        let mut v = inteiro(&self.original);
        let escritas = v["operacoes"].as_array_mut().into_iter().flatten();
        for (o, e) in self.operacoes.iter_mut().zip(escritas) {
            if o.op == "traco"
                && let Some(l) = e.get_mut("tracos")
            {
                por_extenso(l, &salvos);
                o.parametros["tracos"] = l.clone();
            }
        }
        self.original = v;
    }

    /// A configuração com o que o próprio pedido muda nela.
    pub fn configurar(&self, config: &Config) -> Result<Config, String> {
        match &self.config {
            Some(v) => config.com("pedido", v),
            None => Ok(config.clone()),
        }
    }

    /// Como veio, com a versão dos plug-ins que ele usa: aberto depois, dá o mesmo resultado ou
    /// diz que o plug-in mudou.
    pub fn guardado(&self, registro: &Registro) -> Value {
        let usa = registro.versoes(self.operacoes.iter().map(|o| o.op.as_str()));
        if usa.is_empty() {
            return self.original.clone();
        }
        let mut v = inteiro(&self.original);
        v["usa"] = json!(usa);
        v
    }

    /// Recusa o plano feito com outra versão de um plug-in que ele usa.
    pub fn conferir_versoes(&self, registro: &Registro) -> Result<(), String> {
        let tem = registro.versoes(self.operacoes.iter().map(|o| o.op.as_str()));
        for (nome, versao) in &tem {
            if let Some(pedida) = self.usa.get(nome).filter(|v| *v != versao) {
                return Err(format!(
                    "o plano foi feito com {nome} {pedida}, e aqui há o {versao}. Instale o \
                     {pedida} ou, para aceitar o {versao}, tire {nome} do campo usa"
                ));
            }
        }
        Ok(())
    }

    /// `escalar + engrossar`, para dar nome ao que não tem rótulo.
    pub fn nome(&self) -> String {
        if !self.rotulo.is_empty() {
            return self.rotulo.clone();
        }
        let mut l: Vec<&str> = self.operacoes.iter().map(|o| o.op.as_str()).collect();
        l.dedup();
        l.join(" + ")
    }
}

/// Uma lista de operações ou uma operação só também são um plano.
pub(super) fn inteiro(v: &Value) -> Value {
    match v {
        Value::Array(_) => json!({ "operacoes": v }),
        Value::Object(o) if o.contains_key("op") => json!({ "operacoes": [v] }),
        _ => v.clone(),
    }
}

fn texto(nome: &str, v: &Value) -> Result<String, String> {
    let t = v.as_str().map(str::to_owned);
    t.ok_or_else(|| format!("{nome} precisa ser um texto"))
}

pub(super) fn aceites(v: &Value) -> Result<BTreeMap<String, String>, String> {
    let certo = |(k, m): (&String, &Value)| {
        let motivo = m.as_str().filter(|m| !m.trim().is_empty())?;
        (k == "parede").then(|| (k.clone(), motivo.to_owned()))
    };
    let l = v.as_object().and_then(|o| o.iter().map(certo).collect());
    l.ok_or_else(|| "aceitar só vale para a parede, com o motivo: {\"parede\": \"por quê\"}".into())
}

impl Pedido {
    fn ler(v: &Value) -> Result<Self, String> {
        let mut o: Map<String, Value> = v
            .as_object()
            .cloned()
            .ok_or("cada operação precisa ser um objeto JSON")?;
        let op = o.remove("op").ok_or("há operação sem o campo op")?;
        let objetos = match o.remove("objeto") {
            None => vec![],
            Some(Value::String(n)) => vec![n],
            Some(Value::Array(l)) => l
                .iter()
                .map(|n| texto("objeto", n))
                .collect::<Result<_, _>>()?,
            Some(_) => return Err("objeto precisa ser um nome ou uma lista de nomes".into()),
        };
        Ok(Self {
            op: texto("op", &op)?,
            objetos,
            zona: o.remove("zona").map(|z| Zona::ler(&z)).transpose()?,
            espera: o
                .remove("espera")
                .map(|e| Expectativa::ler(&texto("espera", &e)?))
                .transpose()?,
            parametros: Value::Object(o),
        })
    }

    /// As peças pedidas, pelo nome inteiro ou pelo fim dele, depois do ponto.
    pub fn alvo(&self, cena: &Cena) -> Result<Vec<usize>, String> {
        // O objeto real acompanha a peça dele: só entra quando alguém o chama pelo nome.
        let com_forma = |i: &usize| {
            let o = &cena.objetos[*i];
            !o.malha.triangulos.is_empty() && !o.e_real()
        };
        if self.objetos.is_empty() {
            return Ok((0..cena.objetos.len()).filter(com_forma).collect());
        }
        self.objetos.iter().map(|n| cena.peca(n)).collect()
    }
}
