//! Comandos de área: as partes da figura, os nomes delas e o pedido por descrição.

use crate::{
    figura::{Figura, arquivo_de_regioes, pasta_da_analise},
    opcoes::{Opcoes, numeros},
    saida::Falha,
    trabalho::{curto, json_de, olhar, separar, uso},
    ver::cameras,
};
use motor::{
    amostras::Achadas,
    arquivos,
    busca::Busca,
    etiquetas::{Gesto, Olho, destacar, etiquetar},
    frase::Parada,
    mapa::Mapa,
    recibo::{Expectativa, Recibo},
    regiao::{Forma, Regiao, Regioes, gravar_regioes, ler_regioes},
    tela::{Tela, montar},
    terreno::{Area, Terreno},
    trabalho::gravar_json,
    zona::Zona,
};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
};

/// Uma figura aberta para se achar área nela.
pub struct Aberta {
    pub figura: Figura,
    pub regioes: Regioes,
    onde: PathBuf,
    mapa: Option<Mapa>,
}

/// O arquivo da figura e o `mapa.json` dela. As versões de um trabalho dividem o
/// mesmo mapa; arquivo solto tem o dele ao lado da análise.
fn arquivos_de(alvo: &str) -> Result<(String, PathBuf), String> {
    let (pasta, _) = separar(alvo);
    let arquivo = if pasta.join("trabalho.json").exists() {
        let (t, v) = olhar(alvo)?;
        t.arquivo(&v)?.to_string_lossy().into_owned()
    } else {
        alvo.to_owned()
    };
    let junto = Path::new(&arquivo).parent().unwrap_or(Path::new(""));
    let mapa = if junto.join("trabalho.json").exists() {
        junto.join("mapa.json")
    } else {
        pasta_da_analise(&arquivo).join("mapa.json")
    };
    Ok((arquivo, mapa))
}

impl Aberta {
    pub fn abrir(alvo: &str) -> Result<Self, String> {
        let (arquivo, onde) = arquivos_de(alvo)?;
        let lida = arquivos::ler(Path::new(&arquivo), None)?;
        for a in &lida.avisos {
            eprintln!("aviso: {a}");
        }
        Ok(Self {
            regioes: ler_regioes(&arquivo_de_regioes(&arquivo, None))?,
            mapa: Mapa::ler(&onde)?,
            figura: Figura {
                arquivo,
                cena: lida.cena.toda_no_lugar(),
            },
            onde,
        })
    }

    fn guardar(&self, m: &Mapa) -> Result<(), String> {
        if let Some(p) = self.onde.parent() {
            fs::create_dir_all(p).map_err(|e| format!("{}: {e}", p.display()))?;
        }
        gravar_json(&self.onde, m)
    }

    /// O mapa guardado, ou um novo se a figura ainda não tem.
    pub fn mapa(&self, t: &Terreno, refazer: bool) -> Result<(Mapa, Achadas), String> {
        let m = match &self.mapa {
            Some(m) if !refazer => m.clone(),
            _ => {
                let m = Mapa::novo(t)?;
                self.guardar(&m)?;
                m
            }
        };
        let a = m.achar(t);
        Ok((m, a))
    }
}

fn da_lista(m: &Mapa, c: u32) -> String {
    let p = &m.partes[&c];
    let l = [0, 1, 2].map(|i| p.maximo[i] - p.minimo[i]);
    let cor = p.cor.map_or(String::new(), |[r, g, b]| {
        format!(", cor #{r:02X}{g:02X}{b:02X}")
    });
    let [x, y, z] = p.centro;
    format!(
        "{c} {}: {:.0} mm², {:.1} × {:.1} × {:.1} mm em {x:.1},{y:.1},{z:.1}, parede {:.1} mm{cor}",
        m.nome_de(c).unwrap_or(&p.peca),
        p.area_mm2,
        l[0],
        l[1],
        l[2],
        p.parede_mm
    )
}

