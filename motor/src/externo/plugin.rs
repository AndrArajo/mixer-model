//! Plug-ins: programas à parte, em qualquer linguagem. O plug-in só propõe; quem
//! confere e aplica é o motor.
//!
//! Cada um é uma pasta em `plugins/` com a ficha `plugin.json`. O motor escreve o
//! pedido numa pasta, chama o programa com o caminho dela e lê o `resposta.json`
//! que ele deixar lá.

use crate::{
    Arvore, Cena, Objeto, arquivos,
    camadas::Config,
    contrato::Dado,
    esforco::{Cargas, Pior, empacotar_fisica, pintar_valores},
    esquema,
    formas::esfera,
    insumos::{Escolha, Insumo, Pacote, empacotar},
    mapas::diferenca,
    regiao::Forma,
    sessao::{Proposta, Resultado, Sessao},
    trabalho::{self, Evento, Trabalho, gravar_json},
    zona::{MARGEM, Zona},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

/// Saída de texto maior do que isto é programa descontrolado.
const MAIOR_SAIDA: u64 = 10 << 20;
/// Pedido e arquivos ficam nesta pasta do trabalho.
const PEDIDOS: &str = "pedidos";
/// Existe enquanto o programa roda.
const RODANDO: &str = "rodando";
/// Quem criar este arquivo na pasta do pedido manda parar.
const CANCELAR: &str = "cancelar";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tipo {
    /// Devolve forma ou cor.
    Operacao,
    /// Devolve para onde chegar, sem mudar a figura.
    Alvo,
    /// Devolve uma nota.
    Medida,
    /// Lê ou grava um formato de arquivo.
    Arquivo,
}

/// Tudo aqui é obrigatório, menos o que tem um padrão óbvio: quem escreve o
/// plug-in precisa dizer se usa GPU, se custa e se manda dados para fora.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ficha {
    pub nome: String,
    pub versao: String,
    pub licenca: String,
    pub descricao: String,
    pub tipo: Tipo,
    /// Programa e argumentos. A pasta do pedido vai no fim.
    pub comando: Vec<String>,
    pub recebe: Vec<Insumo>,
    /// O que a proposta pode mudar. Vazio nos tipos que não mudam a figura.
    pub devolve: Vec<Dado>,
    pub usa_gpu: bool,
    pub custa_dinheiro: bool,
    pub manda_para_fora: bool,
    pub tempo_limite_s: u64,
    #[serde(default = "dez")]
    pub mudanca_max_mm: f64,
    /// Esquema JSON dos parâmetros, com os limites.
    #[serde(default)]
    pub parametros: Value,
    /// Parâmetros para o `plugin testar`.
    #[serde(default)]
    pub exemplo: Value,
    /// Extensões que lê e que grava, no tipo arquivo.
    #[serde(default)]
    pub le: Vec<String>,
    #[serde(default)]
    pub grava: Vec<String>,
}

fn dez() -> f64 {
    10.0
}

/// O que o dono da figura deixou, só para esta vez.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Autorizacao {
    pub mandar_para_fora: bool,
    pub gastar_dinheiro: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plugin {
    pub ficha: Ficha,
    pub pasta: PathBuf,
}

/// O que o programa deixou em `resposta.json`. Os nomes são de arquivos na pasta
/// do pedido.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct Resposta {
    erro: Option<String>,
    malha: Option<String>,
    imagem: Option<String>,
    alvo: Option<String>,
    arquivo: Option<String>,
    nota: Option<f64>,
    unidade: String,
    texto: String,
    /// Um valor por vértice de cada peça de `fisica.json`: `{"Peça": [1.0, null, ...]}`.
    valores: Option<String>,
    pior: Option<Pior>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Nota {
    pub valor: f64,
    pub unidade: String,
    pub texto: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pior: Option<Pior>,
    /// Imagens dos valores por vértice, com o caminho a partir da pasta do trabalho.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mapas: Vec<String>,
}

