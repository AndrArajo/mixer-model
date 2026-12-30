//! Lê a linha escrita. O que não se entende é recusado com o que caberia ali.

use super::{
    Area, CAMPOS, Casa, Condicao, Conta, DITOS, DO_PROBLEMA, Direta, Linha, Lugar, Passo, Senao,
    letras::{Fila, Tipo},
    ordem::e_versao,
};
use crate::{frase::limpo, regiao::Forma, zona::Zona};
use serde_json::{Map, Value, json};

/// Com que palavras começa o que vale para a linha inteira.
const FINAIS: [&str; 5] = ["aceitando", "usando", "porque", "com", "guardando"];
/// Unidade solta depois de um número, como em `1.6 mm`.
const UNIDADES: [&str; 6] = ["mm", "mm²", "mm2", "cm", "graus", "g"];

pub(super) fn ler(texto: &str, casa: &Casa) -> Result<Linha, String> {
    let mut f = Fila::nova(texto)?;
    let mut linha = Linha {
        simular: f.come("simular"),
        ..Linha::default()
    };
    if f.acabou() {
        return Err("a linha está vazia. Exemplo: em \"capa\": engrossar ate=1.2".into());
    }
    let mut lugar = None;
    loop {
        let mut dito = false;
        if f.come("em") {
            lugar = Some(ler_lugar(&mut f)?);
            dito = true;
        } else if f.come("sem") {
            if !f.come("area") {
                return Err(format!("depois de `sem` vai `área:`, e veio {}", f.aqui()));
            }
            f.exige(":", "depois de `sem área`")?;
            lugar = None;
        }
        let mut p = acao(&mut f, casa)?;
        if casa.usa_area(p.operacao, &p.nome) {
            p.lugar.clone_from(&lugar);
        } else if dito {
            return Err(format!(
                "{} já diz em que mexe pelas peças: tire o `em ...:`",
                p.nome
            ));
        }
        linha.passos.push(p);
        if !f.sinal(";") || f.acabou() || no_final(&f) {
            break;
        }
    }
    finais(&mut f, &mut linha)?;
    if f.acabou() {
        return Ok(linha);
    }
    if f.sinal(";") {
        return Err(
            "`aceitando`, `usando`, `porque` e `com imagem` valem para a linha toda: \
             vão uma vez só, no fim, depois da última ação"
                .into(),
        );
    }
    Err(format!(
        "não entendi {}. Depois da ação vai outro campo=valor, `;` com outra ação, ou \
         `aceitando`, `usando perfil=`, `porque` e `com imagem`",
        f.aqui()
    ))
}

/// A área e a condição dela, sem espera nem dois-pontos.
pub(crate) fn lugar_da_fila(f: &mut Fila) -> Result<Lugar, String> {
    let (area, dentro) = if f.vem("partes") || f.e_sinal(0, "(") {
        (Area::Partes, conjunto(f)?)
    } else {
        (ler_area(f)?, None)
    };
    let onde = f.come("onde").then(|| Condicao::da_fila(f, &CAMPOS));
    let onde = cruzar(dentro, onde.transpose()?);
    if area == Area::Partes && onde.is_none() {
        return Err(
            "`em partes` pede uma condição, como `onde parede < 0.8`. Para a figura inteira, \
             `em tudo`"
                .into(),
        );
    }
    Ok(Lugar {
        area,
        onde,
        espera: None,
    })
}

fn ler_lugar(f: &mut Fila) -> Result<Lugar, String> {
    let mut l = lugar_da_fila(f)?;
    l.espera = f.e_sinal(0, "(").then(|| entre_parenteses(f)).transpose()?;
    f.exige(":", "depois da área")?;
    Ok(l)
}

/// As que passam nas duas condições. Sem condição, todas passam.
pub(super) fn cruzar(a: Option<Condicao>, b: Option<Condicao>) -> Option<Condicao> {
    match (a, b) {
        (Some(a), Some(b)) => Some(Condicao::E(vec![a, b])),
        (a, b) => a.or(b),
    }
}

/// `(partes onde A) unir (partes onde B)`, da esquerda para a direita, como uma condição só.
pub(super) fn conjunto(f: &mut Fila) -> Result<Option<Condicao>, String> {
    let mut a = operando(f)?;
    loop {
        a = if f.come("unir") {
            match (a, operando(f)?) {
                (Some(a), Some(b)) => Some(Condicao::Ou(vec![a, b])),
                _ => None,
            }
        } else if f.come("cruzar") {
            cruzar(a, operando(f)?)
        } else if f.come("tirar") {
            let b = operando(f)?.ok_or("tirar todas as partes não deixa nenhuma")?;
            cruzar(a, Some(Condicao::Nao(Box::new(b))))
        } else {
            return Ok(a);
        };
    }
}

