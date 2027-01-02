//! Comandos de imagem: `render`, `montar`, `ponto` e `regua`.

use super::itens::{PECAS, cena, legenda, lista};
use crate::{
    config::{config_de, perfil_de},
    figura::Figura,
    opcoes::{Opcoes, numeros},
};
use glam::DVec3;
use motor::{
    Arvore, Camera, Cena, Corte, Malha,
    analise::Detalhe,
    defeitos::Cascas,
    desenho::{Desenhista, Miolo, Pedido, Pintura, Referencia},
    formas::juntar,
    impressao::{Espessura, Perfil},
    mapas::{
        Legenda, cores_de_diferenca, cores_de_espessura, cores_de_problemas, diferenca,
        escala_da_diferenca, gravar_mapas, legenda_de_diferenca, legenda_de_espessura,
        legenda_de_problemas,
    },
    olhar::{Visto, angulo, olhar},
    tela::{Cor, Tela, montar as juntar_imagens},
};
use std::path::{Path, PathBuf};

const PAINEL: &str = "frente,direita,costas,esquerda,tq_esq,tq_dir";
const TINTA: Cor = [40, 44, 54];

const USO_RENDER: &str = "\
uso: mixer render ARQUIVO SAIDA.png [opções]
  --modo cinza|textura|espessura|problemas|diferenca   (diferenca pede --contra ARQUIVO)
  --vistas frente,costas,direita,esquerda,topo,baixo,tq_esq,tq_dir,tq_costas_esq,tq_costas_dir,sob_frente
  --direcao DX,DY,DZ      --close X,Y,Z,RAIO | --regiao NOME      --perspectiva GRAUS
  --arame   --corte x|y|z=MM (some o lado maior; -x=MM some o menor) ou \"X,Y,Z;NX,NY,NZ\"   --peca NOME,NOME
  --referencia IMAGEM [--referencia-altura MM] [--referencia-desvio X,Y]
  --mapas PASTA (profundidade, normal, máscara, área, curvatura e câmera)   --areas NOME,NOME
  --lado PONTOS   --colunas N   --perfil NOME   --escala MM   --regioes ARQUIVO
  --sem-sombra   (some a sombra de uma parte na outra)   --sem-rotulo (some o nome da vista)
  --pecas \"NOME=ARQ[:#RRGGBB];...\" no lugar do ARQUIVO: várias peças, cada uma na sua cor
  --miolo igual|peca (no corte, uma cor só ou a de cada peça)   --quadros PASTA (cada vista à parte)";

