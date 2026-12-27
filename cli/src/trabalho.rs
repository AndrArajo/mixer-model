//! Comandos que criam, mudam e entregam versões.

use crate::{
    figura::{Figura, analise_de},
    opcoes::Opcoes,
    ver,
};
use motor::{
    Cena,
    arquivos::{self, Cima},
    conferencia::{Conferencia, Origem, Trava},
    contrato::Dado,
    data::agora,
    exportar as entregar,
    medida::{Fonte, Medida, sem_confirmar},
    plano::Plano,
    regiao::Regiao,
    sessao::{Proposta, Resultado, Sessao},
    trabalho::{Ficha, Trabalho, gravar_json},
    zona::{MARGEM, Zona},
};
use serde_json::{Value, json};
use std::{
    fmt::Write as _,
    fs,
    io::{BufRead, Write},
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
    let t = Trabalho::olhar(&pasta)?;
    let v = versao.unwrap_or_else(|| t.estado.atual.clone());
    t.versao(&v)?;
    Ok((t, v))
}

/// O trabalho para mexer, já na versão pedida.
pub fn abrir(alvo: &str) -> Result<Trabalho, String> {
    let (pasta, versao) = separar(alvo);
    let mut t = Trabalho::abrir(&pasta)?;
    if let Some(v) = versao {
        t.ir(&v)?;
    }
    Ok(t)
}

