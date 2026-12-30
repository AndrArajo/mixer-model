//! Lê o arquivo da figura, uma linha de cada vez. O que não se entende é recusado com o número
//! da linha e o que caberia ali.

use super::{CONFERENCIAS, Entrega, Exige, Figura, Forca, Limites, Pede, Regra, Valor};
use crate::{
    linha::{Area, CAMPOS, Campo, Condicao, Conta, Fila, Lugar, Sinal, lugar_da_fila},
    medida::Fonte,
    zona::Zona,
};

const BLOCOS: [&str; 4] = ["medidas", "regras", "limites", "entrega"];
/// O que se pode aceitar sem perguntar, como no `aceitando` da linha.
const ACEITA: [&str; 1] = ["parede"];

/// A linha sem o comentário, que começa em `#` fora das aspas.
fn sem_comentario(l: &str) -> &str {
    let mut dentro = false;
    for (i, c) in l.char_indices() {
        match c {
            '"' => dentro = !dentro,
            '#' if !dentro => return &l[..i],
            _ => {}
        }
    }
    l
}

pub(super) fn ler(texto: &str) -> Result<Figura, String> {
    let mut f = Figura::default();
    let mut bloco: Option<&str> = None;
    let mut erros = Vec::new();
    for (n, l) in texto.lines().enumerate() {
        let l = sem_comentario(l).trim();
        if l.is_empty() {
            continue;
        }
        if let Err(e) = uma(l, &mut bloco, &mut f) {
            erros.push(format!("linha {}: {e}", n + 1));
        }
    }
    if erros.is_empty() {
        Ok(f)
    } else {
        Err(erros.join("\n"))
    }
}

fn uma<'a>(l: &str, bloco: &mut Option<&'a str>, f: &mut Figura) -> Result<(), String>
where
    'static: 'a,
{
    if let Some(nome) = l.strip_suffix(':') {
        let nome = crate::frase::limpo(nome);
        if let Some(b) = BLOCOS.iter().find(|b| **b == nome) {
            *bloco = Some(b);
            return Ok(());
        }
    }
    let mut p = Fila::nova(l)?;
    if p.come("usa") {
        loop {
            f.usa.push(nome(&mut p, "o nome do modelo da casa")?);
            if !p.sinal(",") {
                return fim(&p);
            }
        }
    }
    match *bloco {
        Some("medidas") => medida(&mut p, f),
        Some("regras") => regra(l, f),
        Some("limites") => limite(&mut p, &mut f.limites),
        Some("entrega") => entrega(&mut p, &mut f.entrega),
        _ => Err(format!(
            "antes dela falta dizer o bloco: {}",
            BLOCOS.map(|b| format!("`{b}:`")).join(", ")
        )),
    }
}

fn fim(f: &Fila) -> Result<(), String> {
    if f.acabou() {
        return Ok(());
    }
    Err(format!("sobrou {}", f.aqui()))
}

/// Uma palavra, ou um texto entre aspas.
fn nome(f: &mut Fila, o_que: &str) -> Result<String, String> {
    if let Some(t) = f.aspas().filter(|t| !t.trim().is_empty()) {
        return Ok(t);
    }
    if !f.e_palavra(0) {
        return Err(format!("aqui vai {o_que}, e veio {}", f.aqui()));
    }
    f.i += 1;
    Ok(f.escrito_antes())
}

fn nomes(f: &mut Fila, o_que: &str) -> Result<Vec<String>, String> {
    let mut l = vec![nome(f, o_que)?];
    while f.sinal(",") {
        l.push(nome(f, o_que)?);
    }
    Ok(l)
}

/// Um número com a unidade, junto ou separada: `2 mm`, `2mm`, `5%`.
fn numero(f: &mut Fila, unidades: &[&str]) -> Result<f64, String> {
    f.come("ate");
    if f.e_palavra(0) {
        let t = f.escrito(0);
        let n = t.trim_end_matches(|c: char| !c.is_ascii_digit());
        if let (Ok(v), true) = (n.parse::<f64>(), unidades.contains(&&t[n.len()..])) {
            f.i += 1;
            return Ok(v);
        }
    }
    let n = f.numero()?;
    for u in unidades {
        if f.come(u) || f.sinal(u) {
            break;
        }
    }
    if n < 0.0 {
        return Err(format!("{n} não serve: o limite é zero ou mais"));
    }
    Ok(n)
}

