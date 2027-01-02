//! Comandos que criam, mudam e entregam versões.

use crate::{
    combinado::proteger, config::ativa, opcoes::Opcoes, plugin::autorizacao, saida::Falha,
};
use motor::{
    Cena,
    arquivos::{self, Cima},
    conferencia::{Conferencia, Origem},
    contrato::Dado,
    medida::sem_confirmar,
    plano::Plano,
    sessao::{Proposta, Resultado, Sessao},
    trabalho::{Ficha, Trabalho},
    zona::{MARGEM, Zona},
};
use serde_json::{Value, json};
use std::{
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
};

/// Onde ficam os trabalhos chamados só pelo nome.
pub const TRABALHOS: &str = "trabalhos";

/// `NOME`, `NOME/v03` ou o caminho da pasta, com ou sem versão no fim.
pub fn separar(alvo: &str) -> (PathBuf, Option<String>) {
    let alvo = alvo.trim_end_matches('/');
    let e_versao = |v: &str| {
        let n = v.strip_prefix('v').unwrap_or_default();
        n.len() >= 2 && n.bytes().all(|b| b.is_ascii_digit())
    };
    let (pasta, versao) = match alvo.rsplit_once('/') {
        Some((p, v)) if e_versao(v.trim_end_matches(".mixer")) => {
            (p, Some(v.trim_end_matches(".mixer").to_owned()))
        }
        _ => (alvo, None),
    };
    let p = Path::new(pasta);
    if pasta.contains('/') || p.join("trabalho.json").exists() {
        (p.into(), versao)
    } else {
        (Path::new(TRABALHOS).join(p), versao)
    }
}

/// O trabalho para olhar, e a versão pedida ou a atual.
pub fn olhar(alvo: &str) -> Result<(Trabalho, String), String> {
    let (pasta, versao) = separar(alvo);
    let t = Trabalho::olhar_com(&pasta, &ativa()?)?;
    let v = versao.unwrap_or_else(|| t.estado.atual.clone());
    t.versao(&v)?;
    Ok((t, v))
}

/// O trabalho para mexer, já na versão pedida.
pub fn abrir(alvo: &str) -> Result<Trabalho, String> {
    let (pasta, versao) = separar(alvo);
    let mut t = Trabalho::abrir_com(&pasta, &ativa()?)?;
    if let Some(v) = versao {
        t.ir(&v)?;
    }
    Ok(t)
}

pub fn uso<T, E: From<String>>(texto: &str) -> Result<T, E> {
    Err(format!("uso: mixer {texto}").into())
}

/// Um JSON escrito na linha de comando ou dentro de um arquivo.
pub fn json_de(texto: &str) -> Result<Value, String> {
    let t = texto.trim();
    if t.starts_with(['{', '[', '"']) {
        return serde_json::from_str(t).map_err(|e| format!("JSON errado: {e}"));
    }
    let b = fs::read(t).map_err(|e| format!("{t}: {e}"))?;
    serde_json::from_slice(&b).map_err(|e| format!("{t}: {e}"))
}

/// `--zona JSON`, `--regiao NOME` ou `--area "PEDIDO"`.
pub fn zona(o: &Opcoes) -> Result<Option<Zona>, String> {
    match (o.valor("zona"), o.valor("regiao"), o.valor("area")) {
        (Some("tudo"), None, None) => Ok(Some(Zona::Tudo)),
        (Some(z), None, None) => Zona::ler(&json_de(z)?).map(Some),
        (None, Some(n), None) => Ok(Some(Zona::Nome(n.into()))),
        (None, None, Some(p)) => Ok(Some(Zona::Area(p.into()))),
        (None, None, None) => Ok(None),
        _ => Err("use --zona, --regiao ou --area: um só, não os dois".into()),
    }
}

/// Um texto que não estoura a tela.
pub fn curto(t: &str, cabe: usize) -> String {
    if t.chars().count() <= cabe {
        return t.into();
    }
    let t: String = t.chars().take(cabe).collect();
    format!("{t}…")
}