pub fn uso<T>(texto: &str) -> Result<T, String> {
    Err(format!("uso: mixer {texto}"))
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
    if m.vertices > 0 {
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

fn avisar(t: &Trabalho) {
    for a in &t.avisos {
        eprintln!("aviso: {a}");
    }
}

pub fn novo(args: &[&str], cima: Option<Cima>) -> Result<String, String> {
    let o = Opcoes::ler(args, &["nome", "altura", "estilo", "perfil"], &[])?;
    let (&[entrada], Some(nome)) = (&o.livres[..], o.valor("nome")) else {
        return uso("novo ENTRADA --nome NOME [--altura MM] [--perfil P] [--estilo E]");
    };
    let altura: Option<f64> = o.numero("altura")?;
    if altura.is_some_and(|a| !(1.0..=1000.0).contains(&a)) {
        return Err("--altura vai de 1 a 1000 mm".into());
    }
    let (pasta, versao) = separar(nome);
    let curto = pasta.file_name().unwrap_or_default().to_string_lossy();
    if versao.is_some() || curto.is_empty() {
        return Err(format!("{nome} não serve de nome"));
    }
    let lida = arquivos::ler(Path::new(entrada), cima)?;
    let ficha = Ficha {
        nome: curto.into(),
        entrada: entrada.into(),
        perfil: o.valor("perfil").unwrap_or("fdm").into(),
        estilo: o.valor("estilo").unwrap_or_default().into(),
        criterio: Default::default(),
        criado_em: String::new(),
    };
    let t = Trabalho::criar(&pasta, ficha, &lida.cena)?;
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

fn alturas(cena: &Cena) -> (f64, f64) {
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
pub fn veredito(r: &Resultado, texto: String) -> Result<String, String> {
    if r.motivos.is_empty() {
        Ok(texto)
    } else {
        Err(texto)
    }
}

pub fn corrigir(args: &[&str]) -> Result<String, String> {
    const USO: &str = "corrigir NOME[/vNN] PLANO.json | --op JSON [--area \"camisa - gola\"] [--espera \"um pedaço, até 15 mm\"] [--rotulo R] [--detalhe]\n     \
         mixer corrigir NOME --mao ARQUIVO --zona JSON --motivo TEXTO   (mudança feita fora)";
    let o = Opcoes::ler(
        args,
        &[
            "op", "rotulo", "mao", "zona", "regiao", "area", "espera", "motivo",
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
            _ => return Err(format!("o plano já diz a {campo}: tire --{campo}")),
        };
    }
    let plano = Plano::ler(&valor)?;
    let t = abrir(alvo)?;
    avisar(&t);
    let (r, texto) = executar(Sessao::abrir(t)?, &plano, o.valor("rotulo"))?;
    let texto = if o.tem("detalhe") {
        format!("{texto}\n{}", detalhe(&r))
    } else {
        texto
    };
    veredito(&r, texto)
}

/// O arquivo editado em outro programa entra como versão, e a área fica travada.
fn da_mao(alvo: &str, arquivo: &str, o: &Opcoes) -> Result<String, String> {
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

pub fn proteger(
    t: &mut Trabalho,
    nome: &str,
    area: Regiao,
    por: Origem,
    motivo: &str,
) -> Result<(), String> {
    let versao = t.estado.atual.clone();
    t.travar(
        nome,
        Trava {
            area,
            por,
            motivo: motivo.into(),
            versao,
            em: agora(),
        },
    )
}

pub fn travar(args: &[&str]) -> Result<String, String> {
    let o = Opcoes::ler(args, &["zona", "regiao", "area"], &["mao"])?;
    let &[alvo, nome, motivo] = &o.livres[..] else {
        return uso(
            "travar NOME AREA \"motivo\" --zona JSON | --regiao R | --area \"PEDIDO\" [--mao]",
        );
    };
    let mut t = abrir(alvo)?;
    let zona = zona(&o)?.ok_or("diga a área com --zona, --regiao ou --area")?;
    let (guia, cena) = (t.guia()?, t.cena(&t.estado.atual)?);
    let area = guia.trocar(&zona, &cena)?.area(&guia.regioes)?;
    let area = area.ok_or("para travar uma peça inteira, use a caixa dela")?;
    let por = if o.tem("mao") {
        Origem::Mao
    } else {
        Origem::Aprovada
    };
    proteger(&mut t, nome, area, por, motivo)?;
    Ok(format!(
        "área {nome} travada: só muda depois de aceitar-zona"
    ))
}

pub fn aceitar_zona(args: &[&str]) -> Result<String, String> {
    let &[alvo, nome, motivo] = args else {
        return uso("aceitar-zona NOME AREA \"motivo\"");
    };
    abrir(alvo)?.aceitar_zona(nome, motivo)?;
    Ok(format!(
        "área {nome} liberada; trave de novo quando terminar"
    ))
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
    let mut t = Trabalho::abrir(&pasta)?;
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

pub fn medida(args: &[&str]) -> Result<String, String> {
    const USO: &str = "medida NOME                          lista\n     \
         mixer medida NOME MEDIDA VALOR --fonte medida|foto|pesquisa|estimada [--encaixe] [--confirmada] [--nota T]\n     \
         mixer medida NOME MEDIDA confirmar\n     \
         mixer medida NOME MEDIDA calcular altura|largura|profundidade [--encaixe]";
    let o = Opcoes::ler(args, &["fonte", "nota"], &["encaixe", "confirmada"])?;
    let linha = |n: &str, m: &Medida| {
        format!(
            "{n}: {} mm, {}, {}{}",
            m.valor_mm,
            m.fonte.em_texto(),
            if m.confirmada {
                "confirmada"
            } else {
                "sem confirmar"
            },
            if m.encaixe { ", de encaixe" } else { "" }
        )
    };
    let nova = |valor_mm: f64, fonte: Fonte| Medida {
        valor_mm,
        fonte,
        confirmada: o.tem("confirmada"),
        encaixe: o.tem("encaixe"),
        nota: o.valor("nota").unwrap_or_default().into(),
        em: agora(),
    };
    let (nome, m, t) = match o.livres[..] {
        [alvo] => {
            let l = olhar(alvo)?.0.medidas()?;
            let l: Vec<String> = l.iter().map(|(n, m)| linha(n, m)).collect();
            return Ok(if l.is_empty() {
                "nenhuma medida anotada".into()
            } else {
                l.join("\n")
            });
        }
        [alvo, nome, "confirmar"] => {
            let t = abrir(alvo)?;
            let m = t.medidas()?.remove(nome);
            let m = m.ok_or(format!("não há a medida {nome}"))?;
            (
                nome,
                Medida {
                    confirmada: true,
                    em: agora(),
                    ..m
                },
                t,
            )
        }
        [alvo, nome, "calcular", eixo] => {
            let i = ["largura", "profundidade", "altura"]
                .iter()
                .position(|e| *e == eixo);
            let i = i.ok_or("calculo altura, largura ou profundidade")?;
            let t = abrir(alvo)?;
            let cena = t.cena(&t.estado.atual)?.no_lugar();
            let (mut a, mut b) = (f64::INFINITY, f64::NEG_INFINITY);
            for m in cena.malhas().map(motor::Malha::medir) {
                (a, b) = (a.min(m.minimo[i]), b.max(m.maximo[i]));
            }
            (
                nome,
                nova(((b - a) * 1000.0).round() / 1000.0, Fonte::Calculada),
                t,
            )
        }
        [alvo, nome, valor] => {
            let valor = valor.replace(',', ".").parse().ok();
            let valor = valor.filter(|v: &f64| *v > 0.0 && v.is_finite());
            let valor = valor.ok_or("a medida precisa ser um número maior que zero, em mm")?;
            let fonte = o.valor("fonte").ok_or("diga de onde veio, com --fonte")?;
            let fonte = Fonte::ler(fonte)?;
            if fonte == Fonte::Calculada {
                return Err("calculada é só a que o motor mede: use `calcular`".into());
            }
            (nome, nova(valor, fonte), abrir(alvo)?)
        }
        _ => return uso(USO),
    };
    let s = linha(nome, &m);
    t.anotar_medida(nome, m)?;
    Ok(s)
}

pub fn exportar(args: &[&str]) -> Result<String, String> {
    let o = Opcoes::ler(args, &["formatos", "forcar"], &[])?;
    let &[alvo] = &o.livres[..] else {
        return uso("exportar NOME[/vNN] [--formatos stl,3mf,glb] [--forcar \"motivo\"]");
    };
    let (pasta, _) = separar(alvo);
    let (t, versao) = olhar(alvo)?;
    let formatos: Vec<&str> = o.valor("formatos").unwrap_or("stl").split(',').collect();
    // Antes da análise, que demora: sem a medida confirmada não há o que fazer.
    let impede = if sem_confirmar(&t.medidas()?).is_empty() {
        let a = t.arquivo(&versao)?;
        analise_de(&a.to_string_lossy(), &t.ficha.perfil)?
            .relatorio
            .impede
    } else {
        vec![]
    };
    let mut t = Trabalho::abrir(&pasta)?;
    let feitos = entregar::exportar(&mut t, &versao, &formatos, &impede, o.valor("forcar"))?;
    let l: Vec<String> = feitos.iter().map(|a| a.display().to_string()).collect();
    let mut s = format!("{versao} exportada e conferida: {}", l.join(", "));
    if !impede.is_empty() {
        let _ = write!(
            s,
            "\nforçada, apesar de: {}",
            curto(&impede.join("; "), 300)
        );
    }
    Ok(s)
}

/// Troca um valor do plano pelo caminho `escalar.fator` ou `escalar.regiao.raio`.
fn trocar(plano: &Value, caminho: &str, novo: &str) -> Result<Value, String> {
    let erro = || format!("--variar: não achei {caminho} no plano");
    let mut p = match plano {
        Value::Object(o) if o.contains_key("op") => json!({ "operacoes": [plano] }),
        _ => plano.clone(),
    };
    let (op, resto) = caminho.split_once('.').ok_or_else(erro)?;
    let l = p.get_mut("operacoes").and_then(Value::as_array_mut);
    let mut no = l.and_then(|l| l.iter_mut().find(|o| o["op"] == op));
    for k in resto.split('.') {
        no = no.and_then(|n| n.get_mut(k));
    }
    let valor = serde_json::from_str(novo).unwrap_or_else(|_| json!(novo));
    *no.ok_or_else(erro)? = valor;
    Ok(p)
}

pub fn ensaiar(args: &[&str]) -> Result<String, String> {
    const CABEM: usize = 6;
    let o = Opcoes::ler(args, &["variar", "mais", "imagem"], &[])?;
    let &[alvo, plano] = &o.livres[..] else {
        return uso(
            "ensaiar NOME PLANO.json [--variar op.campo=v1,v2]... [--mais P2.json,P3.json] [--imagem ARQ.png]",
        );
    };
    let mut opcoes = vec![(String::new(), json_de(plano)?)];
    for v in o.valores("variar") {
        let (caminho, valores) = v.split_once('=').ok_or("--variar é op.campo=v1,v2")?;
        let mut l = Vec::new();
        for (nome, p) in &opcoes {
            for x in valores.split(',') {
                let nome = format!("{nome} {caminho}={x}");
                l.push((nome.trim().to_owned(), trocar(p, caminho, x)?));
            }
        }
        opcoes = l;
    }
    for a in o.valores("mais").iter().flat_map(|m| m.split(',')) {
        opcoes.push((a.into(), json_de(a)?));
    }
    if opcoes.len() > CABEM {
        return Err(format!(
            "são {} opções; cabem {CABEM} por vez",
            opcoes.len()
        ));
    }
    let planos = opcoes
        .iter()
        .map(|o| Plano::ler(&o.1))
        .collect::<Result<Vec<_>, _>>()?;
    let mut s = Sessao::abrir(abrir(alvo)?)?;
    let feitos = s.ensaiar(&planos)?;
    let raiz = s.trabalho.pasta.join("ensaios");
    let numero = fs::read_dir(&raiz).map_or(0, Iterator::count) + 1;
    let pasta = raiz.join(format!("{numero:03}"));
    fs::create_dir_all(&pasta).map_err(|e| format!("{}: {e}", pasta.display()))?;
    let mut l = Vec::new();
    let mut cenas = vec![("antes".to_owned(), s.cena().clone())];
    for (i, ((nome, plano), r)) in opcoes.iter().zip(feitos).enumerate() {
        let letra = char::from(b'A' + i as u8);
        gravar_json(&pasta.join(format!("{letra}.json")), plano)?;
        let fim = match r {
            Err(e) => format!("não começou: {}", curto(&e, 160)),
            Ok(r) if !r.motivos.is_empty() => {
                format!("recusada: {}", curto(&r.motivos.join("; "), 200))
            }
            Ok(r) => {
                let t = r.medidas.last().map(|m| mudou(&m.1)).unwrap_or_default();
                cenas.extend(r.cena.map(|c| (letra.to_string(), c)));
                format!("aceita: {t}")
            }
        };
        l.push(format!("{letra} {nome}: {fim}"));
    }
    if let Some(destino) = o.valor("imagem") {
        ver::lado_a_lado(cenas, Path::new(destino))?;
        l.push(format!("imagem {destino}"));
    }
    let atual = &s.trabalho.estado.atual;
    l.push(format!(
        "nenhuma versão criada, segue a {atual}. Para usar: corrigir NOME {}/A.json",
        pasta.display()
    ));
    Ok(l.join("\n"))
}

const AJUDA_DA_SESSAO: &str = "\
corrigir PLANO.json|JSON   aplica e confere     desfazer · refazer
gravar [rótulo]            cria a versão        onde · info · sair";

/// A figura fica na memória e os comandos vêm um por linha.
pub fn sessao(args: &[&str], entrada: impl BufRead, mut saida: impl Write) -> Result<(), String> {
    let &[alvo] = args else {
        return uso("sessao NOME   (depois, um comando por linha; `ajuda` mostra quais)");
    };
    let t = abrir(alvo)?;
    let havia = t.estado.rascunho.is_some();
    avisar(&t);
    let mut s = Sessao::continuar(t)?;
    let mut diz = |t: String| {
        let r = writeln!(saida, "{t}").and_then(|()| saida.flush());
        r.map_err(|e| e.to_string())
    };
    let recuperei = if havia { "recuperei o rascunho: " } else { "" };
    diz(format!("{recuperei}{}", s.lugar()))?;
    for linha in entrada.lines() {
        let linha = linha.map_err(|e| e.to_string())?;
        let (comando, resto) = linha.trim().split_once(' ').unwrap_or((linha.trim(), ""));
        let resto = resto.trim();
        let r = match comando {
            "" => continue,
            "sair" => break,
            "ajuda" => Ok(AJUDA_DA_SESSAO.into()),
            "onde" => Ok(s.lugar()),
            "info" => Ok(info(s.cena())),
            "corrigir" => json_de(resto)
                .and_then(|v| Plano::ler(&v))
                .and_then(|p| s.corrigir(&p))
                .map(|r| {
                    let t = resposta(&r, &s.lugar());
                    if r.motivos.is_empty() {
                        format!("{t}\n{}", s.lugar())
                    } else {
                        t
                    }
                }),
            "desfazer" => s.desfazer(),
            "refazer" => s.refazer(),
            "gravar" => s.gravar(Some(resto).filter(|r| !r.is_empty())),
            _ => Err(format!("não conheço {comando}\n{AJUDA_DA_SESSAO}")),
        };
        diz(r.unwrap_or_else(|e| format!("erro: {e}")))?;
    }
    if !s.passos().is_empty() {
        diz(format!("fica o rascunho: {}", s.lugar()))?;
    }
    Ok(())
}

fn info(cena: &Cena) -> String {
    let f = Figura {
        arquivo: String::new(),
        cena: cena.clone().no_lugar(),
    };
    let (a, b) = alturas(&f.cena);
    let (n, t) = (f.cena.objetos.len(), f.cena.triangulos());
    format!("{n} peça(s), {t} triângulos, de Z = {a:.1} a {b:.1} mm")
}
