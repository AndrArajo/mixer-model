//! Comandos das peças que se encaixam: a folga entre elas, a montagem, os cortadores, o
//! cupom de teste, a zona livre, o logo, a primeira camada e o diagnóstico de impressão.

use crate::{
    config::{self, config_de, perfil_de},
    figura::{Figura, analise_autorizada, guia_de},
    opcoes::{Opcoes, numeros},
    plugin::autorizacao,
    saida::Falha,
    trabalho::{abrir, curto, json_de, olhar, uso, zona},
};
use glam::DVec3;
use motor::{
    Cena,
    arquivos::{self, npz},
    caminho::{desmontar, sair},
    contrato::Uso,
    cortador::cortadores,
    cupom::{self, De},
    encaixe::Mede,
    entre::{Entre, Espera, conferir, vizinhas},
    imprimir::{diagnosticar, plano},
    livre::Livre,
    logo::{Medidas, largura_que_serve, refazer},
    primeira::{Ponto, desenhar},
    tela::Tela,
    trabalho::gravar_json,
};
use serde_json::json;
use std::path::Path;

/// A resposta padrão cabe em 10 linhas.
const CABEM: usize = 7;

/// O arquivo de um trabalho, com ou sem versão, ou o próprio arquivo.
fn arquivo_de(alvo: &str) -> Result<String, String> {
    if Path::new(alvo).is_file() {
        return Ok(alvo.into());
    }
    let (t, v) = olhar(alvo)?;
    Ok(t.arquivo(&v)?.to_string_lossy().into_owned())
}

fn uso_de(arquivo: &str, perfil: Option<&str>) -> Result<Uso, String> {
    let c = config_de(arquivo)?;
    Uso::novo(&c, &perfil_de(arquivo, perfil, &c))
}

fn eixo(o: &Opcoes) -> Result<DVec3, String> {
    Ok(o.numeros::<3>("eixo")?.map_or(DVec3::Z, DVec3::from))
}

/// Mostra o que cabe na tela e quantas linhas ficaram de fora.
fn cortar(mut l: Vec<String>, cabem: usize) -> String {
    let mais = l.len().saturating_sub(cabem);
    if mais > 1 {
        l.truncate(cabem - 1);
        l.push(format!("e mais {}", mais + 1));
    }
    l.join("\n")
}

/// Junta as peças de vários arquivos numa cena só: cada um pode ter vindo de um desenho.
fn abrir_varios(arquivos: &[&str]) -> Result<(String, Cena), String> {
    let mut todas = Cena::default();
    let mut primeiro = None;
    for a in arquivos {
        let a = arquivo_de(a)?;
        let f = Figura::abrir(&a, None)?;
        let nome = Path::new(&a)
            .file_stem()
            .map_or("peça".into(), |n| n.to_string_lossy());
        let sozinha = f.cena.objetos.len() == 1 && arquivos.len() > 1;
        for mut o in f.cena.objetos {
            // Num STL a peça não tem nome próprio: vale o do arquivo.
            if sozinha {
                o.nome = nome.clone().into_owned();
            }
            o.malha.material = vec![];
            o.pai = None;
            todas.objetos.push(o);
        }
        primeiro.get_or_insert(a);
    }
    todas.verificar()?;
    Ok((primeiro.unwrap_or_default(), todas))
}

/// Os arquivos vêm antes; o que não é arquivo nem trabalho é nome de peça.
fn separar_pecas<'a>(livres: &[&'a str]) -> (Vec<&'a str>, Vec<&'a str>) {
    let e_arquivo = |a: &&str| Path::new(a).is_file() || arquivo_de(a).is_ok();
    let n = livres.iter().take_while(|a| e_arquivo(a)).count();
    (livres[..n].to_vec(), livres[n..].to_vec())
}

