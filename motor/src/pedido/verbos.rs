//! Os pedidos simples, o nível de cima: "engrossar o indicador até 1,6 mm". Cada um tem um
//! esquema, como as operações, e vira um plano delas. O que faltar vem do perfil e é dito na
//! resposta.

use super::contrato::Uso;
use crate::{
    Arvore, Cena,
    consertar::Quais,
    corte::{Face, achar},
    encaixe::Modo,
    esquema,
    guia::Guia,
    obra::Obra,
    operacoes::destacar,
    pele::Faces,
    plugin::Plugin,
    regiao::Forma,
    zona::Zona,
};
use glam::DVec3;
use schemars::JsonSchema;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};

/// O campo que escolhe outro jeito de fazer o pedido.
pub const COM: &str = "com";

/// O manual de um pedido simples.
#[derive(Clone, Debug, PartialEq)]
pub struct Verbo {
    pub nome: String,
    pub descricao: String,
    pub serve_para: Vec<String>,
    /// Esquema JSON dos campos, com a unidade e os limites de cada um.
    pub parametros: Value,
    /// O jeito de escrever, depois do nome do trabalho.
    pub exemplo: String,
}

impl Verbo {
    pub fn manual(&self) -> String {
        let mut l = vec![format!("{}: {}", self.nome, self.descricao)];
        l.extend(esquema::explicar(&self.parametros));
        l.push(format!("exemplo: pedir NOME {}", self.exemplo));
        l.join("\n")
    }

    /// Troca texto por número, lista ou sim e não, como o esquema pede, e confere tudo.
    pub fn conferir(&self, campos: &Value) -> Result<Value, String> {
        let o = campos.as_object().ok_or("o pedido é um grupo de campos")?;
        let mut certo = Map::new();
        for (k, v) in o {
            let e = &self.parametros["properties"][k];
            let v = match v {
                Value::String(t) => arrumar(k, t, e)?,
                v => v.clone(),
            };
            certo.insert(k.clone(), v);
        }
        let v = Value::Object(certo);
        esquema::conferir(&v, &self.parametros)
            .map_err(|e| format!("{}: {e}. Exemplo: {}", self.nome, self.exemplo))?;
        Ok(v)
    }
}

/// `1,6`, `1.6mm` e `1.6 mm` são 1,6. Unidade diferente da do campo é recusada: ninguém
/// adivinha se 2 cm era mesmo 2 cm.
fn arrumar(campo: &str, t: &str, e: &Value) -> Result<Value, String> {
    let quer = |t: &str| match &e["type"] {
        Value::String(x) => x == t,
        Value::Array(l) => l.iter().any(|x| x == t),
        _ => false,
    };
    let limpo = t.trim();
    if quer("number") || quer("integer") {
        let fim = limpo.find(|c: char| !(c.is_ascii_digit() || ".,+-".contains(c)));
        let (numero, unidade) = limpo.split_at(fim.unwrap_or(limpo.len()));
        let certa = e["unidade"].as_str().unwrap_or_default();
        let unidade = unidade.trim();
        if !unidade.is_empty() && !unidade.eq_ignore_ascii_case(certa) && !numero.is_empty() {
            return Err(match certa {
                "" => format!("{campo} é um número sem unidade, e veio {t}"),
                c => format!("{campo} é em {c}, e veio {t}"),
            });
        }
        let n = numero.replace(',', ".");
        let erro = || format!("{campo} precisa ser um número, e veio {t}");
        if quer("integer")
            && let Ok(n) = n.parse::<i64>()
        {
            return Ok(json!(n));
        }
        let n = n.parse::<f64>().ok().filter(|n| n.is_finite());
        return Ok(json!(n.ok_or_else(erro)?));
    }
    if quer("boolean") {
        return match limpo.to_lowercase().as_str() {
            "sim" | "true" => Ok(json!(true)),
            "não" | "nao" | "false" => Ok(json!(false)),
            _ => Err(format!("{campo} é sim ou não, e veio {t}")),
        };
    }
    if quer("array") {
        let l = limpo.split(',').map(str::trim).filter(|p| !p.is_empty());
        return Ok(json!(l.collect::<Vec<_>>()));
    }
    Ok(json!(t))
}

