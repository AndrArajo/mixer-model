//! Comandos que só respondem ou anotam: `ver`, `diario`, `historico`, `decidir`,
//! `ref` e `mapa`.

use crate::{
    COMANDOS,
    config::ativa,
    opcoes::Opcoes,
    trabalho::{TRABALHOS, curto, json_de, olhar, separar, uso},
};
use motor::{
    contrato::{Contrato, Registro},
    data::agora,
    trabalho::{Fim, Trabalho},
    verbos::Verbo,
};
use serde_json::{Value, json};
use std::{
    fmt::Write as _,
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
};

const DIARIO: &str = "DIARIO.md";

/// Lista grande só em `--todas`: a resposta padrão cabe em 10 linhas.
fn em_dez(l: Vec<String>, resto: &str) -> String {
    const CABEM: usize = 9;
    let n = l.len();
    let mut s = l.into_iter().take(CABEM).collect::<Vec<_>>().join("\n");
    if n > CABEM {
        let _ = write!(s, "\ne mais {} ({resto})", n - CABEM);
    }
    s
}

/// Um pedaço de um JSON, sem despejar o arquivo inteiro na tela.
pub fn ver(args: &[&str]) -> Result<String, String> {
    let (arquivo, caminho) = match *args {
        [a] => (a, ""),
        [a, c] => (a, c),
        _ => return uso("ver ARQUIVO.json [caminho.dentro.dele]"),
    };
    let v = json_de(arquivo)?;
    let mut no = &v;
    for k in caminho.split('.').filter(|k| !k.is_empty()) {
        let achou = match no {
            Value::Array(l) => k.parse::<usize>().ok().and_then(|i| l.get(i)),
            no => no.get(k),
        };
        no = achou.ok_or_else(|| format!("não há {k} aí. Existe: {}", nomes(no)))?;
    }
    let resumo = |v: &Value| match v {
        Value::Array(l) if l.len() > 4 => format!("lista de {}", l.len()),
        Value::Object(o) if o.len() > 4 => format!("{{{}}}", curto(&nomes(v), 100)),
        v => curto(&v.to_string(), 160),
    };
    Ok(match no {
        Value::Object(o) => {
            let l = o.iter().map(|(k, v)| format!("{k}: {}", resumo(v)));
            em_dez(l.collect(), "diga o caminho")
        }
        Value::Array(l) => {
            let l = l.iter().enumerate();
            let l = l.map(|(i, v)| format!("{i}: {}", resumo(v)));
            em_dez(l.collect(), "diga o número")
        }
        Value::String(t) => curto(t, 1000),
        v => v.to_string(),
    })
}

fn nomes(v: &Value) -> String {
    match v {
        Value::Object(o) => o.keys().cloned().collect::<Vec<_>>().join(", "),
        Value::Array(l) => format!("de 0 a {}", l.len().saturating_sub(1)),
        _ => "nada".into(),
    }
}

pub fn anotar_no_diario(pasta: &Path, titulo: &str, texto: &str) -> Result<(), String> {
    let a = pasta.join(DIARIO);
    let erro = |e: std::io::Error| format!("{}: {e}", a.display());
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&a)
        .map_err(erro)?;
    write!(f, "## {titulo}\n{}\n\n{}\n\n", agora(), texto.trim()).map_err(erro)
}

pub fn diario(args: &[&str]) -> Result<String, String> {
    match *args {
        [alvo] => {
            let (pasta, _) = separar(alvo);
            let t = fs::read_to_string(pasta.join(DIARIO)).unwrap_or_default();
            let l = t.lines().filter(|l| l.starts_with("## ")).rev();
            let l: Vec<String> = l.map(|l| curto(&l[3..], 120)).collect();
            if l.is_empty() {
                return Ok("diário vazio".into());
            }
            Ok(em_dez(l, &format!("em {}", pasta.join(DIARIO).display())))
        }
        [alvo, titulo, texto] => {
            let (t, _) = olhar(alvo)?;
            anotar_no_diario(&t.pasta, titulo, texto)?;
            Ok(format!("anotado em {}", t.pasta.join(DIARIO).display()))
        }
        _ => uso("diario NOME [\"título\" \"texto\"]"),
    }
}