/// O que mudou, quantos mm e onde, numa linha.
pub fn mudou(c: &Conferencia) -> String {
    let m = &c.mudanca;
    if m.nenhuma() {
        return "nada mudou".into();
    }
    let mut l = Vec::new();
    // Peça nova não andou: dizer onde seria inventar um lugar.
    if m.vertices > 0 && m.maior_mm == 0.0 {
        l.push(format!("{} vértices", m.vertices));
    } else if m.vertices > 0 {
        let [x, y, z] = m.onde;
        l.push(format!(
            "{} vértices, até {:.2} mm em {x:.1},{y:.1},{z:.1} ({})",
            m.vertices, m.maior_mm, m.lugar
        ));
    }
    if m.faces_com_outra_cor > 0 {
        l.push(format!("{} faces com outra cor", m.faces_com_outra_cor));
    }
    let [a, b] = m.triangulos;
    if a != b {
        l.push(format!("{a} → {b} triângulos"));
    }
    let [a, b] = m.tamanho_mm;
    if (0..3).any(|i| (a[i] - b[i]).abs() >= 0.05) {
        l.push(format!(
            "tamanho {:.1} × {:.1} × {:.1} mm",
            b[0], b[1], b[2]
        ));
    }
    if l.is_empty() {
        l.push(format!("mudaram as peças {}", m.pecas.join(", ")));
    }
    l.join("; ")
}

/// Até 8 linhas: o que mudou, onde, e o veredito.
pub fn resposta(r: &Resultado, ficou: &str) -> String {
    const CABEM: usize = 3;
    let mut l: Vec<String> = Vec::new();
    for (op, c) in r.medidas.iter().take(CABEM) {
        l.push(format!("{op}: {}", mudou(c)));
    }
    if r.medidas.len() > CABEM {
        l.push(format!("e mais {} operação(ões)", r.medidas.len() - CABEM));
    }
    if !r.avisos.is_empty() {
        l.push(format!("aviso: {}", curto(&r.avisos.join("; "), 300)));
    }
    if r.motivos.is_empty() {
        l.push(format!("veredito: aceita ({:.1} s)", r.segundos));
    } else {
        l.push(format!(
            "veredito: recusada, voltou sozinha ({:.1} s)",
            r.segundos
        ));
        l.extend(
            r.motivos
                .iter()
                .take(CABEM)
                .map(|m| format!("  {}", curto(m, 300))),
        );
        if r.motivos.len() > CABEM {
            l.push(format!("  e mais {} motivo(s)", r.motivos.len() - CABEM));
        }
        l.push(format!("a figura continua como estava: {ficou}"));
    }
    l.join("\n")
}

fn detalhe(r: &Resultado) -> String {
    serde_json::to_string_pretty(&r.medidas).unwrap_or_default()
}

pub fn avisar(t: &Trabalho) {
    for a in &t.avisos {
        eprintln!("aviso: {a}");
    }
}