/// Onde o plug-in quer chegar, guardado para a escultura usar depois.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Alvo {
    pub arquivo: String,
    pub versao: String,
    pub maior_distancia_mm: f64,
}

/// Cada pasta de `raiz` com `plugin.json`, em ordem. Sem a pasta, a lista é vazia.
pub fn listar(raiz: &Path) -> Vec<(String, Result<Plugin, String>)> {
    let itens = fs::read_dir(raiz).into_iter().flatten();
    let mut l: Vec<PathBuf> = itens
        .filter_map(|i| Some(i.ok()?.path()))
        .filter(|p| p.join("plugin.json").is_file())
        .collect();
    l.sort();
    l.into_iter()
        .map(|p| {
            let nome = p.file_name().unwrap_or_default().to_string_lossy();
            (nome.into_owned(), Plugin::abrir(&p))
        })
        .collect()
}

pub fn achar(raiz: &Path, nome: &str) -> Result<Plugin, String> {
    achar_em(&[raiz.into()], nome)
}

/// Na primeira das pastas que tiver um com esse nome.
pub fn achar_em(raizes: &[PathBuf], nome: &str) -> Result<Plugin, String> {
    let l: Vec<_> = raizes.iter().flat_map(|r| listar(r)).collect();
    let nomes: Vec<String> = l.iter().map(|p| p.0.clone()).collect();
    let onde: Vec<String> = raizes.iter().map(|r| r.display().to_string()).collect();
    match l.into_iter().find(|p| p.0 == nome) {
        Some((_, p)) => p,
        None if nomes.is_empty() => Err(format!("não há plug-in em {}", onde.join(", "))),
        None => Err(format!(
            "não há o plug-in {nome}. Existem: {}",
            nomes.join(", ")
        )),
    }
}

impl Plugin {
    pub fn abrir(pasta: &Path) -> Result<Self, String> {
        let a = pasta.join("plugin.json");
        let erro = |e: String| format!("{}: {e}", a.display());
        let b = fs::read(&a).map_err(|e| erro(e.to_string()))?;
        let f: Ficha = serde_json::from_slice(&b).map_err(|e| erro(e.to_string()))?;
        let nome = pasta.file_name().unwrap_or_default().to_string_lossy();
        let certo = |c: bool, diz: &str| if c { Ok(()) } else { Err(erro(diz.into())) };
        certo(f.nome == nome, "o nome precisa ser o da pasta")?;
        certo(
            !f.versao.is_empty() && !f.licenca.is_empty(),
            "falta versão ou licença",
        )?;
        certo(!f.comando.is_empty(), "falta o comando")?;
        certo(
            (1..=3600).contains(&f.tempo_limite_s),
            "tempo_limite_s vai de 1 a 3600",
        )?;
        certo(
            f.mudanca_max_mm > 0.0 && f.mudanca_max_mm <= 1000.0,
            "mudanca_max_mm vai até 1000",
        )?;
        certo(
            f.devolve.is_empty() != (f.tipo == Tipo::Operacao),
            "operação diz o que devolve (forma, triangulos, cor); os outros tipos deixam vazio",
        )?;
        certo(
            !f.devolve.contains(&Dado::Pecas),
            "plug-in não cria nem apaga peças",
        )?;
        certo(
            (f.le.is_empty() && f.grava.is_empty()) != (f.tipo == Tipo::Arquivo),
            "le e grava são do tipo arquivo, e só dele",
        )?;
        Ok(Self {
            ficha: f,
            pasta: pasta.into(),
        })
    }

    /// Para o histórico: basta para saber de onde a mudança veio.
    fn assinatura(&self, parametros: &Value) -> Value {
        let f = &self.ficha;
        json!({"nome": f.nome, "versao": f.versao, "licenca": f.licenca, "parametros": parametros})
    }