/// Por que não deu, e o que fazer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recusa {
    pub motivo: String,
    pub saidas: Vec<String>,
}

impl From<String> for Recusa {
    fn from(motivo: String) -> Self {
        Self {
            motivo,
            saidas: vec![],
        }
    }
}

impl From<&str> for Recusa {
    fn from(motivo: &str) -> Self {
        motivo.to_owned().into()
    }
}

/// A figura e os números que valem para o pedido.
pub struct Mesa<'a> {
    pub cena: &'a Cena,
    /// A mesma, com as peças no lugar.
    pub posta: &'a Cena,
    pub guia: &'a Guia,
    pub uso: &'a Uso,
}

/// As duas peças de um encaixe que o pedido fez, para conferir a montagem.
#[derive(Clone, Debug, PartialEq)]
pub struct Par {
    pub pecas: [String; 2],
    /// Para onde a segunda sai.
    pub eixo: DVec3,
    /// O tipo de encaixe entre as faces.
    pub tipo: String,
    /// O vão pedido entre elas.
    pub vao_mm: f64,
    /// O que os furos tiram, menos o que os pinos põem.
    pub tirado_mm3: f64,
    /// As faces do encontro nasceram agora, do corte. As de `encaixar` já existiam.
    pub cortado: bool,
}

/// O que o pedido virou.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Montado {
    pub plano: Option<Value>,
    /// Depois do plano, consertar isto.
    pub conserta: Option<Quais>,
    pub par: Option<Par>,
    /// Cada valor que valeu e de onde ele veio.
    pub valores: Vec<String>,
    /// O pedido não disse a área: mostrar onde dá para cortar.
    pub propor: bool,
}

/// Um pedido simples do motor. Os campos dele são os do JSON.
pub trait Simples: DeserializeOwned + JsonSchema + 'static {
    const NOME: &'static str;
    const DESCRICAO: &'static str;
    const SERVE_PARA: &'static [&'static str];
    const EXEMPLO: &'static str;

    fn montar(&self, m: &Mesa) -> Result<Montado, Recusa>;

    /// O mesmo pedido com menos força, do mais forte ao mais fraco: é por aqui que se acha
    /// até onde dá. Cada um traz só os campos que mudam.
    fn menores(&self, _uso: &Uso) -> Vec<Value> {
        vec![]
    }
}

type Montar = Box<dyn Fn(&Mesa) -> Result<Montado, Recusa>>;
type Menores = Box<dyn Fn(&Uso) -> Vec<Value>>;

/// O que se faz com um pedido já conferido.
pub(super) struct Pronto {
    pub montar: Montar,
    pub menores: Menores,
}

pub(super) type Preparar = fn(&Value) -> Result<Pronto, String>;

pub(super) fn verbo<S: Simples>() -> (Verbo, Preparar) {
    let mut parametros = schemars::schema_for!(S).to_value();
    parametros["properties"][COM] = json!({
        "type": "string",
        "description": "O plug-in que faz este pedido, no lugar do motor.",
    });
    let v = Verbo {
        nome: S::NOME.into(),
        descricao: S::DESCRICAO.into(),
        serve_para: S::SERVE_PARA.iter().map(|t| (*t).into()).collect(),
        parametros,
        exemplo: S::EXEMPLO.into(),
    };
    let preparar: Preparar = |v| {
        let s = || serde_json::from_value::<S>(v.clone()).map_err(|e| e.to_string());
        let (a, b) = (s()?, s()?);
        Ok(Pronto {
            montar: Box::new(move |m| a.montar(m)),
            menores: Box::new(move |u| b.menores(u)),
        })
    };
    (v, preparar)
}

