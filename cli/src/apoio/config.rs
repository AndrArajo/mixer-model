//! Comando `config` e a configuração que vale para todos os outros: a do motor, a da pasta de
//! quem usa, a do trabalho e o que veio na linha de comando.

use crate::{
    opcoes::Opcoes,
    plugin::PLUGINS,
    trabalho::{curto, json_de, separar as achar_trabalho, uso},
};
use motor::{
    camadas::{Config, PASTA},
    regra::Forca,
    regras::SO_COM_A_ROSCA,
    trabalho::{Ficha, gravar_json, ler_json},
};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    env,
    path::{Path, PathBuf},
};

/// Diz a pasta de configuração sem precisar repetir `--config`.
const VARIAVEL: &str = "MIXER_CONFIG";

#[derive(Clone, Debug, Default)]
struct Pedida {
    pasta: Option<PathBuf>,
    ajustes: Vec<Value>,
}

thread_local! {
    static PEDIDA: RefCell<Pedida> = RefCell::default();
}

/// Tira `--config PASTA` e os `--ajustar caminho=valor` de onde estiverem, e os guarda.
pub fn separar<'a>(args: &[&'a str]) -> Result<Vec<&'a str>, String> {
    let (mut p, mut ficam) = (Pedida::default(), Vec::new());
    let mut resto = args.iter();
    while let Some(&a) = resto.next() {
        let (nome, colado) = match a.split_once('=') {
            Some((n, v)) => (n, Some(v)),
            None => (a, None),
        };
        let mut valor = || colado.or_else(|| resto.next().copied());
        match nome {
            "--config" => p.pasta = Some(valor().ok_or("falta a pasta de --config")?.into()),
            "--ajustar" => {
                let a = valor().ok_or("falta o valor de --ajustar")?;
                p.ajustes.push(ajuste(a)?);
            }
            _ => ficam.push(a),
        }
    }
    PEDIDA.set(p);
    Ok(ficam)
}

/// `perfis.fdm.parede_min_mm=1.5` vira o pedaço de configuração que muda só isso.
fn ajuste(texto: &str) -> Result<Value, String> {
    let (caminho, valor) = texto
        .split_once('=')
        .ok_or("--ajustar é caminho=valor, como perfis.fdm.parede_min_mm=1.5")?;
    let valor = serde_json::from_str(valor).unwrap_or_else(|_| json!(valor));
    let partes = caminho.split('.').rev();
    Ok(partes.fold(valor, |v, parte| json!({ parte: v })))
}

/// A pasta de quem usa e por que ela vale. Pasta pedida que não existe é erro.
fn pasta() -> Result<Option<(PathBuf, &'static str)>, String> {
    let certa = |p: PathBuf, de: &'static str| {
        if p.is_dir() {
            Ok(Some((p, de)))
        } else {
            Err(format!("{de}: não há a pasta {}", p.display()))
        }
    };
    if let Some(p) = PEDIDA.with_borrow(|p| p.pasta.clone()) {
        return certa(p, "--config");
    }
    if let Some(p) = env::var_os(VARIAVEL).filter(|p| !p.is_empty()) {
        return certa(p.into(), VARIAVEL);
    }
    let p = PathBuf::from(PASTA);
    Ok(p.is_dir().then_some((p, "pasta atual")))
}

/// Motor, projeto e o que veio na linha de comando. A do trabalho entra quando ele é aberto.
pub fn ativa() -> Result<Config, String> {
    let mut c = Config::padrao().com_plugins(Path::new(PLUGINS));
    if let Some((p, _)) = pasta()? {
        c = c.com_pasta("projeto", &p)?;
    }
    for a in PEDIDA.with_borrow(|p| p.ajustes.clone()) {
        c = c.com("pedido", &a)?;
    }
    Ok(c)
}

pub fn trabalho_de(arquivo: &str) -> Option<PathBuf> {
    let pasta = Path::new(arquivo).parent()?;
    pasta.join("trabalho.json").is_file().then(|| pasta.into())
}

/// A que vale para um arquivo: versão de um trabalho leva a dele também.
pub fn config_de(arquivo: &str) -> Result<Config, String> {
    match trabalho_de(arquivo) {
        Some(t) => ativa()?.com_pasta("trabalho", &t.join(PASTA)),
        None => ativa(),
    }
}

/// O perfil pedido, o do trabalho do arquivo ou o padrão da configuração.
pub fn perfil_de(arquivo: &str, pedido: Option<&str>, config: &Config) -> String {
    let do_trabalho = || {
        let f = trabalho_de(arquivo)?.join("trabalho.json");
        ler_json::<Option<Ficha>>(&f).ok()?.map(|f| f.perfil)
    };
    let pedido = pedido.map(str::to_owned).or_else(do_trabalho);
    pedido.unwrap_or_else(|| config.perfil_padrao())
}