pub fn render(args: &[&str]) -> Result<String, String> {
    let o = Opcoes::ler(
        args,
        &[
            "modo",
            "contra",
            "vistas",
            "direcao",
            "close",
            "regiao",
            "perspectiva",
            "corte",
            "peca",
            "referencia",
            "referencia-altura",
            "referencia-desvio",
            "mapas",
            "areas",
            "lado",
            "colunas",
            "perfil",
            "escala",
            "regioes",
            "pecas",
            "miolo",
            "quadros",
        ],
        &["arame", "sem-grade", "sem-sombra", "sem-rotulo"],
    )?;
    let (arquivo, saida) = match o.livres[..] {
        [s] if o.valor("pecas").is_some() && o.valor("mapas").is_none() => ("", Some(s)),
        [a, s] if o.valor("pecas").is_none() => (a, Some(s)),
        [a] if o.valor("mapas").is_some() && o.valor("pecas").is_none() => (a, None),
        _ => return Err(USO_RENDER.into()),
    };
    let itens = o
        .valor("pecas")
        .map(|l| lista(l, "--pecas", &PECAS))
        .transpose()?;
    if itens.is_some() && (o.valor("peca").is_some() || o.valor("modo").is_some()) {
        return Err("--pecas já escolhe as peças e as cores: vai sem --peca e sem --modo".into());
    }
    let f = match &itens {
        Some(l) => Figura {
            arquivo: String::new(),
            cena: cena(l),
        },
        // As cores de medida são da peça que se imprime: o objeto real só entra no desenho.
        None if matches!(o.valor("modo"), None | Some("cinza" | "textura")) => {
            Figura::abrir_com_reais(arquivo, o.valor("peca"))?
        }
        None => Figura::abrir(arquivo, o.valor("peca"))?,
    };
    let config = config_de(arquivo)?;
    let perfil = config.perfil(&perfil_de(arquivo, o.valor("perfil"), &config))?;
    let cameras = cameras(&o, &f)?;
    let mut texto = Vec::new();

    if let Some(pasta) = o.valor("mapas") {
        let mut areas = Vec::new();
        for nome in o.valor("areas").iter().flat_map(|a| a.split(',')) {
            areas.push((
                nome.to_string(),
                f.regiao(nome, o.valor("regioes"))?.1.vertices,
            ));
        }
        for c in &cameras {
            let n = gravar_mapas(&f.cena, c, &areas, Path::new(pasta))?.len();
            texto.push(format!("{n} arquivos da vista {} em {pasta}", c.vista));
        }
    }
    if let Some(saida) = saida {
        let rotulado = !o.tem("sem-rotulo");
        let (pintura, legenda) = match &itens {
            Some(l) if rotulado => (Pintura::Textura, legenda(l)),
            Some(_) => (Pintura::Textura, Vec::new()),
            None => pintura(&o, &f, &perfil, &mut texto)?,
        };
        let pedido = Pedido {
            pintura,
            arame: o.tem("arame"),
            corte: o.valor("corte").map(corte).transpose()?,
            referencia: referencia(&o)?,
            grade: !o.tem("sem-grade"),
            sem_sombra: o.tem("sem-sombra"),
            miolo: match o.valor("miolo") {
                None | Some("igual") => Miolo::Igual,
                Some("peca") => Miolo::DaPeca,
                Some(m) => return Err(format!("--miolo é igual ou peca, e veio {m}")),
            },
        };
        let colunas = o.numero("colunas")?.unwrap_or(3);
        if colunas == 0 {
            return Err("--colunas precisa ser 1 ou mais".into());
        }
        let t = painel(
            &f,
            &cameras,
            &pedido,
            &legenda,
            colunas,
            &Moldura {
                so_algumas: o.valor("peca").is_some(),
                rotulado,
                quadros: o.valor("quadros"),
            },
        )?;
        t.gravar(Path::new(saida))?;
        texto.push(format!(
            "{} vista(s), {} × {} pontos, {:.3} mm por ponto, em {saida}",
            cameras.len(),
            t.largura,
            t.altura,
            cameras[0].mm_por_ponto
        ));
    }
    Ok(texto.join("\n"))
}

pub fn cameras(o: &Opcoes, f: &Figura) -> Result<Vec<Camera>, String> {
    let lado: usize = o.numero("lado")?.unwrap_or(super::lado_padrao(800));
    if !(64..=4000).contains(&lado) {
        return Err("--lado precisa ficar entre 64 e 4000 pontos".into());
    }
    let graus: Option<f64> = o.numero("perspectiva")?;
    if graus.is_some_and(|g| !(5.0..=100.0).contains(&g)) {
        return Err("--perspectiva precisa ficar entre 5 e 100 graus".into());
    }
    let close = match (o.numeros::<4>("close")?, o.valor("regiao")) {
        (Some([x, y, z, r]), None) if r > 0.0 => Some((DVec3::new(x, y, z), r)),
        (None, Some(nome)) => {
            let t = f.regiao(nome, o.valor("regioes"))?.1.tamanho;
            let (a, b) = (DVec3::from(t.minimo), DVec3::from(t.maximo));
            Some(((a + b) / 2.0, ((b - a).length() / 2.0 * 1.1).max(0.5)))
        }
        (None, None) => None,
        _ => return Err("use --close com raio maior que zero, ou --regiao, não os dois".into()),
    };
    let direcao = o.numeros::<3>("direcao")?;
    let vistas = o.valor("vistas").unwrap_or(match (direcao, close) {
        (Some(_), _) => "",
        (None, Some(_)) => "frente,tq_esq,tq_dir",
        (None, None) => PAINEL,
    });
    let mut l = Vec::new();
    for v in vistas.split(',').map(str::trim).filter(|v| !v.is_empty()) {
        l.push(Camera::da_vista(v, DVec3::ZERO)?);
    }
    if let Some(d) = direcao {
        l.push(Camera::nova("direcao", d.into(), DVec3::ZERO)?);
    }
    if l.is_empty() {
        return Err("nenhuma vista pedida".into());
    }
    enquadrar(&mut l, &f.cena, close, graus, lado);
    Ok(l)
}