/// O pedido que um plug-in acrescenta: os campos dele e a área, que nenhum pedido dispensa.
pub(super) fn de_fora(p: &Plugin) -> Verbo {
    let f = &p.ficha;
    let mut e = f.parametros.clone();
    if !e.is_object() {
        e = json!({"type": "object", "additionalProperties": false});
    }
    if !e["properties"].is_object() {
        e["properties"] = json!({});
    }
    let area = "A área: palavras, nome, \"tudo\" ou centro e raio.";
    e["properties"]["em"] =
        json!({"anyOf": [{"type": "string"}, {"type": "object"}], "description": area});
    e["properties"]["peca"] = json!({"type": "string", "description": "Só nesta peça."});
    let mut falta = e["required"].as_array().cloned().unwrap_or_default();
    falta.push(json!("em"));
    e["required"] = json!(falta);
    Verbo {
        nome: p.composto(),
        descricao: f.descricao.clone(),
        serve_para: f.serve_para.clone(),
        parametros: e,
        exemplo: format!("{} \"ÁREA\"", p.composto()),
    }
}

/// Os pedidos do motor, na ordem em que o manual os mostra.
pub(super) fn da_casa() -> Vec<(Verbo, Preparar)> {
    vec![
        verbo::<Consertar>(),
        verbo::<Separar>(),
        verbo::<Unir>(),
        verbo::<Engrossar>(),
        verbo::<Alisar>(),
        verbo::<Mover>(),
        verbo::<Encaixar>(),
        verbo::<Preparo>(),
    ]
}

/// Uma área em palavras, como "camisa - gola", o nome de uma região, "tudo", ou uma forma:
/// `{"centro": [x,y,z], "raio": mm}`.
#[derive(Clone, Debug, PartialEq, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Em {
    Palavras(String),
    Forma(Map<String, Value>),
}

impl Em {
    pub fn zona(&self) -> Result<Zona, String> {
        match self {
            Self::Palavras(t) if t.trim().is_empty() => Err("a área está vazia".into()),
            Self::Palavras(t) if t.trim() == "tudo" => Ok(Zona::Tudo),
            Self::Palavras(t) => Ok(Zona::Area(t.clone())),
            Self::Forma(o) => Zona::ler(&Value::Object(o.clone())),
        }
    }

    /// Um pedaço do nome da peça nova.
    fn apelido(&self) -> Option<String> {
        let Self::Palavras(t) = self else { return None };
        let t = crate::frase::limpo(t);
        let t: Vec<&str> = t
            .split(|c: char| !c.is_alphanumeric())
            .filter(|p| !p.is_empty())
            .take(3)
            .collect();
        (!t.is_empty()).then(|| t.join("_"))
    }
}

/// Um plano com uma operação só, na área e na peça pedidas.
fn numa_area(em: &Em, peca: Option<&String>, mut op: Value) -> Result<Value, Recusa> {
    let zona = em.zona()?;
    // Números na zona só limitam: quem diz onde agir, aí, é a região da operação.
    op["regiao"] = match &zona {
        Zona::Forma(Forma::Esfera { centro, raio }) => {
            json!({"tipo": "esfera", "centro": centro, "raio": raio})
        }
        Zona::Forma(Forma::Caixa { min, max }) => {
            json!({"tipo": "caixa", "min": min, "max": max, "borda": 0})
        }
        Zona::Forma(_) => {
            return Err("diga a área em palavras, pelo nome, ou por centro e raio".into());
        }
        _ => Value::Null,
    };
    if op["regiao"].is_null() {
        op.as_object_mut().map(|o| o.remove("regiao"));
    }
    if let Some(p) = peca {
        op["objeto"] = json!(p);
    }
    Ok(json!({"zona": zona.em_json(), "operacoes": [op]}))
}

/// Um valor que valeu: o pedido, ou o de quem configurou.
fn valeu(l: &mut Vec<String>, campo: &str, pedido: Option<f64>, (v, de): (f64, &str)) -> f64 {
    match pedido {
        Some(p) => {
            l.push(format!("{campo} {p} mm"));
            p
        }
        None => {
            l.push(format!("{campo} {v} mm ({de})"));
            v
        }
    }
}

macro_rules! simples {
    ($tipo:ty: $nome:literal, $diz:literal, [$($serve:literal),+ $(,)?], $exemplo:literal;
     $($corpo:item)+) => {
        impl Simples for $tipo {
            const NOME: &'static str = $nome;
            const DESCRICAO: &'static str = $diz;
            const SERVE_PARA: &'static [&'static str] = &[$($serve),+];
            const EXEMPLO: &'static str = $exemplo;
            $($corpo)+
        }
    };
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Consertar {
    /// Os códigos do comando `problemas`, como P1, P3, ou `seguros`: todos os que o motor
    /// resolve sem mudar o que se vê.
    pub quais: Vec<String>,
}

