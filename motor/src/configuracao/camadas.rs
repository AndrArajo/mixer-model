//! A configuração em camadas: motor, projeto, trabalho e pedido. Cada uma escreve só o que
//! muda, a mais forte vale, e de cada valor se sabe de onde ele veio.

use super::{
    encaixe::Encaixes,
    perfil::Perfil,
    regra::{Examinador, Forca, Regra},
};
use crate::{
    arquivos::digital,
    escultura::pinceis::{self, Pinceis},
    esquema, figura,
    medir::regras,
};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::OnceLock,
};

/// Número do formato dos arquivos. Um motor novo abre todos os de antes.
pub const FORMATO: u64 = 1;
/// A pasta de configuração, no projeto de quem usa e dentro de cada trabalho.
pub const PASTA: &str = "mixer";
/// A camada mais forte.
pub const PEDIDO: &str = "pedido";

/// Os plug-ins que olham a figura, em `regras.json`, ao lado das regras.
pub const EXAMINADORES: [&str; 2] = ["detectores", "validadores"];

const DE_FABRICA: [(&str, &str); 4] = [
    ("perfis", include_str!("../../padroes/perfis.json")),
    ("encaixes", include_str!("../../padroes/encaixes.json")),
    ("regras", include_str!("../../padroes/regras.json")),
    ("pinceis", include_str!("../../padroes/pinceis.json")),
];

/// Os valores que valem agora. Nada aqui muda sozinho: outra camada dá outra `Config`.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// `{padrao, perfis: {nome: campos}, encaixes, regras: {nome: campos}, pinceis: {nome:
    /// campos}}`, já somado.
    valores: Value,
    /// Camada que escreveu cada valor, pelo caminho dele.
    origens: BTreeMap<String, String>,
    /// Pastas de plug-in, da mais fraca para a mais forte.
    plugins: Vec<PathBuf>,
    /// Pastas com os modelos do arquivo da figura, na mesma ordem.
    figuras: Vec<PathBuf>,
    /// O que só este pedido muda: continua por cima de camada que entre depois.
    pedido: Vec<Value>,
}

/// O que os arquivos aceitam, tirado das próprias estruturas.
struct Aceita {
    perfil: Value,
    encaixes: Value,
    regra: Value,
}

fn aceita() -> &'static Aceita {
    static A: OnceLock<Aceita> = OnceLock::new();
    A.get_or_init(|| {
        let mut perfil = schemars::schema_for!(Perfil).to_value();
        let texto = json!({"type": "string"});
        perfil["properties"]["herda"] =
            json!({"anyOf": [texto, {"type": "array", "items": texto}]});
        Aceita {
            perfil,
            encaixes: schemars::schema_for!(Encaixes).to_value(),
            regra: schemars::schema_for!(Regra).to_value(),
        }
    })
}

/// Quantas letras trocar, pôr ou tirar para uma palavra virar a outra.
fn distancia(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut linha: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut canto = linha[0];
        linha[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let troca = canto + usize::from(x != *y);
            canto = linha[j + 1];
            linha[j + 1] = troca.min(canto + 1).min(linha[j] + 1);
        }
    }
    linha[b.len()]
}

/// O nome que existe e que mais se parece com o que foi escrito, se algum se parecer.
pub fn perto<'a>(nome: &str, existem: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let (d, x) = existem.map(|x| (distancia(nome, x), x)).min()?;
    (d <= 2.max(nome.chars().count() / 3)).then_some(x)
}

/// "Quis dizer X?", quando há um nome parecido; senão, a lista.
pub fn parecido<'a>(nome: &str, existem: impl Iterator<Item = &'a str>) -> String {
    let l: Vec<&str> = existem.collect();
    match perto(nome, l.iter().copied()) {
        Some(x) => format!("Quis dizer {x}?"),
        None => format!("Existem: {}", l.join(", ")),
    }
}

fn junto(onde: &str, campo: &str) -> String {
    if onde.is_empty() {
        campo.into()
    } else {
        format!("{onde}.{campo}")
    }
}