fn operando(f: &mut Fila) -> Result<Option<Condicao>, String> {
    if f.sinal("(") {
        let c = conjunto(f)?;
        f.exige(")", "para fechar as partes")?;
        return Ok(c);
    }
    if !f.come("partes") {
        return Err(format!(
            "aqui vai `partes onde ...`, e veio {}. Uma área entra na condição: partes onde em \"ÁREA\"",
            f.aqui()
        ));
    }
    let c = f.come("onde").then(|| Condicao::da_fila(f, &CAMPOS));
    c.transpose()
}

/// A área de uma ordem, sem condição nem espera.
pub(super) fn ler_lugar_de(f: &mut Fila) -> Result<Lugar, String> {
    Ok(Lugar {
        area: ler_area(f)?,
        onde: None,
        espera: None,
    })
}

fn ler_area(f: &mut Fila) -> Result<Area, String> {
    if let Some(d) = Direta::da_fila(f)? {
        return Ok(Area::Direta(d));
    }
    if let Some(t) = f.aspas() {
        if t.trim().is_empty() {
            return Err("a área está vazia. Para a figura inteira, `em tudo`".into());
        }
        return Ok(Area::de(Zona::Area(t)));
    }
    if f.come("tudo") {
        return Ok(Area::Zona(Zona::Tudo));
    }
    if f.come("regiao") {
        let n = f.aspas().filter(|n| !n.is_empty() && n != "tudo");
        let n = n.ok_or("depois de `região` vai o nome dela entre aspas")?;
        return Ok(Area::Zona(Zona::Nome(n)));
    }
    if f.come("bola") {
        let centro = f.ponto()?;
        if !f.come("raio") {
            return Err("faltou o raio: bola 10,5,30 raio 7".into());
        }
        let raio = f.numero()?;
        f.come("mm");
        return Ok(Area::Zona(Zona::Forma(Forma::Esfera { centro, raio })));
    }
    if f.come("caixa") {
        let min = f.ponto()?;
        if !f.come("ate") {
            return Err("faltou o outro canto: caixa 0,0,0 até 10,10,20".into());
        }
        let max = f.ponto()?;
        return Ok(Area::Zona(Zona::Forma(Forma::Caixa { min, max })));
    }
    if let Some(Tipo::Json(v)) = f.letra(0).map(|l| &l.tipo) {
        let a = Area::ler(v)?;
        f.i += 1;
        return Ok(a);
    }
    if f.e_palavra(0) {
        return Err(format!(
            "a área vai entre aspas: em \"{}\". Sem aspas só `tudo`, `partes onde ...`, `bola`, \
             `caixa`, `região`, `ponto`, `vértice`, `clique` e o código de uma, como `A3`",
            f.escrito(0)
        ));
    }
    Err(format!("depois de `em` vai a área, e veio {}", f.aqui()))
}

/// O texto da espera, como foi escrito.
fn entre_parenteses(f: &mut Fila) -> Result<String, String> {
    let de = f.letra(0).map_or(0, |l| l.ate);
    let mut dentro = 0;
    while let Some(l) = f.letra(0) {
        let ate = l.de;
        if f.e_sinal(0, "(") {
            dentro += 1;
        } else if f.e_sinal(0, ")") {
            dentro -= 1;
        }
        f.i += 1;
        if dentro == 0 {
            let t = f.texto[de..ate].trim();
            // Entre aspas, vale o texto delas: assim cabe qualquer um.
            let mut so = Fila::nova(t)?;
            return match so.aspas() {
                Some(t) if so.acabou() => Ok(t),
                _ if t.is_empty() => Err("a espera entre parênteses está vazia".into()),
                _ => Ok(t.into()),
            };
        }
    }
    Err("faltou fechar o parêntese da espera".into())
}

/// Se vem o que vale para a linha inteira.
fn no_final(f: &Fila) -> bool {
    FINAIS.iter().any(|p| f.vem(p))
}

/// Uma ação sozinha, sem área.
pub(super) fn uma_acao(texto: &str, casa: &Casa) -> Result<Passo, String> {
    acao(&mut Fila::nova(texto)?, casa)
}

