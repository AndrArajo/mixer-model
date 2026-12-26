//! Comando `mixer`.

mod figura;
mod medir;
mod opcoes;
mod ver;

use motor::{
    Cena, Vizinhanca,
    arquivos::{self, Cima, Leitura},
    caso,
};
use std::{
    collections::BTreeSet, env, fmt::Write as _, fs, io::ErrorKind, path::Path, path::PathBuf,
    process::ExitCode, time::Instant,
};

const AJUDA: &str = "\
mixer importar ENTRADA SAIDA [--cima y|z]
    lê .mixer, .stl, .obj, .glb ou .ply e grava .mixer, .stl, .obj, .glb, .ply ou .3mf
    --cima diz qual eixo aponta para cima em STL, OBJ e PLY (costume: Y no OBJ, Z nos outros)
mixer info ARQUIVO [--cima y|z]
    mostra peças, tamanho, volume e defeitos
mixer analisar ARQUIVO [--perfil fdm|fdm_bico02_petg|fdm_bico04_petg] [--imagem ARQ.png] [--sem-imagem]
    furos, cascas, parede, balanço e apoio; pre-analisar faz a conta e só guarda
mixer render ARQUIVO SAIDA.png [--modo ...] [--vistas ...] [--close X,Y,Z,RAIO]
    imagem da figura; mixer render sozinho mostra todas as opções
mixer montar SAIDA.png IMAGEM IMAGEM... [--rotulos \"A|B\"] [--recorte X0,Y0,X1,Y1]
mixer ponto IMAGEM.png X,Y          posição na figura de um ponto da imagem
mixer regua P1 P2 [P3]              distância, e ângulo no ponto do meio
mixer regiao ARQUIVO [criar|apagar NOME]    áreas com nome
mixer rugosidade | frestas | secao | degrau ARQUIVO ...
mixer casos [PASTA]
    abre todos os casos reais e confere as malhas (padrão: casos)
mixer --version
Os arquivos precisam estar dentro da pasta do projeto.";

/// A resposta padrão cabe em 10 linhas.
const PECAS_NA_TELA: usize = 7;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (args, cima) = match args[..] {
        [ref antes @ .., "--cima", "y"] => (antes, Some(Cima::Y)),
        [ref antes @ .., "--cima", "z"] => (antes, Some(Cima::Z)),
        _ => (&args[..], None),
    };
    let r = match *args {
        ["importar", entrada, saida] => importar(Path::new(entrada), Path::new(saida), cima),
        ["info", arquivo] => arquivos::ler(Path::new(arquivo), cima).map(|l| resumo(&l)),
        ["pre-analisar", ref a @ ..] => medir::pre_analisar(a),
        ["analisar", ref a @ ..] => medir::analisar(a),
        ["rugosidade", ref a @ ..] => medir::medir_rugosidade(a),
        ["frestas", ref a @ ..] => medir::medir_frestas(a),
        ["secao", ref a @ ..] => medir::medir_secao(a),
        ["degrau", ref a @ ..] => medir::medir_degrau(a),
        ["regiao", ref a @ ..] => medir::regiao(a),
        ["render", ref a @ ..] => ver::render(a),
        ["montar", ref a @ ..] => ver::montar(a),
        ["ponto", ref a @ ..] => ver::ponto(a),
        ["regua", ref a @ ..] => ver::regua(a),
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
        pecas.len(),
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
    if !cena.objetos[i].visivel {
        t.push_str(", escondida");
    }
    t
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
        Err(format!("{} problema(s)\n{}", erros.len(), erros.join("\n")))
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