/// Confere uma camada, que pode ter só uma parte dos campos. Anota todos os erros.
fn parcial(v: &Value, e: &Value, raiz: &Value, onde: &str, ruins: &mut Vec<String>) {
    let e = esquema::seguir(e, raiz);
    let (Some(o), true) = (v.as_object(), e["type"] == "object") else {
        ruins.extend(esquema::no(v, e, raiz, onde).err());
        return;
    };
    let vazio = Map::new();
    let campos = e["properties"].as_object().unwrap_or(&vazio);
    for (k, v) in o {
        let aqui = junto(onde, k);
        match campos.get(k) {
            Some(c) => parcial(v, c, raiz, &aqui, ruins),
            None if e["additionalProperties"] == false => ruins.push(format!(
                "{aqui}: não conheço este campo. {} O que é só do seu projeto vai em extra",
                parecido(k, campos.keys().map(String::as_str))
            )),
            None if e["additionalProperties"].is_object() => {
                parcial(v, &e["additionalProperties"], raiz, &aqui, ruins);
            }
            None => {}
        }
    }
}

/// Soma `de` em `para` e anota quem escreveu cada valor.
fn somar(
    para: &mut Value,
    de: &Value,
    onde: &str,
    camada: &str,
    origens: &mut BTreeMap<String, String>,
) {
    match (para, de) {
        (Value::Object(p), Value::Object(d)) => {
            for (k, v) in d {
                let destino = p.entry(k.clone()).or_insert_with(|| match v {
                    Value::Object(_) => json!({}),
                    _ => Value::Null,
                });
                somar(destino, v, &junto(onde, k), camada, origens);
            }
        }
        (p, d) => {
            let dentro = format!("{onde}.");
            origens.retain(|k, _| !k.starts_with(&dentro));
            *p = d.clone();
            origens.insert(onde.into(), camada.into());
        }
    }
}

/// O conteúdo de um dos arquivos como pedaço da árvore, no formato de hoje.
fn abrir_arquivo(nome: &str, v: Value) -> Result<Value, String> {
    let mut o = match v {
        Value::Object(o) => o,
        _ => return Err("precisa ser um grupo de campos".into()),
    };
    // Campo que começa com _ é anotação de quem escreveu.
    o.retain(|k, _| !k.starts_with('_'));
    let formato = o.remove("formato");
    let numero = formato.as_ref().map(Value::as_u64);
    match numero {
        Some(Some(n)) if n <= FORMATO => {}
        None => {}
        Some(Some(n)) => {
            return Err(format!(
                "é do formato {n}, e este motor lê até o {FORMATO}: use um motor mais novo"
            ));
        }
        Some(None) => return Err("formato precisa ser um número inteiro".into()),
    }
    if nome == "encaixes" {
        return Ok(json!({ "encaixes": o }));
    }
    let padrao = o.remove("padrao").map(|p| ("padrao".to_owned(), p));
    let mut de_fora = Map::new();
    if nome == "regras" {
        for k in EXAMINADORES {
            de_fora.extend(o.remove(k).map(|l| (k.to_owned(), l)));
        }
    }
    let dentro = match o.remove(nome) {
        Some(d) if o.is_empty() => d,
        // Dá para escolher só os plug-ins e ficar com as regras de antes.
        None if o.is_empty() && !de_fora.is_empty() => json!({}),
        // O formato de antes do número: um perfil ao lado do outro, cada um completo.
        None if nome == "perfis" && formato.is_none() => {
            for (_, p) in o.iter_mut() {
                if let Some(p) = p.as_object_mut() {
                    p.entry("herda").or_insert_with(|| json!(de_fabrica()));
                }
            }
            Value::Object(std::mem::take(&mut o))
        }
        _ => {
            let l: Vec<&str> = o.keys().map(String::as_str).collect();
            let sobra = if l.is_empty() {
                format!("falta {nome}")
            } else {
                format!("não conheço {}", l.join(", "))
            };
            return Err(format!("{sobra}. O arquivo tem formato e {nome}"));
        }
    };
    let mut fim = json!({ nome: dentro });
    if let (Some((k, p)), "perfis") = (padrao, nome) {
        fim[k] = p;
    }
    for (k, l) in de_fora {
        fim[k] = l;
    }
    Ok(fim)
}