/// Todas as vistas saem do mesmo tamanho e na mesma escala.
pub(super) fn enquadrar(
    l: &mut [Camera],
    cena: &Cena,
    close: Option<(DVec3, f64)>,
    graus: Option<f64>,
    lado: usize,
) {
    if let Some((c, raio)) = close {
        for c_ in l {
            c_.centro = c.to_array();
            (c_.largura, c_.altura) = (lado, lado);
            c_.mm_por_ponto = 2.0 * raio / lado as f64;
            c_.distancia = graus.map(|g| raio / (g.to_radians() / 2.0).tan());
        }
        return;
    }
    let maior = l
        .iter()
        .map(|c| c.tamanho_visto(cena))
        .fold([1e-3_f64; 2], |a, b| [a[0].max(b[0]), a[1].max(b[1])]);
    let e = lado as f64 / maior[0].max(maior[1]);
    let [largura, altura] = maior.map(|m| ((m * e) as usize).clamp(lado / 3, lado));
    for c in l.iter_mut() {
        c.enquadrar(cena, largura, altura, graus);
    }
    if graus.is_none() {
        let mm = l.iter().map(|c| c.mm_por_ponto).fold(0.0, f64::max);
        l.iter_mut().for_each(|c| c.mm_por_ponto = mm);
    }
}

fn espessuras(m: &Malha) -> Vec<f32> {
    let a = Arvore::nova(m);
    let c = Cascas::nova(&a);
    Espessura::nova(&a, &c).em_todos()
}

fn pintura(
    o: &Opcoes,
    f: &Figura,
    perfil: &Perfil,
    texto: &mut Vec<String>,
) -> Result<(Pintura, Legenda), String> {
    let contra = o.valor("contra");
    let modo = o.valor("modo").unwrap_or(if contra.is_some() {
        "diferenca"
    } else {
        "cinza"
    });
    if contra.is_some() != (modo == "diferenca") {
        return Err("--contra e --modo diferenca andam juntos".into());
    }
    let pecas = &f.cena.objetos;
    Ok(match modo {
        "cinza" => (Pintura::Cinza, Vec::new()),
        "textura" => (Pintura::Textura, Vec::new()),
        "espessura" => {
            let c = pecas
                .iter()
                .map(|p| cores_de_espessura(&espessuras(&p.malha), perfil));
            (Pintura::Mapa(c.collect()), legenda_de_espessura(perfil))
        }
        "problemas" => {
            let d: Vec<Detalhe> = pecas.iter().map(|o| Detalhe::medir(&o.malha)).collect();
            (problemas(f, &d, perfil), legenda_de_problemas(perfil))
        }
        "diferenca" => {
            let outra = Figura::abrir(contra.unwrap_or_default(), None)?;
            let malhas: Vec<Malha> = outra
                .cena
                .objetos
                .into_iter()
                .map(|o| so_forma(o.malha))
                .collect();
            let junta = juntar(&malhas);
            let base = Arvore::nova(&junta);
            let d: Vec<Vec<f32>> = pecas.iter().map(|p| diferenca(&p.malha, &base)).collect();
            let escala = o
                .numero("escala")?
                .unwrap_or_else(|| escala_da_diferenca(&d));
            if escala <= 0.0 {
                return Err("--escala precisa ser maior que zero".into());
            }
            let vale = || d.iter().flatten().copied().filter(|d| d.is_finite());
            let mudou = vale().filter(|d| d.abs() > 0.01).count();
            let total: usize = d.iter().map(Vec::len).sum();
            texto.push(format!(
                "{:.2}% dos vértices mudaram mais de 0,01 mm; de {:.3} para dentro a {:.3} mm para fora{}",
                100.0 * mudou as f64 / total.max(1) as f64,
                vale().fold(0.0, f32::min).abs(),
                vale().fold(0.0, f32::max),
                match total - vale().count() {
                    0 => String::new(),
                    n => format!("; {n} vértices a mais de 5 mm"),
                }
            ));
            let c = d.iter().map(|d| cores_de_diferenca(d, escala)).collect();
            (Pintura::Mapa(c), legenda_de_diferenca(escala))
        }
        m => return Err(format!("não conheço o modo {m}\n{USO_RENDER}")),
    })
}