pub fn partes(args: &[&str]) -> Result<String, String> {
    const CABEM: usize = 6;
    let o = Opcoes::ler(args, &[], &["refazer", "confirmar", "todas"])?;
    let (alvo, qual) = match o.livres[..] {
        [a] => (a, None),
        [a, n] => (
            a,
            Some(
                n.parse::<u32>()
                    .map_err(|_| format!("{n} não é o número de uma parte"))?,
            ),
        ),
        _ => return uso("partes ALVO [NÚMERO] [--todas] [--refazer] [--confirmar]"),
    };
    let f = Aberta::abrir(alvo)?;
    if o.tem("refazer") && f.mapa.as_ref().is_some_and(|m| !m.nomes.is_empty()) {
        return Err(format!(
            "refazer apaga os nomes já dados: tire {} do lugar antes, se for isso mesmo",
            f.onde.display()
        ));
    }
    let t = Terreno::novo(&f.figura.cena);
    let (mut m, mut a) = f.mapa(&t, o.tem("refazer"))?;
    if o.tem("confirmar") {
        m.confirmar(&t, &mut a)?;
        f.guardar(&m)?;
    }
    if let Some(c) = qual {
        let c = m.existe(c)?;
        let mut v: Vec<(u32, f64)> = m.partes[&c].vizinhas.iter().map(|v| (*v.0, *v.1)).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        let v: Vec<String> = v
            .iter()
            .map(|(c, mm)| format!("{} {mm:.0} mm", m.chamar(*c)))
            .collect();
        let v = if v.is_empty() {
            "nenhuma".into()
        } else {
            curto(&v.join(", "), 400)
        };
        return Ok(format!("{}\nvizinhas: {v}", da_lista(&m, c)));
    }
    let com_nome: BTreeSet<u32> = m
        .nomes
        .values()
        .flat_map(|n| n.partes.iter().copied())
        .collect();
    let mut l = vec![format!(
        "{} partes, {} com nome, em {}",
        m.partes.len(),
        com_nome.len(),
        f.onde.display()
    )];
    if !m.nomes.is_empty() {
        let nomes: Vec<&str> = m.nomes.keys().map(String::as_str).collect();
        l.push(format!("nomes: {}", curto(&nomes.join(", "), 700)));
    }
    let mut sem: Vec<u32> = m
        .partes
        .keys()
        .copied()
        .filter(|c| !com_nome.contains(c))
        .collect();
    sem.sort_by(|a, b| m.partes[b].area_mm2.total_cmp(&m.partes[a].area_mm2));
    let cabem = if o.tem("todas") { sem.len() } else { CABEM };
    l.extend(sem.iter().take(cabem).map(|&c| da_lista(&m, c)));
    if sem.len() > cabem {
        l.push(format!("e mais {} sem nome (--todas)", sem.len() - cabem));
    }
    Ok(l.join("\n"))
}

/// `{"nome": "pedido"}`, ou `[["nome", "pedido"]]` quando a ordem importa: um nome
/// pode usar os que vêm antes dele.
fn pares_da_lista(v: &Value) -> Result<Vec<(String, String)>, String> {
    let texto = |v: &Value| v.as_str().map(str::to_owned);
    let l: Option<Vec<_>> = match v {
        Value::Object(o) => o
            .iter()
            .map(|(n, p)| Some((n.clone(), texto(p)?)))
            .collect(),
        Value::Array(l) => l
            .iter()
            .map(|p| Some((texto(p.get(0)?)?, texto(p.get(1)?)?)))
            .collect(),
        _ => None,
    };
    l.ok_or_else(|| "a lista é {\"nome\": \"pedido\"} ou [[\"nome\", \"pedido\"]]".into())
}

pub fn nomear(args: &[&str]) -> Result<String, String> {
    let o = Opcoes::ler(args, &["por", "lista"], &["trocar", "esquecer"])?;
    let (alvo, pares): (&str, Vec<(String, String)>) = match (&o.livres[..], o.valor("lista")) {
        (&[alvo, nome], None) if o.tem("esquecer") => {
            let f = Aberta::abrir(alvo)?;
            let mut m = f.mapa.clone().ok_or("esta figura ainda não tem nomes")?;
            m.esquecer(nome)?;
            f.guardar(&m)?;
            return Ok(format!("{nome} esquecido; as partes continuam"));
        }
        (&[alvo, nome, pedido], None) => (alvo, vec![(nome.into(), pedido.into())]),
        (&[alvo], Some(lista)) => (alvo, pares_da_lista(&json_de(lista)?)?),
        _ => {
            return uso(
                "nomear ALVO \"cabeça > cabelo\" \"PEDIDO\" [--trocar] [--por QUEM]\n     \
                 mixer nomear ALVO NOME --esquecer\n     \
                 mixer nomear ALVO --lista ARQ.json   (vários de uma vez: {\"nome\": \"pedido\"})",
            );
        }
    };
    let f = Aberta::abrir(alvo)?;
    let t = Terreno::novo(&f.figura.cena);
    let (mut m, mut a) = f.mapa(&t, false)?;
    let mut l = Vec::new();
    for (nome, pedido) in pares {
        let erro = |e: String| format!("{nome}: {e}");
        let area = {
            let b = Busca {
                t: &t,
                mapa: Some((&m, &a)),
                regioes: &f.regioes,
            };
            b.pedir(&pedido).map_err(|e| erro(e.into()))?.0
        };
        let por = o.valor("por").unwrap_or("pessoa");
        m.nomear(&t, &mut a, &nome, &area, por, o.tem("trocar"))
            .map_err(erro)?;
        l.push(nome);
    }
    f.guardar(&m)?;
    Ok(format!(
        "{} com nome, em todas as versões",
        curto(&l.join(", "), 400)
    ))
}