fn acao(f: &mut Fila, casa: &Casa) -> Result<Passo, String> {
    let (operacao, nome, campos) = uma(f, casa)?;
    let mut senao = Vec::new();
    // `senão ate=1.2` troca o campo da última ação dita.
    let mut dela = (operacao, nome.clone());
    while f.come("senao") {
        if matches!(senao.last(), Some(Senao::Perguntar)) {
            return Err("`senão perguntar` é o último: depois dele não vai outro `senão`".into());
        }
        if f.come("perguntar") {
            senao.push(Senao::Perguntar);
        } else if f.e_palavra(0) && f.e_sinal(1, "=") {
            senao.push(Senao::Campos(ler_campos(f, casa, dela.0, &dela.1)?));
        } else if !f.e_palavra(0) || no_final(f) {
            return Err(format!(
                "depois de `senão` vai campo=valor, outra ação ou `perguntar`, e veio {}",
                f.aqui()
            ));
        } else {
            let (operacao, outra, campos) = uma(f, casa)?;
            if casa.usa_area(operacao, &outra) != casa.usa_area(dela.0, &nome) {
                return Err(format!(
                    "{outra} não serve de plano B de {nome}: só uma das duas ações usa a área"
                ));
            }
            dela = (operacao, outra.clone());
            senao.push(Senao::Acao {
                operacao,
                nome: outra,
                campos,
            });
        }
    }
    Ok(Passo {
        lugar: None,
        operacao,
        nome,
        campos,
        senao,
    })
}

/// O nome de uma ação e os campos dela. `true` é operação do motor, e não pedido simples.
fn uma(f: &mut Fila, casa: &Casa) -> Result<(bool, String, Map<String, Value>), String> {
    let forcada = f.vem("operacao") && f.e_palavra(1);
    f.i += usize::from(forcada);
    if !f.e_palavra(0) || f.e_sinal(1, "=") || no_final(f) {
        return Err(format!(
            "esperava uma ação, como `engrossar`, e veio {}",
            f.aqui()
        ));
    }
    if f.vem("mostrar") {
        return Err("`mostrar` só pergunta: vai sozinho, no começo da linha".into());
    }
    if !forcada && let Some((nome, mut dela)) = frase(f)? {
        let ordem = dela.len();
        dela.extend(ler_campos(f, casa, false, nome)?);
        if dela.len() < ordem {
            return Err(format!("{nome}: há um campo duas vezes"));
        }
        return Ok((false, nome.into(), dela));
    }
    let nome = f.escrito(0).to_owned();
    f.i += 1;
    let operacao = forcada || casa.pedido(&nome).is_none();
    let campos = ler_campos(f, casa, operacao, &nome)?;
    Ok((operacao, nome, campos))
}