/// `--rosca`: a peça tem rosca, e a camada dela é a de rosca do perfil. Um arquivo solto não diz
/// onde a rosca fica: as regras que dependem disso não são medidas, e isso é dito.
pub fn com_rosca(c: Config, perfil: &str, tem: bool) -> Result<Config, String> {
    if !tem {
        return Ok(c);
    }
    let c = c.para_rosca(perfil)?.ok_or_else(|| {
        format!(
            "o perfil {perfil} não diz a camada de rosca. Em perfis.json: \
             \"rosca\": {{\"camada_mm\": ...}}"
        )
    })?;
    let mut fora = Vec::new();
    let mut v = json!({});
    for (nome, r) in c.regras()? {
        if SO_COM_A_ROSCA.contains(&r.medida.as_str()) && r.forca != Forca::Desligada {
            v["regras"][&nome] = json!({"forca": "desligada"});
            fora.push(nome);
        }
    }
    if fora.is_empty() {
        return Ok(c);
    }
    eprintln!(
        "aviso: não medi {}: um arquivo solto não diz onde a rosca fica. Use conferir-projeto",
        fora.join(", ")
    );
    c.com("rosca", &v)
}

/// Escreve no arquivo da pasta de quem usa, mudando só o que `v` diz. A soma é conferida
/// antes: número fora do limite não chega ao arquivo.
pub fn guardar(nome: &str, v: &Value) -> Result<String, String> {
    fn somar(a: &mut Value, b: &Value) {
        match (a, b) {
            (Value::Object(a), Value::Object(b)) => {
                for (k, v) in b {
                    somar(a.entry(k.as_str()).or_insert(Value::Null), v);
                }
            }
            (a, b) => *a = b.clone(),
        }
    }
    let Some((pasta, _)) = pasta()? else {
        return Err(format!(
            "não há pasta de configuração onde anotar: crie {PASTA}/ aqui ou diga --config PASTA"
        ));
    };
    let onde = pasta.join(format!("{nome}.json"));
    let mut tudo: Value = if onde.exists() {
        json_de(&onde.to_string_lossy())?
    } else {
        json!({})
    };
    somar(&mut tudo, v);
    Config::padrao().com_arquivo("projeto", nome, tudo.clone())?;
    gravar_json(&onde, &tudo)?;
    Ok(onde.display().to_string())
}

pub fn config(args: &[&str]) -> Result<String, String> {
    const CABEM: usize = 8;
    let o = Opcoes::ler(args, &["trabalho"], &["tudo"])?;
    let do_trabalho = o.valor("trabalho").map(|t| achar_trabalho(t).0.join(PASTA));
    if let ["conferir"] = o.livres[..] {
        return conferir(do_trabalho.as_deref());
    }
    let trecho = match o.livres[..] {
        [] => "",
        [t] => t,
        _ => return uso("config [TRECHO] [--trabalho NOME] [--tudo]   ou   config conferir"),
    };
    let mut c = ativa()?;
    if let Some(t) = &do_trabalho {
        c = c.com_pasta("trabalho", t)?;
    }
    let de = pasta()?.map_or("nenhuma: valem os padrões do motor".into(), |(p, de)| {
        format!("{} ({de})", p.display())
    });
    let mut l = vec![format!(
        "pasta: {de}; perfil padrão {}; perfis: {}",
        c.perfil_padrao(),
        c.perfis().join(", ")
    )];
    // Sem trecho, só o que alguém mudou: o resto é o padrão.
    let mostra = |x: &(String, Value, String)| {
        x.0.contains(trecho) && (!trecho.is_empty() || o.tem("tudo") || !x.2.starts_with("motor"))
    };
    let linhas = c.linhas();
    let linhas: Vec<_> = linhas.iter().filter(|x| mostra(x)).collect();
    if linhas.is_empty() {
        l.push(if trecho.is_empty() {
            "nada foi mudado; veja um valor com `config parede` ou todos com --tudo".into()
        } else {
            format!("nenhum valor com {trecho}")
        });
    }
    let mostrar = if o.tem("tudo") { linhas.len() } else { CABEM };
    for (campo, v, de) in linhas.iter().take(mostrar) {
        l.push(format!("{campo} = {} · {de}", curto(&v.to_string(), 80)));
    }
    if linhas.len() > mostrar {
        l.push(format!("e mais {} (--tudo)", linhas.len() - mostrar));
    }
    Ok(l.join("\n"))
}

fn conferir(do_trabalho: Option<&Path>) -> Result<String, String> {
    let base = Config::padrao();
    let projeto = pasta()?.map(|x| x.0);
    let mut l = Vec::new();
    let mut certo = true;
    let mut soma = base;
    let camadas = [("projeto", projeto.as_deref()), ("trabalho", do_trabalho)];
    for (camada, p) in camadas {
        let Some(p) = p else { continue };
        let (erros, notas) = soma.conferir_pasta(camada, p);
        certo &= erros.is_empty();
        l.push(format!(
            "{} ({camada}): {} erro(s)",
            p.display(),
            erros.len()
        ));
        l.extend(erros.iter().map(|e| format!("  {e}")));
        l.extend(notas.iter().map(|n| format!("  nota: {n}")));
        if erros.is_empty() {
            soma = soma.com_pasta(camada, p)?;
        }
    }
    match (l.is_empty(), certo) {
        (true, _) => Err(format!(
            "não há o que conferir: diga --config PASTA, a variável {VARIAVEL} ou crie {PASTA}/"
        )),
        (_, true) => Ok(l.join("\n")),
        _ => Err(l.join("\n")),
    }
}
