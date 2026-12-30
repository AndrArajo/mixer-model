//! As ordens da linha: o que não mexe numa área, como `comparar v01 com v03` e `ir para v03`.
//! Uma tabela só diz como cada uma se escreve; dela saem a leitura, a escrita, o Tab e o erro.

use super::{
    Area, CAMPOS, Condicao, DITOS, DO_PROBLEMA, Lugar,
    leitor::{ler_lugar_de, valor},
    letras::{Fila, Tipo},
    lugar_em_json, lugar_escrito,
};
use crate::frase::limpo;
use serde_json::{Map, Value, json};

/// O que cabe num lugar do molde.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Que {
    /// Nome entre aspas ou uma palavra só.
    Nome,
    Versao,
    /// `P3, P7`, um ou vários.
    Codigos,
    /// Palavras separadas por vírgula, como `stl, 3mf`.
    Palavras,
    Numero,
    /// `frente`, `costas` e as outras vistas.
    Vista,
    Area,
    /// O que se escreve depois de `partes onde`.
    Partes,
    /// O que se escreve depois de `problemas onde`.
    Problemas,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Peca {
    /// Palavra ou sinal que se escreve sempre igual.
    P(&'static str),
    /// Um valor, com o campo em que ele fica no JSON.
    V(&'static str, Que),
}

/// Um jeito de escrever uma ordem.
#[derive(Debug)]
pub struct Molde {
    /// O nome dela no JSON.
    pub nome: &'static str,
    pub pecas: &'static [Peca],
    /// Os `campo=valor` que podem vir depois.
    pub campos: &'static [&'static str],
    /// Precisa do `porque`.
    pub motivo: bool,
    pub exemplo: &'static str,
}

use Peca::{P, V};

macro_rules! moldes {
    ($($nome:literal $exemplo:literal [$($peca:expr),+] [$($campo:literal),*] $motivo:literal;)+) => {
        &[$(Molde {
            nome: $nome,
            pecas: &[$($peca),+],
            campos: &[$($campo),*],
            motivo: $motivo,
            exemplo: $exemplo,
        }),+]
    };
}

/// Todas as ordens. A mais comprida vem antes da que é o começo dela.
pub const MOLDES: &[Molde] = moldes! {
    "chamar" "chamar \"pontas finas\" = partes onde parede < 0.8" [P("chamar"), V("nome", Que::Nome), P("="), P("partes"), P("onde"), V("condicao", Que::Partes)] [] false;
    "chamar" "chamar \"frente da capa\" = \"capa + frente\"" [P("chamar"), V("nome", Que::Nome), P("="), V("area", Que::Area)] [] false;
    "nomear" "nomear \"capa\" = \"capa + parte 12\"" [P("nomear"), V("nome", Que::Nome), P("="), V("area", Que::Area)] [] false;
    "esquecer" "esquecer \"pontas finas\"" [P("esquecer"), V("nome", Que::Nome)] [] false;
    "conferir encaixe" "conferir encaixe de \"tampa\" com \"corpo\" tipo=rosca" [P("conferir"), P("encaixe"), P("de"), V("a", Que::Nome), P("com"), V("b", Que::Nome)] ["tipo", "eixo"] false;
    "conferir montagem" "conferir montagem" [P("conferir"), P("montagem")] ["ordem", "eixo"] false;
    "conferir figura" "conferir figura" [P("conferir"), P("figura")] [] false;
    "cumprir figura" "cumprir figura" [P("cumprir"), P("figura")] ["de_novo"] false;
    "conferir tudo" "conferir tudo" [P("conferir"), P("tudo")] [] false;
    "aceitar" "aceitar problemas onde tipo = \"apoio\" porque \"vai com suporte\"" [P("aceitar"), P("problemas"), P("onde"), V("condicao", Que::Problemas)] [] true;
    "aceitar" "aceitar P3, P7 porque \"vai com suporte\"" [P("aceitar"), V("quais", Que::Codigos)] [] true;
    "deixar de aceitar" "deixar de aceitar P3" [P("deixar"), P("de"), P("aceitar"), V("quais", Que::Codigos)] [] false;
    "travar" "travar \"rosto\" porque \"aprovado\"" [P("travar"), V("area", Que::Area)] ["nome"] true;
    "destravar" "destravar \"rosto\" porque \"vou refazer\"" [P("destravar"), V("nome", Que::Nome)] [] true;
    "zona livre" "zona livre \"tampa\" em caixa -20,-30,0 até 20,-25,40 distancia=0.5" [P("zona"), P("livre"), V("nome", Que::Nome), P("em"), V("area", Que::Area)] ["distancia", "pecas"] false;
    "tirar zona livre" "tirar zona livre \"tampa\"" [P("tirar"), P("zona"), P("livre"), V("nome", Que::Nome)] [] false;
    "cupom" "cupom pino folga=0.15,0.20,0.25" [P("cupom"), V("tipo", Que::Nome)] ["folga", "peca", "centro", "eixo", "lado", "saida"] false;
    "nao serviu" "não serviu rosca folga=0.20 porque \"travou\"" [P("não"), P("serviu"), V("tipo", Que::Nome)] ["folga"] true;
    "serviu" "serviu rosca folga=0.25" [P("serviu"), V("tipo", Que::Nome)] ["folga"] false;
    "ver" "ver \"óculos\" de frente" [P("ver"), V("area", Que::Area), P("de"), V("vista", Que::Vista)] ["sem_sombra", "saida"] false;
    "ver" "ver \"óculos\"" [P("ver"), V("area", Que::Area)] ["sem_sombra", "saida"] false;
    "comparar" "comparar v01 com v03" [P("comparar"), V("a", Que::Versao), P("com"), V("b", Que::Versao)] ["sem_sombra"] false;
    "comparar" "comparar v03" [P("comparar"), V("b", Que::Versao)] ["sem_sombra"] false;
    "onde nasceu" "onde nasceu P7" [P("onde"), P("nasceu"), V("codigo", Que::Codigos)] [] false;
    "escolher" "escolher 2" [P("escolher"), V("opcao", Que::Numero)] [] false;
    "ir para" "ir para v03" [P("ir"), P("para"), V("versao", Que::Versao)] [] false;
    "desfazer" "desfazer" [P("desfazer")] [] false;
    "refazer passos" "refazer passos de v02 até v05 sobre v01" [P("refazer"), P("passos"), P("de"), V("de", Que::Versao), P("até"), V("ate", Que::Versao), P("sobre"), V("sobre", Que::Versao)] [] false;
    "refazer" "refazer" [P("refazer")] [] false;
    "exportar" "exportar stl, 3mf ate=800000 triângulos" [P("exportar"), V("formatos", Que::Palavras)] ["ate", "forcar", "separadas"] false;
};

/// Uma ordem lida.
#[derive(Clone, Debug, PartialEq)]
pub struct Ordem {
    pub nome: String,
    /// O que foi dito, com os nomes do JSON.
    pub campos: Map<String, Value>,
    /// A área da ordem, ou a condição dela, quando há.
    pub lugar: Option<Lugar>,
    pub porque: Option<String>,
    pub perfil: Option<String>,
    pub imagem: bool,
}

pub const VISTAS: [&str; 7] = [
    "frente", "costas", "direita", "esquerda", "cima", "baixo", "todas",
];

/// Se o texto é uma palavra que diz uma versão: hoje, `v03`.
pub fn e_versao(t: &str) -> bool {
    let n = t.strip_prefix(['v', 'V']);
    n.is_some_and(|n| n.len() > 1 && n.bytes().all(|c| c.is_ascii_digit()))
}

fn e_codigo(t: &str) -> bool {
    let n = t.strip_prefix(['p', 'P']);
    n.is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
}

/// O que se esperava ali, para o erro.
fn esperado(p: &Peca) -> String {
    match p {
        P(t) => format!("`{t}`"),
        V(_, q) => match q {
            Que::Nome => "um nome entre aspas".into(),
            Que::Versao => "uma versão, como v03".into(),
            Que::Codigos => "o código de um problema, como P3".into(),
            Que::Palavras => "um formato, como stl".into(),
            Que::Numero => "um número".into(),
            Que::Vista => format!("uma vista: {}", VISTAS.join(", ")),
            Que::Area => "uma área entre aspas, ou `tudo`".into(),
            Que::Partes | Que::Problemas => "uma condição".into(),
        },
    }
}

impl Ordem {
    /// Se a linha começa com uma ordem. `consertar problemas` e `em ...` são ações.
    pub fn e_uma(texto: &str) -> bool {
        let Ok(f) = Fila::nova(texto) else {
            // Aspas ou chaves abertas: a primeira palavra já diz.
            let p = limpo(texto.split_whitespace().next().unwrap_or_default());
            return MOLDES.iter().any(|m| m.pecas[0] == P(p_estatico(&p)));
        };
        MOLDES.iter().any(|m| {
            let P(t) = m.pecas[0] else { return false };
            f.vem(&limpo(t))
        })
    }

    pub fn ler(texto: &str) -> Result<Self, String> {
        let texto = &com_lista(texto);
        let mut melhor: (usize, String) = (0, String::new());
        for m in MOLDES {
            let mut f = Fila::nova(texto)?;
            match pelo_molde(&mut f, m) {
                Ok(o) => return Ok(o),
                Err(e) if f.i > melhor.0 => melhor = (f.i, format!("{e}. Exemplo: {}", m.exemplo)),
                Err(_) => {}
            }
        }
        Err(match melhor.0 {
            0 => format!("não conheço essa ordem: {texto}"),
            _ => melhor.1,
        })
    }

    pub fn em_json(&self) -> Value {
        let mut o = self.campos.clone();
        o.insert("ordem".into(), json!(self.nome));
        if let Some(l) = &self.lugar {
            o.extend(lugar_em_json(l));
        }
        for (k, v) in [("porque", &self.porque), ("perfil", &self.perfil)] {
            if let Some(v) = v {
                o.insert(k.into(), json!(v));
            }
        }
        if self.imagem {
            o.insert("imagem".into(), json!(true));
        }
        Value::Object(o)
    }

    pub fn de_json(v: &Value) -> Result<Self, String> {
        let mut o = v.as_object().cloned().unwrap_or_default();
        let mut texto = |k: &str| match o.remove(k) {
            None => Ok(None),
            Some(Value::String(t)) => Ok(Some(t)),
            Some(v) => Err(format!("{k} é um texto, e veio {v}")),
        };
        let nome = texto("ordem")?.ok_or("falta o campo ordem, com o nome dela")?;
        let (porque, perfil) = (texto("porque")?, texto("perfil")?);
        let imagem = o.remove("imagem") == Some(json!(true));
        let campos = if nome == "aceitar" {
            &DO_PROBLEMA[..]
        } else {
            &CAMPOS[..]
        };
        let lugar = super::lugar_de_json(&mut o, campos)?;
        let ordem = Self {
            nome,
            campos: o,
            lugar,
            porque,
            perfil,
            imagem,
        };
        // A escrita é que diz se ela está inteira: o que não se escreve não se faz.
        let escrita = ordem.escrever()?;
        match Self::ler(&escrita)? {
            lida if lida == ordem => Ok(ordem),
            _ => Err(format!("não entendi a ordem {}", ordem.em_json())),
        }
    }

    /// O molde em que todos os valores desta ordem cabem.
    fn molde(&self) -> Option<&'static Molde> {
        let tem = |p: &Peca| match p {
            P(_) => true,
            V(_, Que::Area) => self.lugar.as_ref().is_some_and(|l| l.area != Area::Partes),
            V(_, Que::Partes | Que::Problemas) => {
                self.lugar.as_ref().is_some_and(|l| l.area == Area::Partes)
            }
            V(k, _) => self.campos.contains_key(*k),
        };
        let serve = |m: &&Molde| {
            let do_molde = |k: &String| {
                m.campos.contains(&k.as_str())
                    || m.pecas.iter().any(|p| matches!(p, V(c, _) if c == k))
            };
            m.nome == self.nome && m.pecas.iter().all(tem) && self.campos.keys().all(do_molde)
        };
        MOLDES.iter().find(serve)
    }

    /// A linha que diz esta ordem.
    pub fn escrever(&self) -> Result<String, String> {
        let m = self
            .molde()
            .ok_or_else(|| format!("não entendi a ordem {}", self.em_json()))?;
        let mut l: Vec<String> = Vec::new();
        for p in m.pecas {
            l.push(match p {
                P(t) => (*t).into(),
                V(_, Que::Area) => {
                    let t = lugar_escrito(self.lugar.as_ref());
                    t.trim_start_matches("em ").trim_end_matches(": ").into()
                }
                V(_, Que::Partes | Que::Problemas) => {
                    let c = self.lugar.as_ref().and_then(|l| l.onde.as_ref());
                    c.map_or(String::new(), ToString::to_string)
                }
                V(k, q) => escrito(&self.campos[*k], *q),
            });
        }
        for k in m.campos {
            match self.campos.get(*k) {
                Some(v) if *k == "sem_sombra" && *v == json!(true) => l.push("sem sombra".into()),
                Some(v) => l.push(format!("{k}={}", super::escritor::escrever_valor(v))),
                None => {}
            }
        }
        if let Some(p) = &self.perfil {
            l.push(format!("usando perfil={}", super::escritor::um(&json!(p))));
        }
        if let Some(p) = &self.porque {
            l.push(format!("porque {}", json!(p)));
        }
        if self.imagem {
            l.push("com imagem".into());
        }
        Ok(l.join(" "))
    }
}

