//! Comando `mixer`.

mod apoio;
mod areas;
mod fora;
mod impressao;
mod olhar;
mod pedidos;
mod saber;
mod versoes;

// As pastas só organizam: aqui dentro cada arquivo é chamado pelo próprio nome.
use apoio::{config, figura, opcoes, saida};
use areas::{area, regiao, selecionar};
use fora::{insumos, plugin};
use impressao::{entrega, imprimir, pecas, projeto};
use olhar::{medir, ver, vitrine};
use pedidos::{arquivo, fechar, linha, pedir, problemas, terminal};
use saber::{diario, manual};
use versoes::{biblioteca, combinado, julgar, sessao, trabalho};

use motor::{
    Cena, Vizinhanca,
    arquivos::{self, Cima, Leitura},
    caso,
};
use saida::{Falha, Saida};
use std::{
    collections::BTreeSet,
    env,
    fmt::Write as _,
    fs,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    process::ExitCode,
    time::Instant,
};

type Faz = fn(&[&str], Option<Cima>) -> Saida;

/// Um comando. A ajuda e o `mapa` saem desta tabela.
pub struct Comando {
    pub grupo: &'static str,
    pub nome: &'static str,
    pub uso: &'static str,
    pub para: &'static str,
    faz: Faz,
}

macro_rules! comandos {
    ($($grupo:literal { $($uso:literal, $para:literal, $faz:expr;)* })*) => {
        &[$($(Comando {
            grupo: $grupo,
            nome: primeira($uso),
            uso: $uso,
            para: $para,
            faz: |a, cima| {
                let faz: fn(&[&str], Option<Cima>) -> Result<_, _> = $faz;
                faz(a, cima).into()
            },
        },)*)*]
    };
}