    /// Confere o pedido antes de escrever ou mandar qualquer coisa.
    fn liberar(&self, tipo: Tipo, parametros: &Value, a: Autorizacao) -> Result<(), String> {
        let f = &self.ficha;
        if f.tipo != tipo {
            return Err(format!("{} é do tipo {:?}, não {tipo:?}", f.nome, f.tipo).to_lowercase());
        }
        esquema::conferir(parametros, &f.parametros).map_err(|e| format!("{}: {e}", f.nome))?;
        let mut pede = Vec::new();
        if f.manda_para_fora && !a.mandar_para_fora {
            pede.push("manda o modelo para fora desta máquina (--autorizar fora)");
        }
        if f.custa_dinheiro && !a.gastar_dinheiro {
            pede.push("custa dinheiro (--autorizar dinheiro)");
        }
        if pede.is_empty() {
            Ok(())
        } else {
            let pede = pede.join(" e ");
            Err(format!(
                "{} não rodou: {pede}. Só o dono da figura autoriza",
                f.nome
            ))
        }
    }

    /// Roda o programa em outro processo e espera a resposta. Se ele travar, passar
    /// do tempo ou for cancelado, ele e os filhos dele são encerrados.
    fn rodar(&self, pasta: &Path, pedido: &Value) -> Result<Resposta, String> {
        let nome = &self.ficha.nome;
        let erro = |e: std::io::Error| format!("{nome}: {e}");
        gravar_json(&pasta.join("pedido.json"), pedido)?;
        let pasta = pasta.canonicalize().map_err(erro)?;
        let (saida, rodando) = (pasta.join("saida.txt"), pasta.join(RODANDO));
        let texto = File::create(&saida).map_err(erro)?;
        let mut filho = Command::new(&self.ficha.comando[0])
            .args(&self.ficha.comando[1..])
            .arg(&pasta)
            .current_dir(&self.pasta)
            // Nenhuma senha ou chave da máquina vai junto.
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("HOME", &pasta)
            .env("LANG", "C.UTF-8")
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .stdin(Stdio::null())
            .stdout(texto.try_clone().map_err(erro)?)
            .stderr(texto)
            .process_group(0)
            .spawn()
            .map_err(|e| format!("{nome}: não consegui rodar {}: {e}", self.ficha.comando[0]))?;
        let grupo = format!("-{}", filho.id());
        fs::write(&rodando, &grupo).map_err(erro)?;
        let limite = Duration::from_secs(self.ficha.tempo_limite_s);
        let inicio = Instant::now();
        let fim = loop {
            if let Some(s) = filho.try_wait().map_err(erro)? {
                break Ok(s);
            }
            if inicio.elapsed() > limite {
                break Err(format!("passou de {} s e foi encerrado", limite.as_secs()));
            }
            if pasta.join(CANCELAR).exists() {
                break Err("cancelado".into());
            }
            if fs::metadata(&saida).is_ok_and(|m| m.len() > MAIOR_SAIDA) {
                break Err("escreveu texto demais e foi encerrado".into());
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        // O grupo inteiro, para não sobrar filho rodando sozinho.
        let _ = Command::new("kill")
            .args(["-KILL", "--", &grupo])
            .stderr(Stdio::null())
            .status();
        let _ = filho.wait();
        let _ = fs::remove_file(&rodando);
        let estado = fim.map_err(|e| format!("{nome}: {e}"))?;
        if !estado.success() {
            let texto = fs::read(&saida).unwrap_or_default();
            let texto = String::from_utf8_lossy(&texto).into_owned();
            let ultima = texto.lines().rfind(|l| !l.trim().is_empty());
            let ultima: String = ultima
                .unwrap_or("sem dizer por quê")
                .chars()
                .take(200)
                .collect();
            return Err(format!("{nome}: o programa falhou: {ultima}"));
        }
        let b = fs::read(pasta.join("resposta.json"))
            .map_err(|_| format!("{nome}: terminou sem deixar o resposta.json"))?;
        let r: Resposta =
            serde_json::from_slice(&b).map_err(|e| format!("{nome}: resposta.json: {e}"))?;
        match r.erro {
            Some(e) => Err(format!("{nome}: {e}")),
            None => Ok(r),
        }
    }

    /// Arquivo que o programa deixou, sem sair da pasta do pedido.
    fn arquivo(&self, pasta: &Path, nome: Option<&String>, que: &str) -> Result<PathBuf, String> {
        let plugin = &self.ficha.nome;
        let nome = nome.ok_or(format!("{plugin}: a resposta não trouxe {que}"))?;
        let a = pasta.join(nome);
        let dentro = |a: &Path| {
            Some(
                a.canonicalize()
                    .ok()?
                    .starts_with(pasta.canonicalize().ok()?),
            )
        };
        if a.is_file() && dentro(&a) == Some(true) {
            Ok(a)
        } else {
            Err(format!("{plugin}: {nome} não está na pasta do pedido"))
        }
    }
}

/// Pasta nova para um pedido, dentro do trabalho.
fn pasta_do_pedido(t: &Trabalho, nome: &str) -> Result<PathBuf, String> {
    let raiz = t.pasta.join(PEDIDOS);
    (1..10_000)
        .map(|n| raiz.join(format!("{n:03}_{nome}")))
        .find(|p| !p.exists())
        .ok_or_else(|| "pedidos demais neste trabalho".into())
}

/// Um pedido a um plug-in sobre a figura de uma sessão.
pub struct Chamado<'a> {
    pub plugin: &'a Plugin,
    pub zona: Zona,
    pub parametros: Value,
    pub autorizado: Autorizacao,
    /// O que prende a figura e o que age nela, para quem recebe `fisica`.
    pub cargas: Cargas,
}

impl Chamado<'_> {
    fn pedido(&self) -> Value {
        json!({
            "plugin": self.plugin.ficha.nome,
            "tipo": self.plugin.ficha.tipo,
            "zona": self.zona.em_json(),
            "parametros": self.parametros,
        })
    }