pub fn novo(args: &[&str], cima: Option<Cima>) -> Result<String, String> {
    let o = Opcoes::ler(args, &["nome", "altura", "estilo", "perfil"], &[])?;
    let (&([] | [_]), Some(nome)) = (&o.livres[..], o.valor("nome")) else {
        return uso("novo [ENTRADA] --nome NOME [--altura MM] [--perfil P] [--estilo E]");
    };
    let entrada = o.livres.first().copied();
    let altura: Option<f64> = o.numero("altura")?;
    if entrada.is_none() && altura.is_some() {
        return Err(
            "--altura muda o tamanho de um arquivo, e não veio nenhum: a altura da peça se diz \
             no pedido construir"
                .into(),
        );
    }
    if altura.is_some_and(|a| !(1.0..=1000.0).contains(&a)) {
        return Err("--altura vai de 1 a 1000 mm".into());
    }
    let (pasta, versao) = separar(nome);
    let curto = pasta.file_name().unwrap_or_default().to_string_lossy();
    if versao.is_some() || curto.is_empty() {
        return Err(format!("{nome} não serve de nome"));
    }
    let lida = entrada.map(|e| arquivos::ler(Path::new(e), cima));
    let lida = lida.transpose()?;
    let config = ativa()?;
    let ficha = Ficha {
        nome: curto.into(),
        entrada: entrada.unwrap_or_default().into(),
        perfil: (o.valor("perfil").map(str::to_owned)).unwrap_or_else(|| config.perfil_padrao()),
        estilo: o.valor("estilo").unwrap_or_default().into(),
        criterio: Default::default(),
        criado_em: String::new(),
    };
    let Some(lida) = lida else {
        let t = Trabalho::criar_vazio(&pasta, ficha, &config)?;
        return Ok(format!(
            "trabalho {} criado, v00 sem nenhuma peça\npróximo: mixer linha {nome} 'construir \
             peca=base forma=cilindro diametro=60 altura=4'",
            t.ficha.nome
        ));
    };
    let t = Trabalho::criar_com(&pasta, ficha, &lida.cena, &config)?;
    let mut s = format!(
        "trabalho {} criado, v00\n{}",
        t.ficha.nome,
        crate::resumo(&lida)
    );
    let (baixo, alto) = alturas(&lida.cena.no_lugar());
    if baixo.abs() > 0.01 {
        let _ = write!(
            s,
            "\naviso: a figura não está no chão, começa em Z = {baixo:.2} mm"
        );
    }
    if let Some(a) = altura {
        let plano = json!({
            "rotulo": format!("altura {a} mm"),
            "zona": "tudo",
            "operacoes": [{"op": "escalar", "fator": a / (alto - baixo).max(1e-9)}],
        });
        let feito = executar(Sessao::abrir(t)?, &Plano::ler(&plano)?, None)?;
        let _ = write!(s, "\n{}", feito.1);
    }
    Ok(s)
}

/// Zero e zero quando não há peça.
pub fn alturas(cena: &Cena) -> (f64, f64) {
    if cena.triangulos() == 0 {
        return (0.0, 0.0);
    }
    let l = cena.malhas().map(motor::Malha::medir);
    l.fold((f64::INFINITY, f64::NEG_INFINITY), |s, m| {
        (s.0.min(m.minimo[2]), s.1.max(m.maximo[2]))
    })
}

/// Aplica, confere e, se passou, grava a versão.
pub fn executar(
    mut s: Sessao,
    plano: &Plano,
    rotulo: Option<&str>,
) -> Result<(Resultado, String), String> {
    let r = s.corrigir(plano)?;
    let texto = fechar(&mut s, &r, rotulo)?;
    Ok((r, texto))
}

/// Grava a versão do que passou e monta a resposta.
pub fn fechar(s: &mut Sessao, r: &Resultado, rotulo: Option<&str>) -> Result<String, String> {
    if !r.motivos.is_empty() {
        return Ok(resposta(r, &s.lugar()));
    }
    let base = s.trabalho.estado.atual.clone();
    let v = s.gravar(rotulo)?;
    Ok(format!(
        "{}\n{base} → {v}, em {}",
        resposta(r, &v),
        s.trabalho.arquivo(&v)?.display()
    ))
}

/// Recusa também é resposta: vai inteira, mas o comando termina com erro.
pub fn veredito(r: &Resultado, texto: String) -> Result<String, Falha> {
    if r.motivos.is_empty() {
        Ok(texto)
    } else {
        Err(Falha::Nao(texto))
    }
}