/// O nome é a primeira palavra do uso.
const fn primeira(uso: &'static str) -> &'static str {
    let b = uso.as_bytes();
    let mut n = 0;
    while n < b.len() && b[n] != b' ' {
        n += 1;
    }
    uso.split_at(n).0
}

pub const COMANDOS: &[Comando] = comandos! {
    "pedidos" {
        "pedir NOME VERBO \"ÁREA\" [campo=valor] [--simular]", "um pedido simples: consertar, separar, unir, engrossar, alisar, mover, encaixar ou preparar", |a, _| pedir::pedir(a);
        "linha NOME 'em \"ÁREA\" onde parede < 0.8: engrossar ate=1.2'", "o pedido escrito numa linha: a área, a condição e uma ação ou várias; sem o pedido, abre o terminal", |a, _| match terminal::pedido(a) {
            Some(p) => terminal::abrir(&p, io::stdin().lock(), io::stdout()).map(|()| String::new()).map_err(Falha::Erro),
            None => linha::linha(a),
        };
        "figura NOME [--completo] [--novo] [--fazer]", "compara a figura com o figura.txt dela e, com --fazer, faz só o que falta, dentro dos limites", |a, _| arquivo::figura(a);
        "problemas NOME [P7]", "o que está errado, onde, por quê e o que resolve, com um código para cada", |a, _| problemas::problemas(a);
        "consertar NOME P1 P3 | seguros [com=PLUGIN] [--simular]", "conserta, mede de novo e repete até sobrar só o que você decide", |a, _| problemas::consertar(a);
    }
    "versões" {
        "novo [ENTRADA] --nome NOME [--altura MM]", "começa um trabalho, de um arquivo ou do zero", trabalho::novo;
        "corrigir NOME PLANO.json | --op JSON", "aplica, confere e grava a versão; --mao traz mudança feita fora", |a, _| trabalho::corrigir(a);
        "fechar-local NOME --centro X,Y,Z --raio MM [--g MM] [--tunel]", "enche o vão ou o furo em volta de um ponto", |a, _| fechar::fechar_local(a);
        "ensaiar NOME PLANO.json [--variar op.campo=v1,v2]", "compara opções sem criar versão", |a, _| sessao::ensaiar(a);
        "sessao NOME", "vários comandos seguidos, com a figura na memória", |a, _| {
            sessao::sessao(a, io::stdin().lock(), io::stdout()).map(|()| String::new())
        };
        "desfazer NOME", "volta uma versão", |a, _| trabalho::desfazer(a);
        "refazer NOME", "desfaz o desfazer", |a, _| trabalho::refazer(a);
        "versoes NOME", "lista as versões", |a, _| trabalho::versoes(a);
        "estado NOME", "onde o trabalho está e o que falta", |a, _| trabalho::estado(a);
        "descartar NOME/vNN \"motivo\"", "tira uma versão do caminho, sem apagar", |a, _| trabalho::descartar(a);
        "exportar NOME [--formatos stl,3mf]", "grava os arquivos de impressão", |a, _| entrega::exportar(a);
    }
    "julgar" {
        "comparar NOME/vNN | A B [--imagem ARQ.png]", "o que mudou de uma para a outra", |a, _| julgar::comparar(a);
        "validar NOME", "confere a versão inteira e anota no diário", |a, _| julgar::validar(a);
        "revisar NOME [--aprovar NOTA | --reprovar MOTIVO]", "nota de cada regra e a sua decisão", |a, _| julgar::revisar(a);
        "criterio NOME [basico|avancado] [regra=limite]", "o rigor da revisão", |a, _| julgar::criterio(a);
        "travar NOME AREA MOTIVO --regiao R", "a área não muda mais sem ordem", |a, _| combinado::travar(a);
        "aceitar-zona NOME AREA MOTIVO", "libera uma área travada", |a, _| combinado::aceitar_zona(a);
        "medida NOME [MEDIDA VALOR --fonte F]", "medidas, de onde vieram e se foram confirmadas", |a, _| combinado::medida(a);
    }
    "saber" {
        "config [TRECHO] [--trabalho NOME] | conferir", "cada número de impressão que vale e de onde veio", |a, _| config::config(a);
        "ref [PEDIDO | OPERAÇÃO]", "manual dos pedidos e das operações", |a, _| manual::referencia(a);
        "decidir \"problema\"", "qual pedido ou operação serve", |a, _| manual::decidir(a);
        "mapa [TRECHO]", "o que existe no motor", |a, _| manual::mapa(a);
        "ver ARQUIVO.json [CAMINHO]", "um pedaço de um JSON", |a, _| diario::ver(a);
        "diario NOME [TÍTULO TEXTO]", "anotações do trabalho", |a, _| diario::diario(a);
        "historico NOME [--saida ARQ.jsonl]", "todas as tentativas, para calibrar e treinar", |a, _| diario::historico(a);
    }
    "áreas" {
        "partes ALVO [NÚMERO]", "divide a figura em partes numeradas e lista", |a, _| area::partes(a);
        "etiquetas ALVO SAIDA.png", "imagem com o número ou o nome de cada parte", |a, _| area::etiquetas(a);
        "nomear ALVO \"cabeça > cabelo\" \"PEDIDO\"", "dá nome a partes, para todas as versões", |a, _| area::nomear(a);
        "area ALVO \"camisa + costas - gola\"", "acha a área e dá o recibo; vale também clique, caixa e traço", |a, _| area::area(a);
        "dividir ALVO PARTE [\"PEDIDO\"]", "corta uma parte do mapa, sem mexer na figura; para cortar a figura, operação dividir", |a, _| area::dividir(a);
        "juntar ALVO PARTE PARTE...", "faz de várias partes uma só", |a, _| area::juntar(a);
        "selecionar ALVO PASSO... [--modo M] [--guardar GRUPO]", "vértices, arestas ou faces à mão, e grupo com nome e peso", |a, _| selecionar::selecionar(a);
    }
    "medir" {
        "info ARQUIVO [--cima y|z]", "peças, tamanho, volume e defeitos", |a, cima| match *a {
            [arquivo] => arquivos::ler(Path::new(arquivo), cima).map(|l| resumo(&l)),
            _ => trabalho::uso("info ARQUIVO [--cima y|z]"),
        };
        "analisar ARQUIVO [--perfil P] [--imagem ARQ.png]", "furos, cascas, parede, balanço e apoio", |a, _| medir::analisar(a);
        "pre-analisar ARQUIVO", "faz a conta e só guarda", |a, _| medir::pre_analisar(a);
        "regiao ARQUIVO [criar|apagar NOME]", "áreas com nome", |a, _| regiao::regiao(a);
        "rugosidade ARQUIVO --regiao R", "listras, facetado e relevo", |a, _| medir::medir_rugosidade(a);
        "frestas ARQUIVO", "vãos estreitos", |a, _| medir::medir_frestas(a);
        "secao ARQUIVO X,Y,Z EIXO", "área e diâmetro de um corte", |a, _| medir::medir_secao(a);
        "degrau ARQUIVO --regiao R", "salto numa emenda", |a, _| medir::medir_degrau(a);
        "ponto IMAGEM.png X,Y", "posição na figura de um ponto da imagem", |a, _| ver::ponto(a);
        "regua P1 P2 [P3]", "distância, e ângulo no ponto do meio", |a, _| ver::regua(a);
    }
    "peças e impressão" {
        "pecas-conferir ARQUIVO [ARQUIVO] [PEÇA PEÇA] [--tipo T]", "folga, contato e volume dividido entre as peças; recusa apertado e frouxo", |a, _| pecas::conferir_pecas(a);
        "conferir-projeto ARQ.json [--json SAIDA.json]", "peças, encaixes e zonas livres de um projeto inteiro, num veredito só", |a, _| projeto::conferir(a);
        "montagem ARQUIVO [ARQUIVO] [--ordem A,B,C] [--passo MM | --giro GRAUS]", "simula cada peça entrando e saindo, reto ou girando, e diz onde bate", |a, _| pecas::montagem(a);
        "pecas-campo ARQUIVO SAIDA.npz --base \"ÁREA\"", "faz os cortadores que separar_pecas usa", |a, _| pecas::campo(a);
        "cupom SAIDA.3mf | serviu TIPO FOLGA | aguenta DIAMETRO", "teste do encaixe com três folgas numeradas, ou com --z só uma fatia da peça", |a, _| pecas::cupom(a);
        "livre NOME [ZONA --zona JSON --distancia MM]", "espaço que nenhuma operação pode invadir", |a, _| pecas::livre(a);
        "imprimir NOME | ARQUIVO [--plano ARQ.json]", "o que atrapalha a impressão, onde, e o plano de conserto", |a, _| imprimir::imprimir(a);
        "logo IMAGEM.png --largura MM [--saida ARQ]", "refaz o traço do logo na largura que o bico consegue", |a, _| imprimir::logo(a);
        "primeira ARQUIVO SAIDA.png", "imagem da primeira camada: o que fica aberto e o que o brim tapa", |a, _| imprimir::primeira(a);
    }
    "imagem e arquivos" {
        "render ARQUIVO SAIDA.png [opções]", "imagem da figura; sozinho mostra as opções", |a, _| ver::render(a);
        "vitrine SAIDA.png --pecas \"NOME=ARQ;...\" [--com \"NOME=ARQ;...\"] | --projeto ARQ.json", "a peça de cima, de baixo e em corte com a contraparte, cada uma na sua cor", |a, _| vitrine::vitrine(a);
        "montar SAIDA.png IMAGEM IMAGEM...", "junta imagens numa só", |a, _| ver::montar(a);
        "importar ENTRADA SAIDA [--cima y|z]", "lê .mixer .stl .obj .glb .ply; grava esses e .3mf", |a, cima| match *a {
            [e, s] => importar(Path::new(e), Path::new(s), cima),
            _ => trabalho::uso("importar ENTRADA SAIDA [--cima y|z]"),
        };
        "biblioteca [guardar NOME PEÇA COMO]", "peças prontas para usar em qualquer trabalho", |a, _| biblioteca::biblioteca(a);
        "casos [PASTA]", "abre todos os casos reais e confere as malhas", |a, _| match *a {
            [] => casos(Path::new("casos")),
            [pasta] => casos(Path::new(pasta)),
            _ => trabalho::uso("casos [PASTA]"),
        };
    }
    "ia" {
        "insumos NOME --regiao R | --zona JSON", "pacote de uma área: malha, vistas, mapas e encaixe", |a, _| insumos::insumos(a);
        "plugin listar | testar | rodar | cancelar", "programas de fora, que só propõem", |a, _| plugin::plugin(a);
    }
};

fn ajuda() -> String {
    let mut t = String::new();
    let mut grupo = "";
    for c in COMANDOS {
        if c.grupo != grupo {
            grupo = c.grupo;
            let _ = writeln!(t, "{grupo}:");
        }
        let _ = writeln!(t, "  mixer {}\n      {}", c.uso, c.para);
    }
    t + "Em qualquer comando: --config PASTA (perfis.json, encaixes.json, regras.json, pinceis.json e plugins/)\n\
         e --ajustar perfis.fdm.parede_min_mm=1.5. Sem isso vale a pasta mixer/ de onde se roda.\n\
         mixer --version   ou   mixer COMANDO --help\n\
         Saída: 0 passa, 1 não passa, 2 erro de uso ou de configuração.\n\
         Os arquivos precisam estar dentro da pasta do projeto. Comando sem argumentos mostra o uso dele."
}

/// O uso inteiro de um comando e para que ele serve.
fn ajuda_de(c: &Comando) -> String {
    // Quem precisa de argumento mostra o uso inteiro ao ser chamado sem nenhum. O que aceita
    // ficar sem não pode ser chamado: ele faria o trabalho.
    let sozinho = c.uso.split_once(' ').is_none_or(|u| u.1.starts_with('['));
    let inteiro = (!sozinho).then(|| (c.faz)(&[], None).texto);
    let inteiro = inteiro.as_deref().and_then(|t| t.strip_prefix("uso: "));
    let uso = inteiro.map_or_else(|| format!("mixer {}", c.uso), str::to_owned);
    format!("uso: {uso}\n{}", c.para)
}

/// A resposta padrão cabe em 10 linhas.
const PECAS_NA_TELA: usize = 7;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let s = match config::separar(&args) {
        Ok(a) => rodar(&a),
        Err(e) => Err::<String, _>(e).into(),
    };
    if s.erro {
        eprintln!("erro: {}", s.texto);
    } else if !s.texto.is_empty() {
        println!("{}", s.texto);
    }
    ExitCode::from(s.codigo)
}