pub fn conferir_pecas(args: &[&str]) -> Result<String, Falha> {
    const USO: &str = "pecas-conferir ARQUIVO [ARQUIVO] [PEÇA PEÇA] [--tipo TIPO] \
                       [--eixo X,Y,Z] [--perfil P] [--json ARQ.json]";
    let o = Opcoes::ler(args, &["tipo", "eixo", "perfil", "json"], &[])?;
    let (arqs, pecas) = separar_pecas(&o.livres);
    if arqs.is_empty() || pecas.len() == 1 || pecas.len() > 2 {
        return uso(USO);
    }
    let (arquivo, cena) = abrir_varios(&arqs)?;
    let u = uso_de(&arquivo, o.valor("perfil"))?;
    let espera = Espera {
        tipo: o.valor("tipo").unwrap_or(&u.encaixes.padrao).into(),
        eixo: o.numeros::<3>("eixo")?.map(DVec3::from),
    };
    let aceita = u.encaixes.aceita(&espera.tipo, &u.perfil)?;
    let alcance = u.encaixes.alcance(&espera.tipo, &u.perfil)?;
    let guardar = |l: &[Entre]| match o.valor("json") {
        Some(a) => gravar_json(Path::new(a), &l),
        None => Ok(()),
    };
    // Os pares que ficaram sem medida também vão para o JSON, com o motivo.
    let sem_medida = |motivo: Option<&str>| -> Vec<Entre> {
        let nomes: Vec<&str> = cena.objetos.iter().map(|o| o.nome.as_str()).collect();
        let n = nomes.len();
        let mut l: Vec<[&str; 2]> = (0..n)
            .flat_map(|i| (i + 1..n).map(move |j| [i, j]))
            .map(|p| p.map(|i| nomes[i]))
            .collect();
        if l.is_empty() {
            l.extend(nomes.first().map(|a| [*a, ""]));
        }
        let um = |p: [&str; 2]| {
            let mut e = Entre::sem_medida(p.map(str::to_owned), &espera.tipo, aceita, "");
            e.motivos = motivo.iter().map(|m| (*m).to_owned()).collect();
            e
        };
        l.into_iter().map(um).collect()
    };
    let longe = || {
        const LONGE: &str = "não há duas peças perto uma da outra para conferir";
        guardar(&sem_medida(Some(LONGE)))?;
        Err(Falha::Nao(LONGE.into()))
    };
    // Num lugar que precisa ficar vago, longe é o certo.
    let vago = u.encaixes.tipo(&espera.tipo)?.mede == Mede::Volume;
    let pares: Vec<[usize; 2]> = if let [a, b] = pecas[..] {
        vec![[cena.peca(a)?, cena.peca(b)?]]
    } else if vago && cena.objetos.len() == 2 {
        vec![[0, 1]]
    } else {
        let malhas: Vec<_> = (0..cena.objetos.len())
            .map(|i| cena.malha_no_lugar(i))
            .collect();
        let perto = |i: usize, j: usize| vizinhas(&malhas[i], &malhas[j], alcance);
        // Pinos soltos estão no lugar de imprimir, e não no de montar.
        let vale = |i: usize| !cena.objetos[i].soltas;
        let n = malhas.len();
        let l = (0..n).flat_map(|i| (i + 1..n).map(move |j| [i, j]));
        l.filter(|&[i, j]| vale(i) && vale(j) && perto(i, j))
            .collect()
    };
    if pares.is_empty() && vago && cena.objetos.len() > 1 {
        guardar(&sem_medida(None))?;
        return Ok("nenhuma peça chega perto de outra: o lugar está vago".into());
    }
    if pares.is_empty() {
        return longe();
    }
    let feitos: Result<Vec<_>, String> = (pares.iter())
        .map(|&p| conferir(&cena, p, &espera, &u.encaixes, &u.perfil))
        .collect();
    let mut feitos = feitos?;
    let mut perto = vec![];
    if pecas.is_empty() && !vago {
        feitos.retain(|e| !e.longe());
        // Uma espada a 1 mm da perna não é um encaixe: só conta, sem recusar.
        (perto, feitos) = feitos.into_iter().partition(Entre::so_perto);
    }
    if feitos.is_empty() && perto.is_empty() {
        return longe();
    }
    // Se nenhum par é encaixe, o motivo está nos que ficam só perto.
    guardar(if feitos.is_empty() { &perto } else { &feitos })?;
    let certo = !feitos.is_empty() && feitos.iter().all(|e| e.motivos.is_empty());
    // As recusadas vêm primeiro: são elas que não podem sumir da tela.
    let mut l: Vec<_> = feitos.iter().collect();
    l.sort_by_key(|e| e.motivos.is_empty());
    let mut l: Vec<String> = l.iter().map(|e| e.em_texto()).collect();
    l.extend(perto.iter().map(|e| {
        let ([a, b], v) = (&e.pecas, e.vao_mm.unwrap_or_default());
        format!("{a} × {b}: só perto, a {v:.2} mm, sem se encostar; para conferir, diga as duas")
    }));
    let t = cortar(l, CABEM);
    if certo { Ok(t) } else { Err(Falha::Nao(t)) }
}

