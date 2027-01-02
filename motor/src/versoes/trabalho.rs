//! Um trabalho: uma figura, as versões dela e tudo que já se tentou.
//!
//! Na pasta ficam `v00.mixer`, `v01.mixer`... (que nunca mudam), `trabalho.json`,
//! `estado.json` (em que versão estamos), `historico.jsonl` (só cresce),
//! `regioes.json`, `mapa.json` (as partes e os nomes delas), `travas.json`,
//! `medidas.json`, `mixer/` (a configuração só deste trabalho) e `configs/` (os números
//! com que cada versão foi feita).

use crate::{
    Cena, arquivos,
    camadas::{Config, PASTA},
    conferencia::{Conferencia, Trava},
    data::agora,
    figura::{self, Figura},
    guia::Guia,
    livre::Livre,
    mapa::Mapa,
    medida::{Medida, Medidas},
    plugin::{Alvo, Nota},
    regiao::{Regioes, ler_regioes},
    revisao::Criterio,
    terreno::Terreno,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

/// Depois de tantas versões em fila, a próxima é guardada inteira. Assim abrir
/// uma versão nunca exige ler muitas.
const FILA: u32 = 8;

/// Arquivo das partes e dos nomes, na pasta do trabalho.
pub const MAPA: &str = "mapa.json";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ficha {
    pub nome: String,
    /// Arquivo de onde a figura veio.
    pub entrada: String,
    /// Nome em `perfis.json`.
    pub perfil: String,
    #[serde(default)]
    pub estilo: String,
    #[serde(default)]
    pub criterio: Criterio,
    pub criado_em: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Estado {
    pub atual: String,
    /// Versões desfeitas, da mais antiga para a última desfeita.
    pub refazer: Vec<String>,
    /// O que a sessão fez e ainda não virou versão.
    pub rascunho: Option<Rascunho>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rascunho {
    pub passos: Vec<Passo>,
    /// Quantos valem; os outros foram desfeitos.
    pub feitos: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Passo {
    pub arquivo: String,
    pub nome: String,
    pub descricao: String,
    pub tentativa: usize,
    /// O que o pedido mudou na configuração, só para ele.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<Value>,
    /// O motivo de quem aceitou uma recusa neste passo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forcada: Option<String>,
    /// As peças que este passo mudou aceitando parede fina.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parede_em: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Versao {
    pub versao: String,
    pub base: Option<String>,
    pub rotulo: String,
    pub descricao: String,
    /// Números das tentativas que deram nesta versão.
    pub tentativas: Vec<usize>,
    /// Os números com que foi feita: o nome do arquivo em `configs/`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<String>,
    /// O arquivo da figura que valia, já somado com os modelos: o nome dele em `figuras/`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub figura: Option<String>,
    /// Feita aceitando uma recusa, com o motivo. Só se exporta com a parede dela aceita.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forcada: Option<String>,
}

/// O que se diz de uma versão nova, além da figura.
#[derive(Clone, Debug, Default)]
pub struct Nova<'a> {
    pub base: Option<&'a str>,
    pub rotulo: &'a str,
    pub descricao: &'a str,
    pub tentativas: Vec<usize>,
    pub forcada: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fim {
    Aceita,
    Recusada,
    /// O pedido estava errado e nem começou.
    Erro,
}

/// Um pedido e o que deu, inclusive quando não deu certo.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tentativa {
    pub numero: usize,
    pub base: String,
    pub pedido: Value,
    /// Ficha e parâmetros, quando quem propôs foi um plug-in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<Value>,
    /// O mesmo de cada operação de fora que um plano usou.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plugins: Vec<Value>,
    /// Só experiência, sem intenção de gravar.
    #[serde(default)]
    pub ensaio: bool,
    pub resultado: Fim,
    pub motivos: Vec<String>,
    /// Operação e o que ela mudou, em números.
    pub medidas: Vec<(String, Conferencia)>,
    pub segundos: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "evento", rename_all = "snake_case")]
pub enum Evento {
    Versao(Versao),
    Tentativa(Box<Tentativa>),
    Descarte {
        versao: String,
        motivo: String,
    },
    Julgamento {
        versao: String,
        aprovada: bool,
        motivo: String,
    },
    Trava {
        nome: String,
        motivo: String,
    },
    Liberacao {
        nome: String,
        motivo: String,
    },
    Exportacao {
        versao: String,
        arquivos: Vec<String>,
        forcada: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        config: Option<String>,
    },
    Nota {
        versao: String,
        plugin: Value,
        nota: Nota,
    },
    Alvo {
        plugin: Value,
        alvo: Alvo,
    },
}

impl Evento {
    /// Uma linha para gente ler.
    pub fn resumo(&self) -> String {
        match self {
            Self::Versao(v) => {
                let f = v.forcada.as_ref();
                let f = f.map_or(String::new(), |m| format!(" (forçada: {m})"));
                format!("{} gravada: {}{f}", v.versao, v.rotulo)
            }
            Self::Tentativa(t) => format!(
                "tentativa {}{}: {}",
                t.numero,
                if t.ensaio { " (ensaio)" } else { "" },
                match t.resultado {
                    Fim::Aceita => "aceita".into(),
                    _ => format!("recusada: {}", t.motivos.join("; ")),
                }
            ),
            Self::Descarte { versao, motivo } => format!("{versao} descartada: {motivo}"),
            Self::Julgamento {
                versao,
                aprovada,
                motivo,
            } => {
                let fim = if *aprovada { "aprovada" } else { "reprovada" };
                format!("{versao} {fim}: {motivo}")
            }
            Self::Trava { nome, motivo } => format!("área {nome} travada: {motivo}"),
            Self::Liberacao { nome, motivo } => format!("área {nome} liberada: {motivo}"),
            Self::Exportacao {
                versao, arquivos, ..
            } => format!("{versao} exportada: {}", arquivos.join(", ")),
            Self::Nota { versao, nota, .. } => {
                format!("{versao} teve nota {} {}", nota.valor, nota.unidade)
            }
            Self::Alvo { alvo, .. } => format!("alvo novo: {}", alvo.arquivo),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Linha {
    pub em: String,
    #[serde(flatten)]
    pub evento: Evento,
}

pub struct Trabalho {
    pub pasta: PathBuf,
    pub ficha: Ficha,
    pub estado: Estado,
    pub historico: Vec<Linha>,
    /// O que foi consertado ou estranhado ao abrir.
    pub avisos: Vec<String>,
    /// A do motor, a do projeto e a da pasta `mixer` deste trabalho.
    pub config: Config,
    /// Enquanto existir, nenhum outro comando mexe no trabalho.
    trava: Option<File>,
}

fn erro(arquivo: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| format!("{}: {e}", arquivo.display())
}

/// Lê um JSON. Arquivo que não existe vale o padrão.
pub fn ler_json<T: DeserializeOwned + Default>(arquivo: &Path) -> Result<T, String> {
    match fs::read(arquivo) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("{}: {e}", arquivo.display())),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(erro(arquivo)(e)),
    }
}

/// Grava ao lado e troca o nome no fim: se a luz cair, fica o antigo inteiro.
pub fn gravar_json<T: Serialize>(arquivo: &Path, valor: &T) -> Result<(), String> {
    let texto = serde_json::to_string_pretty(valor).map_err(|e| e.to_string())?;
    let parcial = arquivo.with_added_extension("parcial");
    let fazer = || {
        let mut f = File::create(&parcial)?;
        f.write_all(texto.as_bytes())?;
        f.sync_all()?;
        fs::rename(&parcial, arquivo)
    };
    fazer().map_err(erro(arquivo))
}

fn numero(versao: &str) -> Option<u32> {
    let n = versao.strip_prefix('v')?;
    (n.len() >= 2 && n.bytes().all(|b| b.is_ascii_digit())).then(|| n.parse().ok())?
}

impl Trabalho {
    /// Começa do zero: a `v00` não tem peça nenhuma, e a primeira vem de um pedido.
    pub fn criar_vazio(pasta: &Path, ficha: Ficha, config: &Config) -> Result<Self, String> {
        Self::criar_com(pasta, ficha, &Cena::default(), config)
    }

    /// Começa um trabalho com a figura em `v00`. A pasta não pode ter outro.
    pub fn criar(pasta: &Path, ficha: Ficha, cena: &Cena) -> Result<Self, String> {
        Self::criar_com(pasta, ficha, cena, &Config::padrao())
    }

    /// Com a configuração do projeto de quem usa.
    pub fn criar_com(
        pasta: &Path,
        mut ficha: Ficha,
        cena: &Cena,
        config: &Config,
    ) -> Result<Self, String> {
        let config = config.com_pasta("trabalho", &pasta.join(PASTA))?;
        config.perfil(&ficha.perfil)?;
        if pasta.join("trabalho.json").exists() {
            return Err(format!("{}: já existe um trabalho aqui", pasta.display()));
        }
        fs::create_dir_all(pasta).map_err(erro(pasta))?;
        ficha.criado_em = agora();
        let mut t = Self {
            pasta: pasta.into(),
            estado: Estado::default(),
            historico: vec![],
            avisos: vec![],
            config,
            trava: Some(trancar(pasta)?),
            ficha,
        };
        let descricao = match t.ficha.entrada.as_str() {
            "" => "começou do zero".to_owned(),
            e => format!("veio de {e}"),
        };
        t.gravar(cena, None, "base", &descricao, vec![])?;
        // Sem peça não há o que dividir: o mapa se faz quando alguém pedir as partes.
        if cena.triangulos() > 0 {
            let posta = cena.toda_no_lugar();
            match Mapa::novo(&Terreno::novo(&posta)) {
                Ok(m) => gravar_json(&t.pasta.join(MAPA), &m)?,
                Err(e) => t
                    .avisos
                    .push(format!("não deu para dividir em partes: {e}")),
            }
        }
        // Por último: sem este arquivo a pasta ainda não é um trabalho.
        gravar_json(&t.pasta.join("trabalho.json"), &t.ficha)?;
        Ok(t)
    }

    /// Só para olhar. Não conserta nada e não impede outro comando.
    pub fn olhar(pasta: &Path) -> Result<Self, String> {
        Self::olhar_com(pasta, &Config::padrao())
    }

    pub fn olhar_com(pasta: &Path, config: &Config) -> Result<Self, String> {
        let a = pasta.join("trabalho.json");
        let b = fs::read(&a).map_err(|e| match e.kind() {
            ErrorKind::NotFound => format!("{}: não há trabalho aqui", pasta.display()),
            _ => erro(&a)(e),
        })?;
        let mut t = Self {
            pasta: pasta.into(),
            ficha: serde_json::from_slice(&b).map_err(|e| format!("{}: {e}", a.display()))?,
            estado: Estado::default(),
            historico: vec![],
            avisos: vec![],
            config: config.com_pasta("trabalho", &pasta.join(PASTA))?,
            trava: None,
        };
        t.ler_historico()?;
        match ler_json::<Estado>(&pasta.join("estado.json")) {
            Ok(e) if t.arquivo(&e.atual).is_ok() => t.estado = e,
            _ => {
                let ultima = t.versoes().rfind(|v| t.descarte(&v.versao).is_none());
                let ultima = ultima.map(|v| v.versao.clone());
                t.estado.atual = ultima.ok_or("o trabalho não tem nenhuma versão")?;
                let aviso = format!("estado.json perdido: voltei para a {}", t.estado.atual);
                t.avisos.push(aviso);
            }
        }
        Ok(t)
    }

    /// Para mexer. Conserta o que uma queda de luz deixou pela metade.
    pub fn abrir(pasta: &Path) -> Result<Self, String> {
        Self::abrir_com(pasta, &Config::padrao())
    }

    pub fn abrir_com(pasta: &Path, config: &Config) -> Result<Self, String> {
        Self::olhar_com(pasta, config)?;
        let trava = trancar(pasta)?;
        for a in arquivos_de(pasta)? {
            if a.ends_with(".parcial") {
                let a = pasta.join(a);
                fs::remove_file(&a).map_err(erro(&a))?;
            }
        }
        // De novo, agora que ninguém mais mexe.
        let mut t = Self::olhar_com(pasta, config)?;
        t.trava = Some(trava);
        for a in arquivos_de(pasta)? {
            let Some(v) = a.strip_suffix(".mixer").filter(|v| numero(v).is_some()) else {
                continue;
            };
            if t.versoes().any(|x| x.versao == v) {
                continue;
            }
            // A versão ficou pronta, mas faltou anotar.
            let base = arquivos::base_de(&pasta.join(&a))?;
            t.anotar(Evento::Versao(Versao {
                versao: v.into(),
                base: base.map(|b| b.0.trim_end_matches(".mixer").to_owned()),
                rotulo: "recuperada".into(),
                descricao: "o computador parou antes de anotar esta versão".into(),
                tentativas: vec![],
                config: None,
                figura: None,
                forcada: None,
            }))?;
            t.avisos
                .push(format!("recuperei a {v}, que não estava anotada"));
        }
        Ok(t)
    }

    fn ler_historico(&mut self) -> Result<(), String> {
        let a = self.pasta.join("historico.jsonl");
        let texto = match fs::read(&a) {
            Ok(b) => String::from_utf8_lossy(&b).into_owned(),
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(erro(&a)(e)),
        };
        let mut ruins = 0;
        for l in texto.lines().filter(|l| !l.trim().is_empty()) {
            match serde_json::from_str(l) {
                Ok(l) => self.historico.push(l),
                Err(_) => ruins += 1,
            }
        }
        if ruins > 0 {
            let aviso = format!("{ruins} linha(s) estragada(s) no histórico, que pulei");
            self.avisos.push(aviso);
        }
        Ok(())
    }

    pub fn anotar(&mut self, evento: Evento) -> Result<(), String> {
        let linha = Linha {
            em: agora(),
            evento,
        };
        let texto = serde_json::to_string(&linha).map_err(|e| e.to_string())?;
        let a = self.pasta.join("historico.jsonl");
        let fazer = || {
            // Se a última linha ficou pela metade, esta começa em outra.
            let inteiro = fs::read(&a).is_ok_and(|b| b.is_empty() || b.ends_with(b"\n"));
            let quebra = if inteiro || !a.exists() { "" } else { "\n" };
            let mut f = OpenOptions::new().create(true).append(true).open(&a)?;
            f.write_all(format!("{quebra}{texto}\n").as_bytes())?;
            f.sync_all()
        };
        fazer().map_err(erro(&a))?;
        self.historico.push(linha);
        Ok(())
    }

    pub fn versoes(&self) -> impl DoubleEndedIterator<Item = &Versao> {
        self.historico.iter().filter_map(|l| match &l.evento {
            Evento::Versao(v) => Some(v),
            _ => None,
        })
    }

    pub fn tentativas(&self) -> impl DoubleEndedIterator<Item = &Tentativa> {
        self.historico.iter().filter_map(|l| match &l.evento {
            Evento::Tentativa(t) => Some(&**t),
            _ => None,
        })
    }

    pub fn versao(&self, nome: &str) -> Result<&Versao, String> {
        self.versoes().find(|v| v.versao == nome).ok_or_else(|| {
            let n = self.versoes().count();
            let ultima = self.versoes().last().map_or("nenhuma", |v| &v.versao);
            format!(
                "não há {nome} em {}: são {n}, até a {ultima}",
                self.ficha.nome
            )
        })
    }

    /// Motivo do descarte, se a versão foi descartada.
    pub fn descarte(&self, versao: &str) -> Option<&str> {
        self.historico.iter().rev().find_map(|l| match &l.evento {
            Evento::Descarte { versao: v, motivo } if v == versao => Some(motivo.as_str()),
            _ => None,
        })
    }

    /// Último julgamento da versão: se foi aprovada e por quê.
    pub fn julgamento(&self, versao: &str) -> Option<(bool, &str)> {
        self.historico.iter().rev().find_map(|l| match &l.evento {
            Evento::Julgamento {
                versao: v,
                aprovada,
                motivo,
            } if v == versao => Some((*aprovada, motivo.as_str())),
            _ => None,
        })
    }

    pub fn arquivo(&self, versao: &str) -> Result<PathBuf, String> {
        numero(versao).ok_or_else(|| format!("{versao} não é uma versão, como v03"))?;
        let a = self.pasta.join(format!("{versao}.mixer"));
        if a.exists() {
            Ok(a)
        } else {
            Err(format!("{}: não existe", a.display()))
        }
    }

    pub fn cena(&self, versao: &str) -> Result<Cena, String> {
        Ok(arquivos::ler(&self.arquivo(versao)?, None)?.cena)
    }

    /// Como [`Trabalho::cena`], para quem aguenta a figura sem peça de quem começou do zero.
    pub fn cena_ou_vazia(&self, versao: &str) -> Result<Cena, String> {
        Ok(arquivos::ler_ou_vazia(&self.arquivo(versao)?, None)?.cena)
    }

    pub fn regioes(&self) -> Result<Regioes, String> {
        ler_regioes(&self.pasta.join("regioes.json"))
    }

    /// As partes da figura, com os nomes que valem para todas as versões.
    pub fn mapa(&self) -> Result<Option<Mapa>, String> {
        Mapa::ler(&self.pasta.join(MAPA))
    }

    pub fn guia(&self) -> Result<Guia, String> {
        Ok(Guia {
            regioes: self.regioes()?,
            mapa: self.mapa()?,
            livres: self.livres()?,
            buscas: BTreeMap::new(),
        })
    }

    /// O que nenhuma operação pode invadir.
    pub fn livres(&self) -> Result<BTreeMap<String, Livre>, String> {
        ler_json(&self.pasta.join("livres.json"))
    }

    /// Põe ou, com `None`, tira uma zona livre.
    pub fn deixar_livre(&self, nome: &str, l: Option<Livre>) -> Result<(), String> {
        let mut todas = self.livres()?;
        match l {
            Some(l) => {
                l.verificar()?;
                todas.insert(nome.into(), l);
            }
            None if todas.remove(nome).is_none() => {
                return Err(format!("não há zona livre {nome}"));
            }
            None => {}
        }
        gravar_json(&self.pasta.join("livres.json"), &todas)
    }

    pub fn travas(&self) -> Result<BTreeMap<String, Trava>, String> {
        ler_json(&self.pasta.join("travas.json"))
    }

    pub fn medidas(&self) -> Result<Medidas, String> {
        ler_json(&self.pasta.join("medidas.json"))
    }

    pub fn anotar_medida(&self, nome: &str, m: Medida) -> Result<(), String> {
        let mut todas = self.medidas()?;
        todas.insert(nome.into(), m);
        gravar_json(&self.pasta.join("medidas.json"), &todas)
    }

    pub fn guardar_ficha(&self) -> Result<(), String> {
        gravar_json(&self.pasta.join("trabalho.json"), &self.ficha)
    }

    pub fn guardar_estado(&self) -> Result<(), String> {
        gravar_json(&self.pasta.join("estado.json"), &self.estado)
    }

    /// Grava `cena` em `nome`, guardando só o que mudou de `base` quando dá.
    pub(crate) fn guardar(
        &self,
        cena: &Cena,
        nome: &str,
        base: Option<&str>,
    ) -> Result<(), String> {
        let a = self.pasta.join(nome);
        if let Some(b) = base {
            let b = self.pasta.join(b);
            if arquivos::base_de(&b)?.map_or(0, |b| b.1) + 1 < FILA {
                let cena_base = arquivos::ler_ou_vazia(&b, None)?.cena;
                return arquivos::gravar_sobre(cena, &a, &b, &cena_base);
            }
        }
        arquivos::gravar(cena, &a).map(|_| ())
    }

    /// Guarda os números da configuração, uma vez só cada conjunto, e diz o nome dele.
    pub fn guardar_config(&self, config: &Config) -> Result<String, String> {
        let nome = config.digital(&self.ficha.perfil)?;
        let a = self.pasta.join("configs").join(format!("{nome}.json"));
        if !a.exists() {
            fs::create_dir_all(self.pasta.join("configs")).map_err(erro(&a))?;
            gravar_json(&a, &config.guardada(&self.ficha.perfil)?)?;
        }
        Ok(nome)
    }

    /// Os números com que a versão foi entregue da última vez ou, sem entrega, com que foi
    /// feita. `None` na versão de antes de isto existir.
    pub fn config_da(&self, versao: &str) -> Result<Option<Config>, String> {
        let entrega = self.historico.iter().rev().find_map(|l| match &l.evento {
            Evento::Exportacao {
                versao: v, config, ..
            } if v == versao => config.clone(),
            _ => None,
        });
        let Some(nome) = entrega.or_else(|| self.versao(versao).ok()?.config.clone()) else {
            return Ok(None);
        };
        let v: Value = ler_json(&self.pasta.join("configs").join(format!("{nome}.json")))?;
        self.config.de_guardada(&v).map(Some)
    }

    /// O arquivo da figura deste trabalho, somado com os modelos da casa que ele usa.
    pub fn figura(&self) -> Result<Option<Figura>, String> {
        let a = self.pasta.join(figura::ARQUIVO);
        match fs::read_to_string(&a) {
            Ok(t) => self
                .somar_modelos(&t, &mut vec![])
                .map(Some)
                .map_err(|e| format!("{}: {e}", a.display())),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(erro(&a)(e)),
        }
    }

    /// `dentro`: os modelos que já se está lendo, para um não usar a si mesmo.
    fn somar_modelos(&self, texto: &str, dentro: &mut Vec<String>) -> Result<Figura, String> {
        let mut f = Figura::ler(texto)?;
        // O último escrito vale mais, e a figura vale mais do que todos.
        for nome in f.usa.clone().into_iter().rev() {
            if dentro.contains(&nome) {
                return Err(format!("o modelo {nome} usa a si mesmo"));
            }
            let arquivo = format!("{nome}.txt");
            let a = self
                .config
                .figuras()
                .map(|p| p.join(&arquivo))
                .find(|a| a.is_file());
            let a = a.ok_or_else(|| {
                format!(
                    "não achei o modelo da casa {nome}: ele fica em {}/{}/{arquivo}, na pasta da \
                 configuração",
                    PASTA,
                    figura::MODELOS
                )
            })?;
            let t = fs::read_to_string(&a).map_err(erro(&a))?;
            dentro.push(nome.clone());
            let base = self.somar_modelos(&t, dentro);
            dentro.pop();
            f = f.sobre(&nome, &base.map_err(|e| format!("modelo {nome}: {e}"))?);
        }
        Ok(f)
    }

    /// Guarda o texto que vale agora, uma vez só cada um, e diz o nome dele.
    fn guardar_figura(&self) -> Result<Option<String>, String> {
        let Some(f) = self.figura()? else {
            return Ok(None);
        };
        let texto = f.sem_origem().escrever(false);
        let nome = arquivos::digital([&texto]);
        let a = self.pasta.join(figura::MODELOS).join(format!("{nome}.txt"));
        if !a.exists() {
            fs::create_dir_all(self.pasta.join(figura::MODELOS)).map_err(erro(&a))?;
            fs::write(&a, texto).map_err(erro(&a))?;
        }
        Ok(Some(nome))
    }

    /// O arquivo da figura que valia nesta versão. O que muda depois não muda a entrega dela.
    pub fn figura_da(&self, versao: &str) -> Result<Option<Figura>, String> {
        let Some(nome) = &self.versao(versao)?.figura else {
            return Ok(None);
        };
        let a = self.pasta.join(figura::MODELOS).join(format!("{nome}.txt"));
        let t = fs::read_to_string(&a).map_err(erro(&a))?;
        Figura::ler(&t)
            .map(Some)
            .map_err(|e| format!("{}: {e}", a.display()))
    }

    /// Cria a próxima versão e passa a trabalhar nela. As outras não mudam.
    pub fn gravar(
        &mut self,
        cena: &Cena,
        base: Option<&str>,
        rotulo: &str,
        descricao: &str,
        tentativas: Vec<usize>,
    ) -> Result<String, String> {
        let config = self.config.clone();
        let n = Nova {
            base,
            rotulo,
            descricao,
            tentativas,
            forcada: None,
        };
        self.gravar_com(&config, cena, n)
    }

    /// Como [`Trabalho::gravar`], com os números que valeram nesta versão.
    pub fn gravar_com(&mut self, config: &Config, cena: &Cena, n: Nova) -> Result<String, String> {
        let base = n.base;
        // Conta também os arquivos: um pode ter ficado sem anotação.
        let no_disco = arquivos_de(&self.pasta)?;
        let no_disco = no_disco
            .iter()
            .filter_map(|a| numero(a.strip_suffix(".mixer")?));
        let maior = self
            .versoes()
            .filter_map(|v| numero(&v.versao))
            .chain(no_disco)
            .max();
        let versao = format!("v{:02}", maior.map_or(0, |n| n + 1));
        let nome = format!("{versao}.mixer");
        self.guardar(cena, &nome, base.map(|b| format!("{b}.mixer")).as_deref())?;
        // Nem por engano alguém escreve por cima.
        let a = self.pasta.join(&nome);
        let mut p = fs::metadata(&a).map_err(erro(&a))?.permissions();
        p.set_readonly(true);
        fs::set_permissions(&a, p).map_err(erro(&a))?;
        let config = Some(self.guardar_config(config)?);
        let figura = self.guardar_figura()?;
        self.anotar(Evento::Versao(Versao {
            versao: versao.clone(),
            base: base.map(str::to_owned),
            rotulo: n.rotulo.into(),
            descricao: n.descricao.into(),
            tentativas: n.tentativas,
            config,
            figura,
            forcada: n.forcada,
        }))?;
        self.estado.atual.clone_from(&versao);
        self.estado.refazer.clear();
        self.guardar_estado()?;
        Ok(versao)
    }

    /// Volta para a versão de onde a atual veio. Nada é apagado.
    pub fn desfazer(&mut self) -> Result<String, String> {
        let atual = self.estado.atual.clone();
        let base = self.versao(&atual)?.base.clone();
        let base = base.ok_or(format!("a {atual} é a primeira: não há o que desfazer"))?;
        self.estado.refazer.push(atual);
        self.estado.atual.clone_from(&base);
        self.guardar_estado()?;
        Ok(base)
    }

    /// Passa a trabalhar em outra versão, que pode estar em outro ramo. Só vai
    /// para o disco quando algo for gravado: olhar uma versão, ou ter o pedido
    /// recusado, não muda qual é a atual.
    pub fn ir(&mut self, versao: &str) -> Result<(), String> {
        self.versao(versao)?;
        if self.estado.atual != versao {
            self.sem_rascunho()?;
            self.estado.atual = versao.into();
            self.estado.refazer.clear();
        }
        Ok(())
    }

    /// Recusa se houver rascunho: ele se perderia calado.
    pub fn sem_rascunho(&self) -> Result<(), String> {
        let Some(r) = &self.estado.rascunho else {
            return Ok(());
        };
        Err(format!(
            "há um rascunho de {} passo(s) sobre a {} que não virou versão. \
             Recupere com `sessao` ou apague com `descartar NOME rascunho`",
            r.feitos, self.estado.atual
        ))
    }

    /// Cada tentativa e o que se decidiu sobre ela: aprovada, reprovada ou, sem
    /// julgamento, `None`. É o que serve para calibrar e treinar por fora.
    pub fn tentativas_julgadas(&self) -> Vec<(&Tentativa, Option<bool>)> {
        let fim = |t: &Tentativa| {
            let v = self.versoes().find(|v| v.tentativas.contains(&t.numero))?;
            let descartada = self.descarte(&v.versao).map(|_| false);
            descartada.or_else(|| self.julgamento(&v.versao).map(|j| j.0))
        };
        self.tentativas().map(|t| (t, fim(t))).collect()
    }

    pub fn refazer(&mut self) -> Result<String, String> {
        let v = self.estado.refazer.pop().ok_or("não há o que refazer")?;
        self.estado.atual.clone_from(&v);
        self.guardar_estado()?;
        Ok(v)
    }

    /// Marca a versão como abandonada. O arquivo continua lá.
    pub fn descartar(&mut self, versao: &str, motivo: &str) -> Result<(), String> {
        let base = self.versao(versao)?.base.clone();
        if self.descarte(versao).is_some() {
            return Err(format!("a {versao} já foi descartada"));
        }
        let base = base.ok_or("a primeira versão não se descarta")?;
        self.anotar(Evento::Descarte {
            versao: versao.into(),
            motivo: motivo.into(),
        })?;
        self.estado.refazer.retain(|v| v != versao);
        if self.estado.atual == versao {
            self.estado.atual = base;
        }
        self.guardar_estado()
    }

    pub fn julgar(&mut self, versao: &str, aprovada: bool, motivo: &str) -> Result<(), String> {
        self.versao(versao)?;
        self.anotar(Evento::Julgamento {
            versao: versao.into(),
            aprovada,
            motivo: motivo.into(),
        })
    }

    /// Protege uma área. A área precisa existir na versão dela.
    pub fn travar(&mut self, nome: &str, mut t: Trava) -> Result<(), String> {
        let mut todas = self.travas()?;
        if todas.contains_key(nome) {
            return Err(format!("já há uma área travada com o nome {nome}"));
        }
        let cena = self.cena(&t.versao)?.toda_no_lugar();
        t.area.criada_com = Some(t.area.achar(&cena)?.tamanho);
        let motivo = t.motivo.clone();
        todas.insert(nome.into(), t);
        gravar_json(&self.pasta.join("travas.json"), &todas)?;
        self.anotar(Evento::Trava {
            nome: nome.into(),
            motivo,
        })
    }

    /// Ordem explícita para poder mudar uma área travada.
    pub fn aceitar_zona(&mut self, nome: &str, motivo: &str) -> Result<Trava, String> {
        if motivo.trim().is_empty() {
            return Err("diga o motivo".into());
        }
        let mut todas = self.travas()?;
        let t = todas.remove(nome).ok_or_else(|| {
            let l: Vec<&str> = todas.keys().map(String::as_str).collect();
            let l = if l.is_empty() {
                "nenhuma".into()
            } else {
                l.join(", ")
            };
            format!("não há área travada {nome}. Existem: {l}")
        })?;
        gravar_json(&self.pasta.join("travas.json"), &todas)?;
        self.anotar(Evento::Liberacao {
            nome: nome.into(),
            motivo: motivo.into(),
        })?;
        Ok(t)
    }

    /// Apaga os passos que não viraram versão.
    pub fn apagar_rascunho(&mut self) -> Result<usize, String> {
        let n = self.estado.rascunho.take().map_or(0, |r| r.passos.len());
        self.guardar_estado()?;
        for a in arquivos_de(&self.pasta)? {
            if a.starts_with("rascunho_") {
                let a = self.pasta.join(a);
                fs::remove_file(&a).map_err(erro(&a))?;
            }
        }
        Ok(n)
    }
}

fn trancar(pasta: &Path) -> Result<File, String> {
    let a = pasta.join(".em_uso");
    let f = File::create(&a).map_err(erro(&a))?;
    // Um programa que está nascendo leva a trava junto por um instante; quem está
    // mesmo mexendo no trabalho fica com ela por mais tempo.
    for _ in 0..20 {
        if f.try_lock().is_ok() {
            return Ok(f);
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    Err(format!(
        "{}: outro comando está mexendo neste trabalho",
        pasta.display()
    ))
}

fn arquivos_de(pasta: &Path) -> Result<Vec<String>, String> {
    let mut l: Vec<String> = fs::read_dir(pasta)
        .map_err(erro(pasta))?
        .filter_map(|i| i.ok()?.file_name().into_string().ok())
        .collect();
    l.sort();
    Ok(l)
}