fn rodar(args: &[&str]) -> Saida {
    let (args, cima) = match args {
        [antes @ .., "--cima", "y"] | [antes @ .., "--cima=y"] => (antes, Some(Cima::Y)),
        [antes @ .., "--cima", "z"] | [antes @ .., "--cima=z"] => (antes, Some(Cima::Z)),
        _ => (args, None),
    };
    let r: Result<String, String> = match *args {
        ["--version"] => Ok(format!("mixer {}", env!("CARGO_PKG_VERSION"))),
        [] | ["--help"] => Ok(ajuda()),
        [nome, ref resto @ ..] => match COMANDOS.iter().find(|c| c.nome == nome) {
            Some(c) if resto.contains(&"--help") => Ok(ajuda_de(c)),
            Some(c) => return (c.faz)(resto, cima),
            None => Err(format!("não conheço esse comando\n{}", ajuda())),
        },
    };
    r.into()
}

fn importar(entrada: &Path, saida: &Path, cima: Option<Cima>) -> Result<String, String> {
    let inicio = Instant::now();
    let lida = arquivos::ler(entrada, cima)?;
    let leitura = inicio.elapsed().as_secs_f64();
    let perdas = arquivos::gravar(&lida.cena, saida)?;
    let mut t = resumo(&lida);
    let gravacao = inicio.elapsed().as_secs_f64() - leitura;
    let _ = write!(t, "\ngravado em {}", saida.display());
    let _ = write!(t, " (leitura {leitura:.2} s, gravação {gravacao:.2} s)");
    if !perdas.is_empty() {
        let _ = write!(t, "\neste formato não guarda: {}", perdas.join(", "));
    }
    Ok(t)
}