pub fn corrigir(args: &[&str]) -> Result<String, Falha> {
    const USO: &str = "corrigir NOME[/vNN] PLANO.json | --op JSON [--area \"camisa - gola\"] [--espera \"um pedaço, até 15 mm\"] [--rotulo R] [--autorizar fora,dinheiro] [--detalhe]\n     \
         mixer corrigir NOME --mao ARQUIVO --zona JSON --motivo TEXTO   (mudança feita fora)";
    let o = Opcoes::ler(
        args,
        &[
            "op",
            "rotulo",
            "mao",
            "zona",
            "regiao",
            "area",
            "espera",
            "motivo",
            "autorizar",
        ],
        &["detalhe"],
    )?;
    if let (&[alvo], Some(arquivo)) = (&o.livres[..], o.valor("mao")) {
        return da_mao(alvo, arquivo, &o);
    }
    let (alvo, pedido) = match (&o.livres[..], o.valor("op")) {
        (&[alvo, plano], None) => (alvo, plano),
        (&[alvo], Some(op)) => (alvo, op),
        _ => return uso(USO),
    };
    let mut valor = json_de(pedido)?;
    // O que vem na linha de comando vale quando o pedido não diz o dele.
    let espera = o.valor("espera").map(|e| json!(e));
    let zona = zona(&o)?.map(|z| z.em_json());
    for (campo, v) in [("zona", zona), ("espera", espera)] {
        let Some(v) = v else { continue };
        if valor.get("op").is_some() {
            valor = json!({ "operacoes": [valor] });
        }
        match valor.as_object_mut() {
            Some(m) if !m.contains_key(campo) => m.insert(campo.into(), v),
            _ => return Err(format!("o plano já diz a {campo}: tire --{campo}").into()),
        };
    }
    let autorizado = autorizacao(o.valor("autorizar"))?;
    let t = abrir(alvo)?;
    let plano = Plano::ler_com(&valor, &t.config)?;
    avisar(&t);
    let mut s = Sessao::abrir(t)?;
    s.autorizado = autorizado;
    let (r, texto) = executar(s, &plano, o.valor("rotulo"))?;
    let texto = if o.tem("detalhe") {
        format!("{texto}\n{}", detalhe(&r))
    } else {
        texto
    };
    veredito(&r, texto)
}

/// O arquivo editado em outro programa entra como versão, e a área fica travada.
fn da_mao(alvo: &str, arquivo: &str, o: &Opcoes) -> Result<String, Falha> {
    let motivo = o.valor("motivo").filter(|m| !m.trim().is_empty());
    let motivo = motivo.ok_or("diga o que foi feito à mão com --motivo")?;
    let zona = zona(o)?.ok_or("diga onde mexeu, com --zona ou --regiao")?;
    let mut cena = arquivos::ler(Path::new(arquivo), None)?.cena;
    let mut s = Sessao::abrir(abrir(alvo)?)?;
    // STL não guarda nome: com uma peça só de cada lado, é a mesma.
    if let ([nova], [antiga]) = (&mut cena.objetos[..], &s.cena().objetos[..]) {
        nova.nome.clone_from(&antiga.nome);
    }
    let guia = s.trabalho.guia()?;
    let achada = guia.trocar(&zona, s.cena())?;
    let r = s.propor(Proposta {
        nome: "edição à mão".into(),
        cena,
        zona: achada.clone(),
        margem: MARGEM,
        altera: vec![Dado::Forma, Dado::Triangulos, Dado::Cor],
        mudanca_max_mm: 1000.0,
        pedido: json!({"mao": arquivo, "motivo": motivo, "zona": zona.em_json()}),
        plugin: None,
    })?;
    let mut texto = fechar(&mut s, &r, o.valor("rotulo"))?;
    if r.motivos.is_empty() {
        let versao = s.trabalho.estado.atual.clone();
        let nome = format!("mao_{versao}");
        if let Some(area) = achada.area(&guia.regioes)? {
            proteger(&mut s.trabalho, &nome, area, Origem::Mao, motivo)?;
            let _ = write!(texto, "\nárea travada: {nome}");
        }
    }
    veredito(&r, texto)
}

pub fn desfazer(args: &[&str]) -> Result<String, String> {
    let &[alvo] = args else {
        return uso("desfazer NOME");
    };
    let mut s = Sessao::abrir(abrir(alvo)?)?;
    Ok(format!("voltou para a {}", s.desfazer()?))
}

pub fn refazer(args: &[&str]) -> Result<String, String> {
    let &[alvo] = args else {
        return uso("refazer NOME");
    };
    let mut s = Sessao::abrir(abrir(alvo)?)?;
    Ok(format!("foi para a {}", s.refazer()?))
}