/// O perfil de quem não diz nenhum, no próprio motor.
fn de_fabrica() -> &'static str {
    static N: OnceLock<String> = OnceLock::new();
    N.get_or_init(|| {
        let v: Value = serde_json::from_str(DE_FABRICA[0].1).unwrap_or_default();
        v["padrao"].as_str().unwrap_or_default().to_owned()
    })
}

/// A lista de plug-ins de um dos grupos, sem repetir.
fn examinadores(grupo: &str, v: &Value) -> Result<Vec<Examinador>, String> {
    let l = v.as_array().map(Vec::as_slice);
    let l = if v.is_null() { Some(&[][..]) } else { l };
    let l = l.ok_or(format!("{grupo} precisa ser uma lista"))?.iter();
    let l: Vec<Examinador> = l
        .map(|x| Examinador::ler(x).map_err(|e| format!("{grupo}: {e}")))
        .collect::<Result<_, _>>()?;
    match (1..l.len()).find(|&i| l[..i].iter().any(|x| x.nome == l[i].nome)) {
        Some(i) => Err(format!("{grupo}: {} está duas vezes", l[i].nome)),
        None => Ok(l),
    }
}

/// O que está errado numa camada, sozinha.
fn problemas(v: &Value) -> Vec<String> {
    let mut l = Vec::new();
    let Some(o) = v.as_object() else {
        return vec!["a configuração precisa ser um grupo de campos".into()];
    };
    let a = aceita();
    for (k, v) in o {
        let lista = |esquema: &Value, l: &mut Vec<String>| match v.as_object() {
            None => l.push(format!("{k} precisa ser um grupo de campos")),
            Some(o) => {
                for (nome, v) in o {
                    if nome.trim().is_empty() || nome.contains(['.', '/', '\\']) {
                        l.push(format!("{k}: {nome:?} não serve de nome"));
                    } else if v.is_object() {
                        parcial(v, esquema, esquema, &junto(k, nome), l);
                    } else {
                        l.push(format!("{k}.{nome} precisa ser um grupo de campos"));
                    }
                }
            }
        };
        match k.as_str() {
            "padrao" if v.is_string() => {}
            "padrao" => l.push("padrao precisa ser o nome de um perfil".into()),
            "perfis" => lista(&a.perfil, &mut l),
            "regras" => lista(&a.regra, &mut l),
            "pinceis" => lista(pinceis::aceita(), &mut l),
            "encaixes" => parcial(v, &a.encaixes, &a.encaixes, k, &mut l),
            k if EXAMINADORES.contains(&k) => l.extend(examinadores(k, v).err()),
            _ => {
                let existem = ["padrao", "perfis", "encaixes", "regras", "pinceis"].into_iter();
                let perto = parecido(k, existem.chain(EXAMINADORES));
                l.push(format!("não conheço {k}. {perto}"));
            }
        }
    }
    l
}

/// Troca `{"arquivo": "x.ini"}` pelo conteúdo do arquivo: a configuração guardada com a versão
/// não pode depender de um arquivo que alguém apague.
fn trazer_arquivos(v: &mut Value, pasta: &Path) -> Result<(), String> {
    let perfis = v.get_mut("perfis").and_then(Value::as_object_mut);
    for (_, p) in perfis.into_iter().flatten() {
        let l = p.get_mut("fatiador").and_then(Value::as_object_mut);
        for (_, f) in l.into_iter().flatten() {
            let nome = match f.as_object() {
                Some(o) if o.len() == 1 => o.get("arquivo").and_then(Value::as_str),
                _ => None,
            };
            if let Some(nome) = nome {
                let a = pasta.join(nome);
                let t = fs::read_to_string(&a).map_err(|e| format!("{}: {e}", a.display()))?;
                *f = Value::String(t);
            }
        }
    }
    Ok(())
}