pub fn juntar(args: &[&str]) -> Result<String, String> {
    let [alvo, quais @ ..] = args else {
        return uso("juntar ALVO PARTE PARTE...");
    };
    let numero = |n: &&str| {
        n.parse::<u32>()
            .map_err(|_| format!("{n} não é o número de uma parte"))
    };
    let quais: BTreeSet<u32> = quais.iter().map(numero).collect::<Result<_, _>>()?;
    let f = Aberta::abrir(alvo)?;
    let t = Terreno::novo(&f.figura.cena);
    let (mut m, mut a) = f.mapa(&t, false)?;
    let nova = m.juntar(&t, &mut a, &quais)?;
    f.guardar(&m)?;
    Ok(format!("viraram a parte {}", da_lista(&m, nova)))
}

pub fn dividir(args: &[&str]) -> Result<String, String> {
    let (alvo, parte, pedido) = match *args {
        [a, p] => (a, p, None),
        [a, p, q] => (a, p, Some(q)),
        _ => {
            return uso(
                "dividir ALVO PARTE [\"PEDIDO\"]   (número ou nome da parte; sem \
                pedido, procura a borda natural)\n     \
                só muda o mapa de áreas. Para cortar a figura em dois, use a operação \
                dividir: mixer ref dividir",
            );
        }
    };
    let f = Aberta::abrir(alvo)?;
    let t = Terreno::novo(&f.figura.cena);
    let (mut m, mut a) = f.mapa(&t, false)?;
    let (parte, area) = {
        let b = Busca {
            t: &t,
            mapa: Some((&m, &a)),
            regioes: &f.regioes,
        };
        let parte = b.uma_parte(parte)?;
        let area = pedido.map(|q| b.pedir_na_parte(parte, q)).transpose()?;
        (parte, area)
    };
    let novas = match area {
        None => m.dividir(&t, &mut a, parte)?,
        Some((area, _)) => m.dividir_em(&t, &mut a, parte, &area)?,
    };
    f.guardar(&m)?;
    let l: Vec<String> = novas.iter().take(7).map(|&c| da_lista(&m, c)).collect();
    Ok(format!(
        "a parte {parte} virou {}\n{}",
        novas.len(),
        l.join("\n")
    ))
}

/// Faz o gesto com os pontos dele.
type Faz = fn(Vec<[f64; 2]>) -> Gesto;

/// O gesto feito numa imagem do motor, já nos pontos da câmera dela.
fn gesto(o: &Opcoes, b: &Busca) -> Result<Option<String>, Parada> {
    let pontos = |t: &str| {
        t.split(';')
            .map(numeros::<2>)
            .collect::<Result<Vec<_>, _>>()
    };
    let (imagem, l, faz): (&str, _, Faz) = match (
        o.valor("na"),
        o.valor("clique"),
        o.valor("caixa"),
        o.valor("traco"),
    ) {
        (None, None, None, None) => return Ok(None),
        (Some(i), Some(p), None, None) => (i, vec![numeros::<2>(p)?], |l| Gesto::Clique(l[0])),
        (Some(i), None, Some(p), None) => {
            let [a, b, c, d] = numeros(p)?;
            (i, vec![[a, b], [c, d]], |l| Gesto::Caixa([l[0], l[1]]))
        }
        (Some(i), None, None, Some(p)) => (i, pontos(p)?, Gesto::Traco),
        _ => return Err("use --na IMAGEM.png com um só: --clique, --caixa ou --traco".into()),
    };
    let tela = Tela::ler(Path::new(imagem))?;
    let mut janela = None;
    let mut postos = Vec::new();
    for [x, y] in l {
        let fora = format!("{x},{y} não está em nenhuma vista de {imagem}");
        let (j, x, y) = tela.janela_em(x, y).ok_or(fora)?;
        if janela.replace(j).is_some_and(|a| a != j) {
            return Err("o gesto precisa ficar dentro de uma vista só".into());
        }
        postos.push([x, y]);
    }
    let j = janela.ok_or("o traço está vazio")?;
    let olho = Olho {
        camera: &j.camera,
        corte: j.corte.as_ref(),
        pecas: &j.pecas,
    };
    faz(postos).pedido(b, &olho).map(Some)
}

/// Grava as vistas numa imagem só.
pub fn gravar_vistas(l: &[Tela], colunas: usize, saida: &str) -> Result<String, String> {
    let t = montar(l, colunas)?;
    t.gravar(Path::new(saida))?;
    Ok(format!(
        "{} vista(s), {} × {} pontos, em {saida}",
        l.len(),
        t.largura,
        t.altura
    ))
}

