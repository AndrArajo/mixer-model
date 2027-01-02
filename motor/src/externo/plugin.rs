//! Plug-ins: programas à parte, em qualquer linguagem. O plug-in só propõe; quem
//! confere e aplica é o motor.
//!
//! Cada um é uma pasta em `plugins/` com a ficha `plugin.json` (`ficha.rs`). O motor
//! escreve o pedido numa pasta, chama o programa com o caminho dela e lê o
//! `resposta.json` que ele deixar lá.

use crate::{
    Arvore, Cena, Objeto, arquivos,
    camadas::Config,
    contrato::Uso,
    esforco::{Cargas, Pior, empacotar_fisica, pintar_valores},
    formas::esfera,
    formula::Formula,
    guia::Guia,
    insumos::{Escolha, Insumo, Pacote, empacotar},
    mapas::diferenca,
    medida::Medidas,
    perfil::Perfil,
    plano::Plano,
    regiao::Forma,
    regra::Examinador,
    sessao::{Proposta, Resultado, Sessao},
    trabalho::{self, Evento, Trabalho, gravar_json},
    zona::{MARGEM, Zona},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::ErrorKind,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

pub use super::{
    examinador::{Olhar, Visto},
    ficha::{Autorizacao, Ficha, Plugin, Tipo, achar, achar_em, listar},
};

/// Saída de texto maior do que isto é programa descontrolado.
const MAIOR_SAIDA: u64 = 10 << 20;
/// Pedido e arquivos ficam nesta pasta do trabalho.
const PEDIDOS: &str = "pedidos";
/// Existe enquanto o programa roda.
const RODANDO: &str = "rodando";
/// Quem criar este arquivo na pasta do pedido manda parar.
const CANCELAR: &str = "cancelar";

/// O que o programa deixou em `resposta.json`. Os nomes são de arquivos na pasta
/// do pedido.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub(super) struct Resposta {
    erro: Option<String>,
    malha: Option<String>,
    /// Arquivo com a fórmula nova da peça, no lugar da malha.
    formula: Option<String>,
    imagem: Option<String>,
    alvo: Option<String>,
    arquivo: Option<String>,
    nota: Option<f64>,
    unidade: String,
    texto: String,
    /// Um valor por vértice de cada peça de `fisica.json`: `{"Peça": [1.0, null, ...]}`.
    valores: Option<String>,
    pior: Option<Pior>,
    /// Do tipo pedido: as operações que o fazem.
    plano: Option<Value>,
    /// Do detector e do validador. Lista vazia é "olhei, e não há nada".
    pub(super) problemas: Option<Vec<Visto>>,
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

impl Plugin {
    /// Roda o programa em outro processo e espera a resposta. Se ele travar, passar
    /// do tempo ou for cancelado, ele e os filhos dele são encerrados.
    pub(super) fn rodar(&self, pasta: &Path, pedido: &Value) -> Result<Resposta, String> {
        let nome = &self.nome();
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
        let plugin = self.nome();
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

/// Pasta nova para um pedido, dentro do trabalho. Dois pedidos ao mesmo tempo nunca ficam
/// com a mesma.
pub(super) fn pasta_do_pedido(trabalho: &Path, nome: &str) -> Result<PathBuf, String> {
    let raiz = trabalho.join(PEDIDOS);
    let erro = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    fs::create_dir_all(&raiz).map_err(|e| erro(&raiz, e))?;
    for n in 1..10_000 {
        let p = raiz.join(format!("{n:03}_{nome}"));
        match fs::create_dir(&p) {
            Ok(()) => return Ok(p),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(erro(&p, e)),
        }
    }
    Err("pedidos demais neste trabalho".into())
}

/// O que o programa de fora fica sabendo do trabalho em que roda.
pub struct Meio<'a> {
    /// A pasta do trabalho.
    pub pasta: &'a Path,
    pub versao: String,
    pub guia: &'a Guia,
    pub config: &'a Config,
    pub perfil: &'a Perfil,
    pub autorizado: Autorizacao,
    /// O que prende a figura e o que age nela, para quem recebe `fisica`.
    pub cargas: &'a Cargas,
}

/// O que a pessoa pediu ao programa.
struct Pedida<'a> {
    tipo: Tipo,
    /// Como foi escrita.
    zona: &'a Zona,
    /// A mesma área, já procurada na figura, quando alguém já procurou.
    achada: Option<&'a Zona>,
    parametros: &'a Value,
}

impl Plugin {
    fn pedido(&self, p: &Pedida) -> Value {
        self.com_oferta(json!({
            "plugin": self.ficha.nome,
            "tipo": p.tipo,
            "zona": p.zona.em_json(),
            "parametros": p.parametros,
        }))
    }

    /// Um programa que oferece várias coisas precisa saber qual delas é esta.
    pub(super) fn com_oferta(&self, mut pedido: Value) -> Value {
        if !self.ficha.oferta.is_empty() {
            pedido["oferta"] = json!(self.ficha.oferta);
        }
        pedido
    }

    /// Empacota a área, roda o programa e devolve o que ele respondeu.
    fn chamar(
        &self,
        cena: &Cena,
        p: &Pedida,
        m: &Meio,
    ) -> Result<(PathBuf, Resposta, Option<Pacote>), String> {
        self.liberar(p.tipo, p.parametros, m.autorizado)?;
        let recebe = &self.ficha.recebe;
        let fisica = recebe.contains(&Insumo::Fisica);
        if !fisica && !m.cargas.vazias() {
            return Err(format!(
                "{} não recebe área fixa, força nem queda",
                self.nome()
            ));
        }
        let pasta = pasta_do_pedido(m.pasta, &self.nome())?;
        // Quem só quer o corpo da figura não precisa de área nenhuma.
        let so_fisica = p.tipo == Tipo::Medida && *recebe == [Insumo::Fisica];
        let montar = || -> Result<Option<Pacote>, String> {
            let pacote = if so_fisica {
                None
            } else {
                let zona = match p.achada {
                    Some(z) => z.clone(),
                    None => m.guia.trocar(p.zona, cena)?,
                };
                let escolha = Escolha {
                    versao: &m.versao,
                    zona: &zona,
                    regioes: &m.guia.regioes,
                    partes: recebe,
                    vistas: &[],
                    lado: 512,
                };
                Some(empacotar(cena, &escolha, &pasta)?)
            };
            if fisica {
                let c = m.config.encaixes()?.conferir;
                empacotar_fisica(cena, m.perfil, &c, Some((m.cargas, m.guia)), &pasta)?;
            }
            Ok(pacote)
        };
        let pacote = montar().inspect_err(|_| {
            // Área errada não deixa pasta vazia para trás. Com algo dentro, ela fica.
            let _ = fs::remove_dir(&pasta);
        })?;
        // O programa recebe também o perfil, com o bloco `extra` de quem configurou.
        let mut pedido = self.pedido(p);
        pedido["perfil"] = json!(m.perfil);
        let r = self.rodar(&pasta, &pedido)?;
        Ok((pasta, r, pacote))
    }

    /// Tipo operação: a figura com o que o programa devolveu já no lugar. Quem chama confere.
    fn mudada(&self, cena: &Cena, p: &Pedida, m: &Meio) -> Result<Cena, String> {
        let (pasta, r, pacote) = self.chamar(cena, p, m)?;
        let pacote = pacote.ok_or("a proposta ficou sem o recorte")?;
        let mut cena = cena.clone();
        if r.formula.is_some() {
            if r.malha.is_some() || r.imagem.is_some() {
                let nome = self.nome();
                return Err(format!(
                    "{nome}: devolva a fórmula ou a malha, uma das duas"
                ));
            }
            let a = self.arquivo(&pasta, r.formula.as_ref(), "fórmula")?;
            let texto = fs::read_to_string(&a).map_err(|e| e.to_string())?;
            let lida = Formula::com_ditos(&texto).map_err(|e| format!("{}: {e}", self.nome()));
            let (nova, ditos) = lida?;
            let i = cena.peca(&pacote.encaixe.peca)?;
            let uso = Uso {
                perfil: m.perfil.clone(),
                encaixes: m.config.encaixes()?,
                medidas: Medidas::new(),
                pinceis: m.config.pinceis(),
            };
            let o = &mut cena.objetos[i];
            // Onde a peça está e o que nela é exato quem diz é o motor.
            let velha = o.formula.as_ref();
            let velha = velha.ok_or_else(|| format!("{} não é uma peça por fórmula", o.nome))?;
            let mut nova = Formula {
                lugar: velha.lugar,
                exatos: velha.exatos.clone(),
                margem_mm: velha.margem_mm,
                ..nova
            };
            nova.marcar_textos(Some(velha))
                .map_err(|e| format!("{}: {e}", self.nome()))?;
            let feita = o.com_formula(nova, &uso, &mut cena.materiais);
            feita.map_err(|e| ditos.no_erro(e))?;
            return Ok(cena);
        }
        if r.malha.is_some() || r.imagem.is_none() {
            let a = self.arquivo(&pasta, r.malha.as_ref(), "malha")?;
            let volta = arquivos::ler(&a, None)?.cena;
            cena = pacote.encaixe.aplicar(&cena, &volta.objetos[0].malha)?;
        }
        if r.imagem.is_some() {
            let a = self.arquivo(&pasta, r.imagem.as_ref(), "imagem")?;
            let i = pacote.imagem.ok_or("a peça não tem textura para trocar")?;
            cena.imagens[i].dados = fs::read(&a).map_err(|e| e.to_string())?;
        }
        Ok(cena)
    }

    /// A operação de fora no meio de um plano. O programa só vê as peças `alvo`. A zona vem
    /// como foi pedida e como o guia a achou.
    pub fn mudar(
        &self,
        cena: &mut Cena,
        alvo: &[usize],
        (zona, achada): (&Zona, &Zona),
        parametros: &Value,
        m: &Meio,
    ) -> Result<(), String> {
        let visivel: Vec<bool> = cena.objetos.iter().map(|o| o.visivel).collect();
        for (i, o) in cena.objetos.iter_mut().enumerate() {
            o.visivel &= alvo.contains(&i);
        }
        let p = Pedida {
            tipo: Tipo::Operacao,
            zona,
            achada: Some(achada),
            parametros,
        };
        let r = self.mudada(cena, &p, m);
        if let Ok(nova) = r.as_ref() {
            cena.clone_from(nova);
        }
        for (o, v) in cena.objetos.iter_mut().zip(visivel) {
            o.visivel = v;
        }
        r.map(|_| ())
    }
}

/// O que o plano de um plug-in pode dizer. O resto, como aceitar parede fina ou mudar a
/// configuração, é de quem é dono da figura.
const DO_PLANO: [&str; 5] = ["operacoes", "rotulo", "descricao", "zona", "zona_margem_mm"];

impl Plugin {
    /// Tipo pedido: o plano que o programa montou, ainda sem conferir operação nenhuma.
    pub fn planejar(
        &self,
        cena: &Cena,
        zona: &Zona,
        parametros: &Value,
        m: &Meio,
    ) -> Result<Value, String> {
        let p = Pedida {
            tipo: Tipo::Pedido,
            zona,
            achada: None,
            parametros,
        };
        let (_, r, _) = self.chamar(cena, &p, m)?;
        let nome = self.nome();
        let v = r
            .plano
            .ok_or(format!("{nome}: a resposta não trouxe o plano"))?;
        let v = match v {
            Value::Array(_) => json!({ "operacoes": v }),
            v => v,
        };
        let o = v
            .as_object()
            .ok_or(format!("{nome}: o plano precisa ser um objeto"))?;
        match o.keys().find(|k| !DO_PLANO.contains(&k.as_str())) {
            Some(k) => Err(format!(
                "{nome}: o plano dele traz {k}, que só o dono da figura decide"
            )),
            None => Ok(v),
        }
    }
}

/// A peça em que se testa o plug-in de fórmula: 20 mm de diâmetro e de altura.
fn cilindro() -> Result<Cena, String> {
    let f = r#"{"medidas": {"diametro": 20, "altura": 20}, "passos": [{"nome": "corpo",
        "forma": {"tipo": "cilindro", "diametro": "diametro", "altura": "altura"}}]}"#;
    let f = Formula::escrita(f)?;
    let mut c = Cena::de("Figura", f.gerar()?.malha);
    c.objetos[0].formula = Some(Box::new(f));
    Ok(c)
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
    fn pedida(&self, tipo: Tipo) -> Pedida<'_> {
        Pedida {
            tipo,
            zona: &self.zona,
            achada: None,
            parametros: &self.parametros,
        }
    }

    fn com_meio<T>(
        &self,
        s: &Sessao,
        faz: impl FnOnce(&Meio) -> Result<T, String>,
    ) -> Result<T, String> {
        let t = &s.trabalho;
        faz(&Meio {
            pasta: &t.pasta,
            versao: s.lugar(),
            guia: &t.guia()?,
            config: &t.config,
            perfil: &t.config.perfil(&t.ficha.perfil)?,
            autorizado: self.autorizado,
            cargas: &self.cargas,
        })
    }

    fn rodar(&self, s: &Sessao, tipo: Tipo) -> Result<(PathBuf, Resposta, Option<Pacote>), String> {
        self.com_meio(s, |m| self.plugin.chamar(s.cena(), &self.pedida(tipo), m))
    }

    /// Tipo operação: a proposta passa pela mesma conferência, trava e zona.
    pub fn propor(&self, s: &mut Sessao) -> Result<Resultado, String> {
        let (p, pedida) = (self.plugin, self.pedida(Tipo::Operacao));
        let feito = self.com_meio(s, |m| p.mudada(s.cena(), &pedida, m));
        let (pedido, assinatura) = (p.pedido(&pedida), p.assinatura(&self.parametros));
        match feito {
            Ok(cena) => s.propor(Proposta {
                nome: p.nome(),
                cena,
                zona: self.zona.clone(),
                margem: MARGEM,
                altera: p.ficha.devolve.clone(),
                mudanca_max_mm: p.ficha.mudanca_max_mm,
                pedido,
                plugin: Some(assinatura),
            }),
            Err(e) => Err(s.falhou(&p.nome(), e, &pedido, assinatura)),
        }
    }

    /// Tipo medida: uma nota, que fica no histórico.
    pub fn medir(&self, s: &mut Sessao) -> Result<Nota, String> {
        let nome = self.plugin.nome();
        let (pasta, r, _) = self.rodar(s, Tipo::Medida)?;
        let valor = r.nota.filter(|n| n.is_finite());
        if let Some(x) = &r.pior {
            s.cena()
                .peca(&x.peca)
                .map_err(|e| format!("{nome}: pior: {e}"))?;
        }
        let mapas = if r.valores.is_some() {
            let a = self.plugin.arquivo(&pasta, r.valores.as_ref(), "valores")?;
            let l = pintar_valores(s.cena(), &a, &r.unidade, &pasta)
                .map_err(|e| format!("{nome}: {e}"))?;
            let onde = pasta.file_name().unwrap_or_default().to_string_lossy();
            l.iter().map(|n| format!("{PEDIDOS}/{onde}/{n}")).collect()
        } else {
            vec![]
        };
        let nota = Nota {
            valor: valor.ok_or(format!("{nome}: a resposta não trouxe a nota"))?,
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
                self.plugin.nome(),
                f.mudanca_max_mm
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
            &self.com_oferta(json!({"tipo": "arquivo", "acao": "ler", "entrada": copia})),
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
        let r = self.rodar(pasta, &self.com_oferta(pedido))?;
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
            Err(format!("{} não {verbo} .{e}, só: {l}", self.nome()))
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
        // Quem trabalha com fórmula ganha um cilindro por fórmula, no lugar da bola.
        let por_formula = self.ficha.recebe.contains(&Insumo::Formula);
        let amostra = if por_formula {
            cilindro()?
        } else {
            bola.clone()
        };
        let mut s = Sessao::abrir(Trabalho::criar(&pasta.join("teste"), ficha, &amostra)?)?;
        let topo = Forma::Esfera {
            centro: [0.0, 0.0, 20.0],
            raio: 5.0,
        };
        let c = Chamado {
            plugin: self,
            zona: if por_formula {
                Zona::Tudo
            } else {
                Zona::Forma(topo)
            },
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
            Tipo::Pedido => {
                let monta = |m: &Meio| self.planejar(s.cena(), &c.zona, &c.parametros, m);
                let mut plano = c.com_meio(&s, monta)?;
                if plano["zona"].is_null() {
                    plano["zona"] = c.zona.em_json();
                }
                let r = s.tentar(&Plano::ler_com(&plano, &s.trabalho.config)?)?;
                if r.motivos.is_empty() {
                    let l: Vec<&str> = r.medidas.iter().map(|m| m.0.as_str()).collect();
                    Ok(format!("montou um plano que passa: {}", l.join(", ")))
                } else {
                    Err(format!("o plano dele não passa: {}", r.motivos.join("; ")))
                }
            }
            Tipo::Detector | Tipo::Validador => {
                let pedido = Examinador {
                    nome: self.nome(),
                    parametros: Some(c.parametros.clone()),
                };
                let config = Config::padrao();
                let olhar = Olhar {
                    pasta,
                    perfil: &config.perfil(&config.perfil_padrao())?,
                    regras: &config.regras()?,
                    autorizado: a,
                };
                let l = self.examinar(&bola, &pedido, &olhar)?;
                Ok(format!("olhou a bola e achou {} problema(s)", l.len()))
            }
            Tipo::Alvo | Tipo::Arquivo => c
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