pub(super) fn so_forma(m: Malha) -> Malha {
    Malha {
        posicoes: m.posicoes,
        triangulos: m.triangulos,
        ..Malha::default()
    }
}

fn problemas(f: &Figura, detalhes: &[Detalhe], perfil: &Perfil) -> Pintura {
    let pecas = f.cena.objetos.iter().zip(detalhes);
    Pintura::Mapa(
        pecas
            .map(|(o, d)| cores_de_problemas(&o.malha, d, perfil))
            .collect(),
    )
}

pub fn painel_de_problemas(
    f: &Figura,
    detalhes: &[Detalhe],
    perfil: &Perfil,
    destino: &Path,
) -> Result<(), String> {
    let mut l = Vec::new();
    for v in ["frente", "costas", "tq_esq", "baixo"] {
        l.push(Camera::da_vista(v, DVec3::ZERO)?);
    }
    enquadrar(&mut l, &f.cena, None, None, 700);
    let pedido = Pedido {
        pintura: problemas(f, detalhes, perfil),
        ..Pedido::default()
    };
    painel(
        f,
        &l,
        &pedido,
        &legenda_de_problemas(perfil),
        4,
        &Moldura::default(),
    )?
    .gravar(destino)
}

/// Um eixo, como `y=0`, ou um plano qualquer, `X,Y,Z;NX,NY,NZ`: um ponto dele e para que lado
/// fica o pedaço que some.
pub(super) fn corte(texto: &str) -> Result<Corte, String> {
    let erro = || {
        format!("--corte: esperava algo como y=0 ou -x=12.5, ou \"X,Y,Z;NX,NY,NZ\", veio {texto}")
    };
    if let Some((p, n)) = texto.split_once(';') {
        let tres = |t: &str| numeros::<3>(t).map_err(|_| erro());
        let normal = DVec3::from(tres(n)?).try_normalize().ok_or_else(erro)?;
        return Ok(Corte {
            ponto: tres(p)?,
            normal: normal.to_array(),
        });
    }
    let (eixo, onde) = texto.split_once('=').ok_or_else(erro)?;
    let onde: f64 = onde.parse().map_err(|_| erro())?;
    let (sinal, eixo) = eixo.strip_prefix('-').map_or((1.0, eixo), |e| (-1.0, e));
    let i = ["x", "y", "z"]
        .iter()
        .position(|e| *e == eixo)
        .ok_or_else(erro)?;
    let (mut ponto, mut normal) = ([0.0; 3], [0.0; 3]);
    (ponto[i], normal[i]) = (onde, sinal);
    Ok(Corte { ponto, normal })
}