fn inteiro(f: &mut Fila, unidades: &[&str]) -> Result<usize, String> {
    let n = numero(f, unidades)?;
    if n.fract() != 0.0 || n < 1.0 {
        return Err(format!(
            "{n} não serve: aqui vai um número inteiro, de 1 em diante"
        ));
    }
    Ok(n as usize)
}

/// `parede_min = 0.8 mm, medida, confirmada`.
fn medida(f: &mut Fila, tudo: &mut Figura) -> Result<(), String> {
    let n = nome(f, "o nome da medida")?;
    f.exige("=", "depois do nome da medida")?;
    let conta = Conta::da_fila(f)?;
    f.come("mm");
    let mut v = Valor {
        conta,
        fonte: Fonte::Estimada,
        confirmada: false,
        encaixe: false,
        nota: String::new(),
        de: None,
    };
    let mut disse = false;
    while f.sinal(",") {
        if f.come("confirmada") {
            v.confirmada = true;
        } else if f.come("encaixe") {
            v.encaixe = true;
        } else if let Some(t) = f.aspas() {
            v.nota = t;
        } else {
            let fonte = Fonte::ler(&crate::frase::limpo(f.escrito(0)))?;
            if fonte == Fonte::Calculada {
                return Err(
                    "calculada é só pelo motor: `medida NOME MEDIDA calcular altura`".into(),
                );
            }
            v.fonte = fonte;
            disse = true;
            f.i += 1;
        }
    }
    fim(f)?;
    if !disse {
        return Err(format!(
            "falta dizer de onde veio {n}: medida, foto, pesquisa ou estimada"
        ));
    }
    if tudo.medidas.insert(n.clone(), v).is_some() {
        return Err(format!("a medida {n} aparece duas vezes"));
    }
    Ok(())
}

fn forca(f: &mut Fila) -> Forca {
    if f.come("desejavel") {
        return Forca::Desejavel;
    }
    let _ = f.come("obrigatoria") || f.come("obrigatorio");
    Forca::Obrigatoria
}

fn aspas(f: &mut Fila, o_que: &str) -> Result<String, String> {
    let t = f.aspas().filter(|t| !t.trim().is_empty());
    t.ok_or_else(|| format!("aqui vai {o_que}, entre aspas, e veio {}", f.aqui()))
}

/// A regra e, depois dos dois-pontos, a ação que resolve.
fn regra(l: &str, tudo: &mut Figura) -> Result<(), String> {
    let mut f = Fila::nova(l)?;
    if f.come("tirar") {
        let p = pede(&mut f, false)?;
        fim(&f)?;
        tudo.tirar.push(p);
        return Ok(());
    }
    let pede = pede(&mut f, true)?;
    let faz = if f.sinal(":") {
        let de = f
            .letra(0)
            .map(|x| x.de)
            .ok_or("depois dos dois-pontos vai a ação")?;
        Some(l[de..].trim().to_owned())
    } else {
        fim(&f)?;
        None
    };
    if faz.is_some() && matches!(pede, Pede::NaoMexer(_)) {
        return Err("`não mexer` não tem ação".into());
    }
    let chave = pede.chave();
    if tudo.regras.iter().any(|r| r.pede.chave() == chave) {
        return Err(format!(
            "já há uma regra para isso: junte as duas, como `{} >= 0.8, >= 1.2 desejável`",
            chave.split(' ').next().unwrap_or_default()
        ));
    }
    tudo.regras.push(Regra {
        pede,
        faz,
        de: None,
    });
    Ok(())
}