fn resumo(lida: &Leitura) -> String {
    let cena = &lida.cena;
    let pecas: Vec<usize> = (0..cena.objetos.len())
        .filter(|&i| !cena.objetos[i].malha.triangulos.is_empty())
        .collect();
    let mut t = format!(
        "{} peça(s), {} triângulos, {} material(is), {} imagem(ns)",
        pecas.iter().filter(|&&i| !cena.objetos[i].e_real()).count(),
        cena.triangulos(),
        cena.materiais.len(),
        cena.imagens.len()
    );
    // Sobrando só uma, é melhor mostrar a peça do que dizer que falta uma.
    let mostra = if pecas.len() <= PECAS_NA_TELA {
        pecas.len()
    } else {
        PECAS_NA_TELA - 1
    };
    for &i in &pecas[..mostra] {
        let _ = write!(t, "\n  {}", linha(cena, i));
    }
    if pecas.len() > mostra {
        let _ = write!(t, "\n  e mais {} peças", pecas.len() - mostra);
    }
    if !lida.avisos.is_empty() {
        let _ = write!(t, "\naviso: {}", lida.avisos.join("; "));
    }
    t
}

fn linha(cena: &Cena, i: usize) -> String {
    let m = cena.malha_no_lugar(i);
    let d = m.medir();
    let [x, y, z] = [0, 1, 2].map(|i| d.maximo[i] - d.minimo[i]);
    let v = Vizinhanca::nova(&m);
    let bordas = v.arestas().iter().filter(|a| a.e_borda()).count();
    let ramos = v.arestas().iter().filter(|a| a.e_ramificada()).count();
    let mut t = format!(
        "{}: {} triângulos, {} vértices, {x:.1} × {y:.1} × {z:.1} mm",
        cena.objetos[i].nome,
        m.triangulos.len(),
        m.posicoes.len()
    );
    // Volume de malha aberta não quer dizer nada.
    let _ = if bordas == 0 {
        write!(t, ", {:.2} cm³, fechada", d.volume / 1000.0)
    } else {
        write!(t, ", aberta ({bordas} arestas de borda)")
    };
    if ramos > 0 {
        let _ = write!(t, ", {ramos} arestas com 3 ou mais faces");
    }
    if let Some(de) = cena.objetos[i].real_de() {
        let _ = write!(t, ", objeto real de {de}, não vai para a impressora");
    }
    if !cena.objetos[i].visivel {
        t.push_str(", escondida");
    }
    t
}