fn referencia(o: &Opcoes) -> Result<Option<Referencia>, String> {
    let Some(a) = o.valor("referencia") else {
        return Ok(None);
    };
    let altura_mm: Option<f64> = o.numero("referencia-altura")?;
    if altura_mm.is_some_and(|a| a <= 0.0) {
        return Err("--referencia-altura precisa ser maior que zero".into());
    }
    Ok(Some(Referencia {
        imagem: Tela::ler(Path::new(a))?,
        altura_mm,
        desvio: o.numeros("referencia-desvio")?.unwrap_or_default(),
    }))
}

/// O que vai em volta de cada vista.
struct Moldura<'a> {
    so_algumas: bool,
    /// O nome da vista, no canto.
    rotulado: bool,
    /// Pasta em que cada vista também sai sozinha.
    quadros: Option<&'a str>,
}

impl Default for Moldura<'_> {
    fn default() -> Self {
        Self {
            so_algumas: false,
            rotulado: true,
            quadros: None,
        }
    }
}

/// Grava uma vista sozinha, quando alguém pediu a pasta.
pub(super) fn gravar_quadro(t: &Tela, pasta: Option<&str>, nome: &str) -> Result<(), String> {
    let Some(p) = pasta else { return Ok(()) };
    std::fs::create_dir_all(p).map_err(|e| format!("{p}: {e}"))?;
    t.gravar(&Path::new(p).join(format!("{nome}.png")))
}

fn painel(
    f: &Figura,
    cameras: &[Camera],
    pedido: &Pedido,
    legenda: &Legenda,
    colunas: usize,
    moldura: &Moldura,
) -> Result<Tela, String> {
    let d = Desenhista::novo(&f.cena, pedido)?;
    let mut l = Vec::new();
    for c in cameras {
        let mut t = d.desenhar(c, pedido, &f.arquivo)?;
        if moldura.so_algumas {
            for j in &mut t.janelas {
                j.pecas = f.cena.objetos.iter().map(|o| o.nome.clone()).collect();
            }
        }
        if moldura.rotulado {
            rotulo(&mut t, c.titulo());
        }
        gravar_quadro(&t, moldura.quadros, &c.vista)?;
        l.push(t);
    }
    let t = juntar_imagens(&l, colunas)?;
    Ok(com_legenda(t, legenda))
}

pub(super) fn rotulo(t: &mut Tela, texto: &str) {
    let tamanho = if t.largura >= 500 { 2 } else { 1 };
    t.retangulo(
        0,
        0,
        Tela::largura_do_texto(texto, tamanho) + 12,
        8 * tamanho + 8,
        [255; 3],
    );
    t.texto(6, 5, tamanho, texto, TINTA);
}

/// A legenda fica numa faixa própria, embaixo, sem cobrir a figura.
pub(super) fn com_legenda(t: Tela, legenda: &Legenda) -> Tela {
    if legenda.is_empty() {
        return t;
    }
    let largo = |e: i64| -> i64 {
        legenda
            .iter()
            .map(|l| Tela::largura_do_texto(&l.1, e) + 20 * e)
            .sum()
    };
    let e = if largo(2) < t.largura as i64 { 2 } else { 1 };
    // Imagem estreita: um item por linha.
    let em_linha = largo(e) < t.largura as i64;
    let alta = 14 * e;
    let linhas = if em_linha { 1 } else { legenda.len() as i64 };
    let mut nova = Tela::nova(t.largura, t.altura + (alta * linhas) as usize, [255; 3]);
    nova.colar(&t, 0, 0);
    let (mut x, mut y) = (6, t.altura as i64 + 3 * e);
    for (cor, texto) in legenda {
        nova.retangulo(x, y, 8 * e, 8 * e, *cor);
        nova.texto(x + 12 * e, y, e, texto, TINTA);
        if em_linha {
            x += Tela::largura_do_texto(texto, e) + 20 * e;
        } else {
            y += alta;
        }
    }
    nova
}