/// A camada escrita numa pasta e o que há de errado nela. Arquivo que falta não é erro.
fn ler_pasta(pasta: &Path) -> (Value, Vec<String>) {
    let (mut tudo, mut ruins) = (json!({}), Vec::new());
    for (nome, _) in DE_FABRICA {
        let a = pasta.join(format!("{nome}.json"));
        let lido = match fs::read(&a) {
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => Err(e.to_string()),
            Ok(b) => serde_json::from_slice::<Value>(&b).map_err(|e| format!("JSON errado: {e}")),
        };
        let lido = lido.and_then(|v| abrir_arquivo(nome, v)).and_then(|mut v| {
            trazer_arquivos(&mut v, pasta)?;
            Ok(v)
        });
        let aqui = |e: String| format!("{}: {e}", a.display());
        match lido {
            Err(e) => ruins.push(aqui(e)),
            Ok(v) => {
                ruins.extend(problemas(&v).into_iter().map(aqui));
                somar(&mut tudo, &v, "", "", &mut BTreeMap::new());
            }
        }
    }
    (tudo, ruins)
}

impl Config {
    /// Só os valores de fábrica.
    pub fn padrao() -> Self {
        static C: OnceLock<Config> = OnceLock::new();
        C.get_or_init(|| {
            let mut c = Self {
                valores: json!({}),
                origens: BTreeMap::new(),
                plugins: vec![],
                figuras: vec![],
                pedido: vec![],
            };
            for (nome, texto) in DE_FABRICA {
                let v = serde_json::from_str(texto).map_err(|e| e.to_string());
                // Estes arquivos vão dentro do programa, e um teste os abre.
                let v = v.and_then(|v| abrir_arquivo(nome, v)).unwrap_or_default();
                somar(&mut c.valores, &v, "", "motor", &mut c.origens);
            }
            c
        })
        .clone()
    }

    /// Mais uma camada, mais forte que as de antes.
    pub fn com(&self, camada: &str, v: &Value) -> Result<Self, String> {
        let ruins = self.examinar(camada, v).1;
        if ruins.is_empty() {
            let mut c = self.clone();
            somar(&mut c.valores, v, "", camada, &mut c.origens);
            for p in &c.pedido {
                somar(&mut c.valores, p, "", PEDIDO, &mut c.origens);
            }
            if camada == PEDIDO {
                c.pedido.push(v.clone());
            }
            Ok(c)
        } else {
            Err(format!("configuração do {camada}: {}", ruins.join("; ")))
        }
    }

    /// O conteúdo de um dos arquivos da pasta (`perfis`, `encaixes`, `regras` ou `pinceis`) como a
    /// camada seguinte.
    pub fn com_arquivo(&self, camada: &str, nome: &str, v: Value) -> Result<Self, String> {
        self.com(camada, &abrir_arquivo(nome, v)?)
    }

    /// Os arquivos de uma pasta como a camada seguinte. Pasta que não existe não muda nada.
    pub fn com_pasta(&self, camada: &str, pasta: &Path) -> Result<Self, String> {
        let (v, ruins) = ler_pasta(pasta);
        if !ruins.is_empty() {
            return Err(ruins.join("; "));
        }
        let mut c = self.com(camada, &v)?;
        let l = pasta.join("plugins");
        if l.is_dir() {
            c.plugins.push(l);
        }
        let l = pasta.join(figura::MODELOS);
        if l.is_dir() {
            c.figuras.push(l);
        }
        Ok(c)
    }

    /// Todos os erros de uma pasta de configuração, e o que é só para saber.
    pub fn conferir_pasta(&self, camada: &str, pasta: &Path) -> (Vec<String>, Vec<String>) {
        if !pasta.is_dir() {
            return (
                vec![format!("{}: a pasta não existe", pasta.display())],
                vec![],
            );
        }
        let (v, mut ruins) = ler_pasta(pasta);
        if !ruins.is_empty() {
            return (ruins, vec![]);
        }
        let (c, mais) = self.examinar(camada, &v);
        ruins.extend(mais);
        let mut notas = Vec::new();
        for nome in c.nomes("perfis") {
            if let Err(e) = c.perfil(&nome) {
                notas.push(format!("{e} Sozinho ele não serve; outro pode herdar dele"));
            }
        }
        (ruins, notas)
    }