/// `inteira`: com os valores. Em `tirar`, basta dizer qual é.
fn pede(f: &mut Fila, inteira: bool) -> Result<Pede, String> {
    const FOLGA: Campo = Campo {
        nome: "folga",
        unidade: "mm",
        texto: false,
        para: "a menor distância entre as duas",
    };
    static DA_FOLGA: Campo = FOLGA;
    if f.come("nao") {
        if !f.come("mexer") || !f.come("em") {
            return Err(format!(
                "depois de `não` vai `mexer em \"ÁREA\"`, e veio {}",
                f.aqui()
            ));
        }
        return aspas(f, "a área que não muda").map(Pede::NaoMexer);
    }
    if f.come("folga") {
        if !f.come("entre") {
            return Err(format!(
                "depois de `folga` vai `entre \"A\" e \"B\"`, e veio {}",
                f.aqui()
            ));
        }
        let entre = par(f, "e")?;
        let exige = if inteira {
            valores(f, &DA_FOLGA, &mut None)?
        } else {
            vec![]
        };
        return Ok(Pede::Folga { entre, exige });
    }
    if let Some(a) = f.aspas() {
        return entre_duas(f, a);
    }
    if !f.e_palavra(0) {
        return Err(format!("não entendi a regra: {}", f.aqui()));
    }
    let campo = Campo::ler(f.escrito(0), &CAMPOS)?;
    if campo.texto {
        return Err(format!(
            "{} é texto: regra é de medida ou contagem",
            campo.nome
        ));
    }
    f.i += 1;
    let mut lugar = None;
    let exige = if inteira {
        valores(f, campo, &mut lugar)?
    } else {
        if f.come("em") {
            lugar = Some(lugar_da_fila(f)?);
        }
        vec![]
    };
    let lugar = lugar.unwrap_or(Lugar {
        area: Area::Zona(Zona::Tudo),
        onde: None,
        espera: None,
    });
    Ok(Pede::Medida {
        campo,
        lugar,
        exige,
    })
}

fn par(f: &mut Fila, meio: &str) -> Result<[String; 2], String> {
    let a = aspas(f, "a primeira área")?;
    if !f.come(meio) {
        return Err(format!(
            "faltou `{meio}` entre as duas áreas, antes de {}",
            f.aqui()
        ));
    }
    Ok([a, aspas(f, "a outra área")?])
}

fn entre_duas(f: &mut Fila, a: String) -> Result<Pede, String> {
    let com = |f: &mut Fila, a: String| Ok::<_, String>([a, aspas(f, "a outra área")?]);
    if f.come("encosta") {
        f.come("em");
        let areas = com(f, a)?;
        return Ok(Pede::Encosta {
            areas,
            forca: forca(f),
        });
    }
    if f.come("igual") || f.come("simetrico") || f.come("simetrica") {
        let _ = f.come("a") || f.come("ao") || f.come("com");
        let areas = com(f, a)?;
        let cor = f.come("com") && f.come("cor");
        return Ok(Pede::Igual {
            areas,
            cor,
            forca: forca(f),
        });
    }
    if f.come("alinhado") || f.come("alinhada") {
        f.come("com");
        let areas = com(f, a)?;
        f.come("em");
        let eixo = ['x', 'y', 'z'].into_iter().find(|e| f.come(&e.to_string()));
        let eixo =
            eixo.ok_or_else(|| format!("aqui vai o eixo, x, y ou z, e veio {}", f.aqui()))?;
        return Ok(Pede::Alinhado {
            areas,
            eixo,
            forca: forca(f),
        });
    }
    Err(format!(
        "depois de \"{a}\" vai `encosta em`, `igual a` ou `alinhado com`, e veio {}",
        f.aqui()
    ))
}

/// `>= 0.8 em tudo obrigatória, >= 1.2 desejável`. A área pode vir antes ou depois do valor.
fn valores(
    f: &mut Fila,
    campo: &'static Campo,
    lugar: &mut Option<Lugar>,
) -> Result<Vec<Exige>, String> {
    let mut l = Vec::new();
    loop {
        area(f, campo, lugar)?;
        let sinal = Sinal::da_fila(f).filter(|s| *s != Sinal::Diferente);
        let sinal = sinal.ok_or_else(|| {
            format!(
                "depois de {} vai <, <=, >, >= ou = e o valor, e veio {}",
                campo.nome,
                f.aqui()
            )
        })?;
        let valor = Condicao::conta(campo, f)?;
        area(f, campo, lugar)?;
        let forca = forca(f);
        area(f, campo, lugar)?;
        l.push(Exige {
            sinal,
            valor,
            forca,
        });
        if !f.sinal(",") {
            return Ok(l);
        }
    }
}