/// O nome de um pedido e os campos dele.
type Dita = (&'static str, Map<String, Value>);

/// As ações que se escrevem como uma frase, e o pedido que cada uma é. O contrário fica em
/// `escritor::frase`.
fn frase(f: &mut Fila) -> Result<Option<Dita>, String> {
    let um = |k: &str, v: Value| Map::from_iter([(k.to_owned(), v)]);
    let duas = |f: &mut Fila, a: &str, b: &str| {
        let tem = f.vem(a) && f.e_palavra(1) && limpo(f.escrito(1)) == b;
        f.i += 2 * usize::from(tem);
        tem
    };
    if duas(f, "igual", "a") {
        let de = f.aspas().filter(|t| !t.trim().is_empty());
        let de = de.ok_or("depois de `igual a` vai a outra área, entre aspas")?;
        let mut o = um("de", json!(de));
        if f.vem("com") && f.e_palavra(1) && limpo(f.escrito(1)) == "cor" {
            f.i += 2;
            o.insert("cor".into(), json!(true));
        }
        return Ok(Some(("igualar", o)));
    }
    if duas(f, "ir", "para") {
        return Ok(Some(("ir_para", um("ponto", json!(f.ponto()?)))));
    }
    if duas(f, "como", "em") {
        if !e_versao(f.escrito(0)) {
            return Err(format!(
                "depois de `como em` vai a versão, como v03, e veio {}",
                f.aqui()
            ));
        }
        let v = f.escrito(0).to_lowercase();
        f.i += 1;
        return Ok(Some(("como", um("versao", json!(v)))));
    }
    if f.vem("consertar") && f.e_palavra(1) && limpo(f.escrito(1)) == "problemas" {
        f.i += 2;
        if !f.come("onde") {
            return Err("depois de `consertar problemas` vai `onde` e a condição".into());
        }
        let c = Condicao::da_fila(f, &DO_PROBLEMA)?;
        return Ok(Some(("consertar", um("onde", json!(c.to_string())))));
    }
    if f.vem("deitar") && !(f.e_palavra(1) && f.e_sinal(2, "=")) {
        f.i += 1;
        let peca = f.aspas().filter(|t| !t.trim().is_empty());
        let mut o = um("peca", json!(peca.ok_or(DEITAR)?));
        if f.come("com") {
            let face = f.aspas().filter(|t| !t.trim().is_empty());
            o.insert("face".into(), json!(face.ok_or(DEITAR)?));
        }
        if !(f.come("na") && f.come("mesa")) {
            return Err(DEITAR.into());
        }
        return Ok(Some(("deitar", o)));
    }
    if f.vem("aumentar") && !f.e_sinal(1, "=") && !(f.e_palavra(1) && f.e_sinal(2, "=")) {
        f.i += 1;
        // `0.5mm` vem junto, como uma palavra.
        let junto = f
            .escrito(0)
            .strip_suffix("mm")
            .and_then(|n| n.parse::<f64>().ok());
        if let Some(n) = junto {
            f.i += 1;
            return Ok(Some(("aumentar", um("mm", inteiro(n)))));
        }
        let n = f.numero().map_err(|_| QUANTO.to_owned())?;
        if f.sinal("%") {
            return Ok(Some(("aumentar", um("porcento", inteiro(n)))));
        }
        if f.come("mm") {
            return Ok(Some(("aumentar", um("mm", inteiro(n)))));
        }
        return Err(QUANTO.into());
    }
    Ok(None)
}

/// `10` fica 10, e não 10.0.
fn inteiro(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 1e9 {
        json!(n as i64)
    } else {
        json!(n)
    }
}

const DEITAR: &str =
    "escreva `deitar \"PEÇA\" com \"FACE\" na mesa`; sem a face, vai o lado de baixo";
const QUANTO: &str = "diga quanto: `aumentar 10%` ou `aumentar 0.5mm`; negativo diminui";

/// Os campos de uma ação, até o fim dela.
fn ler_campos(
    f: &mut Fila,
    casa: &Casa,
    operacao: bool,
    nome: &str,
) -> Result<Map<String, Value>, String> {
    let mut campos = Map::new();
    let mut soltos = Vec::new();
    let por = |campos: &mut Map<String, Value>, k: &str, v: Value| {
        if campos.insert(k.into(), v).is_some() {
            return Err(format!("{k} está duas vezes"));
        }
        Ok(())
    };
    while !f.acabou() && !f.e_sinal(0, ";") && !f.vem("senao") && !no_final(f) {
        if f.e_palavra(0) && f.e_sinal(1, "=") {
            let k = f.escrito(0).to_owned();
            f.i += 2;
            let v = valor(f).map_err(|e| format!("{k}: {e}"))?;
            por(&mut campos, &k, v)?;
            continue;
        }
        match f.letra(0).map(|l| &l.tipo) {
            // Campo de nome estranho, ou muitos de uma vez.
            Some(Tipo::Json(Value::Object(o))) => {
                for (k, v) in o.clone() {
                    por(&mut campos, &k, v)?;
                }
            }
            Some(Tipo::Palavra) => soltos.push(f.escrito(0).to_owned()),
            Some(Tipo::Texto(t)) => soltos.push(t.clone()),
            _ if f.e_sinal(0, ",") && !soltos.is_empty() => {}
            _ => {
                return Err(format!(
                    "em {nome}, não entendi {}: use campo=valor",
                    f.aqui()
                ));
            }
        }
        f.i += 1;
    }
    if !soltos.is_empty() {
        // `faz o nariz maior`: o que não existe é a ação, e não a palavra depois dela.
        if operacao {
            casa.registro.contrato(nome)?;
        }
        let k = casa.soltos(operacao, nome).ok_or_else(|| {
            format!(
                "em {nome}, não entendi {}: use campo=valor. A área vai antes: em \"ÁREA\": {nome}",
                soltos[0]
            )
        })?;
        por(&mut campos, k, json!(soltos))?;
    }
    Ok(campos)
}

/// O valor de um campo: número, texto, sim ou não, lista, conta ou JSON.
pub(super) fn valor(f: &mut Fila) -> Result<Value, String> {
    let um = item(f)?;
    if !f.e_sinal(0, ",") {
        return Ok(um);
    }
    let mut l = vec![um];
    while f.sinal(",") {
        l.push(item(f)?);
    }
    Ok(Value::Array(l))
}

fn item(f: &mut Fila) -> Result<Value, String> {
    let inicio = f.i;
    let conta = |f: &Fila| ["+", "-", "*", "/"].iter().any(|s| f.e_sinal(0, s));
    if !conta(f) && !f.e_sinal(0, "(") && !Conta::vem_medida(f) {
        let escrito = f.escrito(0);
        let v = match f.letra(0).map(|l| &l.tipo) {
            Some(Tipo::Texto(t)) => json!(t),
            Some(Tipo::Json(v)) => v.clone(),
            Some(Tipo::Numero) => serde_json::from_str(escrito)
                .map_err(|_| format!("não entendi o número {escrito}"))?,
            Some(Tipo::Palavra) => match escrito.to_lowercase().as_str() {
                "sim" => json!(true),
                "não" | "nao" => json!(false),
                "nulo" => Value::Null,
                _ => json!(escrito),
            },
            _ => return Err(format!("esperava um valor, e veio {}", f.aqui())),
        };
        f.i += 1;
        if v.is_number() && UNIDADES.contains(&f.escrito(0)) && !f.e_sinal(1, "=") {
            let u = f.escrito(0);
            f.i += 1;
            if !conta(f) {
                return Ok(json!(format!("{escrito} {u}")));
            }
        } else if !conta(f) {
            return Ok(v);
        }
        f.i = inicio;
    }
    let c = Conta::da_fila(f)?;
    f.come("mm");
    Ok(json!(c.to_string()))
}

/// Depois de `com imagem`: `sem sombra`.
pub(super) fn sem_sombra(f: &mut Fila) -> Result<bool, String> {
    if !f.come("sem") {
        return Ok(false);
    }
    if f.come("sombra") {
        return Ok(true);
    }
    Err(format!("depois de `sem` vai `sombra`, e veio {}", f.aqui()))
}

fn finais(f: &mut Fila, l: &mut Linha) -> Result<(), String> {
    let duas = |tem: bool, o_que: &str| match tem {
        true => Err(format!("`{o_que}` está duas vezes")),
        false => Ok(()),
    };
    loop {
        if f.come("aceitando") {
            if !f.e_palavra(0) {
                return Err(
                    "depois de `aceitando` vai o que se aceita: aceitando parede \"por \
                            quê\""
                        .into(),
                );
            }
            let k = f.escrito(0).to_owned();
            f.i += 1;
            let m = f.aspas().filter(|m| !m.trim().is_empty());
            let m = m.ok_or(format!(
                "falta o motivo entre aspas: aceitando {k} \"por quê\""
            ))?;
            duas(l.aceitar.insert(k, m).is_some(), "aceitando")?;
        } else if f.come("usando") {
            if !(f.e_palavra(0) && f.escrito(0) == "perfil" && f.e_sinal(1, "=")) {
                return Err("depois de `usando` vai perfil=NOME".into());
            }
            f.i += 2;
            let Value::String(p) = item(f)? else {
                return Err("o perfil é um nome, como em usando perfil=petg".into());
            };
            duas(l.perfil.replace(p).is_some(), "usando")?;
        } else if f.come("porque") {
            let m = f
                .aspas()
                .ok_or("depois de `porque` vai o motivo entre aspas")?;
            duas(l.porque.replace(m).is_some(), "porque")?;
        } else if f.vem("com") {
            f.i += 1;
            if !f.come("imagem") {
                return Err(format!("depois de `com` vai `imagem`, e veio {}", f.aqui()));
            }
            duas(std::mem::replace(&mut l.imagem, true), "com imagem")?;
            l.sem_sombra = sem_sombra(f)?;
        } else if f.come("guardando") {
            let Some(Tipo::Json(Value::Object(o))) = f.letra(0).map(|l| &l.tipo) else {
                return Err("depois de `guardando` vão os outros campos do plano, em JSON".into());
            };
            if let Some(k) = o.keys().find(|k| DITOS.contains(&k.as_str())) {
                return Err(format!("{k} se escreve na linha, e não em `guardando`"));
            }
            duas(!l.resto.is_empty(), "guardando")?;
            l.resto.clone_from(o);
            f.i += 1;
        } else {
            return Ok(());
        }
    }
}