    /// A soma com a camada nova e o que está errado nela.
    fn examinar(&self, camada: &str, v: &Value) -> (Self, Vec<String>) {
        let mut ruins = problemas(v);
        let mut c = self.clone();
        if !ruins.is_empty() {
            return (c, ruins);
        }
        somar(&mut c.valores, v, "", camada, &mut c.origens);
        let nomes = |grupo: &str| -> Vec<String> {
            let o = v[grupo].as_object().into_iter().flatten();
            o.map(|x| x.0.clone()).collect()
        };
        for n in nomes("perfis") {
            // Faltar campo não é erro: o perfil pode ser só um pedaço para outro herdar.
            ruins.extend(c.herdado(&n, &mut vec![]).err());
        }
        if v.get("padrao").is_some() {
            ruins.extend(c.perfil(&c.perfil_padrao()).err());
        }
        if v.get("encaixes").is_some() {
            ruins.extend(c.encaixes().err());
        }
        for n in nomes("pinceis") {
            let p = pinceis::abrir(&c.valores["pinceis"][&n]);
            ruins.extend(p.err().map(|e| format!("pinceis.{n}: {e}")));
        }
        for n in nomes("regras") {
            let r = c.regra(&n).and_then(|r| {
                let antiga = self.valores["regras"][&n]["medida"].as_str();
                if antiga.is_some_and(|m| m != r.medida) {
                    return Err(format!(
                        "regras.{n}: a medida de uma regra que já existe não muda"
                    ));
                }
                Ok(())
            });
            ruins.extend(r.err());
        }
        (c, ruins)
    }

    fn nomes(&self, grupo: &str) -> Vec<String> {
        let o = self.valores[grupo].as_object().into_iter().flatten();
        o.map(|x| x.0.clone()).collect()
    }

    pub fn perfis(&self) -> Vec<String> {
        self.nomes("perfis")
    }

    /// O perfil de quem não diz nenhum.
    pub fn perfil_padrao(&self) -> String {
        self.valores["padrao"].as_str().unwrap_or_default().into()
    }

    /// Os campos de um perfil somados com os de quem ele herda, e de onde veio cada um.
    fn herdado(
        &self,
        nome: &str,
        caminho: &mut Vec<String>,
    ) -> Result<(Value, BTreeMap<String, String>), String> {
        let Some(proprio) = self.valores["perfis"].get(nome) else {
            let l = self.perfis();
            return Err(format!(
                "não conheço o perfil {nome}. Existem: {}",
                l.join(", ")
            ));
        };
        if caminho.iter().any(|n| n == nome) {
            return Err(format!(
                "perfis.{nome}: herda dele mesmo ({} → {nome})",
                caminho.join(" → ")
            ));
        }
        caminho.push(nome.into());
        let pais: Vec<&str> = match &proprio["herda"] {
            Value::String(p) => vec![p],
            Value::Array(l) => l.iter().filter_map(Value::as_str).collect(),
            _ => vec![],
        };
        let (mut v, mut origens) = (json!({}), BTreeMap::new());
        for pai in pais {
            let (p, o) = self.herdado(pai, caminho)?;
            for (campo, o) in o {
                let o = if o.contains(", perfil ") {
                    o
                } else {
                    format!("{o}, perfil {pai}")
                };
                origens.insert(campo, o);
            }
            somar(&mut v, &p, "", "", &mut BTreeMap::new());
        }
        caminho.pop();
        let mut proprio = proprio.clone();
        if let Some(o) = proprio.as_object_mut() {
            o.remove("herda");
        }
        somar(&mut v, &proprio, "", "", &mut BTreeMap::new());
        let dele = format!("perfis.{nome}.");
        for (campo, o) in &self.origens {
            if let Some(campo) = campo.strip_prefix(&dele).filter(|c| *c != "herda") {
                origens.insert(campo.into(), o.clone());
            }
        }
        Ok((v, origens))
    }

    pub fn perfil(&self, nome: &str) -> Result<Perfil, String> {
        let (mut v, _) = self.herdado(nome, &mut vec![])?;
        // Estes três nascem vazios: grupo vazio não tem valor para guardar.
        for campo in ["folgas", "fatiador", "extra"] {
            let o = v.as_object_mut().ok_or("perfil vazio")?;
            o.entry(campo).or_insert_with(|| json!({}));
        }
        abrir(&v, &aceita().perfil).map_err(|e| {
            format!("perfis.{nome}: {e}. Para partir de um pronto, use \"herda\": \"fdm\".")
        })
    }