pub fn montagem(args: &[&str]) -> Result<String, Falha> {
    let o = Opcoes::ler(args, &["eixo", "caminho", "peca", "ordem", "perfil"], &[])?;
    let (arqs, resto) = separar_pecas(&o.livres);
    if arqs.is_empty()
        || !resto.is_empty()
        || o.valor("caminho").is_some() != o.valor("peca").is_some()
    {
        return uso("montagem ARQUIVO [ARQUIVO] [--ordem A,B,C] [--eixo X,Y,Z] \
             [--peca A --caminho \"X,Y,Z;X,Y,Z\"]");
    }
    let (arquivo, cena) = abrir_varios(&arqs)?;
    let c = uso_de(&arquivo, o.valor("perfil"))?.encaixes.conferir;
    let eixo = eixo(&o)?;
    let todas: Vec<usize> = (0..cena.objetos.len())
        .filter(|&i| !cena.objetos[i].soltas)
        .collect();
    if todas.len() < 2 {
        return Err(Falha::Erro("são precisas duas peças para montar".into()));
    }
    let (certas, presas) = if let (Some(p), Some(l)) = (o.valor("peca"), o.valor("caminho")) {
        let l: Result<Vec<DVec3>, String> = l
            .split(';')
            .map(|p| numeros::<3>(p).map(DVec3::from))
            .collect();
        let s = sair(&cena, cena.peca(p)?, &todas, eixo, Some(&l?), &c)?;
        if s.sai {
            (vec![s], vec![])
        } else {
            (vec![], vec![s])
        }
    } else if let Some(l) = o.valor("ordem") {
        let l: Result<Vec<usize>, String> = l.split(',').map(|p| cena.peca(p.trim())).collect();
        let l = motor::caminho::montar(&cena, &l?, eixo, &c)?;
        l.into_iter().partition(|s| s.sai)
    } else {
        desmontar(&cena, &todas, eixo, &c)?
    };
    let l: Vec<String> = presas.iter().chain(&certas).map(|s| s.em_texto()).collect();
    let t = cortar(l, CABEM);
    if presas.is_empty() {
        Ok(format!("dá para montar, nesta ordem:\n{t}"))
    } else {
        Err(Falha::Nao(t))
    }
}