/// No cupom, `folga={0.15 | 0.20}` são os furos de um cupom só, e não um cupom para cada.
fn com_lista(texto: &str) -> String {
    let t = texto.trim();
    let partes = t
        .split_once('{')
        .and_then(|(a, r)| Some((a, r.split_once('}')?)));
    match partes {
        Some((a, (dentro, b))) if limpo(t).starts_with("cupom") && dentro.contains('|') => {
            let l: Vec<&str> = dentro.split('|').map(str::trim).collect();
            format!("{a}{}{b}", l.join(","))
        }
        _ => t.into(),
    }
}

/// O que pode vir no ponto em que uma ordem parou.
pub(super) enum Falta {
    /// Uma palavra do molde, com o espaço do fim.
    Palavra(String),
    Valor(Que),
    /// Uma área ou uma condição que começou nesta letra da linha e ainda não acabou.
    Dentro {
        o_que: Que,
        de: usize,
    },
    /// Os finais, e os `campo=` que ainda cabem.
    Finais(Vec<String>),
}

/// O que cada molde ainda pede depois do que já foi escrito. Vazio: não é uma ordem.
pub(super) fn faltam(texto: &str) -> Vec<Falta> {
    let mut l = Vec::new();
    for m in MOLDES {
        let Ok(mut f) = Fila::nova(texto) else {
            return l;
        };
        let mut o = None;
        for (i, p) in m.pecas.iter().enumerate() {
            if f.acabou() {
                o = Some(match p {
                    P(t) => Falta::Palavra(format!("{t} ")),
                    V(_, q @ (Que::Partes | Que::Problemas)) => Falta::Dentro {
                        o_que: *q,
                        de: texto.len(),
                    },
                    V(_, q) => Falta::Valor(*q),
                });
                break;
            }
            let de = f.letra(0).map_or(texto.len(), |l| l.de);
            let passou = match p {
                P(t) => f.come(&limpo(t)) || f.sinal(t),
                V(_, q @ (Que::Partes | Que::Problemas)) => {
                    o = Some(Falta::Dentro { o_que: *q, de });
                    break;
                }
                V(_, Que::Area) => {
                    if ler_lugar_de(&mut f).is_err() {
                        o = Some(Falta::Dentro {
                            o_que: Que::Area,
                            de,
                        });
                        break;
                    }
                    true
                }
                V(_, q @ (Que::Codigos | Que::Palavras)) => {
                    f.i += 1;
                    while f.sinal(",") {
                        if f.acabou() {
                            o = Some(Falta::Valor(*q));
                        }
                        f.i += 1;
                    }
                    if o.is_some() {
                        break;
                    }
                    true
                }
                V(..) => {
                    f.i += 1;
                    true
                }
            };
            if !passou {
                o = Some(Falta::Palavra(String::new()));
                break;
            }
            if i + 1 == m.pecas.len() {
                let ainda = |k: &&&str| !texto.contains(&format!("{k}="));
                let campos = m.campos.iter().filter(ainda).map(|k| match *k {
                    "sem_sombra" => "sem sombra".to_owned(),
                    k => format!("{k}="),
                });
                let mut campos: Vec<String> = campos.collect();
                if m.nome == "exportar" && texto.trim_end().ends_with(|c: char| c.is_ascii_digit())
                {
                    campos.push("triângulos ".into());
                }
                campos.push("porque ".into());
                campos.push("com imagem".into());
                o = Some(Falta::Finais(campos));
            }
        }
        l.extend(o.filter(|o| !matches!(o, Falta::Palavra(t) if t.is_empty())));
    }
    l
}