    /// A mesma configuração para uma peça com rosca: a camada passa a ser a de rosca do perfil.
    /// `None`, o perfil não diz nenhuma.
    pub fn para_rosca(&self, perfil: &str) -> Result<Option<Self>, String> {
        let Some(r) = self.perfil(perfil)?.rosca else {
            return Ok(None);
        };
        let v = json!({"perfis": {perfil: {"camada_mm": r.camada_mm}}});
        self.com("rosca", &v).map(Some)
    }

    pub fn encaixes(&self) -> Result<Encaixes, String> {
        let e: Encaixes = abrir(&self.valores["encaixes"], &aceita().encaixes)
            .map_err(|e| format!("encaixes: {e}"))?;
        e.tipo(&e.padrao)?;
        e.tipo(&e.pino.tipo)?;
        for (nome, t) in &e.tipos {
            let [a, b] = t.aceita_mm;
            if !(a <= t.folga_mm && t.folga_mm <= b) {
                return Err(format!(
                    "encaixes.tipos.{nome}: a folga {} está fora do que ele mesmo aceita, de {a} \
                     a {b}",
                    t.folga_mm
                ));
            }
        }
        if e.cupom.folgas_mm.is_empty() || e.cupom.folgas_mm.len() > 9 {
            return Err("encaixes.cupom.folgas_mm: cabem de 1 a 9 folgas".into());
        }
        Ok(e)
    }

    fn regra(&self, nome: &str) -> Result<Regra, String> {
        let erro = |e: String| format!("regras.{nome}: {e}");
        let r: Regra = abrir(&self.valores["regras"][nome], &aceita().regra).map_err(erro)?;
        let m = regras::medida(&r.medida).map_err(erro)?;
        let fraca = match m.no_minimo {
            Some(Forca::Impede) => r.forca != Forca::Impede || r.limite > 0.0,
            Some(_) => r.forca == Forca::Desligada,
            None => false,
        };
        // Valer só para algumas peças também afrouxa: as outras ficariam sem ela.
        let fraca = fraca || m.no_minimo.is_some() && !r.pecas.is_empty();
        if fraca && nome == r.medida {
            return Err(erro(
                "protege a malha e não se afrouxa por configuração. Para uma entrega só, use \
                 --forcar com o motivo"
                    .into(),
            ));
        }
        if r.area.is_some() && !m.por_area {
            return Err(erro(format!("{} não se mede numa área", r.medida)));
        }
        Ok(r)
    }

    /// As regras que valem, com o nome de cada uma. As desligadas vêm junto.
    pub fn regras(&self) -> Result<Vec<(String, Regra)>, String> {
        let l = self.nomes("regras").into_iter();
        l.map(|n| Ok((n.clone(), self.regra(&n)?))).collect()
    }

    /// Os pincéis salvos, pelo nome.
    pub fn pinceis(&self) -> Pinceis {
        let o = self.valores["pinceis"].as_object().into_iter().flatten();
        o.map(|(k, v)| (k.clone(), v.clone())).collect()
    }

    /// Os plug-ins que olham a figura além das regras do motor: `detectores` ou `validadores`.
    pub fn examinadores(&self, grupo: &str) -> Result<Vec<Examinador>, String> {
        examinadores(grupo, &self.valores[grupo])
    }

    /// Os plug-ins de `outra` que não estão nesta entram também: uma versão antiga não escapa
    /// do validador que passou a valer depois dela.
    pub fn com_examinadores_de(&self, outra: &Self) -> Result<Self, String> {
        let mut v = json!({});
        for k in EXAMINADORES {
            let mut l = self.examinadores(k)?;
            let mais = outra.examinadores(k)?.into_iter();
            let mais: Vec<_> = mais
                .filter(|x| l.iter().all(|y| y.nome != x.nome))
                .collect();
            if !mais.is_empty() {
                l.extend(mais);
                v[k] = json!(l);
            }
        }
        self.com("exame", &v)
    }

