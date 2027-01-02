//! A ficha de um plug-in: quem ele é, o que oferece, o que recebe e o que pode mudar.
//! Uma pasta pode oferecer uma coisa só ou várias, cada uma com nome próprio.

use crate::{
    contrato::{Contrato, Dado, Exigencia},
    esquema,
    insumos::Insumo,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tipo {
    /// Devolve forma ou cor.
    Operacao,
    /// Devolve para onde chegar, sem mudar a figura.
    Alvo,
    /// Devolve uma nota.
    Medida,
    /// Lê ou grava um formato de arquivo.
    Arquivo,
    /// Um pedido novo: devolve o plano de operações que o faz.
    Pedido,
    /// Acha problemas que o motor não conhece.
    Detector,
    /// Diz se as peças, deitadas como vão para a mesa, podem ser impressas.
    Validador,
}

impl Tipo {
    pub fn em_texto(self) -> String {
        json!(self).as_str().unwrap_or_default().into()
    }
}

/// Tudo aqui é obrigatório, menos o que tem um padrão óbvio: quem escreve o
/// plug-in precisa dizer se usa GPU, se custa e se manda dados para fora.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ficha {
    pub nome: String,
    pub versao: String,
    pub licenca: String,
    pub descricao: String,
    pub tipo: Tipo,
    /// Programa e argumentos. A pasta do pedido vai no fim.
    pub comando: Vec<String>,
    pub recebe: Vec<Insumo>,
    /// O que a proposta pode mudar. Vazio nos tipos que não mudam a figura.
    pub devolve: Vec<Dado>,
    pub usa_gpu: bool,
    pub custa_dinheiro: bool,
    pub manda_para_fora: bool,
    pub tempo_limite_s: u64,
    #[serde(default = "dez")]
    pub mudanca_max_mm: f64,
    /// Esquema JSON dos parâmetros, com os limites.
    #[serde(default)]
    pub parametros: Value,
    /// Parâmetros para o `plugin testar`.
    #[serde(default)]
    pub exemplo: Value,
    /// Extensões que lê e que grava, no tipo arquivo.
    #[serde(default)]
    pub le: Vec<String>,
    #[serde(default)]
    pub grava: Vec<String>,
    /// Palavras de quem pede, para o `decidir` achar.
    #[serde(default)]
    pub serve_para: Vec<String>,
    /// O que precisa ser verdade antes de começar.
    #[serde(default)]
    pub exige: Vec<Exigencia>,
    /// O pedido simples que esta operação sabe fazer no lugar do motor, como `consertar`.
    #[serde(default)]
    pub jeito_de: String,
    /// Num jeito de `consertar`, as regras que ela resolve. Vazio: qualquer uma.
    #[serde(default)]
    pub resolve: Vec<String>,
    /// Qual das coisas de `oferece` esta é. Vazio: a pasta oferece uma só.
    #[serde(skip)]
    pub oferta: String,
}

fn dez() -> f64 {
    10.0
}

/// O que cada item de `oferece` diz. O resto vale para a pasta inteira.
const DA_OFERTA: [&str; 14] = [
    "nome",
    "tipo",
    "descricao",
    "serve_para",
    "recebe",
    "devolve",
    "exige",
    "parametros",
    "exemplo",
    "mudanca_max_mm",
    "le",
    "grava",
    "jeito_de",
    "resolve",
];

/// O que o dono da figura deixou, só para esta vez.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Autorizacao {
    pub mandar_para_fora: bool,
    pub gastar_dinheiro: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plugin {
    pub ficha: Ficha,
    pub pasta: PathBuf,
}

/// Cada coisa que as pastas de `raiz` com `plugin.json` oferecem, em ordem. Sem a pasta, a
/// lista é vazia.
pub fn listar(raiz: &Path) -> Vec<(String, Result<Plugin, String>)> {
    let itens = fs::read_dir(raiz).into_iter().flatten();
    let mut l: Vec<PathBuf> = itens
        .filter_map(|i| Some(i.ok()?.path()))
        .filter(|p| p.join("plugin.json").is_file())
        .collect();
    l.sort();
    l.into_iter()
        .flat_map(|p| match Plugin::ofertas(&p) {
            Ok(l) => l.into_iter().map(|p| (p.nome(), Ok(p))).collect(),
            Err(e) => {
                let nome = p.file_name().unwrap_or_default().to_string_lossy();
                vec![(nome.into_owned(), Err(e))]
            }
        })
        .collect()
}