/// O mesmo texto da tabela, para comparar com ela.
fn p_estatico(p: &str) -> &'static str {
    let mut l = MOLDES.iter().filter_map(|m| match m.pecas[0] {
        P(t) if limpo(t) == p => Some(t),
        _ => None,
    });
    l.next().unwrap_or("")
}

fn escrito(v: &Value, q: Que) -> String {
    match (v, q) {
        (Value::String(t), Que::Nome) => json!(t).to_string(),
        (Value::String(t), _) => t.clone(),
        (Value::Array(l), _) => {
            let l = l
                .iter()
                .map(|x| x.as_str().map_or_else(|| x.to_string(), Into::into));
            l.collect::<Vec<String>>().join(", ")
        }
        _ => v.to_string(),
    }
}

/// Uma palavra que `serve`, ou o que se esperava ali.
fn palavra(f: &mut Fila, p: &Peca, serve: impl Fn(&str) -> bool) -> Result<String, String> {
    let t = f.escrito(0).to_owned();
    if f.e_palavra(0) && serve(&t) {
        f.i += 1;
        return Ok(t);
    }
    Err(format!("aqui vai {}, e veio {}", esperado(p), f.aqui()))
}

fn varias(f: &mut Fila, p: &Peca, serve: impl Fn(&str) -> bool) -> Result<Value, String> {
    let mut l = vec![palavra(f, p, &serve)?];
    while f.sinal(",") {
        l.push(palavra(f, p, &serve)?);
    }
    Ok(json!(l))
}