pub fn campo(args: &[&str]) -> Result<String, String> {
    const USO: &str = "pecas-campo ARQUIVO SAIDA.npz --base \"ÁREA\" [--proximos \"ÁREA\"] \
                       [--peca P] [--folga MM] [--passo MM]";
    let o = Opcoes::ler(args, &["base", "proximos", "peca", "folga", "passo"], &[])?;
    let [alvo, saida] = o.livres[..] else {
        return uso(USO);
    };
    let arquivo = arquivo_de(alvo)?;
    let cena = Figura::abrir(&arquivo, o.valor("peca"))?.cena;
    if cena.objetos.len() != 1 {
        let nomes: Vec<&str> = cena.objetos.iter().map(|o| o.nome.as_str()).collect();
        return Err(format!("diga qual em --peca: {}", nomes.join(", ")));
    }
    let guia = guia_de(&arquivo)?;
    let faces = |nome: &str| -> Result<Option<Vec<bool>>, String> {
        let Some(pede) = o.valor(nome) else {
            return Ok(None);
        };
        let z = if pede.trim_start().starts_with('{') {
            motor::zona::Zona::ler(&json_de(pede)?)?
        } else {
            motor::zona::Zona::Area(pede.into())
        };
        guia.faces(&z, &cena)
            .map(|mut l| l.pop())
            .map_err(|e| format!("--{nome}: {e}"))
    };
    let (folga, passo) = (
        o.numero("folga")?.unwrap_or(0.0),
        o.numero("passo")?.unwrap_or(0.5),
    );
    if !(0.0..=1.5).contains(&folga) || !(0.05..=5.0).contains(&passo) {
        return Err("--folga vai de 0 a 1,5 mm e --passo de 0,05 a 5".into());
    }
    let (base, proximos) = (faces("base")?, faces("proximos")?);
    let malha = &cena.objetos[0].malha;
    let c = cortadores(malha, base.as_deref(), proximos.as_deref(), folga, passo)?;
    c.gravar(Path::new(saida))?;
    let nomes: Vec<String> = (c.sem.iter())
        .map(|(n, m)| format!("{n} ({} triângulos)", m.triangulos.len()))
        .collect();
    Ok(format!(
        "{saida}: {}\nuse com separar_pecas e folga_mm {folga}",
        nomes.join(", ")
    ))
}

const USO_CUPOM: &str = "cupom SAIDA.3mf [--folgas 0.2,0.3,0.4] [--em-pe] [--perfil P]
     [--de ARQUIVO --peca P --centro X,Y,Z --eixo X,Y,Z --lado MM]
   ou, só um pedaço das peças entre duas alturas:  cupom SAIDA --de ARQUIVO --z Z0,Z1
   ou, depois de imprimir:  cupom serviu TIPO FOLGA [--perfil P]
                            cupom aguenta DIAMETRO";

pub fn cupom(args: &[&str]) -> Result<String, String> {
    let com = [
        "folgas", "perfil", "de", "peca", "centro", "eixo", "lado", "z",
    ];
    let o = Opcoes::ler(args, &com, &["em-pe"])?;
    let numero = |t: &str| {
        let n = t.replace(',', ".").parse::<f64>();
        n.map_err(|_| format!("{t} não é um número"))
    };
    match o.livres[..] {
        ["serviu", tipo, folga] => serviu(tipo, numero(folga)?, o.valor("perfil")),
        ["aguenta", d] => {
            let v = json!({"formato": 1, "pino": {"em_pe_diametro_min_mm": numero(d)?}});
            let onde = config::guardar("encaixes", &v)?;
            Ok(format!(
                "pino de {d} mm ou mais nasce em pé na peça; anotado em {onde}"
            ))
        }
        [saida] if saida.contains('.') && o.valor("z").is_some() => fatia_de(&o, saida),
        [saida] if saida.contains('.') => novo_cupom(&o, saida),
        _ => uso(USO_CUPOM),
    }
}

/// A folga que serviu no papel de quem imprimiu passa a valer para aquele perfil.
fn serviu(tipo: &str, folga: f64, perfil: Option<&str>) -> Result<String, String> {
    let c = config::ativa()?;
    c.encaixes()?.tipo(tipo)?;
    let perfil = perfil.map_or_else(|| c.perfil_padrao(), str::to_owned);
    c.perfil(&perfil)?;
    let v = json!({"formato": 1, "perfis": {&perfil: {"folgas": {tipo: folga}}}});
    let onde = config::guardar("perfis", &v)?;
    Ok(format!(
        "encaixe {tipo} com o perfil {perfil} passa a ter folga de {folga} mm por lado; \
         anotado em {onde}"
    ))
}