    /// Empacota a área, roda o programa e devolve o que ele respondeu.
    fn rodar(&self, s: &Sessao, tipo: Tipo) -> Result<(PathBuf, Resposta, Option<Pacote>), String> {
        let p = self.plugin;
        p.liberar(tipo, &self.parametros, self.autorizado)?;
        let pasta = pasta_do_pedido(&s.trabalho, &p.ficha.nome)?;
        let guia = s.trabalho.guia()?;
        let perfil = s.trabalho.config.perfil(&s.trabalho.ficha.perfil)?;
        let fisica = p.ficha.recebe.contains(&Insumo::Fisica);
        if !fisica && !self.cargas.vazias() {
            return Err(format!(
                "{} não recebe área fixa, força nem queda",
                p.ficha.nome
            ));
        }
        // Quem só quer o corpo da figura não precisa de área nenhuma.
        let so_fisica = tipo == Tipo::Medida && p.ficha.recebe == [Insumo::Fisica];
        let pacote = if so_fisica {
            None
        } else {
            let escolha = Escolha {
                versao: &s.lugar(),
                zona: &guia.trocar(&self.zona, s.cena())?,
                regioes: &guia.regioes,
                partes: &p.ficha.recebe,
                vistas: &[],
                lado: 512,
            };
            Some(empacotar(s.cena(), &escolha, &pasta)?)
        };
        if fisica {
            let c = s.trabalho.config.encaixes()?.conferir;
            let cargas = Some((&self.cargas, &guia));
            empacotar_fisica(s.cena(), &perfil, &c, cargas, &pasta)?;
        }
        // O programa recebe também o perfil, com o bloco `extra` de quem configurou.
        let mut pedido = self.pedido();
        pedido["perfil"] = json!(perfil);
        let r = p.rodar(&pasta, &pedido)?;
        Ok((pasta, r, pacote))
    }