fn pelo_molde(f: &mut Fila, m: &Molde) -> Result<Ordem, String> {
    let mut o = Ordem {
        nome: m.nome.into(),
        campos: Map::new(),
        lugar: None,
        porque: None,
        perfil: None,
        imagem: false,
    };
    for p in m.pecas {
        let (campo, que) = match p {
            P(t) => {
                if !(f.come(&limpo(t)) || f.sinal(t)) {
                    return Err(format!("aqui vai {}, e veio {}", esperado(p), f.aqui()));
                }
                continue;
            }
            V(c, q) => (*c, *q),
        };
        let v = match que {
            Que::Nome => match f.aspas() {
                Some(t) if t.trim().is_empty() => return Err("o nome está vazio".into()),
                Some(t) => json!(t),
                None => json!(palavra(f, p, |_| true)?),
            },
            Que::Versao => json!(palavra(f, p, e_versao)?.to_lowercase()),
            Que::Codigos if campo == "codigo" => json!(palavra(f, p, e_codigo)?.to_uppercase()),
            Que::Codigos => {
                let v = varias(f, p, e_codigo)?;
                let l = v.as_array().into_iter().flatten().filter_map(Value::as_str);
                json!(l.map(str::to_uppercase).collect::<Vec<_>>())
            }
            Que::Palavras => varias(f, p, |_| true)?,
            Que::Numero => json!(f.numero()? as i64),
            Que::Vista => json!(limpo(
                &palavra(f, p, |t| VISTAS.contains(&limpo(t).as_str()))?
            )),
            Que::Area => {
                o.lugar = Some(ler_lugar_de(f)?);
                continue;
            }
            Que::Partes | Que::Problemas => {
                let campos = if que == Que::Partes {
                    &CAMPOS[..]
                } else {
                    &DO_PROBLEMA[..]
                };
                o.lugar = Some(Lugar {
                    area: Area::Partes,
                    onde: Some(Condicao::da_fila(f, campos)?),
                    espera: None,
                });
                continue;
            }
        };
        o.campos.insert(campo.into(), v);
    }
    finais(f, m, &mut o)?;
    if m.motivo && o.porque.is_none() {
        return Err(format!("{} pede o motivo: porque \"...\" no fim", m.nome));
    }
    Ok(o)
}