simples! {
    Consertar: "consertar",
    "resolve problemas da lista, mede de novo e recusa o conserto que cria outro",
    ["consertar", "arrumar", "corrigir defeito", "furo", "problema"],
    "consertar quais=P1,P3";

    fn montar(&self, _m: &Mesa) -> Result<Montado, Recusa> {
        let quais = match &self.quais[..] {
            [] => return Err("diga os códigos, como P1,P3, ou seguros".into()),
            [q] if q == "seguros" => Quais::Seguros,
            l => Quais::Codigos(l.to_vec()),
        };
        Ok(Montado {
            conserta: Some(quais),
            ..Montado::default()
        })
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Engrossar {
    /// A área: palavras, nome, "tudo" ou centro e raio.
    pub em: Em,
    /// Só nesta peça.
    pub peca: Option<String>,
    /// A parede que tem de haver ali. Sem dizer, a recomendada do perfil.
    #[schemars(range(min = 0.1, max = 20.0), extend("unidade" = "mm"))]
    pub ate: Option<f64>,
}

simples! {
    Engrossar: "engrossar",
    "deixa a parede de uma área com a espessura que a impressora precisa",
    ["engrossar", "parede fina", "reforçar", "fino", "quebra"],
    "engrossar \"indicador direito\" ate=1.6";

    fn montar(&self, m: &Mesa) -> Result<Montado, Recusa> {
        let mut valores = vec![];
        let do_perfil = (m.uso.perfil.parede_recomendada_mm, "parede recomendada do perfil");
        let ate = valeu(&mut valores, "ate", self.ate, do_perfil);
        let op = json!({"op": "engrossar", "minimo_mm": ate});
        Ok(Montado {
            plano: Some(numa_area(&self.em, self.peca.as_ref(), op)?),
            valores,
            ..Montado::default()
        })
    }

    fn menores(&self, uso: &Uso) -> Vec<Value> {
        let p = &uso.perfil;
        let ate = self.ate.unwrap_or(p.parede_recomendada_mm);
        let l = [(ate + p.parede_min_mm) / 2.0, p.parede_min_mm];
        let l = l.map(|v| (v * 100.0).round() / 100.0);
        l.into_iter().filter(|v| *v < ate).map(|v| json!({"ate": v})).collect()
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Alisar {
    /// A área: palavras, nome, "tudo" ou centro e raio.
    pub em: Em,
    /// Só nesta peça.
    pub peca: Option<String>,
    /// Quantas passadas. Mais passadas, mais liso.
    #[serde(default = "dez")]
    #[schemars(range(min = 1, max = 100))]
    pub vezes: u32,
}

fn dez() -> u32 {
    10
}

simples! {
    Alisar: "alisar",
    "tira o serrilhado e a aspereza de uma área, sem encolher a peça",
    ["alisar", "suavizar", "liso", "áspero", "serrilhado"],
    "alisar \"camisa - gola\" vezes=20";

    fn montar(&self, _m: &Mesa) -> Result<Montado, Recusa> {
        let op = json!({"op": "suavizar", "iteracoes": self.vezes});
        Ok(Montado {
            plano: Some(numa_area(&self.em, self.peca.as_ref(), op)?),
            valores: vec![format!("vezes {}", self.vezes)],
            ..Montado::default()
        })
    }

    fn menores(&self, _uso: &Uso) -> Vec<Value> {
        let l = [self.vezes / 2, self.vezes / 4, 1];
        let mut l: Vec<u32> = l.into_iter().filter(|v| *v > 0 && *v < self.vezes).collect();
        l.dedup();
        l.into_iter().map(|v| json!({"vezes": v})).collect()
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Mover {
    /// A área: palavras, nome, "tudo" ou centro e raio.
    pub em: Em,
    /// Só esta peça.
    pub peca: Option<String>,
    /// Para a direita de quem olha de frente; negativo, para a esquerda.
    #[serde(default)]
    #[schemars(range(min = -1000.0, max = 1000.0), extend("unidade" = "mm"))]
    pub x: f64,
    /// Para trás; negativo, para a frente.
    #[serde(default)]
    #[schemars(range(min = -1000.0, max = 1000.0), extend("unidade" = "mm"))]
    pub y: f64,
    /// Para cima; negativo, para baixo.
    #[serde(default)]
    #[schemars(range(min = -1000.0, max = 1000.0), extend("unidade" = "mm"))]
    pub z: f64,
}

simples! {
    Mover: "mover",
    "leva uma área ou uma peça para outro lugar, com a borda presa no resto",
    ["mover", "puxar", "empurrar", "afastar", "levantar", "abaixar"],
    "mover \"braço direito\" z=2";

    fn montar(&self, _m: &Mesa) -> Result<Montado, Recusa> {
        let v = [self.x, self.y, self.z];
        if v == [0.0; 3] {
            return Err("diga quanto em x, y ou z, em mm".into());
        }
        let op = json!({"op": "puxar", "vetor": v});
        let nomes = ["x", "y", "z"].iter().zip(v).filter(|x| x.1 != 0.0);
        Ok(Montado {
            plano: Some(numa_area(&self.em, self.peca.as_ref(), op)?),
            valores: nomes.map(|(n, v)| format!("{n} {v} mm")).collect(),
            ..Montado::default()
        })
    }

    fn menores(&self, _uso: &Uso) -> Vec<Value> {
        let campos = [("x", self.x), ("y", self.y), ("z", self.z)];
        let com = |parte: f64| {
            let l = campos.iter().filter(|c| c.1 != 0.0);
            let l = l.map(|(n, v)| ((*n).to_owned(), json!((v * parte * 100.0).round() / 100.0)));
            Value::Object(l.collect())
        };
        [0.75, 0.5, 0.25].map(com).to_vec()
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Unir {
    /// As peças, separadas por vírgula. O resultado fica com o nome da primeira.
    #[schemars(length(min = 2, max = 50))]
    pub pecas: Vec<String>,
}

simples! {
    Unir: "unir",
    "funde peças que se encostam numa só, sem parede no meio",
    ["unir", "fundir", "colar", "juntar", "uma peça só"],
    "unir pecas=corpo,cabeca";

    fn montar(&self, m: &Mesa) -> Result<Montado, Recusa> {
        for p in &self.pecas {
            m.cena.peca(p)?;
        }
        let uma = |p: &String| {
            json!({"op": "booleana", "conta": "unir", "objeto": self.pecas[0], "com": p})
        };
        let ops: Vec<Value> = self.pecas[1..].iter().map(uma).collect();
        Ok(Montado {
            plano: Some(json!({"operacoes": ops})),
            valores: vec![format!("peças {}", self.pecas.join(" + "))],
            ..Montado::default()
        })
    }
}

/// Como as duas peças se prendem.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Prende {
    Pinos,
    Nenhum,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Reto {
    /// Reto, no plano da emenda.
    Plano,
    /// No meio do caminho entre a área e o resto, com a forma que a borda tiver.
    Curvo,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Separar {
    /// A área que vira peça. Sem ela, o motor mostra onde dá para cortar e não corta nada.
    pub em: Option<Em>,
    /// A peça que a área divide.
    pub peca: Option<String>,
    /// Nome da peça nova. Sem dizer, o da área.
    pub nome: Option<String>,
    /// `pinos` ou `nenhum`. Sem dizer, pinos no corte plano e nenhum no curvo.
    pub encaixe: Option<Prende>,
    /// `plano` ou `curvo`. Sem dizer, plano.
    pub corte: Option<Reto>,
    /// Vão entre as duas faces. Sem dizer, o do tipo de encaixe em `encaixes.json`.
    #[schemars(range(min = 0.0, max = 5.0), extend("unidade" = "mm"))]
    pub folga: Option<f64>,
    /// Quantos pinos, se couberem.
    #[serde(default = "dois")]
    #[schemars(range(min = 1, max = 6))]
    pub pinos: u32,
    /// Grossura do pino. Sem dizer, a de `encaixes.json`.
    #[schemars(range(min = 0.8, max = 100.0), extend("unidade" = "mm"))]
    pub diametro: Option<f64>,
}

fn dois() -> u32 {
    2
}

/// O tipo de encaixe entre duas faces coladas.
const COLADO: &str = "colado";

/// Os pinos que ligam duas peças: a operação pronta ou por que não cabem.
fn pinos(
    face: &Face,
    figura: &Arvore,
    uso: &Uso,
    (diametro, quantos, sem_pino): (Option<f64>, u32, &str),
    ([de, para], eixo): ([&str; 2], DVec3),
    valores: &mut Vec<String>,
) -> Result<(Value, f64), Recusa> {
    // Em volta do furo sobra parede que a conferência aceite, e não só a que o pino pede.
    let mut c = uso.encaixes.pino.clone();
    c.parede_mm = c.parede_mm.max(uso.perfil.parede_min_mm);
    let c = &c;
    let folga = uso.encaixes.folga(&c.tipo, &uso.perfil)?;
    let d = valeu(valores, "pino", diametro, (c.diametro_mm, "encaixes"));
    let entra = c.entra_mm;
    let l = face.lugares(figura, c, (d, entra, folga), quantos as usize);
    if l.is_empty() {
        let mut saidas = vec![sem_pino.to_owned()];
        if let Some(menor) = face.maior_pino(figura, c, d, (entra, folga)) {
            saidas.insert(0, format!("diametro={menor}, o maior que cabe"));
        }
        return Err(Recusa {
            motivo: format!(
                "o pino de {d} mm não cabe: a face do corte tem {:.1} mm de lado a lado, e o \
                 furo precisa de {} mm de parede em volta, até o fundo",
                face.espessura_mm(),
                c.parede_mm
            ),
            saidas,
        });
    }
    valores.push(format!("{} pino(s), folga {folga} mm por lado", l.len()));
    // O pino solto fura as duas peças; o fixo fura uma e nasce na outra.
    let solto = c.modo == Modo::Solto && d < c.em_pe_diametro_min_mm;
    let cilindro = |r: f64, h: f64| std::f64::consts::PI * r * r * h;
    let furo = cilindro(d / 2.0 + folga, entra + c.fundo_mm);
    let tira = if solto {
        furo * 2.0
    } else {
        furo - cilindro(d / 2.0, entra)
    };
    let um = |p: &DVec3| json!({"centro": p.to_array(), "eixo": eixo.to_array(), "diametro": d});
    let op = json!({
        "op": "pinos", "zona": "tudo", "objeto_pino": de, "objeto_furo": para,
        "lista": l.iter().map(um).collect::<Vec<_>>(),
    });
    Ok((op, tira * l.len() as f64))
}

/// A peça que a área divide e as faces dela.
pub(crate) fn a_peca(
    m: &Mesa,
    zona: &Zona,
    peca: Option<&String>,
) -> Result<(usize, Faces), Recusa> {
    let faces = m.guia.faces(zona, m.posta)?;
    let tem = |i: &usize| faces[*i].contains(&true) && faces[*i].contains(&false);
    let l: Vec<usize> = match peca {
        Some(p) => vec![m.cena.peca(p)?],
        None => (0..faces.len()).filter(tem).collect(),
    };
    match l[..] {
        [i] if tem(&i) => Ok((i, faces.into_iter().nth(i).unwrap_or_default())),
        [] | [_] => Err(
            "a área não divide peça nenhuma: ela é uma peça inteira ou não passa \
                         por ali"
                .into(),
        ),
        _ => Err(Recusa {
            motivo: "a área passa por mais de uma peça".into(),
            saidas: l
                .iter()
                .map(|&i| format!("peca={}", m.cena.objetos[i].nome))
                .collect(),
        }),
    }
}

simples! {
    Separar: "separar",
    "faz de uma área outra peça, com tampa dos dois lados, folga e pinos; sem área, propõe os cortes",
    ["separar", "dividir", "cortar em peças", "tirar a cabeça", "imprimir em partes"],
    "separar \"cabeça\" encaixe=pinos";

    fn montar(&self, m: &Mesa) -> Result<Montado, Recusa> {
        let Some(em) = &self.em else {
            return Ok(Montado { propor: true, ..Montado::default() });
        };
        let zona = em.zona()?;
        if zona == Zona::Tudo {
            return Err("diga a área que vira peça, e não a figura inteira".into());
        }
        let (i, area) = a_peca(m, &zona, self.peca.as_ref())?;
        let resto = m.cena.objetos[i].nome.clone();
        let curvo = self.corte == Some(Reto::Curvo);
        if curvo && self.encaixe == Some(Prende::Pinos) {
            return Err("pino precisa de face plana: use corte=plano, ou encaixe=nenhum".into());
        }
        let com_pinos = !curvo && self.encaixe != Some(Prende::Nenhum);
        let raiz = resto.split_once('.').map_or(resto.as_str(), |r| r.0);
        let nome = match (&self.nome, em.apelido()) {
            (Some(n), _) => n.clone(),
            (None, Some(a)) => m.cena.nome_livre(&format!("{raiz}.{a}")),
            (None, None) => return Err("diga o nome da peça nova, em nome".into()),
        };
        let e = &m.uso.encaixes;
        let tipo = if curvo { e.padrao.as_str() } else { COLADO };
        let mut valores = vec![format!("peça nova {nome}")];
        let folga = (e.folga(tipo, &m.uso.perfil)?.max(0.0), "encaixes");
        let vao = valeu(&mut valores, "folga entre as faces", self.folga, folga);
        let malha = &m.posta.objetos[i].malha;
        let mut op = json!({"op": "destacar", "objeto": resto, "nome": nome, "folga_mm": vao});
        let mut par = Par {
            pecas: [resto.clone(), nome.clone()],
            eixo: DVec3::Z,
            tipo: tipo.into(),
            vao_mm: vao,
            tirado_mm3: 0.0,
            cortado: true,
        };
        if curvo {
            let t = malha.medir();
            let t = DVec3::from(t.maximo).distance(DVec3::from(t.minimo));
            op["corte"] = json!("curvo");
            op["raio_mm"] = json!(t.ceil().clamp(1.0, 500.0));
            return Ok(Montado {
                plano: Some(json!({
                    "zona": zona.em_json(), "zona_margem_mm": 10, "operacoes": [op],
                })),
                par: Some(par),
                valores,
                ..Montado::default()
            });
        }
        let outra_saida = |motivo: String| Recusa {
            motivo,
            saidas: vec![
                "corte=curvo, que segue a borda da área, sem pinos".into(),
                "outra área, com a borda mais reta".into(),
            ],
        };
        let c = achar(malha, &area).map_err(outra_saida)?;
        // A conferência aceita mudança até 10 mm fora da área.
        let margem = c.desvio_mm + 1.0;
        if margem > 10.0 {
            return Err(outra_saida(format!(
                "a borda da área não é plana: sai {:.1} mm do plano", c.desvio_mm
            )));
        }
        par.eixo = DVec3::from(c.normal);
        op["raio_mm"] = json!((c.raio_mm + 1.0).ceil().min(500.0));
        let feita = destacar(&Obra::de(malha), &area, &c, vao).map_err(outra_saida)?;
        let figura = Arvore::nova(malha);
        let face = Face::nova(&figura, &feita.tampa, par.eixo);
        let aparece = match c.aparece {
            a if a < 0.05 => "não aparece de frente".into(),
            a => format!("{:.0}% à vista de frente", a * 100.0),
        };
        valores.push(format!(
            "corte com {:.0} mm² de contato, {:.1} mm de espessura, {aparece}",
            face.area_mm2, face.espessura_mm()
        ));
        if c.emendas > 1 {
            valores.push(format!("a área se prende em {} lugares, e o corte solta todos", c.emendas));
        }
        if c.desvio_mm > 0.5 {
            valores.push(format!(
                "o corte é reto, e a borda da área sai até {:.1} mm dele", c.desvio_mm
            ));
        }
        let mut ops = vec![op];
        if com_pinos {
            let pecas = ([resto.as_str(), nome.as_str()], par.eixo);
            let pedido = (self.diametro, self.pinos, "encaixe=nenhum, para colar");
            let (op, tira) = pinos(&face, &figura, m.uso, pedido, pecas, &mut valores)?;
            ops.push(op);
            par.tirado_mm3 = tira;
        }
        Ok(Montado {
            plano: Some(json!({
                "zona": zona.em_json(), "zona_margem_mm": margem, "operacoes": ops,
            })),
            par: Some(par),
            valores,
            ..Montado::default()
        })
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Encaixar {
    /// As duas peças, separadas por vírgula: a do pino e a do furo.
    #[schemars(length(min = 2, max = 2))]
    pub pecas: Vec<String>,
    /// Quantos pinos, se couberem.
    #[serde(default = "dois")]
    #[schemars(range(min = 1, max = 6))]
    pub pinos: u32,
    /// Grossura do pino. Sem dizer, a de `encaixes.json`.
    #[schemars(range(min = 0.8, max = 100.0), extend("unidade" = "mm"))]
    pub diametro: Option<f64>,
}

simples! {
    Encaixar: "encaixar",
    "põe pinos entre duas peças que já se encostam",
    ["encaixar", "encaixe", "pino", "prender", "montar"],
    "encaixar pecas=corpo,cabeca pinos=2";

    fn montar(&self, m: &Mesa) -> Result<Montado, Recusa> {
        let l = [m.cena.peca(&self.pecas[0])?, m.cena.peca(&self.pecas[1])?];
        let nomes = l.map(|i| m.cena.objetos[i].nome.as_str());
        if l[0] == l[1] {
            return Err("são precisas duas peças diferentes".into());
        }
        let toque = crate::entre::face_plana(m.posta, l, &m.uso.encaixes.conferir);
        let Some((pontos, eixo)) = toque else {
            return Err(Recusa {
                motivo: format!("{} e {} não têm face plana encostada", nomes[0], nomes[1]),
                saidas: vec![format!("mover \"tudo\" peca={} até encostar", nomes[1])],
            });
        };
        let duas = l.map(|i| Obra::de(&m.posta.objetos[i].malha));
        let junta = crate::solidos::combinar(&duas[0], &duas[1], crate::solidos::Conta::Unir)?;
        let mut junta = junta.obra;
        junta.compactar();
        let malha = junta.malha();
        let figura = Arvore::nova(&malha);
        let face = Face::de_pontos(&figura, &pontos, eixo);
        let mut valores = vec![format!("{:.0} mm² de contato", face.area_mm2)];
        let pedido = (self.diametro, self.pinos, "deixar as duas sem pino, para colar");
        let (op, tirado_mm3) =
            pinos(&face, &figura, m.uso, pedido, (nomes, eixo), &mut valores)?;
        Ok(Montado {
            plano: Some(json!({"operacoes": [op]})),
            par: Some(Par {
                pecas: nomes.map(Into::into),
                eixo,
                tipo: COLADO.into(),
                vao_mm: 0.0,
                tirado_mm3,
                cortado: false,
            }),
            valores,
            ..Montado::default()
        })
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Preparo {
    /// Altura final da figura. Sem dizer, a que ela tem.
    #[schemars(range(min = 1.0, max = 1000.0), extend("unidade" = "mm"))]
    pub altura: Option<f64>,
}

simples! {
    Preparo: "preparar",
    "deixa a figura pronta para imprimir: altura, pé no chão e os consertos seguros",
    ["preparar", "imprimir", "altura", "tamanho", "pronta para imprimir"],
    "preparar altura=180";

    fn montar(&self, m: &Mesa) -> Result<Montado, Recusa> {
        let chao = m.posta.malhas().map(|m| m.medir().minimo[2]);
        let chao = chao.fold(f64::INFINITY, f64::min);
        let mut valores = vec![];
        let mut op = json!({"op": "transformar", "apoiar_chao": true});
        if let Some(a) = self.altura {
            op["altura_mm"] = json!(a);
            valores.push(format!("altura {a} mm"));
        }
        let fora = chao.abs() > m.uso.perfil.base_tolerancia_mm.max(0.001);
        if fora {
            valores.push(format!("a figura desce {chao:.2} mm até o chão"));
        }
        let mexe = fora || self.altura.is_some();
        Ok(Montado {
            plano: mexe.then(|| json!({"zona": "tudo", "operacoes": [op]})),
            conserta: Some(Quais::Seguros),
            valores,
            ..Montado::default()
        })
    }
}
