//! A conferência de um projeto inteiro num pedido só: cada peça como vai para a mesa, cada
//! encaixe com a contraparte dele e o que não pode ser invadido. Um arquivo, um veredito.

use super::{
    caminho::{Como, Mao, Saida, soltar},
    entre::{Entre, Pronta, codigo, conferir_prontas, cruza, vizinhas},
    fase::{Filete, conferir_rosca},
};
use crate::{
    Arvore, Cena, Malha, Mesa,
    analise::{Relatorio, Roscas},
    arquivos,
    camadas::Config,
    encaixe::{Encaixes, Gira, Proprio, Rigor},
    exame::Exame,
    guia::Guia,
    impressao::DeRosca,
    imprimir::Achado,
    perfil::Perfil,
    plugin::Autorizacao,
    regra::Forca,
    regras::fora_do_limite,
    trabalho::Trabalho,
};
use glam::{DQuat, DVec3, EulerRot};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, btree_map::Entry},
    path::Path,
};

/// O formato que este motor lê.
pub const FORMATO: u32 = 1;

/// O arquivo do projeto. Os caminhos partem da pasta dele.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Projeto {
    pub formato: u32,
    /// O de toda peça que não disser outro.
    #[serde(default)]
    pub perfil: Option<String>,
    pub pecas: BTreeMap<String, PecaDoProjeto>,
    /// O objeto real em que a peça encaixa, modelado das medidas.
    #[serde(default)]
    pub contrapartes: BTreeMap<String, Modelo>,
    /// O que nenhuma peça pode invadir.
    #[serde(default)]
    pub zonas_livres: BTreeMap<String, Modelo>,
    #[serde(default)]
    pub encaixes: Vec<Encaixe>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Modelo {
    #[serde(default)]
    pub stl: Option<String>,
    /// No lugar de `stl`: a pasta de um trabalho, a peça dele e, se não for a de agora, a versão.
    #[serde(default)]
    pub trabalho: Option<String>,
    #[serde(default)]
    pub peca: Option<String>,
    #[serde(default)]
    pub versao: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PecaDoProjeto {
    #[serde(default)]
    pub stl: Option<String>,
    /// No lugar de `stl`: a pasta de um trabalho, a peça dele e, se não for a de agora, a versão.
    #[serde(default)]
    pub trabalho: Option<String>,
    #[serde(default)]
    pub peca: Option<String>,
    #[serde(default)]
    pub versao: Option<String>,
    #[serde(default)]
    pub perfil: Option<String>,
    /// Só serve quando um único perfil tem este material.
    #[serde(default)]
    pub material: Option<String>,
    /// Quanto a peça gira para ir à mesa, em volta de X, Y e Z, nesta ordem, com os eixos
    /// parados. O giro em volta da vertical não muda o que encosta, e não é guardado.
    #[serde(default)]
    pub graus: Option<[f64; 3]>,
    /// Ou, no lugar dos graus, para onde olha a face que vai para a mesa.
    #[serde(default)]
    pub lado: Option<[f64; 3]>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Encaixe {
    pub peca: String,
    pub contraparte: String,
    /// Um dos tipos de `encaixes.json`.
    pub tipo: String,
    #[serde(default)]
    pub eixo: Option<[f64; 3]>,
    /// Quanto a rosca avança por volta, em mm. Quem o diz é rosca.
    #[serde(default)]
    pub passo: Option<f64>,
    /// A menor e a maior folga deste encaixe, no lugar das do tipo.
    #[serde(default)]
    pub faixa: Option<[f64; 2]>,
    #[serde(default)]
    pub alcance_mm: Option<f64>,
    #[serde(default)]
    pub frouxo: Option<Forca>,
    #[serde(default)]
    pub sem_contato: Option<Forca>,
    /// Quanto a baioneta gira para soltar.
    #[serde(default)]
    pub giro_graus: Option<f64>,
    /// Por onde passa o eixo do giro. Sem ele, vale o centro da peça que for redonda.
    #[serde(default)]
    pub centro: Option<[f64; 3]>,
    #[serde(default)]
    pub mao: Option<Mao>,
    /// Só para quem lê.
    #[serde(default)]
    pub nota: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Conferido {
    pub formato: u32,
    /// Se nada impede.
    pub passa: bool,
    pub pecas: Vec<PecaConferida>,
    pub encaixes: Vec<EncaixeConferido>,
    pub zonas: Vec<ZonaConferida>,
    /// Tudo o que impede e o que avisa, o que impede primeiro.
    pub problemas: Vec<Achado>,
    /// A versão lida de cada peça que veio de um trabalho.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub lidas: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PecaConferida {
    pub nome: String,
    pub perfil: String,
    /// A camada com que a peça foi medida: com rosca, a de rosca do perfil.
    pub camada_mm: f64,
    pub com_rosca: bool,
    /// Para onde olha a face que vai para a mesa.
    pub lado: [f64; 3],
    pub passa: bool,
    pub relatorio: Relatorio,
}

#[derive(Clone, Debug, Serialize)]
pub struct EncaixeConferido {
    pub passa: bool,
    #[serde(flatten)]
    pub medida: Entre,
    /// Como a contraparte sai girando. Só da rosca e de quem diz o giro.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub montagem: Option<Saida>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub nota: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ZonaConferida {
    pub peca: String,
    pub zona: String,
    pub cruza_mm3: f64,
    pub passa: bool,
}

impl Projeto {
    pub fn ler(texto: &str) -> Result<Self, String> {
        let p: Self = serde_json::from_str(texto).map_err(|e| e.to_string())?;
        p.verificar()?;
        Ok(p)
    }

    /// O que não faz sentido, antes de abrir qualquer malha.
    fn verificar(&self) -> Result<(), String> {
        if self.formato != FORMATO {
            return Err(format!(
                "o projeto é do formato {}, e este motor lê o {FORMATO}",
                self.formato
            ));
        }
        if self.pecas.is_empty() {
            return Err("o projeto não tem nenhuma peça".into());
        }
        let repetido = self
            .pecas
            .keys()
            .find(|n| self.contrapartes.contains_key(*n));
        if let Some(n) = repetido {
            return Err(format!(
                "{n} está em pecas e em contrapartes: use nomes diferentes"
            ));
        }
        for (grupo, n, m) in self.modelos() {
            m.verificar().map_err(|e| format!("{grupo}.{n}: {e}"))?;
        }
        for (n, p) in &self.pecas {
            if p.graus.is_some() && p.lado.is_some() {
                return Err(format!("pecas.{n}: diga graus ou lado, e não os dois"));
            }
            let nulo = p
                .lado
                .is_some_and(|l| DVec3::from(l).try_normalize().is_none());
            if nulo {
                return Err(format!("pecas.{n}: o lado da mesa é nulo"));
            }
        }
        for (i, e) in self.encaixes.iter().enumerate() {
            let onde = format!("encaixes[{i}] ({} × {})", e.peca, e.contraparte);
            let falta = |n: &str, l: Vec<&String>, grupo: &str| {
                let l: Vec<&str> = l.into_iter().map(String::as_str).collect();
                format!("{onde}: não há {n} em {grupo}. Existem: {}", l.join(", "))
            };
            if !self.pecas.contains_key(&e.peca) {
                return Err(falta(&e.peca, self.pecas.keys().collect(), "pecas"));
            }
            let par = &e.contraparte;
            if !self.contrapartes.contains_key(par) && !self.pecas.contains_key(par) {
                let l = self.contrapartes.keys().collect();
                return Err(falta(par, l, "contrapartes"));
            }
            if *par == e.peca {
                return Err(format!("{onde}: uma peça não encaixa nela mesma"));
            }
            if e.eixo
                .is_some_and(|x| DVec3::from(x).try_normalize().is_none())
            {
                return Err(format!("{onde}: o eixo é nulo"));
            }
            if (e.passo.is_some() || e.giro_graus.is_some()) && e.eixo.is_none() {
                return Err(format!("{onde}: o que gira precisa do eixo"));
            }
            if e.passo.is_some() && e.giro_graus.is_some() {
                return Err(format!("{onde}: diga passo ou giro_graus, e não os dois"));
            }
        }
        Ok(())
    }
}

/// De onde vem uma malha do projeto.
struct De<'a> {
    stl: &'a Option<String>,
    trabalho: &'a Option<String>,
    peca: &'a Option<String>,
    versao: &'a Option<String>,
}

macro_rules! de {
    ($x:expr) => {
        De {
            stl: &$x.stl,
            trabalho: &$x.trabalho,
            peca: &$x.peca,
            versao: &$x.versao,
        }
    };
}

impl De<'_> {
    fn verificar(&self) -> Result<(), String> {
        match (self.stl, self.trabalho) {
            (Some(_), None) if self.peca.is_some() || self.versao.is_some() => {
                Err("peca e versao são de quem diz trabalho, e aqui há stl".into())
            }
            (Some(_), None) => Ok(()),
            (Some(_), Some(_)) => Err("diga stl ou trabalho, e não os dois".into()),
            (None, Some(_)) if self.peca.is_none() => {
                Err("falta peca: qual peça do trabalho".into())
            }
            (None, Some(_)) => Ok(()),
            (None, None) => Err("falta stl, ou trabalho e peca".into()),
        }
    }
}

impl Projeto {
    /// Cada malha que o projeto cita, com o grupo e o nome.
    fn modelos(&self) -> impl Iterator<Item = (&'static str, &String, De<'_>)> {
        let pecas = self.pecas.iter().map(|(n, x)| ("pecas", n, de!(x)));
        let outras = self.contrapartes.iter();
        let outras = outras.map(|(n, x)| ("contrapartes", n, de!(x)));
        let zonas = self.zonas_livres.iter();
        pecas
            .chain(outras)
            .chain(zonas.map(|(n, x)| (ZONAS, n, de!(x))))
    }
}

impl PecaDoProjeto {
    fn diz_o_lado(&self) -> bool {
        self.lado.is_some() || self.graus.is_some()
    }

    /// A face que vai para a mesa. Sem ninguém dizer, é a de baixo.
    pub fn mesa(&self) -> Mesa {
        let baixo = DVec3::NEG_Z;
        let n = match (self.lado, self.graus) {
            (Some(l), _) => DVec3::from(l).normalize_or(baixo),
            (None, Some(g)) => {
                let [x, y, z] = g.map(f64::to_radians);
                // Desfaz o giro: qual direção da peça acaba olhando para baixo.
                DQuat::from_euler(EulerRot::XYZEx, x, y, z).inverse() * baixo
            }
            (None, None) => baixo,
        };
        // O seno de 90° em conta deixa um nada que não é zero.
        let limpo = |c: f64| (c * 1e9).round() / 1e9 + 0.0;
        Mesa {
            normal: n.to_array().map(limpo),
        }
    }
}

/// O perfil de uma peça: o dela, o do projeto, o único do material, ou o padrão da
/// configuração.
fn perfil_da(p: &Projeto, nome: &str, c: &Config) -> Result<String, String> {
    let peca = &p.pecas[nome];
    if let Some(x) = peca.perfil.as_ref() {
        return Ok(x.clone());
    }
    let Some(m) = &peca.material else {
        return Ok(p.perfil.clone().unwrap_or_else(|| c.perfil_padrao()));
    };
    let mut l = c.perfis();
    l.retain(|n| {
        let dele = c.perfil(n).map(|x| x.material.nome);
        dele.is_ok_and(|d| d.eq_ignore_ascii_case(m))
    });
    // O perfil do projeto desempata, se for deste material.
    if let Some(x) = p.perfil.as_ref().filter(|x| l.contains(x)) {
        return Ok(x.clone());
    }
    match &l[..] {
        [um] => Ok(um.clone()),
        [] => Err(format!("pecas.{nome}: nenhum perfil é de {m}")),
        _ => Err(format!(
            "pecas.{nome}: {m} é o material de mais de um perfil. Diga qual em perfil: {}",
            l.join(", ")
        )),
    }
}

const ZONAS: &str = "zonas_livres";

/// As malhas do projeto, cada uma lida uma vez.
#[derive(Default)]
pub struct Malhas {
    malhas: BTreeMap<String, Malha>,
    /// O lado da mesa guardado na peça de um trabalho. Vale se o projeto não disser outro.
    mesas: BTreeMap<String, Mesa>,
    /// De que versão veio cada malha de um trabalho.
    pub lidas: BTreeMap<String, String>,
}

/// Zona e peça podem ter o mesmo nome: a zona fica guardada com outro.
fn da_zona(nome: &str) -> String {
    format!("zona livre {nome}")
}

impl Malhas {
    /// Lê tudo o que o projeto cita, a partir de `pasta`.
    pub fn abrir(p: &Projeto, pasta: &Path) -> Result<Self, String> {
        let mut l = Self::default();
        // Várias peças do mesmo trabalho leem a figura uma vez só.
        let mut cenas: BTreeMap<_, (String, Cena)> = BTreeMap::new();
        for (grupo, nome, de) in p.modelos() {
            let nome = if grupo == ZONAS {
                da_zona(nome)
            } else {
                nome.clone()
            };
            if let (Some(t), Some(peca)) = (de.trabalho, de.peca) {
                let (v, cena) = match cenas.entry((t, de.versao)) {
                    Entry::Occupied(x) => x.into_mut(),
                    Entry::Vacant(x) => {
                        let lida = do_trabalho(&pasta.join(t), de.versao.as_deref());
                        x.insert(lida.map_err(|e| format!("{nome}: {e}"))?)
                    }
                };
                let i = cena
                    .peca(peca)
                    .map_err(|e| format!("{nome}: {t}/{v}: {e}"))?;
                let o = &cena.objetos[i];
                l.malhas.insert(nome.clone(), o.malha.clone());
                l.mesas.extend(o.mesa.map(|m| (nome.clone(), m)));
                l.lidas.insert(nome, format!("{t}/{v}, peça {}", o.nome));
                continue;
            }
            let Some(stl) = de.stl else { continue };
            let cena = arquivos::ler(&pasta.join(stl), None)?.cena.no_lugar();
            let mut o = cena.objetos.into_iter();
            let (Some(um), None) = (o.next(), o.next()) else {
                return Err(format!("{nome}: {stl} precisa ter uma peça só, visível"));
            };
            l.malhas.insert(nome, um.malha);
        }
        Ok(l)
    }

    /// A malha de uma peça ou contraparte.
    pub fn pegar(&self, nome: &str) -> Result<&Malha, String> {
        let m = self.malhas.get(nome);
        m.ok_or_else(|| format!("não achei a malha de {nome}"))
    }

    pub fn trocar(&mut self, nome: &str, malha: Malha) {
        self.malhas.insert(nome.into(), malha);
    }

    /// Com as malhas já na memória; a de uma zona leva `zona livre ` antes do nome.
    pub fn com(l: impl IntoIterator<Item = (String, Malha)>) -> Self {
        Self {
            malhas: l.into_iter().collect(),
            ..Self::default()
        }
    }
}

/// A versão e as peças dela como vão para a impressão, com os objetos reais, no lugar em que
/// estão umas para as outras.
fn do_trabalho(pasta: &Path, versao: Option<&str>) -> Result<(String, Cena), String> {
    let t = Trabalho::olhar(pasta)?;
    let v = versao.unwrap_or(&t.estado.atual).to_owned();
    if let Some(motivo) = t.descarte(&v) {
        return Err(format!(
            "{}: a {v} foi descartada ({motivo})",
            pasta.display()
        ));
    }
    let cena = t.cena(&v)?.no_lugar_com_reais();
    Ok((v, cena))
}

/// O que vale para uma peça.
struct Uso {
    perfil: String,
    config: Config,
    limites: Perfil,
    encaixes: Encaixes,
    com_rosca: bool,
    /// Tem rosca, e o perfil não diz com que camada.
    sem_camada: bool,
}

fn uso_da(p: &Projeto, nome: &str, c: &Config) -> Result<Uso, String> {
    let perfil = perfil_da(p, nome, c)?;
    let com_rosca = p.encaixes.iter().any(|e| {
        let dela = e.peca == nome || e.contraparte == nome;
        dela && e.passo.is_some()
    });
    let fina = if com_rosca {
        c.para_rosca(&perfil)?
    } else {
        None
    };
    let sem_camada = com_rosca && fina.is_none();
    let config = fina.unwrap_or_else(|| c.clone());
    Ok(Uso {
        limites: config.perfil(&perfil)?,
        encaixes: config.encaixes()?,
        perfil,
        config,
        com_rosca,
        sem_camada,
    })
}

fn aviso(peca: &str, codigo: &str, texto: String) -> Achado {
    Achado {
        peca: peca.into(),
        regra: codigo.into(),
        problema: texto,
        ..Achado::default()
    }
}

/// Quantos triângulos podem estar em conta ao mesmo tempo, somando os pares de um lote.
const POR_LOTE: usize = 2_000_000;

/// Os pares em lotes que cabem na memória. Um par grande demais vai sozinho.
fn lotes<T>(l: Vec<T>, peso: impl Fn(&T) -> usize) -> Vec<Vec<T>> {
    let (mut fim, mut soma): (Vec<Vec<T>>, usize) = (vec![], 0);
    for x in l {
        let p = peso(&x);
        match fim.last_mut() {
            Some(v) if soma + p <= POR_LOTE => {
                soma += p;
                v.push(x);
            }
            _ => {
                soma = p;
                fim.push(vec![x]);
            }
        }
    }
    fim
}

/// Confere tudo. `rascunho` é onde trabalham os plug-ins que a configuração manda olhar.
pub fn conferir_projeto(
    p: &Projeto,
    malhas: &Malhas,
    c: &Config,
    rascunho: &Path,
    autorizado: Autorizacao,
) -> Result<Conferido, String> {
    p.verificar()?;
    let mut usos = BTreeMap::new();
    for nome in p.pecas.keys() {
        usos.insert(nome.as_str(), uso_da(p, nome, c)?);
    }
    // O rigor primeiro: configuração errada não espera a conta.
    let mut pares: Vec<(&Encaixe, Rigor)> = Vec::new();
    for (i, e) in p.encaixes.iter().enumerate() {
        let u = &usos[e.peca.as_str()];
        let dele = Proprio {
            aceita_mm: e.faixa,
            alcance_mm: e.alcance_mm,
            frouxo: e.frouxo,
            sem_contato: e.sem_contato,
        };
        let r = u.encaixes.rigor(&e.tipo, &u.limites, &dele);
        let r = r.map_err(|x| format!("encaixes[{i}] ({} × {}): {x}", e.peca, e.contraparte))?;
        if r.gira == Some(Gira::Rosca) && e.passo.is_none() {
            return Err(format!(
                "encaixes[{i}] ({} × {}): rosca precisa do passo, em mm por volta",
                e.peca, e.contraparte
            ));
        }
        pares.push((e, r));
    }
    let malha = |nome: &str| malhas.pegar(nome);
    let mut prontas = BTreeMap::new();
    for n in p.pecas.keys().chain(p.contrapartes.keys()) {
        prontas.insert(n.as_str(), Pronta::nova(n, malha(n)?));
    }
    let triangulos = |n: &str| prontas[n].malha().triangulos.len();

    // Uma peça por vez: a conta de cada uma já usa todos os núcleos.
    let mut pecas = Vec::new();
    for (nome, dela) in &p.pecas {
        let u = &usos[nome.as_str()];
        let com = p.encaixes.iter().filter(|e| e.peca == *nome);
        let roscas = com.filter_map(|e| {
            Some(DeRosca {
                contraparte: &prontas[e.contraparte.as_str()].arvore,
                // O filete e a parede atrás dele.
                raio_mm: (2.0 * e.passo?).max(1.0),
            })
        });
        let roscas = Roscas::from([(nome.clone(), roscas.collect())]);
        let mut cena = Cena::de(nome, malha(nome)?.clone());
        let guardada = malhas.mesas.get(nome).filter(|_| !dela.diz_o_lado());
        let mesa = guardada.copied().unwrap_or_else(|| dela.mesa());
        cena.objetos[0].mesa = Some(mesa);
        let exame = Exame {
            config: &u.config,
            perfil: &u.perfil,
            guia: &Guia::default(),
            pasta: rascunho,
            autorizado,
        };
        let relatorio = exame.com_roscas(&cena, &roscas)?.0;
        pecas.push(PecaConferida {
            nome: nome.clone(),
            perfil: u.perfil.clone(),
            camada_mm: u.limites.camada_mm,
            com_rosca: u.com_rosca,
            lado: mesa.normal,
            passa: relatorio.impede.is_empty(),
            relatorio,
        });
    }

    let um_par = |(e, rigor): &(&Encaixe, Rigor)| -> Result<EncaixeConferido, String> {
        let u = &usos[e.peca.as_str()];
        let conferir = &u.encaixes.conferir;
        let par = [&prontas[e.peca.as_str()], &prontas[e.contraparte.as_str()]];
        let eixo = e.eixo.map(DVec3::from);
        // A peça gira no lugar em que foi medida: a rosca, na fase certa.
        let mut na_fase = None;
        let mut medida = match (e.passo, eixo) {
            (Some(passo_mm), Some(eixo)) => {
                let f = Filete { eixo, passo_mm };
                let (x, malha) = conferir_rosca(par, f, rigor, conferir, u.limites.rosca.as_ref())?;
                na_fase = Some(malha);
                x
            }
            _ => conferir_prontas(par, eixo, rigor, conferir)?,
        };
        let como = match (e.passo, e.giro_graus) {
            // Sem fase, ela já foi recusada.
            (Some(passo_mm), _) => medida.fase_livre_mm.and(medida.fios).map(|n| Como::Rosca {
                passo_mm,
                voltas: n + 1.0,
            }),
            (None, graus) => graus.map(|graus| Como::Baioneta { graus }),
        };
        let mut montagem = None;
        let mut nao_medida = "";
        if let (Some(como), Some(eixo)) = (como, eixo) {
            let malhas = [par[0].malha(), na_fase.as_ref().unwrap_or(par[1].malha())];
            let centro = e.centro.map(DVec3::from);
            let nomes = par.map(|p| p.nome);
            montagem = soltar(nomes, malhas, eixo, centro, (como, e.mao), conferir)?;
            if montagem.is_none() {
                nao_medida = "nenhuma das duas é redonda: diga o centro do eixo em centro";
            }
        } else if rigor.gira == Some(Gira::Baioneta) {
            nao_medida = "diga em giro_graus quanto ela gira";
        }
        if let Some(s) = montagem.as_ref().filter(|s| !s.sai) {
            medida.dizer(Forca::Impede, codigo::NAO_MONTA, s.em_texto(), None);
        }
        if !nao_medida.is_empty() {
            let t = format!("a montagem não foi conferida: {nao_medida}");
            medida.dizer(Forca::Avisa, codigo::MONTAGEM_SEM_CONFERIR, t, None);
        }
        Ok(EncaixeConferido {
            passa: medida.motivos.is_empty(),
            medida,
            montagem,
            nota: e.nota.clone(),
        })
    };
    let mut encaixes = Vec::new();
    for lote in lotes(pares, |x| {
        triangulos(&x.0.peca) + triangulos(&x.0.contraparte)
    }) {
        let l: Result<Vec<_>, String> = lote.par_iter().map(um_par).collect();
        encaixes.extend(l?);
    }

    let mut zonas = Vec::new();
    for zona in p.zonas_livres.keys() {
        let m = malha(&da_zona(zona))?;
        let arvore = Arvore::nova(m);
        for peca in p.pecas.keys() {
            let dela = &prontas[peca.as_str()];
            // Longe uma da outra, não há o que medir.
            let (cruza_mm3, cegas) = if vizinhas(dela.malha(), m, 0.0) {
                cruza([&dela.arvore, &arvore])
            } else {
                (0.0, [0.0; 2])
            };
            if cegas[1] > super::entre::CEGAS_MAX {
                return Err(format!("a zona livre {zona} está aberta ou do avesso"));
            }
            let maximo = usos[peca.as_str()].encaixes.conferir.cruza_max_mm3;
            zonas.push((
                maximo,
                ZonaConferida {
                    peca: peca.clone(),
                    zona: zona.clone(),
                    cruza_mm3,
                    passa: cruza_mm3 <= maximo,
                },
            ));
        }
    }

    let mut problemas: Vec<Achado> = Vec::new();
    for x in &pecas {
        problemas.extend(x.relatorio.problemas.iter().cloned());
        if usos[x.nome.as_str()].sem_camada {
            let t = format!(
                "tem rosca, e o perfil {} não diz a camada de rosca: medida com {} mm",
                x.perfil, x.camada_mm
            );
            problemas.push(aviso(&x.nome, "sem_camada_de_rosca", t));
        }
    }
    problemas.extend(encaixes.iter().flat_map(|e| e.medida.problemas.clone()));
    for (maximo, z) in zonas.iter().filter(|z| !z.1.passa) {
        let t = fora_do_limite(z.cruza_mm3, *maximo, "mm³", "máximo");
        problemas.push(Achado {
            com: Some(z.zona.clone()),
            valor: Some(z.cruza_mm3),
            limite: Some(*maximo),
            unidade: "mm³".into(),
            impede: true,
            ..aviso(
                &z.peca,
                codigo::INVADE_ZONA,
                format!("invade a zona livre {}: {t}", z.zona),
            )
        });
    }
    if p.contrapartes.is_empty() {
        let t = "sem contraparte: nada garante que a peça encaixa no objeto real";
        problemas.push(aviso("", "sem_contraparte", t.into()));
    }
    for n in p.contrapartes.keys() {
        if p.encaixes.iter().all(|e| e.contraparte != *n) {
            let t = format!("a contraparte {n} não está em encaixe nenhum: não foi conferida");
            problemas.push(aviso(n, "sem_encaixe", t));
        }
    }
    problemas.sort_by_key(|a| !a.impede);
    Ok(Conferido {
        formato: FORMATO,
        passa: problemas.iter().all(|a| !a.impede),
        pecas,
        encaixes,
        zonas: zonas.into_iter().map(|z| z.1).collect(),
        problemas,
        lidas: malhas.lidas.clone(),
    })
}