pub fn achar(raiz: &Path, nome: &str) -> Result<Plugin, String> {
    achar_em(&[raiz.into()], nome)
}

/// Na primeira das pastas que tiver um com esse nome.
pub fn achar_em(raizes: &[PathBuf], nome: &str) -> Result<Plugin, String> {
    let l: Vec<_> = raizes.iter().flat_map(|r| listar(r)).collect();
    let nomes: Vec<String> = l.iter().map(|p| p.0.clone()).collect();
    let onde: Vec<String> = raizes.iter().map(|r| r.display().to_string()).collect();
    let certo = |p: &(String, Result<Plugin, String>)| {
        p.0 == nome || p.1.as_ref().is_ok_and(|p| p.composto() == nome)
    };
    match l.into_iter().find(certo) {
        Some((_, p)) => p,
        None if nomes.is_empty() => Err(format!("não há plug-in em {}", onde.join(", "))),
        None => Err(format!(
            "não há o plug-in {nome}. Existem: {}",
            nomes.join(", ")
        )),
    }
}

impl Ficha {
    fn conferir(&self) -> Result<(), String> {
        let certo = |c: bool, diz: &str| if c { Ok(()) } else { Err(diz.to_owned()) };
        certo(
            !self.versao.is_empty() && !self.licenca.is_empty(),
            "falta versão ou licença",
        )?;
        certo(!self.comando.is_empty(), "falta o comando")?;
        certo(
            (1..=3600).contains(&self.tempo_limite_s),
            "tempo_limite_s vai de 1 a 3600",
        )?;
        certo(
            self.mudanca_max_mm > 0.0 && self.mudanca_max_mm <= 1000.0,
            "mudanca_max_mm vai até 1000",
        )?;
        certo(
            self.devolve.is_empty() != (self.tipo == Tipo::Operacao),
            "operação diz o que devolve (forma, triangulos, cor); os outros tipos deixam vazio",
        )?;
        certo(
            self.jeito_de.is_empty() || self.tipo == Tipo::Operacao,
            "jeito_de é do tipo operacao, e só dele",
        )?;
        certo(
            self.resolve.is_empty() || self.jeito_de == "consertar",
            "resolve vale com jeito_de: consertar",
        )?;
        certo(
            !(self.devolve.iter()).any(|d| matches!(d, Dado::Pecas | Dado::Corte)),
            "plug-in não cria nem apaga peças",
        )?;
        certo(
            !matches!(self.tipo, Tipo::Detector | Tipo::Validador) || self.recebe.is_empty(),
            "detector e validador recebem as peças inteiras: deixe recebe vazio",
        )?;
        certo(
            (self.le.is_empty() && self.grava.is_empty()) != (self.tipo == Tipo::Arquivo),
            "le e grava são do tipo arquivo, e só dele",
        )
    }
}

/// A ficha comum somada com o que um item de `oferece` diz.
fn somada(comum: &Value, item: &Value) -> Result<Ficha, String> {
    let o = item
        .as_object()
        .ok_or("oferece é uma lista de grupos de campos")?;
    let nome = o.get("nome").and_then(Value::as_str).unwrap_or_default();
    let serve = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
    if nome.is_empty() || !nome.chars().all(serve) {
        return Err(format!(
            "oferece: {nome:?} não serve de nome (letras, números, _ e -)"
        ));
    }
    if let Some(k) = o.keys().find(|k| !DA_OFERTA.contains(&k.as_str())) {
        return Err(format!(
            "oferece.{nome}: {k} é da pasta inteira ou não existe. Aqui cabem: {}",
            DA_OFERTA.join(", ")
        ));
    }
    let mut v = comum.clone();
    for (k, x) in o.iter().filter(|x| x.0 != "nome") {
        v[k] = x.clone();
    }
    // Só operação devolve alguma coisa: a nota não herda o que a operação ao lado devolve.
    if v["tipo"] != "operacao" && o.get("devolve").is_none() {
        v["devolve"] = json!([]);
    }
    for k in ["recebe", "devolve"] {
        if v[k].is_null() {
            v[k] = json!([]);
        }
    }
    let f: Ficha = serde_json::from_value(v).map_err(|e| format!("oferece.{nome}: {e}"))?;
    Ok(Ficha {
        oferta: nome.into(),
        ..f
    })
}

impl Plugin {
    /// Uma pasta que oferece uma coisa só.
    pub fn abrir(pasta: &Path) -> Result<Self, String> {
        let mut l = Self::ofertas(pasta)?;
        if l.len() > 1 {
            let l: Vec<String> = l.iter().map(Self::nome).collect();
            return Err(format!("diga qual destes: {}", l.join(", ")));
        }
        Ok(l.remove(0))
    }