fn finais(f: &mut Fila, m: &Molde, o: &mut Ordem) -> Result<(), String> {
    while !f.acabou() {
        if f.e_palavra(0) && f.e_sinal(1, "=") {
            let k = f.escrito(0).to_owned();
            if !m.campos.contains(&k.as_str()) || DITOS.contains(&k.as_str()) {
                let tem = m.campos.join(", ");
                return Err(match tem.is_empty() {
                    true => format!("{} não tem o campo {k}", m.nome),
                    false => format!("{} não tem o campo {k}: tem {tem}", m.nome),
                });
            }
            f.i += 2;
            if f.e_sinal(0, "/") || f.e_sinal(0, ".") {
                return Err(format!(
                    "{k}: caminho de arquivo vai entre aspas, como {k}=\"pasta/nome\""
                ));
            }
            let v = valor(f).map_err(|e| format!("{k}: {e}"))?;
            f.come("triangulos");
            if o.campos.insert(k.clone(), v).is_some() {
                return Err(format!("{k} está duas vezes"));
            }
        } else if f.come("porque") {
            let t = f.aspas().filter(|t| !t.trim().is_empty());
            o.porque = Some(t.ok_or("depois de `porque` vai o motivo entre aspas")?);
        } else if f.come("usando") {
            if !(f.e_palavra(0) && f.escrito(0) == "perfil" && f.e_sinal(1, "=")) {
                return Err("depois de `usando` vai perfil=NOME".into());
            }
            f.i += 2;
            o.perfil = match valor(f)? {
                Value::String(t) => Some(t),
                _ => return Err("o perfil é um nome, como em usando perfil=petg".into()),
            };
        } else if f.vem("com") {
            f.i += 1;
            if !f.come("imagem") {
                return Err(format!("depois de `com` vai `imagem`, e veio {}", f.aqui()));
            }
            o.imagem = true;
        } else if f.vem("sem") && m.campos.contains(&"sem_sombra") {
            super::leitor::sem_sombra(f)?;
            o.campos.insert("sem_sombra".into(), json!(true));
        } else {
            return Err(format!("não entendi {}", f.aqui()));
        }
    }
    Ok(())
}