pub fn montar(args: &[&str]) -> Result<String, String> {
    const USO: &str = "uso: mixer montar SAIDA.png IMAGEM IMAGEM... [--rotulos \"A|B\"] [--colunas N] [--recorte X0,Y0,X1,Y1 (0 a 1)] [--ampliar N] [--max PONTOS]";
    let o = Opcoes::ler(
        args,
        &["rotulos", "colunas", "recorte", "ampliar", "max"],
        &[],
    )?;
    let [saida, ref imagens @ ..] = o.livres[..] else {
        return Err(USO.into());
    };
    if imagens.is_empty() {
        return Err(USO.into());
    }
    let recorte = o.numeros::<4>("recorte")?;
    if recorte.is_some_and(|[a, b, c, d]| {
        !(0.0 <= a && a < c && c <= 1.0 && 0.0 <= b && b < d && d <= 1.0)
    }) {
        return Err(
            "--recorte: os números vão de 0 a 1, com o canto de baixo depois do de cima".into(),
        );
    }
    let ampliar: f64 = o.numero("ampliar")?.unwrap_or(1.0);
    if !(0.05..=16.0).contains(&ampliar) {
        return Err("--ampliar precisa ficar entre 0,05 e 16".into());
    }
    let rotulos: Vec<&str> = o
        .valor("rotulos")
        .map(|r| r.split('|').collect())
        .unwrap_or_default();
    let mut l = Vec::new();
    for (i, a) in imagens.iter().enumerate() {
        let mut t = Tela::ler(Path::new(a))?;
        if let Some([x0, y0, x1, y1]) = recorte {
            let (w, h) = (t.largura as f64, t.altura as f64);
            let p = |v: f64| v.round() as usize;
            t = t.recortar(
                p(x0 * w),
                p(y0 * h),
                p((x1 - x0) * w).max(1),
                p((y1 - y0) * h).max(1),
            );
        }
        if ampliar != 1.0 {
            let n = |v: usize| (v as f64 * ampliar).round() as usize;
            t = t.redimensionar(n(t.largura), n(t.altura));
        }
        if let Some(r) = rotulos.get(i).filter(|r| !r.trim().is_empty()) {
            rotulo(&mut t, r.trim());
        }
        l.push(t);
    }
    let mut t = juntar_imagens(&l, o.numero("colunas")?.unwrap_or(l.len()))?;
    let maior = t.largura.max(t.altura);
    if let Some(max) = o.numero::<usize>("max")?.filter(|m| maior > *m && *m > 0) {
        t = t.redimensionar(t.largura * max / maior, t.altura * max / maior);
    }
    t.gravar(Path::new(saida))?;
    Ok(format!(
        "{} imagem(ns) em {saida}, {} × {} pontos",
        l.len(),
        t.largura,
        t.altura
    ))
}

/// Figura de uma imagem do motor, aberta uma vez para vários pontos.
struct Aberta {
    figura: Figura,
    malhas: Vec<Malha>,
}

/// Lê pontos da imagem e devolve onde eles caem na figura.
fn na_imagem(imagem: &str, pontos: &[[f64; 2]]) -> Result<Vec<(Visto, Aberta)>, String> {
    let t = Tela::ler(Path::new(imagem))?;
    if t.janelas.is_empty() {
        return Err(format!(
            "{imagem} não tem os dados da câmera: só vale imagem feita pelo motor"
        ));
    }
    let mut l = Vec::new();
    for &[x, y] in pontos {
        let (j, cx, cy) = t.janela_em(x, y).ok_or(format!(
            "o ponto {x},{y} não cai em nenhuma vista da imagem"
        ))?;
        let pecas = j.pecas.join(",");
        let figura = Figura::abrir(&j.arquivo, (!pecas.is_empty()).then_some(&pecas))?;
        let malhas: Vec<Malha> = figura
            .cena
            .objetos
            .iter()
            .map(|o| so_forma(o.malha.clone()))
            .collect();
        let arvores: Vec<Arvore> = malhas.iter().map(Arvore::nova).collect();
        let v = olhar(
            &figura.cena,
            &arvores,
            &j.camera,
            j.corte.as_ref(),
            [cx, cy],
        )
        .ok_or(format!("o ponto {x},{y} cai no fundo, fora da figura"))?;
        drop(arvores);
        l.push((v, Aberta { figura, malhas }));
    }
    Ok(l)
}