/// Cada tentativa numa linha JSON: pedido, medidas, resultado e se foi aprovada.
pub fn historico(args: &[&str]) -> Result<String, String> {
    let o = Opcoes::ler(args, &["saida"], &[])?;
    let &[alvo] = &o.livres[..] else {
        return uso("historico NOME [--saida ARQUIVO.jsonl]");
    };
    let (t, _) = olhar(alvo)?;
    let l = t.tentativas_julgadas();
    if let Some(saida) = o.valor("saida") {
        let mut texto = String::new();
        for (t, aprovada) in &l {
            let mut v = json!(t);
            v["aprovada"] = json!(aprovada);
            let _ = writeln!(texto, "{v}");
        }
        fs::write(saida, texto).map_err(|e| format!("{saida}: {e}"))?;
    }
    let conta = |f: &dyn Fn(&Fim, Option<bool>) -> bool| {
        l.iter().filter(|(t, a)| f(&t.resultado, *a)).count()
    };
    let mut s = format!(
        "{} tentativa(s). Conferência: {} aceita(s), {} recusada(s). Você: {} aprovada(s), {} reprovada(s)",
        l.len(),
        conta(&|f, _| *f == Fim::Aceita),
        conta(&|f, _| *f != Fim::Aceita),
        conta(&|_, a| a == Some(true)),
        conta(&|_, a| a == Some(false)),
    );
    if let Some(saida) = o.valor("saida") {
        let _ = write!(s, "\ngravadas em {saida}");
    }
    Ok(s)
}

/// Sem acento e minúscula, para "braço" achar "braco".
fn palavras(t: &str) -> Vec<String> {
    let t = motor::frase::limpo(t);
    t.split(|c: char| !c.is_alphanumeric())
        .filter(|p| p.len() > 3)
        .map(str::to_owned)
        .collect()
}

/// Quantas palavras do pedido aparecem no que a operação ou o verbo diz, pelo começo delas.
fn combina(pedido: &[String], nome: &str, descricao: &str, serve_para: &[String]) -> usize {
    let texto = format!("{nome} {descricao} {}", serve_para.join(" "));
    let dele = palavras(&texto);
    let radical = |p: &str| p.chars().take(5).collect::<String>();
    pedido
        .iter()
        .filter(|p| dele.iter().any(|d| d.starts_with(&radical(p))))
        .count()
}

/// Como a operação se saiu nos trabalhos desta máquina.
fn taxa(raiz: &Path, op: &str) -> String {
    let (mut feitas, mut aceitas, mut aprovadas, mut reprovadas) = (0, 0, 0, 0);
    let itens = fs::read_dir(raiz).into_iter().flatten();
    for t in itens.filter_map(|i| Trabalho::olhar(&i.ok()?.path()).ok()) {
        for (t, julgada) in t.tentativas_julgadas() {
            if !t.medidas.iter().any(|m| m.0 == op) {
                continue;
            }
            feitas += 1;
            aceitas += usize::from(t.resultado == Fim::Aceita);
            aprovadas += usize::from(julgada == Some(true));
            reprovadas += usize::from(julgada == Some(false));
        }
    }
    if feitas == 0 {
        return "nunca usada aqui".into();
    }
    format!(
        "usada {feitas}×: {aceitas} aceita(s), {aprovadas} aprovada(s), {reprovadas} reprovada(s)"
    )
}

pub fn decidir(args: &[&str]) -> Result<String, String> {
    decidir_em(args, Path::new(TRABALHOS))
}

pub fn decidir_em(args: &[&str], raiz: &Path) -> Result<String, String> {
    if args.is_empty() {
        return uso("decidir \"o que está errado ou o que você quer\"");
    }
    let pedido = palavras(&args.join(" "));
    let registro = Registro::de(&ativa()?);
    let mut l: Vec<(usize, &Contrato)> = registro
        .contratos()
        .map(|c| (combina(&pedido, &c.nome, &c.descricao, &c.serve_para), c))
        .filter(|c| c.0 > 0)
        .collect();
    // O registro já vem em ordem de nome, e a ordenação a mantém no empate.
    l.sort_by_key(|c| std::cmp::Reverse(c.0));
    // O pedido simples vem antes: só se desce para a operação quando ele não serve.
    let mut verbos: Vec<(usize, Verbo)> = registro
        .verbos()
        .into_iter()
        .map(|v| (combina(&pedido, &v.nome, &v.descricao, &v.serve_para), v))
        .filter(|v| v.0 > 0)
        .collect();
    verbos.sort_by_key(|v| std::cmp::Reverse(v.0));
    if l.is_empty() && verbos.is_empty() {
        let nomes: Vec<&str> = registro.contratos().map(|c| c.nome.as_str()).collect();
        return Err(format!(
            "nenhuma operação do motor diz que resolve isso. Existem: {}",
            nomes.join(", ")
        ));
    }
    const VERBOS: usize = 3;
    let verbos = verbos.iter().take(VERBOS);
    let verbos = verbos.map(|(_, v)| format!("pedir NOME {} · {}", v.exemplo, v.descricao));
    let l = l.iter().map(|(_, c)| {
        let feito = taxa(raiz, &c.nome);
        format!("{}: {} · {feito}", c.nome, c.descricao)
    });
    Ok(em_dez(verbos.chain(l).collect(), "seja mais específico"))
}