/// O pedaço das peças entre duas alturas, para provar no objeto real antes da peça inteira.
fn fatia_de(o: &Opcoes, saida: &str) -> Result<String, String> {
    let [z0, z1] = o
        .numeros::<2>("z")?
        .ok_or("--z são duas alturas, como 3,12")?;
    let de = o.valor("de").ok_or("falta --de ARQUIVO")?;
    let mut c = Figura::abrir(&arquivo_de(de)?, None)?.cena;
    if let Some(p) = o.valor("peca") {
        c.objetos = vec![c.objetos.swap_remove(c.peca(p)?)];
    }
    const LONGE: f64 = 1e4;
    let em = |x: f64, z: f64| DVec3::new(x, x, z);
    let f = cupom::fatia(&c, em(-LONGE, z0.min(z1)), em(LONGE, z0.max(z1)))?;
    arquivos::gravar(&f, Path::new(saida))?;
    let v: f64 = f.malhas().map(|m| m.medir().volume).sum();
    Ok(format!(
        "{saida}: de {:.1} a {:.1} mm, {} peça(s), {v:.1} mm³",
        z0.min(z1),
        z0.max(z1),
        f.objetos.len()
    ))
}

fn novo_cupom(o: &Opcoes, saida: &str) -> Result<String, String> {
    let folgas = match o.valor("folgas") {
        Some(l) => {
            let l: Result<Vec<f64>, _> = l.split(',').map(|n| n.trim().parse()).collect();
            Some(l.map_err(|_| "--folgas é uma lista como 0.2,0.3,0.4")?)
        }
        None => None,
    };
    let da_peca = o.valor("de").map(arquivo_de).transpose()?;
    let u = uso_de(da_peca.as_deref().unwrap_or_default(), o.valor("perfil"))?;
    let figura = da_peca.map(|a| Figura::abrir(&a, None)).transpose()?;
    let (feito, legenda) = if o.tem("em-pe") {
        (cupom::em_pe(&u)?, "Ø")
    } else {
        let de = match &figura {
            None => De::Pino,
            Some(f) => {
                let falta = |n: &str| format!("falta --{n}\nuso: mixer {USO_CUPOM}");
                let centro = o.numeros::<3>("centro")?.ok_or_else(|| falta("centro"))?;
                De::Peca {
                    peca: f.cena.peca(o.valor("peca").ok_or_else(|| falta("peca"))?)?,
                    cena: &f.cena,
                    centro: DVec3::from(centro),
                    eixo: eixo(o)?,
                    lado_mm: o.numero("lado")?.ok_or_else(|| falta("lado"))?,
                }
            }
        };
        (cupom::montar(&de, folgas.as_deref(), &u)?, "folga ")
    };
    arquivos::gravar(&feito.cena, Path::new(saida))?;
    let l = feito.folgas.iter().zip(1..);
    let l: Vec<String> = l.map(|(f, n)| format!("{n} = {legenda}{f} mm")).collect();
    let depois = if o.tem("em-pe") {
        "o mais fino que não quebrar na mão: mixer cupom aguenta DIAMETRO"
    } else {
        &format!(
            "a que servir: mixer cupom serviu {} FOLGA",
            u.encaixes.pino.tipo
        )
    };
    Ok(format!(
        "{saida}: {}\ndepois de imprimir, {depois}",
        l.join(" · ")
    ))
}

pub fn livre(args: &[&str]) -> Result<String, String> {
    let com = ["zona", "regiao", "area", "distancia", "pecas", "motivo"];
    let o = Opcoes::ler(args, &com, &["tirar"])?;
    match o.livres[..] {
        [nome] => {
            let l = olhar(nome)?.0.livres()?;
            if l.is_empty() {
                return Ok("nenhuma zona livre".into());
            }
            let diz = |(n, l): (&String, &Livre)| {
                let de = curto(&l.de.em_json().to_string(), 90);
                format!("{n}: {} mm de {de} {}", l.distancia_mm, l.motivo)
            };
            Ok(cortar(l.iter().map(diz).collect(), CABEM))
        }
        [nome, qual] if o.tem("tirar") => {
            abrir(nome)?.deixar_livre(qual, None)?;
            Ok(format!("{qual} não é mais zona livre"))
        }
        [nome, qual] => {
            let t = abrir(nome)?;
            let l = Livre {
                de: zona(&o)?.ok_or("diga o lugar com --zona, --regiao ou --area")?,
                distancia_mm: o.numero("distancia")?.unwrap_or(0.0),
                pecas: o.valor("pecas").map_or(vec![], |p| {
                    p.split(',').map(|p| p.trim().to_owned()).collect()
                }),
                motivo: o.valor("motivo").unwrap_or_default().into(),
            };
            // Área que não existe se descobre agora, e não na primeira operação.
            if !matches!(l.de, motor::zona::Zona::Forma(_)) {
                let cena = t.cena(&t.estado.atual)?.toda_no_lugar();
                t.guia()?.seguir(&l.de, &[], &cena)?;
            }
            t.deixar_livre(qual, Some(l))?;
            Ok(format!("{qual} é zona livre: nenhuma operação entra nela"))
        }
        _ => uso(
            "livre NOME [ZONA --zona JSON | --regiao R | --area \"PEDIDO\" [--distancia MM] \
             [--pecas A,B] [--motivo T]]   ou   livre NOME ZONA --tirar",
        ),
    }
}