fn area(f: &mut Fila, campo: &Campo, lugar: &mut Option<Lugar>) -> Result<(), String> {
    if !f.come("em") {
        return Ok(());
    }
    if campo.nome == "folga" {
        return Err("a folga já diz as duas áreas: tire o `em`".into());
    }
    if lugar.replace(lugar_da_fila(f)?).is_some() {
        return Err("a regra tem uma área só: faça outra linha para a outra".into());
    }
    Ok(())
}

fn limite(f: &mut Fila, l: &mut Limites) -> Result<(), String> {
    if f.come("mover") {
        l.mover_mm = Some(numero(f, &["mm"])?);
    } else if f.come("volume") {
        l.volume_pct = Some(numero(f, &["%"])?);
    } else if f.come("triangulos") {
        l.triangulos_pct = Some(numero(f, &["%"])?);
    } else if f.come("so") {
        f.come("em");
        l.so_em.push(aspas(f, "a área")?);
        while f.sinal(",") {
            l.so_em.push(aspas(f, "a área")?);
        }
    } else if f.come("tentativas") {
        l.tentativas = Some(inteiro(f, &[])?);
    } else if f.come("tempo") {
        let n = numero(f, &[])?;
        l.segundos = Some(if f.come("min") {
            n * 60.0
        } else {
            let _ = f.come("s") || f.come("segundos");
            n
        });
    } else if f.come("aceitar") {
        let o_que = nome(f, "o que se pode aceitar")?;
        if !ACEITA.contains(&o_que.as_str()) {
            return Err(format!("só se aceita antes: {}", ACEITA.join(", ")));
        }
        l.aceitar.insert(o_que, aspas(f, "o motivo")?);
    } else if f.come("perguntar") {
        l.perguntar = nomes(f, "o nome de uma ação")?;
    } else {
        return Err(format!(
            "não conheço este limite: {}. Existem: mover até 2 mm, volume até 5%, triângulos até \
             20%, só em \"ÁREA\", tentativas 10, tempo 5 min, aceitar parede \"motivo\", \
             perguntar separar",
            f.aqui()
        ));
    }
    fim(f)
}

fn entrega(f: &mut Fila, e: &mut Entrega) -> Result<(), String> {
    if f.come("arquivos") {
        e.arquivos = nomes(f, "um formato, como stl")?;
    } else if f.come("separadas") {
        e.separadas = Some(true);
    } else if f.come("juntas") {
        e.separadas = Some(false);
    } else if f.come("perfil") {
        e.perfil = Some(nome(f, "o nome do perfil")?);
    } else if f.come("bico") {
        e.bico_mm = Some(numero(f, &["mm"])?);
    } else if f.come("camada") {
        e.camada_mm = Some(numero(f, &["mm"])?);
    } else if f.come("altura") {
        e.altura_mm = Some(numero(f, &["mm"])?);
    } else if f.come("pecas") {
        e.pecas = Some(inteiro(f, &[])?);
    } else if f.come("triangulos") {
        e.triangulos = Some(inteiro(f, &[])?);
    } else if f.come("conferir") {
        let l = nomes(f, "uma conferência")?;
        let l: Vec<String> = l.iter().map(|n| crate::frase::limpo(n)).collect();
        if let Some(n) = l.iter().find(|n| !CONFERENCIAS.iter().any(|c| c.0 == **n)) {
            return Err(format!(
                "não conheço a conferência {n}. Existem: {}",
                CONFERENCIAS.map(|c| c.0).join(", ")
            ));
        }
        e.conferir = l;
    } else {
        return Err(format!(
            "não conheço isto na entrega: {}. Existem: arquivos stl, 3mf; separadas ou juntas; \
             perfil NOME; bico 0.4; camada 0.12; altura 180; peças 3; triângulos até 800000; \
             conferir problemas, medidas, montagem",
            f.aqui()
        ));
    }
    fim(f)
}