/// O nível de baixo: o que mexe em cada vértice, aresta e face.
const A_MAO: &str = "ligar_vertices, virar_aresta, dissolver, colapsar, apagar, preencher";

/// O manual dos três níveis: os pedidos, as operações e a edição à mão.
pub fn referencia(args: &[&str]) -> Result<String, String> {
    let r = Registro::de(&ativa()?);
    match *args {
        [] => {
            let l = r.contratos();
            let l = l.map(|c| format!("{}: {}", c.nome, c.descricao));
            let niveis = [
                format!("comece pelos pedidos (pedir): {}", verbos_de(&r)),
                format!("vértice e face à mão (selecionar, depois corrigir): {A_MAO}"),
                "as operações (corrigir), quando nenhum pedido serve:".to_owned(),
            ];
            Ok(em_dez(
                niveis.into_iter().chain(l).collect(),
                "mixer ref OPERAÇÃO",
            ))
        }
        [nome] => match (r.verbo(nome), r.contrato(nome)) {
            (Ok(v), Ok(c)) => Ok(format!("{}\n\na operação:\n{}", v.manual(), c.manual())),
            (Ok(v), Err(_)) => Ok(v.manual()),
            (Err(_), c) => Ok(c?.manual()),
        },
        _ => uso("ref [PEDIDO | OPERAÇÃO]"),
    }
}

fn verbos_de(r: &Registro) -> String {
    let l: Vec<String> = r.verbos().into_iter().map(|v| v.nome).collect();
    l.join(", ")
}

/// O que existe no motor, por assunto; com um trecho, o uso de cada comando.
pub fn mapa(args: &[&str]) -> Result<String, String> {
    let r = Registro::de(&ativa()?);
    let &[trecho] = args else {
        let mut l: Vec<String> = Vec::new();
        let mut grupo = "";
        for c in COMANDOS {
            if c.grupo == grupo {
                let _ = write!(l.last_mut().expect("já tem grupo"), ", {}", c.nome);
            } else {
                grupo = c.grupo;
                l.push(format!("{grupo}: {}", c.nome));
            }
        }
        if let Some(p) = l.iter_mut().find(|l| l.starts_with("pedidos: ")) {
            let _ = write!(p, " · verbos: {}", verbos_de(&r));
        }
        let ops: Vec<&str> = r.contratos().map(|c| c.nome.as_str()).collect();
        let mut ops = format!("operações: {}", ops.join(", "));
        let p = r.plugins();
        if !p.is_empty() {
            let _ = write!(ops, " · plug-ins: {}", p.join(", "));
        }
        l.push(ops);
        return Ok(l.join("\n"));
    };
    let acha = |t: &str| t.to_lowercase().contains(&trecho.to_lowercase());
    let l: Vec<String> = COMANDOS
        .iter()
        .filter(|c| acha(c.nome) || acha(c.para) || acha(c.grupo))
        .map(|c| format!("mixer {}  {}", c.uso, c.para))
        .chain(
            (r.verbos().into_iter())
                .filter(|v| acha(&v.nome) || acha(&v.descricao))
                .map(|v| format!("pedido {}: {}", v.nome, v.descricao)),
        )
        .chain(
            r.contratos()
                .filter(|c| acha(&c.nome) || acha(&c.descricao))
                .map(|c| format!("operação {}: {}", c.nome, c.descricao)),
        )
        .collect();
    if l.is_empty() {
        return Err(format!("nada no mapa com {trecho}"));
    }
    Ok(em_dez(l, "seja mais específico"))
}