/// Ponto da imagem dado em pontos inteiros vale pelo meio dele.
fn da_imagem(texto: &[&str]) -> Result<Vec<[f64; 2]>, String> {
    texto
        .iter()
        .map(|t| numeros::<2>(t).map(|p| p.map(|v| if v.fract() == 0.0 { v + 0.5 } else { v })))
        .collect()
}

fn posicao(v: &Visto) -> DVec3 {
    match v {
        Visto::Superficie { batida, .. } => batida.ponto,
        Visto::Miolo { ponto, .. } => *ponto,
    }
}

pub fn ponto(args: &[&str]) -> Result<String, String> {
    let [imagem, pontos @ ..] = args else {
        return Err("uso: mixer ponto IMAGEM.png X,Y [X,Y ...]".into());
    };
    if pontos.is_empty() || pontos.len() > 9 {
        return Err("diga de 1 a 9 pontos da imagem, como 350,220".into());
    }
    let mut l = Vec::new();
    for (v, a) in na_imagem(imagem, &da_imagem(pontos)?)? {
        let [x, y, z] = posicao(&v).to_array();
        l.push(match v {
            Visto::Miolo { peca, .. } => format!(
                "{x:.3},{y:.3},{z:.3} · {} · miolo aberto pelo corte",
                a.figura.cena.objetos[peca].nome
            ),
            Visto::Superficie { peca, batida } => {
                let arvore = Arvore::nova(&a.malhas[peca]);
                let c = Cascas::nova(&arvore);
                let frente = batida.normal;
                let e = Espessura::nova(&arvore, &c).em(
                    batida.ponto,
                    frente,
                    c.da_face[batida.face as usize],
                );
                let [nx, ny, nz] = frente.to_array();
                format!(
                    "{x:.3},{y:.3},{z:.3} · {} · normal {nx:.2},{ny:.2},{nz:.2} · espessura {}",
                    a.figura.cena.objetos[peca].nome,
                    e.map_or("acima de 25 mm".into(), |e| format!("{e:.2} mm"))
                )
            }
        });
    }
    Ok(l.join("\n"))
}

pub fn regua(args: &[&str]) -> Result<String, String> {
    const USO: &str = "uso: mixer regua X,Y,Z X,Y,Z [X,Y,Z]   ou   mixer regua IMAGEM.png X,Y X,Y [X,Y]\n2 pontos dão a distância; 3 dão também o ângulo no do meio";
    let p: Vec<DVec3> = match args {
        [imagem, resto @ ..]
            if PathBuf::from(imagem)
                .extension()
                .is_some_and(|e| e == "png") =>
        {
            na_imagem(imagem, &da_imagem(resto)?)?
                .iter()
                .map(|v| posicao(&v.0))
                .collect()
        }
        _ => args
            .iter()
            .map(|a| numeros::<3>(a).map(DVec3::from))
            .collect::<Result<_, _>>()?,
    };
    let reta = |a: DVec3, b: DVec3| {
        let [x, y, z] = (b - a).to_array();
        format!("{:.3} mm (x {x:.3}, y {y:.3}, z {z:.3})", a.distance(b))
    };
    match p[..] {
        [a, b] => Ok(reta(a, b)),
        [a, b, c] => Ok(format!(
            "{}\n{}\nângulo {:.2}°",
            reta(a, b),
            reta(b, c),
            angulo(a, b, c).ok_or("dois dos pontos estão no mesmo lugar")?
        )),
        _ => Err(USO.into()),
    }
}