fn casos(raiz: &Path) -> Result<String, Falha> {
    let lista = pastas(&raiz.join("casos"))?;
    if lista.is_empty() {
        return Ok("0 casos nesta máquina (os modelos são de cliente e não vão no Git)".into());
    }
    let mut versoes = BTreeSet::new();
    let mut erros = Vec::new();
    for pasta in &lista {
        match caso::ler_caso(pasta) {
            Ok(c) => versoes.extend([c.antes, c.depois]),
            Err(e) => erros.push(e),
        }
    }
    let (mut pecas, mut triangulos) = (0, 0);
    for nome in &versoes {
        match caso::abrir_versao(&raiz.join("versoes").join(nome)) {
            Ok(c) => {
                pecas += c.objetos.len();
                triangulos += c.triangulos();
            }
            Err(e) => erros.push(e),
        }
    }
    if erros.is_empty() {
        Ok(format!(
            "{} casos abertos: {} versões, {pecas} peças, {triangulos} triângulos",
            lista.len(),
            versoes.len()
        ))
    } else {
        let t = format!("{} problema(s)\n{}", erros.len(), erros.join("\n"));
        Err(Falha::Nao(t))
    }
}

fn pastas(onde: &Path) -> Result<Vec<PathBuf>, String> {
    let itens = match fs::read_dir(onde) {
        Ok(i) => i,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{}: {e}", onde.display())),
    };
    let mut v: Vec<PathBuf> = itens
        .filter_map(|i| i.ok().map(|i| i.path()))
        .filter(|p| p.is_dir())
        .collect();
    v.sort();
    Ok(v)
}

#[cfg(test)]
#[path = "../../testes/cli/mod.rs"]
mod testes;