    /// Tipo operação: a proposta passa pela mesma conferência, trava e zona.
    pub fn propor(&self, s: &mut Sessao) -> Result<Resultado, String> {
        let p = self.plugin;
        let montar = || {
            let (pasta, r, pacote) = self.rodar(s, Tipo::Operacao)?;
            let pacote = pacote.ok_or("a proposta ficou sem o recorte")?;
            let mut cena = s.cena().clone();
            if r.malha.is_some() || r.imagem.is_none() {
                let a = p.arquivo(&pasta, r.malha.as_ref(), "malha")?;
                let volta = arquivos::ler(&a, None)?.cena;
                cena = pacote.encaixe.aplicar(&cena, &volta.objetos[0].malha)?;
            }
            if r.imagem.is_some() {
                let a = p.arquivo(&pasta, r.imagem.as_ref(), "imagem")?;
                let i = pacote.imagem.ok_or("a peça não tem textura para trocar")?;
                cena.imagens[i].dados = fs::read(&a).map_err(|e| e.to_string())?;
            }
            Ok(cena)
        };
        let (pedido, assinatura) = (self.pedido(), p.assinatura(&self.parametros));
        match montar() {
            Ok(cena) => s.propor(Proposta {
                nome: p.ficha.nome.clone(),
                cena,
                zona: self.zona.clone(),
                margem: MARGEM,
                altera: p.ficha.devolve.clone(),
                mudanca_max_mm: p.ficha.mudanca_max_mm,
                pedido,
                plugin: Some(assinatura),
            }),
            Err(e) => Err(s.falhou(&p.ficha.nome, e, &pedido, assinatura)),
        }
    }

    /// Tipo medida: uma nota, que fica no histórico.
    pub fn medir(&self, s: &mut Sessao) -> Result<Nota, String> {
        let p = &self.plugin.ficha;
        let (pasta, r, _) = self.rodar(s, Tipo::Medida)?;
        let valor = r.nota.filter(|n| n.is_finite());
        if let Some(x) = &r.pior {
            s.cena()
                .peca(&x.peca)
                .map_err(|e| format!("{}: pior: {e}", p.nome))?;
        }
        let mapas = if r.valores.is_some() {
            let a = self.plugin.arquivo(&pasta, r.valores.as_ref(), "valores")?;
            let l = pintar_valores(s.cena(), &a, &r.unidade, &pasta)
                .map_err(|e| format!("{}: {e}", p.nome))?;
            let onde = pasta.file_name().unwrap_or_default().to_string_lossy();
            l.iter().map(|n| format!("{PEDIDOS}/{onde}/{n}")).collect()
        } else {
            vec![]
        };
        let nota = Nota {
            valor: valor.ok_or(format!("{}: a resposta não trouxe a nota", p.nome))?,
            unidade: r.unidade,
            texto: r.texto,
            pior: r.pior,
            mapas,
        };
        let (versao, plugin) = (s.lugar(), self.plugin.assinatura(&self.parametros));
        s.trabalho.anotar(Evento::Nota {
            versao,
            plugin,
            nota: nota.clone(),
        })?;
        Ok(nota)
    }