/// Separa a linha das ordens que vêm depois dela: `em "x": passar para=Y; conferir montagem`.
/// O primeiro pedaço fica vazio quando só há ordens.
pub fn separar(texto: &str) -> (String, Vec<String>) {
    let texto = com_lista(texto);
    let texto = texto.as_str();
    let Ok(mut f) = Fila::nova(texto) else {
        return (texto.trim().into(), vec![]);
    };
    let mut cortes = vec![0];
    while let Some(l) = f.letra(0) {
        if l.tipo == Tipo::Sinal && f.escrito(0) == ";" {
            cortes.push(l.ate);
        }
        f.i += 1;
    }
    let pedacos: Vec<&str> = (0..cortes.len())
        .map(|k| {
            let ate = cortes.get(k + 1).map_or(texto.len(), |c| c - 1);
            texto[cortes[k]..ate].trim()
        })
        .collect();
    let antes = pedacos
        .iter()
        .rposition(|p| !p.is_empty() && !Ordem::e_uma(p));
    let antes = antes.map_or(0, |k| k + 1);
    let linha = match cortes.get(antes) {
        _ if antes == 0 => "",
        Some(c) => &texto[..c - 1],
        None => texto,
    };
    let depois = pedacos[antes..].iter().filter(|p| !p.is_empty());
    (linha.trim().into(), depois.map(|p| (*p).into()).collect())
}
