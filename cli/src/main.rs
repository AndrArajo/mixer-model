//! Comando `mixer`.

use motor::caso;
use std::{
    collections::BTreeSet, env, fs, io::ErrorKind, path::Path, path::PathBuf, process::ExitCode,
};

const AJUDA: &str = "\
mixer casos [PASTA]   abre todos os casos reais e confere as malhas (padrão: casos)
mixer --version       mostra a versão";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let r = match args[..] {
        ["casos"] => casos(Path::new("casos")),
        ["casos", pasta] => casos(Path::new(pasta)),
        ["--version"] => Ok(format!("mixer {}", env!("CARGO_PKG_VERSION"))),
        [] | ["--help"] => Ok(AJUDA.into()),
        _ => Err(format!("não conheço esse comando\n{AJUDA}")),
    };
    match r {
        Ok(texto) => {
            println!("{texto}");
            ExitCode::SUCCESS
        }
        Err(erro) => {
            eprintln!("erro: {erro}");
            ExitCode::FAILURE
        }
    }
}

fn casos(raiz: &Path) -> Result<String, String> {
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
    let (mut objetos, mut triangulos, mut imagens) = (0, 0, BTreeSet::new());
    for nome in &versoes {
        let r = abrir(raiz, nome, &mut imagens);
        match r {
            Ok((o, t)) => {
                objetos += o;
                triangulos += t;
            }
            Err(e) => erros.push(format!("{nome}: {e}")),
        }
    }
    if erros.is_empty() {
        Ok(format!(
            "{} casos abertos: {} versões, {objetos} objetos, {triangulos} triângulos, {} imagens",
            lista.len(),
            versoes.len(),
            imagens.len()
        ))
    } else {
        Err(format!("{} problema(s)\n{}", erros.len(), erros.join("\n")))
    }
}

/// Abre uma versão inteira e devolve quantos objetos e triângulos ela tem.
fn abrir(
    raiz: &Path,
    nome: &str,
    imagens: &mut BTreeSet<String>,
) -> Result<(usize, usize), String> {
    let pasta = raiz.join("versoes").join(nome);
    let versao = caso::ler_versao(&pasta)?;
    let mut triangulos = 0;
    for objeto in &versao.objetos {
        triangulos += objeto.ler(&pasta)?.malha.triangulos.len();
    }
    for arquivo in versao.imagens.into_iter().filter_map(|i| i.arquivo) {
        let caminho = raiz.join("imagens").join(&arquivo);
        if !caminho.is_file() {
            return Err(format!("falta a imagem {}", caminho.display()));
        }
        imagens.insert(arquivo);
    }
    Ok((versao.objetos.len(), triangulos))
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