pub fn imprimir(args: &[&str]) -> Result<String, String> {
    let o = Opcoes::ler(args, &["perfil", "plano", "autorizar"], &["tudo"])?;
    let [alvo] = o.livres[..] else {
        return uso("imprimir NOME[/vNN] | ARQUIVO [--perfil P] [--plano ARQ.json] [--tudo]");
    };
    let arquivo = arquivo_de(alvo)?;
    let config = config_de(&arquivo)?;
    let nome = perfil_de(&arquivo, o.valor("perfil"), &config);
    let autorizado = autorizacao(o.valor("autorizar"))?;
    let r = analise_autorizada(&arquivo, &nome, &config, autorizado)?.relatorio;
    let perfil = config.perfil(&nome)?;
    let l = diagnosticar(&r, &perfil, if o.tem("tudo") { usize::MAX } else { 3 });
    let impede = l.iter().filter(|a| a.impede).count();
    let mut t = vec![if l.is_empty() {
        format!("pronta para imprimir com o perfil {nome}")
    } else {
        format!(
            "{impede} problema(s) impedem a impressão e {} avisam (perfil {nome})",
            l.len() - impede
        )
    }];
    let linhas: Vec<String> = l.iter().map(|a| curto(&a.em_texto(), 200)).collect();
    if !linhas.is_empty() {
        let cabem = if o.tem("tudo") { usize::MAX } else { CABEM - 1 };
        t.push(cortar(linhas, cabem));
    }
    if let Some(f) = r.pecas.iter().find_map(|p| p.fora_da_camada.first()) {
        t.push(format!("sugestão: {}", f.em_texto()));
    }
    match (plano(&l), o.valor("plano")) {
        (Some(p), Some(a)) => {
            gravar_json(Path::new(a), &p)?;
            t.push(format!("plano em {a}: mixer corrigir NOME {a}"));
        }
        (Some(_), None) => t.push("--plano ARQ.json grava o conserto pronto".into()),
        (None, Some(_)) => t.push("não há o que o motor conserte sozinho: nenhum plano".into()),
        (None, None) => {}
    }
    Ok(t.join("\n"))
}

pub fn logo(args: &[&str]) -> Result<String, Falha> {
    let o = Opcoes::ler(args, &["largura", "perfil", "saida"], &["inverter"])?;
    let [imagem] = o.livres[..] else {
        return uso(
            "logo IMAGEM.png --largura MM [--inverter] [--perfil P] [--saida ARQ.png|ARQ.npz]",
        );
    };
    let u = uso_de("", o.valor("perfil"))?;
    let largura: f64 = o.numero("largura")?.ok_or("diga --largura, em mm")?;
    if !(2.0..=1000.0).contains(&largura) {
        return Err(Falha::Erro("--largura vai de 2 a 1000 mm".into()));
    }
    let m = Medidas::do_perfil(&u.perfil, largura, o.tem("inverter"));
    let l = refazer(Path::new(imagem), &m)?;
    let ruim = l.problemas(&m);
    let mut t = vec![format!(
        "{} pedaço(s), traço de {:.2} mm, {:.0}% dos vãos menores que {:.2} mm",
        l.pedacos[1], m.traco_mm, l.vao_ruim_pct, m.vao_mm
    )];
    if let Some(a) = o.valor("saida") {
        let a = Path::new(a);
        if a.extension().is_some_and(|e| e == "npz") {
            let s = l.solido(0.0, u.perfil.logo.profundidade_mm)?;
            npz::gravar(a, &npz::da_malha(&s, "V", "F"))?;
        } else {
            let (w, h) = (l.tinta.largura, l.tinta.altura);
            let mut i = Tela::nova(w, h, [255; 3]);
            for (k, _) in l.tinta.cheio.iter().enumerate().filter(|x| *x.1) {
                i.por((k % w) as i64, (h - 1 - k / w) as i64, [30; 3]);
            }
            i.gravar(a)?;
        }
        t.push(a.display().to_string());
    }
    if ruim.is_empty() {
        t.push("serve: grave com a operação gravar_logo".into());
        return Ok(t.join("\n"));
    }
    t.extend(ruim);
    if let Some(w) = largura_que_serve(Path::new(imagem), &m, largura * 3.0) {
        t.push(format!("com {w:.0} mm de largura ele sai"));
    }
    Err(Falha::Nao(t.join("\n")))
}