    /// Tipo alvo: guarda para onde chegar, sem mudar a figura.
    pub fn mirar(&self, s: &mut Sessao) -> Result<Alvo, String> {
        let f = &self.plugin.ficha;
        let (pasta, r, pacote) = self.rodar(s, Tipo::Alvo)?;
        let pacote = pacote.ok_or("o alvo ficou sem o recorte")?;
        let a = self.plugin.arquivo(&pasta, r.alvo.as_ref(), "alvo")?;
        let volta = arquivos::ler(&a, None)?.cena;
        let base = s
            .cena()
            .malha_no_lugar(s.cena().peca(&pacote.encaixe.peca)?);
        let d = diferenca(&volta.objetos[0].malha, &Arvore::nova(&base));
        let maior = f64::from(d.iter().fold(0.0_f32, |m, d| m.max(d.abs())));
        // `diferenca` só procura até 5 mm: mais longe do que isso é infinito.
        if maior > f.mudanca_max_mm {
            return Err(format!(
                "{}: o alvo fica a {maior:.1} mm da figura, e o limite é {} mm",
                f.nome, f.mudanca_max_mm
            ));
        }
        let nome = pasta.file_name().unwrap_or_default().to_string_lossy();
        let arquivo = format!("alvos/{nome}.mixer");
        let destino = s.trabalho.pasta.join(&arquivo);
        fs::create_dir_all(destino.parent().unwrap_or(&destino)).map_err(|e| e.to_string())?;
        arquivos::gravar(&volta, &destino)?;
        let alvo = Alvo {
            arquivo,
            versao: s.lugar(),
            maior_distancia_mm: maior,
        };
        let plugin = self.plugin.assinatura(&self.parametros);
        s.trabalho.anotar(Evento::Alvo {
            plugin,
            alvo: alvo.clone(),
        })?;
        Ok(alvo)
    }
}

impl Plugin {
    /// Tipo arquivo, leitura: um formato que o motor não conhece vira cena.
    pub fn ler(&self, entrada: &Path, pasta: &Path, a: Autorizacao) -> Result<Cena, String> {
        self.liberar(Tipo::Arquivo, &json!({}), a)?;
        let extensao = self.extensao(entrada, &self.ficha.le, "lê")?;
        let erro = |e: std::io::Error| format!("{}: {e}", entrada.display());
        fs::create_dir_all(pasta).map_err(erro)?;
        let copia = format!("entrada.{extensao}");
        fs::copy(entrada, pasta.join(&copia)).map_err(erro)?;
        let r = self.rodar(
            pasta,
            &json!({"tipo": "arquivo", "acao": "ler", "entrada": copia}),
        )?;
        let feito = self.arquivo(pasta, r.arquivo.as_ref(), "arquivo")?;
        Ok(arquivos::ler(&feito, None)?.cena)
    }

    /// Tipo arquivo, gravação. Nunca escreve por cima.
    pub fn gravar(
        &self,
        cena: &Cena,
        saida: &Path,
        pasta: &Path,
        a: Autorizacao,
    ) -> Result<(), String> {
        self.gravar_com(cena, saida, pasta, a, &Value::Null)
    }

    /// Como [`Plugin::gravar`], levando o perfil de impressão com o que há em `extra`.
    pub fn gravar_com(
        &self,
        cena: &Cena,
        saida: &Path,
        pasta: &Path,
        a: Autorizacao,
        perfil: &Value,
    ) -> Result<(), String> {
        self.liberar(Tipo::Arquivo, &json!({}), a)?;
        let extensao = self.extensao(saida, &self.ficha.grava, "grava")?;
        let erro = |e: std::io::Error| format!("{}: {e}", saida.display());
        if saida.exists() {
            return Err(format!(
                "{}: já existe; escolha outro nome",
                saida.display()
            ));
        }
        fs::create_dir_all(pasta).map_err(erro)?;
        arquivos::gravar(cena, &pasta.join("cena.ply"))?;
        // O PLY não separa as peças: cada uma vai também num arquivo só dela.
        let mut pecas = Vec::new();
        for (i, o) in cena.objetos.iter().enumerate() {
            let arquivo = format!("peca_{i:02}.ply");
            let so = Cena {
                objetos: vec![Objeto {
                    pai: None,
                    ..o.clone()
                }],
                materiais: cena.materiais.clone(),
                imagens: cena.imagens.clone(),
            };
            if cena.objetos.len() > 1 && !o.malha.triangulos.is_empty() {
                arquivos::gravar(&so, &pasta.join(&arquivo))?;
                pecas.push(json!({"nome": o.nome, "arquivo": arquivo}));
            }
        }
        let pedido = json!({
            "tipo": "arquivo", "acao": "gravar", "entrada": "cena.ply",
            "saida": format!("saida.{extensao}"), "pecas": pecas, "perfil": perfil,
        });
        let r = self.rodar(pasta, &pedido)?;
        let feito = self.arquivo(pasta, r.arquivo.as_ref(), "arquivo")?;
        fs::copy(feito, saida).map(|_| ()).map_err(erro)
    }