pub fn descartar(args: &[&str]) -> Result<String, String> {
    if let &[alvo, "rascunho"] = args {
        let n = abrir(alvo)?.apagar_rascunho()?;
        return Ok(format!("rascunho apagado: {n} passo(s)"));
    }
    let (Some((&alvo, motivo)), true) = (args.split_first(), args.len() > 1) else {
        return uso("descartar NOME/vNN \"motivo\"   ou   descartar NOME rascunho");
    };
    let (pasta, versao) = separar(alvo);
    let versao = versao.ok_or("diga a versão, como NOME/v03")?;
    let mut t = Trabalho::abrir_com(&pasta, &ativa()?)?;
    t.descartar(&versao, &motivo.join(" "))?;
    Ok(format!(
        "{versao} descartada; a atual é a {}. O arquivo continua lá",
        t.estado.atual
    ))
}

pub fn versoes(args: &[&str]) -> Result<String, String> {
    const CABEM: usize = 8;
    let o = Opcoes::ler(args, &[], &["todas"])?;
    let &[alvo] = &o.livres[..] else {
        return uso("versoes NOME [--todas]");
    };
    let (t, _) = olhar(alvo)?;
    let l: Vec<String> = t
        .versoes()
        .map(|v| {
            let mut s = v.versao.clone();
            if let Some(b) = &v.base {
                let _ = write!(s, " (de {b})");
            }
            let _ = write!(s, " {}", curto(&v.rotulo, 60));
            if let Some(m) = &v.forcada {
                let _ = write!(s, " · forçada: {}", curto(m, 60));
            }
            if let Some(m) = t.descarte(&v.versao) {
                let _ = write!(s, " · descartada: {}", curto(m, 60));
            }
            match t.julgamento(&v.versao) {
                Some((true, _)) => s.push_str(" · aprovada"),
                Some((false, m)) => drop(write!(s, " · reprovada: {}", curto(m, 60))),
                None => {}
            }
            if v.versao == t.estado.atual {
                s.push_str(" ← atual");
            }
            s
        })
        .collect();
    let pula = if o.tem("todas") {
        0
    } else {
        l.len().saturating_sub(CABEM)
    };
    let mut s = l[pula..].join("\n");
    if pula > 0 {
        let _ = write!(s, "\ne mais {pula} antes destas (--todas)");
    }
    Ok(s)
}

pub fn estado(args: &[&str]) -> Result<String, String> {
    let &[alvo] = args else {
        return uso("estado NOME");
    };
    let (t, _) = olhar(alvo)?;
    let v = t.versao(&t.estado.atual)?;
    let mut linhagem = vec![v.versao.clone()];
    let mut b = v.base.clone();
    while let Some(x) = b {
        b = t.versao(&x)?.base.clone();
        linhagem.push(x);
    }
    let mut l = vec![
        format!(
            "{}: perfil {}, critério {}, {} versão(ões)",
            t.ficha.nome,
            t.ficha.perfil,
            json!(t.ficha.criterio.modo).as_str().unwrap_or_default(),
            t.versoes().count()
        ),
        format!("atual: {} {}", v.versao, curto(&v.rotulo, 80)),
        format!("veio de: {}", curto(&linhagem[1..].join(" ← "), 120)),
    ];
    if linhagem.len() == 1 {
        l.pop();
    }
    if let Some(r) = &t.estado.rascunho {
        l.push(format!("rascunho: {} passo(s) sem gravar", r.feitos));
    }
    let travas: Vec<String> = t.travas()?.into_keys().collect();
    if !travas.is_empty() {
        l.push(format!(
            "áreas travadas: {}",
            curto(&travas.join(", "), 120)
        ));
    }
    let faltam = sem_confirmar(&t.medidas()?);
    if !faltam.is_empty() {
        let faltam = curto(&faltam.join("; "), 160);
        l.push(format!(
            "falta confirmar, e bloqueia a exportação: {faltam}"
        ));
    }
    if let Some(u) = t.historico.last() {
        l.push(format!("último: {}", curto(&u.evento.resumo(), 160)));
    }
    if !t.avisos.is_empty() {
        l.push(format!("aviso: {}", t.avisos.join("; ")));
    }
    Ok(l.join("\n"))
}