    /// Mais uma pasta de plug-ins, a mais fraca de todas. Pasta que não existe não muda nada, e
    /// a que já está na lista não entra de novo.
    pub fn com_plugins(mut self, pasta: &Path) -> Self {
        let real = |p: &Path| p.canonicalize().ok();
        if pasta.is_dir() && !self.plugins.iter().any(|p| real(p) == real(pasta)) {
            self.plugins.insert(0, pasta.into());
        }
        self
    }

    /// As pastas dos modelos da figura, da mais forte para a mais fraca.
    pub fn figuras(&self) -> impl Iterator<Item = &Path> {
        self.figuras.iter().rev().map(PathBuf::as_path)
    }

    /// As pastas de plug-in de quem configurou, da mais forte para a mais fraca.
    pub fn plugins(&self) -> impl Iterator<Item = &Path> {
        self.plugins.iter().rev().map(PathBuf::as_path)
    }

    /// Cada valor, com o caminho e a camada de onde veio. Os perfis já vêm com o que herdam.
    pub fn linhas(&self) -> Vec<(String, Value, String)> {
        let mut l = Vec::new();
        let achar = |v: &Value, campo: &str| {
            let p = format!("/{}", campo.replace('.', "/"));
            v.pointer(&p).cloned().unwrap_or_default()
        };
        for (campo, o) in &self.origens {
            if !campo.starts_with("perfis.") {
                l.push((campo.clone(), achar(&self.valores, campo), o.clone()));
            }
        }
        for n in self.perfis() {
            if let Ok((v, o)) = self.herdado(&n, &mut vec![]) {
                let dele = |(c, o): (String, String)| (format!("perfis.{n}.{c}"), achar(&v, &c), o);
                l.extend(o.into_iter().map(dele));
            }
        }
        l
    }

    /// Os valores que uma versão usa, prontos para guardar com ela: um perfil só, inteiro.
    pub fn guardada(&self, perfil: &str) -> Result<Value, String> {
        let mut v = json!({
            "formato": FORMATO,
            "motor": env!("CARGO_PKG_VERSION"),
            "padrao": perfil,
            "perfis": { perfil: self.perfil(perfil)? },
            "encaixes": self.encaixes()?,
            "regras": self.regras()?.into_iter().collect::<BTreeMap<_, _>>(),
        });
        for k in EXAMINADORES {
            let l = self.examinadores(k)?;
            if !l.is_empty() {
                v[k] = json!(l);
            }
        }
        Ok(v)
    }

    /// Volta os valores que [`Config::guardada`] deu. Campo que o motor ganhou depois vem de
    /// fábrica; regra que não havia não passa a valer.
    pub fn de_guardada(&self, v: &Value) -> Result<Self, String> {
        let mut v = v.clone();
        let o = v
            .as_object_mut()
            .ok_or("a configuração guardada está vazia")?;
        o.remove("motor");
        if o.remove("formato")
            .and_then(|f| f.as_u64())
            .is_none_or(|f| f > FORMATO)
        {
            return Err("a configuração guardada é de um motor mais novo".into());
        }
        let mut c = Self::padrao();
        c.plugins.clone_from(&self.plugins);
        c.figuras.clone_from(&self.figuras);
        c.valores["regras"] = json!({});
        c.origens.retain(|k, _| !k.starts_with("regras."));
        let com_pai = |pai: Value| {
            let mut v = v.clone();
            let perfis = v.get_mut("perfis").and_then(Value::as_object_mut);
            for (nome, p) in perfis.into_iter().flatten() {
                // O de fábrica já está embaixo dele mesmo.
                let dele = nome == de_fabrica();
                p["herda"] = if dele { json!([]) } else { pai.clone() };
            }
            c.com("versão", &v)
        };
        // O perfil guardado pode ser de antes de um campo novo.
        com_pai(json!([])).or_else(|_| com_pai(json!(de_fabrica())))
    }

    /// Muda quando qualquer valor que a análise usa muda.
    pub fn digital(&self, perfil: &str) -> Result<String, String> {
        Ok(digital([self.guardada(perfil)?.to_string().as_bytes()]))
    }
}

fn abrir<T: DeserializeOwned>(v: &Value, e: &Value) -> Result<T, String> {
    esquema::conferir(v, e)?;
    serde_json::from_value(v.clone()).map_err(|e| e.to_string())
}