    fn extensao(&self, a: &Path, aceitas: &[String], verbo: &str) -> Result<String, String> {
        let e = a
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        if aceitas.contains(&e) {
            Ok(e)
        } else {
            let l = aceitas.join(", ");
            Err(format!("{} não {verbo} .{e}, só: {l}", self.ficha.nome))
        }
    }

    /// Roda numa bola de 20 mm, numa pasta própria, e diz o que aconteceu.
    pub fn testar(&self, pasta: &Path, a: Autorizacao) -> Result<String, String> {
        let bola = Cena::de("Figura", esfera([0.0, 0.0, 10.0], 10.0, 5));
        if self.ficha.tipo == Tipo::Arquivo {
            let Some(e) = self
                .ficha
                .grava
                .first()
                .filter(|e| self.ficha.le.contains(e))
            else {
                return Err("para testar, ele precisa ler e gravar o mesmo formato".into());
            };
            let saida = pasta.join(format!("bola.{e}"));
            self.gravar(&bola, &saida, &pasta.join("gravar"), a)?;
            let volta = self.ler(&saida, &pasta.join("ler"), a)?;
            let (antes, depois) = (bola.triangulos(), volta.triangulos());
            return if antes == depois {
                Ok(format!("gravou e leu a bola: {depois} triângulos"))
            } else {
                Err(format!(
                    "a bola foi com {antes} triângulos e voltou com {depois}"
                ))
            };
        }
        let ficha = trabalho::Ficha {
            nome: "teste".into(),
            entrada: "bola de teste".into(),
            perfil: Config::padrao().perfil_padrao(),
            estilo: String::new(),
            criterio: Default::default(),
            criado_em: String::new(),
        };
        let mut s = Sessao::abrir(Trabalho::criar(&pasta.join("teste"), ficha, &bola)?)?;
        let topo = Forma::Esfera {
            centro: [0.0, 0.0, 20.0],
            raio: 5.0,
        };
        let c = Chamado {
            plugin: self,
            zona: Zona::Forma(topo),
            parametros: self.ficha.exemplo.clone(),
            autorizado: a,
            cargas: Cargas::default(),
        };
        match self.ficha.tipo {
            Tipo::Operacao => {
                let r = c.propor(&mut s)?;
                if r.motivos.is_empty() {
                    let mm = r.medidas.first().map_or(0.0, |m| m.1.mudanca.maior_mm);
                    Ok(format!(
                        "propôs uma mudança de até {mm:.2} mm, e a conferência aceitou"
                    ))
                } else {
                    Err(format!("a conferência recusou: {}", r.motivos.join("; ")))
                }
            }
            Tipo::Medida => c
                .medir(&mut s)
                .map(|n| format!("deu nota {} {}", n.valor, n.unidade)),
            _ => c
                .mirar(&mut s)
                .map(|a| format!("mirou a até {:.2} mm", a.maior_distancia_mm)),
        }
    }
}

/// Manda parar os plug-ins que estão rodando num trabalho. Devolve quantos.
pub fn cancelar(trabalho: &Path) -> Result<usize, String> {
    let itens = fs::read_dir(trabalho.join(PEDIDOS)).into_iter().flatten();
    let mut n = 0;
    for p in itens.filter_map(|i| Some(i.ok()?.path())) {
        if p.join(RODANDO).exists() {
            fs::write(p.join(CANCELAR), "").map_err(|e| format!("{}: {e}", p.display()))?;
            n += 1;
        }
    }
    Ok(n)
}