    /// Tudo o que uma pasta oferece, na ordem da ficha. Nunca vem vazio.
    pub fn ofertas(pasta: &Path) -> Result<Vec<Self>, String> {
        let a = pasta.join("plugin.json");
        let erro = |e: String| format!("{}: {e}", a.display());
        let b = fs::read(&a).map_err(|e| erro(e.to_string()))?;
        let mut v: Value = serde_json::from_slice(&b).map_err(|e| erro(e.to_string()))?;
        let itens = v.as_object_mut().and_then(|o| o.remove("oferece"));
        let l = match itens {
            None => {
                let f: Ficha = serde_json::from_slice(&b).map_err(|e| erro(e.to_string()))?;
                vec![f]
            }
            Some(Value::Array(l)) if !l.is_empty() => l
                .iter()
                .map(|i| somada(&v, i))
                .collect::<Result<_, _>>()
                .map_err(erro)?,
            Some(_) => return Err(erro("oferece precisa ser uma lista com itens".into())),
        };
        let nome = pasta.file_name().unwrap_or_default().to_string_lossy();
        for (i, f) in l.iter().enumerate() {
            if f.nome != nome {
                return Err(erro("o nome precisa ser o da pasta".into()));
            }
            f.conferir().map_err(|e| match f.oferta.as_str() {
                "" => erro(e),
                o => erro(format!("oferece.{o}: {e}")),
            })?;
            if l[..i].iter().any(|g| g.oferta == f.oferta) {
                return Err(erro(format!("oferece {} duas vezes", f.oferta)));
            }
        }
        let novo = |ficha| Self {
            ficha,
            pasta: pasta.into(),
        };
        Ok(l.into_iter().map(novo).collect())
    }

    /// Como a pessoa chama: o nome da pasta ou, se ela oferece várias coisas, o composto.
    pub fn nome(&self) -> String {
        if self.ficha.oferta.is_empty() {
            self.ficha.nome.clone()
        } else {
            self.composto()
        }
    }

    /// `figuras.trocar_cabeca`: o nome dentro de um plano, que nunca se confunde com o de uma
    /// operação do motor.
    pub fn composto(&self) -> String {
        let f = &self.ficha;
        let oferta = if f.oferta.is_empty() {
            &f.nome
        } else {
            &f.oferta
        };
        format!("{}.{oferta}", f.nome)
    }

    /// O mesmo contrato das operações do motor, tirado da ficha.
    pub fn contrato(&self) -> Contrato {
        let f = &self.ficha;
        Contrato {
            nome: self.composto(),
            descricao: f.descricao.clone(),
            serve_para: f.serve_para.clone(),
            altera: f.devolve.clone(),
            exige: f.exige.clone(),
            mudanca_max_mm: f.mudanca_max_mm,
            ja_diz_onde: false,
            peca_inteira: false,
            para_na_trava: false,
            parametros: f.parametros.clone(),
        }
    }

    /// Para o histórico: basta para saber de onde a mudança veio.
    pub fn assinatura(&self, parametros: &Value) -> Value {
        let f = &self.ficha;
        let mut v = json!({
            "nome": f.nome, "versao": f.versao, "licenca": f.licenca, "parametros": parametros,
        });
        if !f.oferta.is_empty() {
            v["oferta"] = json!(f.oferta);
        }
        v
    }

    /// Confere o pedido antes de escrever ou mandar qualquer coisa.
    pub fn liberar(&self, tipo: Tipo, parametros: &Value, a: Autorizacao) -> Result<(), String> {
        let (f, nome) = (&self.ficha, self.nome());
        if f.tipo != tipo {
            return Err(format!(
                "{nome} é do tipo {}, não {}",
                f.tipo.em_texto(),
                tipo.em_texto()
            ));
        }
        esquema::conferir(parametros, &f.parametros).map_err(|e| format!("{nome}: {e}"))?;
        let mut pede = Vec::new();
        if f.manda_para_fora && !a.mandar_para_fora {
            pede.push("manda o modelo para fora desta máquina (--autorizar fora)");
        }
        if f.custa_dinheiro && !a.gastar_dinheiro {
            pede.push("custa dinheiro (--autorizar dinheiro)");
        }
        if pede.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "{nome} não rodou: {}. Só o dono da figura autoriza",
                pede.join(" e ")
            ))
        }
    }
}