pub fn primeira(args: &[&str]) -> Result<String, Falha> {
    let o = Opcoes::ler(args, &["perfil", "peca", "json"], &[])?;
    let [alvo, saida] = o.livres[..] else {
        return uso("primeira ARQUIVO SAIDA.png [--peca P] [--perfil P] [--json ARQ.json]");
    };
    let arquivo = arquivo_de(alvo)?;
    let u = uso_de(&arquivo, o.valor("perfil"))?;
    let cena = Figura::abrir(&arquivo, o.valor("peca"))?.cena;
    let (mut l, mut telas) = (Vec::new(), Vec::new());
    for ob in &cena.objetos {
        let m = motor::camada::deitar(&ob.malha, ob.mesa.as_ref());
        let p = motor::primeira::Primeira::medir(&m, &u.perfil);
        l.push(format!(
            "{}: {:.0} mm² na mesa, {:.0} mm² de rebaixo, {:.0}% aberto",
            ob.nome, p.cheia_mm2, p.rebaixo_mm2, p.aberto_pct
        ));
        let Some(d) = desenhar(&m, &u.perfil) else {
            continue;
        };
        if let Some(a) = o.valor("json") {
            if cena.objetos.len() > 1 {
                let t = "diga qual peça vai para o --json, com --peca";
                return Err(Falha::Erro(t.into()));
            }
            let letra = |q: &Ponto| match q {
                Ponto::Fora => '.',
                Ponto::Cheio => '#',
                Ponto::Aberto => 'o',
                Ponto::Tapado => 'x',
                Ponto::Brim => 'b',
            };
            let filas = d.pontos.chunks(d.largura);
            let filas: Vec<String> = filas.map(|f| f.iter().map(letra).collect()).collect();
            let v = json!({"lado_mm": d.lado_mm, "aberto_pct": p.aberto_pct, "pontos": filas});
            gravar_json(Path::new(a), &v)?;
        }
        let mut t = Tela::nova(d.largura, d.altura, [255; 3]);
        for (k, q) in d.pontos.iter().enumerate() {
            let cor = match q {
                Ponto::Fora => continue,
                Ponto::Cheio => [70, 90, 120],
                Ponto::Aberto => [150, 215, 160],
                Ponto::Tapado => [215, 60, 50],
                Ponto::Brim => [240, 190, 90],
            };
            // Vista de cima; na imagem, Y cresce para baixo.
            t.por(
                (k % d.largura) as i64,
                (d.altura - 1 - k / d.largura) as i64,
                cor,
            );
        }
        telas.push(t);
    }
    if telas.is_empty() {
        return Err(Falha::Nao("nenhuma peça encosta na mesa".into()));
    }
    motor::tela::montar(&telas, telas.len().min(3))?.gravar(Path::new(saida))?;
    l.push(format!(
        "{saida}: azul é plástico, verde rebaixo aberto, vermelho o que o brim tapa e laranja \
         o brim"
    ));
    Ok(cortar(l, CABEM + 1))
}