pub fn area(args: &[&str]) -> Result<String, Falha> {
    let o = Opcoes::ler(
        args,
        &[
            "espera", "na", "clique", "caixa", "traco", "imagem", "vistas", "lado", "guardar",
        ],
        &["trocar"],
    )?;
    let (alvo, pedido) = match o.livres[..] {
        [a] => (a, None),
        [a, p] => (a, Some(p)),
        _ => {
            return uso(
                "area ALVO \"camisa + costas - gola\" [--espera \"um pedaço, até 15 mm\"] [--imagem ARQ.png] [--guardar NOME]\n     \
                 mixer area ALVO --na IMAGEM.png --clique X,Y | --caixa X,Y,X,Y | --traco \"X,Y;X,Y\"",
            );
        }
    };
    let espera = o.valor("espera").map(Expectativa::ler).transpose()?;
    let f = Aberta::abrir(alvo)?;
    let t = Terreno::novo(&f.figura.cena);
    let (m, a) = f.mapa(&t, false)?;
    let b = Busca {
        t: &t,
        mapa: Some((&m, &a)),
        regioes: &f.regioes,
    };
    let pedido = match (pedido, gesto(&o, &b)?) {
        (Some(p), None) => p.to_owned(),
        (None, Some(g)) => g,
        // O gesto diz onde, e o texto o que fazer com ele: "crescer 1 mm".
        (Some(p), Some(g)) => format!("{g}, {p}"),
        (None, None) => {
            let t = "diga a área em palavras, ou com --na IMAGEM.png --clique X,Y";
            return Err(Falha::Erro(t.into()));
        }
    };
    let (achada, no) = b.pedir(&pedido)?;
    let r = Recibo::novo(&b, &no, &achada)?;
    let mut s = r.to_string();
    if let Some(e) = espera {
        let l = e.conferir(&b, &achada, &r)?;
        if !l.is_empty() {
            let t = format!("não é o que se esperava: {}\n{s}", l.join("; "));
            return Err(Falha::Nao(t));
        }
        s.push_str("\nbate com o esperado");
    }
    if let Some(saida) = o.valor("imagem") {
        let l = destacar(
            &f.figura.cena,
            &achada,
            &cameras(&o, &f.figura)?,
            &f.figura.arquivo,
        )?;
        let _ = write!(s, "\n{}", gravar_vistas(&l, 3, saida)?);
    }
    let (pasta, _) = separar(alvo);
    if pasta.join("trabalho.json").exists() {
        let (t, versao) = olhar(alvo)?;
        let n = t.encurtar(&Zona::Area(pedido), &versao, &f.figura.cena)?;
        let _ = write!(s, "\ncódigo A{n}: na linha, `em A{n}: ...`");
    }
    if let Some(nome) = o.valor("guardar") {
        let _ = write!(s, "\n{}", guardar(&f, &t, nome, &achada, o.tem("trocar"))?);
    }
    Ok(s)
}

/// Põe a área em `regioes.json`, para os outros comandos usarem pelo nome.
fn guardar(
    f: &Aberta,
    t: &Terreno,
    nome: &str,
    area: &Area,
    trocar: bool,
) -> Result<String, String> {
    let onde = arquivo_de_regioes(&f.figura.arquivo, None);
    let mut todas = f.regioes.clone();
    if todas.contains_key(nome) && !trocar {
        return Err(format!(
            "a região {nome} já existe; use --trocar para refazer"
        ));
    }
    let mut r = Regiao::nova(Forma::da_area(t, area));
    r.criada_com = Some(r.achar(&f.figura.cena)?.tamanho);
    todas.insert(nome.into(), r);
    gravar_regioes(&onde, &todas)?;
    Ok(format!("guardada como região {nome} em {}", onde.display()))
}

pub fn etiquetas(args: &[&str]) -> Result<String, String> {
    let o = Opcoes::ler(args, &["vistas", "lado", "close", "colunas"], &[])?;
    let &[alvo, saida] = &o.livres[..] else {
        return uso(
            "etiquetas ALVO SAIDA.png [--vistas frente,costas] [--close X,Y,Z,RAIO] [--lado PONTOS] [--colunas N]",
        );
    };
    let f = Aberta::abrir(alvo)?;
    let t = Terreno::novo(&f.figura.cena);
    let (m, a) = f.mapa(&t, false)?;
    let c = cameras(&o, &f.figura)?;
    let l = etiquetar(&f.figura.cena, &m, &a.rotulos, &c, &f.figura.arquivo)?;
    gravar_vistas(&l, o.numero("colunas")?.unwrap_or(3).max(1), saida)
}
