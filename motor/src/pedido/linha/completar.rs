//! O que pode vir depois de meia linha, para a tecla Tab, e a palavra que se quis escrever, para
//! o erro. Anda pela linha sem exigir que ela esteja certa; quem confere é o leitor.

use super::{
    CAMPOS, Campo, Casa, DA_VERSAO, DO_PAR, DO_PROBLEMA, Linha, Pergunta,
    letras::{Fila, Letra, Tipo},
    ordem::{Falta, MOLDES, Peca, Que, VISTAS, faltam},
};
use crate::{
    camadas::perto,
    contrato::Registro,
    esquema::{opcoes, seguir},
    frase::limpo,
};
use serde_json::Value;
use std::sync::Arc;

/// Os nomes que esta figura e esta configuração têm.
#[derive(Clone, Debug, Default)]
pub struct Saber {
    pub areas: Vec<String>,
    pub pecas: Vec<String>,
    pub perfis: Vec<String>,
    /// O que uma conta pode usar, como `parede_min`.
    pub nomes: Vec<String>,
    pub versoes: Vec<String>,
    /// Os tipos de encaixe da configuração.
    pub encaixes: Vec<String>,
    /// Os códigos da lista de problemas, como P3.
    pub problemas: Vec<String>,
}

/// O que serve no lugar do texto que começa em `de`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Completa {
    pub de: usize,
    pub opcoes: Vec<String>,
}

/// Que começo de passo: cada um aceita coisas diferentes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Comeco {
    Linha,
    DepoisDeSimular,
    /// Depois do `;`, com a área de antes ainda valendo, se houve uma.
    Outro {
        com_area: bool,
    },
}

/// Os campos que levam o nome de uma peça. O `com` de um pedido simples é outra coisa.
const DE_PECA: [&str; 14] = [
    "a",
    "peca",
    "pecas",
    "objeto",
    "objetos",
    "para",
    "com",
    "pai",
    "personagem",
    "proximos",
    "base",
    "contra",
    "objeto_pino",
    "objeto_furo",
];

/// O que se espera no ponto em que a leitura está.
#[derive(Clone, Debug, PartialEq)]
enum Vem {
    /// O começo de um passo.
    Passo(Comeco),
    SemArea,
    Area,
    Regiao,
    /// Os números de uma bola ou de uma caixa, até esta palavra.
    Forma(&'static str),
    FimDaArea,
    /// `partes onde`, depois de juntar.
    Partes,
    Espera,
    Condicao,
    AreaDaCondicao,
    Sinal(Option<&'static Campo>),
    Valor(Option<&'static Campo>),
    FimDaCondicao,
    Acao,
    Campos,
    Igual(String),
    ValorDe(String),
    FimDoValor(String),
    Aceita,
    Usa,
    Perfil,
    Motivo,
    Com,
    Guarda,
    FimDosFinais,
    /// Ainda cabe `sem sombra`.
    DepoisDaImagem,
    Sombra,
    /// Outros campos da mesma ação, ou outra ação inteira.
    Senao,
    /// `igual a`, e depois a área e `com cor`.
    IgualA,
    OutraArea,
    /// `deitar "Figura.base" com "fundo" na mesa`: a peça, e o que vem depois dela.
    Deitada,
    FimDaDeitada,
    /// `como em`, e depois a versão.
    ComoEm,
    Versao,
    /// `em vértice 12 de`, e depois a versão em que o número foi lido.
    DaVersao,
    Colunas,
    FimDaColuna,
    Lista,
    FimDaLista,
    OutraLista,
    Relacao,
    Por,
    Ordem,
    FimDaOrdem,
    Ate,
}

const FINAIS: [&str; 5] = ["com imagem", "aceitando ", "usando ", "porque ", "senão "];
/// As ações que se escrevem como uma frase.
const FRASES: [&str; 6] = [
    "igual a ",
    "aumentar ",
    "ir para ",
    "como em ",
    "consertar problemas onde ",
    "deitar ",
];
/// As áreas que não vão em palavras.
const DIRETAS: [&str; 5] = ["ponto ", "vértice ", "aresta ", "face ", "clique "];
const JUNTA: [&str; 3] = ["unir ", "cruzar ", "tirar "];
const JEITOS: [&str; 5] = ["contar", "somar ", "menor ", "maior ", "média "];
const LISTAS: [&str; 4] = ["partes ", "peças ", "problemas ", "versões "];
const UNIDADES: [&str; 7] = ["mm", "mm²", "mm2", "cm", "graus", "g", "de"];

struct Andar<'a> {
    casa: Casa<'a>,
    saber: &'a Saber,
    vem: Vem,
    /// Uma área já foi dita, e vale para os passos seguintes.
    com_area: bool,
    pergunta: bool,
    /// A lista de uma pergunta já foi dita.
    lista: bool,
    pares: bool,
    entre: bool,
    campos: &'static [Campo],
    acao: String,
    operacao: bool,
    esquema: Arc<Value>,
    usados: Vec<String>,
}

impl<'a> Andar<'a> {
    fn novo(registro: &'a Registro, saber: &'a Saber) -> Self {
        Self {
            casa: Casa { registro },
            saber,
            vem: Vem::Passo(Comeco::Linha),
            com_area: false,
            pergunta: false,
            lista: false,
            pares: false,
            entre: false,
            campos: &CAMPOS,
            acao: String::new(),
            operacao: false,
            esquema: Arc::default(),
            usados: vec![],
        }
    }

    fn campo(&self, p: &str) -> Option<&'static Campo> {
        self.campos.iter().find(|c| c.nome == p)
    }

    fn final_(p: &str) -> Option<Vem> {
        Some(match p {
            "aceitando" => Vem::Aceita,
            "usando" => Vem::Usa,
            "porque" => Vem::Motivo,
            "com" => Vem::Com,
            "guardando" => Vem::Guarda,
            _ => return None,
        })
    }

    fn escolher(&mut self, nome: &str) -> Vem {
        let r = self.casa.registro;
        let verbo = self.casa.pedido(nome).filter(|_| !self.operacao);
        self.operacao = verbo.is_none();
        self.esquema = match verbo {
            Some(v) => v.parametros,
            None => r
                .contrato(nome)
                .map_or(Value::Null, |c| c.parametros.clone())
                .into(),
        };
        self.acao = nome.into();
        self.usados.clear();
        Vem::Campos
    }

    /// Passa por um pedaço da linha.
    fn passar(&mut self, l: &Letra, escrito: &str) {
        let p = match l.tipo {
            Tipo::Palavra | Tipo::Sinal => limpo(escrito),
            _ => String::new(),
        };
        let p = p.as_str();
        let texto = matches!(l.tipo, Tipo::Texto(_));
        let palavra = l.tipo == Tipo::Palavra;
        if matches!(
            self.vem,
            Vem::Campos | Vem::FimDoValor(_) | Vem::FimDosFinais | Vem::DepoisDaImagem
        ) && let Some(v) = Self::final_(p)
        {
            self.vem = v;
            return;
        }
        self.vem = match std::mem::replace(&mut self.vem, Vem::Espera) {
            Vem::Passo(_) if p == "simular" => Vem::Passo(Comeco::DepoisDeSimular),
            Vem::Passo(_) if p == "em" => Vem::Area,
            Vem::Passo(_) if p == "sem" => Vem::SemArea,
            Vem::Passo(_) if p == "mostrar" => {
                self.pergunta = true;
                Vem::Colunas
            }
            Vem::Passo(_) | Vem::Acao if p == "operacao" => {
                self.operacao = true;
                Vem::Acao
            }
            Vem::Acao if p == "igual" => Vem::IgualA,
            Vem::Acao if p == "como" => Vem::ComoEm,
            Vem::Passo(_) | Vem::Acao if p == "deitar" && !self.operacao => {
                self.sem_campos("deitar");
                Vem::Deitada
            }
            Vem::Deitada => Vem::FimDaDeitada,
            Vem::FimDaDeitada if p == "mesa" => Vem::Campos,
            Vem::FimDaDeitada => Vem::FimDaDeitada,
            Vem::IgualA => {
                self.sem_campos("igualar");
                Vem::OutraArea
            }
            Vem::OutraArea => Vem::Campos,
            Vem::ComoEm => {
                self.sem_campos("como");
                Vem::Versao
            }
            Vem::Versao => Vem::Campos,
            Vem::Senao if palavra && !self.esquema["properties"][escrito].is_null() => {
                Vem::Igual(escrito.into())
            }
            Vem::Campos | Vem::FimDoValor(_) if p == "senao" => Vem::Senao,
            v @ (Vem::Passo(_) | Vem::Acao | Vem::Senao) => {
                if palavra {
                    self.escolher(escrito)
                } else {
                    v
                }
            }
            Vem::SemArea if p == ":" => self.agir(),
            Vem::Area | Vem::Lista | Vem::Partes if p == "partes" => self.da_lista(p),
            Vem::Area if p == "bola" => Vem::Forma("raio"),
            Vem::Area if p == "caixa" => Vem::Forma("até"),
            Vem::Area if p == "regiao" => Vem::Regiao,
            Vem::Area if DIRETAS.iter().any(|d| limpo(d) == p) => Vem::Forma("de"),
            Vem::Forma(_) if p == ":" => self.agir(),
            Vem::Area | Vem::Partes if p == "(" => Vem::Partes,
            Vem::Area | Vem::Regiao => Vem::FimDaArea,
            Vem::Forma("de") if p == "de" => Vem::DaVersao,
            Vem::DaVersao => Vem::FimDaArea,
            Vem::Forma(ate) if p == limpo(ate) => Vem::FimDaArea,
            Vem::FimDaArea if p == "onde" => Vem::Condicao,
            Vem::FimDaArea | Vem::FimDaCondicao | Vem::Espera if p == ":" => self.agir(),
            Vem::FimDaArea if p == "(" => Vem::Espera,
            Vem::FimDaArea | Vem::FimDaCondicao if JUNTA.iter().any(|j| j.trim() == p) => {
                Vem::Partes
            }
            Vem::Condicao if p == "em" => Vem::AreaDaCondicao,
            Vem::Condicao if palavra && p != "nao" => Vem::Sinal(self.campo(p)),
            Vem::AreaDaCondicao if texto => Vem::FimDaCondicao,
            Vem::Sinal(c) => {
                self.entre = p == "entre";
                Vem::Valor(c)
            }
            Vem::Valor(c) if ["um", "uma", "de", "-", "("].contains(&p) => Vem::Valor(c),
            Vem::Valor(_) => Vem::FimDaCondicao,
            Vem::FimDaCondicao if p == "e" && self.entre => {
                self.entre = false;
                Vem::Valor(None)
            }
            Vem::FimDaCondicao if p == "e" || p == "ou" => Vem::Condicao,
            Vem::FimDaCondicao if ["+", "-", "*", "/", ","].contains(&p) => Vem::Valor(None),
            Vem::FimDaCondicao if p == "(" => Vem::Espera,
            Vem::Campos if p == "onde" && self.acao == "consertar" => {
                self.campos = &DO_PROBLEMA;
                Vem::Condicao
            }
            Vem::Campos | Vem::FimDoValor(_) if p == ";" => {
                self.operacao = false;
                Vem::Passo(Comeco::Outro {
                    com_area: self.com_area,
                })
            }
            Vem::FimDoValor(k) if ["+", "-", "*", "/", ",", "("].contains(&p) => Vem::ValorDe(k),
            Vem::FimDoValor(k) if !palavra || UNIDADES.contains(&p) => Vem::FimDoValor(k),
            Vem::Campos | Vem::FimDoValor(_) if palavra => Vem::Igual(escrito.into()),
            Vem::Igual(k) if p == "=" => {
                self.usados.push(k.clone());
                Vem::ValorDe(k)
            }
            // Era uma palavra solta, como em `consertar P1 P3`.
            Vem::Igual(_) => {
                self.vem = Vem::Campos;
                return self.passar(l, escrito);
            }
            Vem::ValorDe(k) if p == "(" || p == "-" => Vem::ValorDe(k),
            Vem::ValorDe(k) => Vem::FimDoValor(k),
            Vem::Aceita if palavra => Vem::Motivo,
            Vem::Usa if p == "=" => Vem::Perfil,
            // `com=PLUGIN` é campo, e não o final da linha.
            Vem::Com if p == "=" => Vem::ValorDe("com".into()),
            Vem::Com if p == "imagem" => Vem::DepoisDaImagem,
            Vem::DepoisDaImagem if p == "sem" => Vem::Sombra,
            // `igual a "x" com cor` ainda não é o fim da linha.
            Vem::Com if p == "cor" => Vem::Campos,
            Vem::Motivo | Vem::Perfil | Vem::Com | Vem::Guarda | Vem::Sombra => Vem::FimDosFinais,
            Vem::Colunas if texto => self.da_lista(""),
            Vem::Colunas if p == "(" => Vem::Partes,
            Vem::Colunas if p == "contar" => Vem::FimDaColuna,
            Vem::Colunas if JEITOS.iter().any(|j| limpo(j) == p) => Vem::Colunas,
            Vem::Colunas | Vem::Lista if LISTAS.iter().any(|j| limpo(j) == p) => self.da_lista(p),
            Vem::Colunas if palavra => Vem::FimDaColuna,
            Vem::FimDaColuna if p == "," => Vem::Colunas,
            Vem::FimDaColuna if p == "de" => Vem::Lista,
            Vem::Lista if p == "(" => Vem::Partes,
            Vem::Lista => self.da_lista(""),
            Vem::FimDaLista if p == "onde" && self.pares => Vem::Relacao,
            Vem::FimDaLista if p == "onde" || p == "e" => Vem::Condicao,
            Vem::FimDaLista | Vem::FimDaCondicao if p == "a" => {
                self.pares = true;
                self.campos = &DO_PAR;
                Vem::OutraLista
            }
            Vem::OutraLista if p == "b" => Vem::FimDaLista,
            Vem::Relacao if p == "b" => Vem::FimDaLista,
            Vem::FimDaCondicao if p == "b" => Vem::FimDaLista,
            Vem::FimDaLista | Vem::FimDaCondicao if self.pergunta && p == "por" => Vem::Por,
            Vem::FimDaLista | Vem::FimDaCondicao if self.pergunta && p == "em" => Vem::Ordem,
            Vem::FimDaLista | Vem::FimDaCondicao | Vem::FimDaOrdem
                if self.pergunta && p == "ate" =>
            {
                Vem::Ate
            }
            Vem::Por => Vem::FimDaLista,
            Vem::Ordem if ["ordem", "de"].contains(&p) => Vem::Ordem,
            Vem::Ordem if p != "contar" && JEITOS.iter().any(|j| limpo(j) == p) => Vem::Ordem,
            Vem::Ordem => Vem::FimDaOrdem,
            outro => outro,
        };
    }

    /// Uma ação escrita como frase: os campos dela não se escrevem com `=`.
    fn sem_campos(&mut self, nome: &str) {
        self.operacao = false;
        self.acao = nome.into();
        self.esquema = Arc::default();
        self.usados.clear();
    }

    fn agir(&mut self) -> Vem {
        self.com_area = true;
        self.operacao = false;
        Vem::Acao
    }

    fn da_lista(&mut self, p: &str) -> Vem {
        if !self.pergunta {
            return Vem::FimDaArea;
        }
        self.lista = true;
        self.campos = match p {
            _ if self.pares => &DO_PAR,
            "problemas" => &DO_PROBLEMA,
            "versoes" => &DA_VERSAO,
            _ => &CAMPOS,
        };
        Vem::FimDaLista
    }

    /// As ações que cabem aqui: com área, as que mexem nela; sem, as outras.
    fn acoes(&self, com_area: bool) -> Vec<String> {
        let r = self.casa.registro;
        let verbos = r.verbos().into_iter().map(|v| v.nome);
        let serve = |n: &String| self.casa.usa_area(false, n) == com_area || n == "consertar";
        let mut l: Vec<String> = verbos.filter(serve).collect();
        let ops = r.contratos().filter(|c| com_area || c.ja_diz_onde);
        l.extend(ops.map(|c| c.nome.clone()));
        l.retain(|n| !["igualar", "ir_para", "como", "deitar"].contains(&n.as_str()));
        l.sort();
        l.dedup();
        let mut l: Vec<String> = l.into_iter().map(|n| n + " ").collect();
        if com_area {
            l.extend(FRASES.iter().take(4).map(|f| (*f).to_owned()));
        } else {
            l.extend(FRASES[4..].iter().map(|f| (*f).to_owned()));
        }
        // Para quando a operação tem o mesmo nome de um pedido.
        l.push("operação ".into());
        l
    }

    fn areas(&self) -> Vec<String> {
        self.saber.areas.iter().map(|n| entre(n)).collect()
    }

    /// Os valores que um campo da ação aceita, quando são poucos e têm nome.
    fn valores(&self, k: &str) -> Vec<String> {
        let mut l = Vec::new();
        if DE_PECA.contains(&k) && (self.operacao || k != "com") {
            l.extend(self.saber.pecas.iter().map(|n| entre(n)));
        }
        do_esquema(
            &self.esquema["properties"][k],
            &self.esquema,
            &self.saber.nomes,
            &mut l,
        );
        l
    }

    fn opcoes(&self) -> Vec<String> {
        let de = |l: &[&str]| l.iter().map(|t| (*t).to_owned()).collect::<Vec<_>>();
        let campos = |l: &'static [Campo], fim: &str| {
            l.iter()
                .map(|c| format!("{}{fim}", c.nome))
                .collect::<Vec<_>>()
        };
        let com = |mut a: Vec<String>, b: Vec<String>| {
            a.extend(b);
            a
        };
        match &self.vem {
            Vem::Passo(comeco) => {
                let mut l = de(match comeco {
                    Comeco::Linha => &["em ", "mostrar ", "simular ", "sem área: "],
                    _ => &["em "],
                });
                l.extend(self.acoes(false));
                // No meio da linha, a área de antes continua valendo.
                if *comeco == (Comeco::Outro { com_area: true }) {
                    let mais = self.acoes(true).into_iter();
                    l.extend(mais.filter(|a| !l.contains(a)).collect::<Vec<_>>());
                }
                l
            }
            Vem::SemArea => de(&["área: "]),
            Vem::Area => com(
                com(
                    de(&["tudo", "partes onde ", "bola ", "caixa ", "região "]),
                    de(&DIRETAS),
                ),
                self.areas(),
            ),
            Vem::Forma(ate) => vec![format!("{ate} ")],
            Vem::FimDaArea => de(&["onde ", ": "]),
            Vem::Partes => de(&["partes onde "]),
            Vem::Condicao => com(campos(self.campos, " "), de(&["não ", "em "])),
            Vem::AreaDaCondicao => self.areas(),
            Vem::Sinal(Some(c)) if c.texto => de(&["= ", "!= ", "é um de "]),
            Vem::Sinal(_) => de(&["< ", "> ", "<= ", ">= ", "= ", "entre "]),
            Vem::Valor(Some(c)) => match c.nome.rsplit('.').next().unwrap_or(c.nome) {
                "nome" => self.areas(),
                "peca" => self.saber.pecas.iter().map(|n| entre(n)).collect(),
                "lado" => ["direita", "esquerda", "meio"].map(entre).to_vec(),
                "impede" | "seguro" | "atual" => ["sim", "não"].map(entre).to_vec(),
                _ if c.texto => vec![],
                _ => self.saber.nomes.clone(),
            },
            Vem::Valor(None) => self.saber.nomes.clone(),
            Vem::FimDaCondicao if self.pergunta => {
                de(&["e ", "ou ", "por ", "em ordem de ", "até "])
            }
            Vem::FimDaCondicao => com(de(&["e ", "ou ", ": "]), de(&JUNTA)),
            Vem::Acao => self.acoes(true),
            Vem::Campos | Vem::FimDoValor(_) | Vem::Igual(_) => {
                let l = self.esquema["properties"].as_object();
                let l = l
                    .into_iter()
                    .flat_map(|o| o.keys())
                    .filter(|k| (self.operacao || *k != "em") && !self.usados.contains(k))
                    .map(|k| format!("{k}="));
                let mut l: Vec<String> = l.collect();
                // Toda operação aceita a peça, que é do plano e não está no esquema dela.
                if self.operacao && !self.usados.iter().any(|k| k.starts_with("objeto")) {
                    l.push("objeto=".into());
                }
                if self.casa.soltos(self.operacao, &self.acao) == Some("quais") {
                    l.push("seguros".into());
                    l.extend(self.saber.problemas.iter().cloned());
                }
                if self.acao == "igualar" {
                    l.push("com cor".into());
                }
                l.push("; ".into());
                com(l, de(&FINAIS))
            }
            Vem::ValorDe(k) => self.valores(k),
            Vem::Aceita => de(&["parede "]),
            Vem::Usa => de(&["perfil="]),
            Vem::Perfil => self.saber.perfis.clone(),
            Vem::Com => de(&["imagem", "imagem sem sombra"]),
            Vem::FimDosFinais => de(&FINAIS),
            Vem::DepoisDaImagem => com(de(&["sem sombra"]), de(&FINAIS)),
            Vem::Sombra => de(&["sombra"]),
            Vem::IgualA => de(&["a "]),
            Vem::OutraArea => self.areas(),
            Vem::Deitada => self.saber.pecas.iter().map(|n| entre(n)).collect(),
            Vem::FimDaDeitada => com(de(&["com ", "na mesa", "mesa"]), self.areas()),
            Vem::ComoEm => de(&["em "]),
            Vem::Versao | Vem::DaVersao => self.saber.versoes.clone(),
            Vem::Senao => {
                let o = self.esquema["properties"].as_object();
                let l = o.into_iter().flat_map(|o| o.keys()).filter(|k| *k != "em");
                com(
                    l.map(|k| format!("{k}=")).collect(),
                    self.acoes(self.com_area),
                )
            }
            Vem::Colunas => {
                // A lista só vem depois: até lá, servem os campos de todas.
                let mut l = campos(&CAMPOS, "");
                let outras = [&DO_PROBLEMA[..], &DA_VERSAO, &DO_PAR];
                for c in outras.into_iter().flat_map(|l| campos(l, "")) {
                    if !l.contains(&c) {
                        l.push(c);
                    }
                }
                com(com(l, de(&JEITOS)), com(de(&LISTAS), self.areas()))
            }
            Vem::FimDaColuna => de(&[", ", "de "]),
            Vem::Lista => com(de(&LISTAS), self.areas()),
            Vem::FimDaLista if self.pares => de(&["onde ", "e ", "por ", "em ordem de ", "até "]),
            Vem::FimDaLista => de(&["onde ", "por ", "em ordem de ", "até ", "a com "]),
            Vem::OutraLista => de(&["com partes b onde a "]),
            Vem::Relacao => de(&[
                "encosta em b",
                "perto de b até ",
                "par de b",
                "na mesma peça de b",
            ]),
            Vem::Por => campos(self.campos, " "),
            Vem::Ordem => com(campos(self.campos, " "), de(&JEITOS)),
            Vem::FimDaOrdem => de(&["decrescente ", "até "]),
            Vem::Regiao | Vem::Espera | Vem::Motivo | Vem::Guarda | Vem::Ate => vec![],
        }
    }

    /// Dentro das aspas: nome de área ou de peça, ou nada, quando é texto livre.
    fn entre_aspas(&self) -> Vec<String> {
        let l = match &self.vem {
            Vem::Motivo | Vem::Espera | Vem::Regiao => vec![],
            Vem::FimDaCondicao | Vem::FimDoValor(_) => self.areas(),
            _ => self.opcoes(),
        };
        l.into_iter().filter(|o| o.starts_with('"')).collect()
    }
}

fn entre(nome: &str) -> String {
    format!("\"{nome}\"")
}

fn do_esquema(e: &Value, raiz: &Value, nomes: &[String], l: &mut Vec<String>) {
    let e = seguir(e, raiz);
    for o in opcoes(e).into_iter().flatten() {
        do_esquema(o, raiz, nomes, l);
    }
    let textos = e["enum"].as_array().into_iter().flatten();
    l.extend(
        textos
            .chain(e.get("const"))
            .filter_map(|v| v.as_str().map(str::to_owned)),
    );
    let tipo = |t: &str| {
        e["type"] == t
            || e["type"]
                .as_array()
                .is_some_and(|l| l.iter().any(|x| x == t))
    };
    if tipo("boolean") {
        l.extend(["sim".to_owned(), "não".to_owned()]);
    }
    if tipo("number") {
        l.extend_from_slice(nomes);
    }
}

/// Onde começam as aspas que ainda não fecharam.
fn abertas(t: &str) -> Option<usize> {
    let (mut em, mut escapa) = (None, false);
    for (i, c) in t.char_indices() {
        match (em, c) {
            _ if escapa => escapa = false,
            (Some(_), '\\') => escapa = true,
            (None, '"' | '“') => em = Some(i),
            (Some(_), '"' | '”') => em = None,
            _ => {}
        }
    }
    em
}

/// O que se escreve de uma opção, sem as aspas nem o que vem depois da palavra.
fn miolo(o: &str) -> String {
    limpo(o.trim_matches('"'))
}

/// O que as ordens pedem no fim de `texto`, que é a linha até o começo da última palavra.
fn das_ordens(texto: &str, registro: &Registro, saber: &Saber) -> Vec<String> {
    // Só o último pedaço: `em "capa": alisar; ver "ca`.
    let Ok(mut f) = Fila::nova(texto) else {
        return vec![];
    };
    let mut de = 0;
    while let Some(l) = f.letra(0) {
        if f.e_sinal(0, ";") {
            de = l.ate;
        }
        f.i += 1;
    }
    let pedaco = &texto[de..];
    if pedaco.trim().is_empty() {
        let mut l: Vec<String> = Vec::new();
        for m in MOLDES {
            if let Peca::P(p) = m.pecas[0] {
                let p = format!("{p} ");
                if !l.contains(&p) {
                    l.push(p);
                }
            }
        }
        return l;
    }
    if pedaco.trim_end().ends_with("tipo=") {
        return saber.encaixes.clone();
    }
    let mut l = Vec::new();
    for q in faltam(pedaco) {
        let novas = match q {
            Falta::Palavra(p) => vec![p],
            Falta::Finais(c) => c,
            Falta::Dentro { o_que, de } => {
                let mut a = Andar::novo(registro, saber);
                a.vem = match o_que {
                    Que::Area => Vem::Area,
                    _ => Vem::Condicao,
                };
                a.campos = match o_que {
                    Que::Problemas => &DO_PROBLEMA,
                    _ => &CAMPOS,
                };
                let Ok(mut f) = Fila::nova(&pedaco[de..]) else {
                    continue;
                };
                while let Some(l) = f.letra(0) {
                    a.passar(l, f.escrito(0));
                    f.i += 1;
                }
                let mut l = a.opcoes();
                if a.vem == Vem::FimDaCondicao {
                    l.retain(|o| ["e ", "ou "].contains(&o.as_str()));
                    l.push("porque ".into());
                }
                l
            }
            Falta::Valor(q) => match q {
                Que::Nome => {
                    let l = saber.encaixes.iter().map(|e| format!("{e} "));
                    let pecas = saber.pecas.iter().chain(&saber.areas).map(|n| entre(n));
                    if limpo(pedaco).contains("cupom") || limpo(pedaco).contains("serviu") {
                        l.collect()
                    } else {
                        pecas.collect()
                    }
                }
                Que::Versao => saber.versoes.iter().map(|v| format!("{v} ")).collect(),
                Que::Vista => VISTAS.iter().map(|v| (*v).to_owned()).collect(),
                Que::Palavras => crate::exportar::FORMATOS.map(str::to_owned).to_vec(),
                Que::Area => {
                    let mut a = Andar::novo(registro, saber);
                    a.vem = Vem::Area;
                    a.opcoes()
                }
                Que::Codigos => saber.problemas.iter().map(|p| format!("{p} ")).collect(),
                Que::Numero | Que::Partes | Que::Problemas => vec![],
            },
        };
        for n in novas {
            if !l.contains(&n) {
                l.push(n);
            }
        }
    }
    l
}

/// Tudo o que pode começar no fim de `texto`.
fn todas(texto: &str, registro: &Registro, saber: &Saber) -> Vec<String> {
    let ordens = das_ordens(texto, registro, saber);
    let dito = texto.trim();
    if !ordens.is_empty() && !dito.is_empty() && !dito.ends_with(';') {
        // Dentro de uma ordem só vale o que ela pede.
        return ordens;
    }
    let Ok(mut f) = Fila::nova(texto) else {
        return vec![];
    };
    let mut a = Andar::novo(registro, saber);
    while let Some(l) = f.letra(0) {
        a.passar(l, f.escrito(0));
        f.i += 1;
    }
    let mut l = a.opcoes();
    l.extend(ordens);
    l
}

/// O resto de uma opção de várias palavras que já começou a ser escrita: depois de
/// `em ordem`, falta `de`.
fn seguindo(texto: &str, registro: &Registro, saber: &Saber) -> Vec<String> {
    /// `na mesma peça de b` é a mais comprida.
    const PALAVRAS: usize = 6;
    let (mut inicio, mut ditas, mut l) = (texto, Vec::new(), Vec::new());
    for _ in 0..PALAVRAS {
        let antes = inicio.trim_end();
        let da_palavra = |c: char| c.is_alphanumeric() || "_.".contains(c);
        inicio = antes.trim_end_matches(da_palavra);
        // Coladas não são palavras de uma frase, e entre aspas é nome.
        if inicio.len() == antes.len() || antes.len() == texto.len() && ditas.is_empty() {
            break;
        }
        ditas.insert(0, limpo(&antes[inicio.len()..]));
        for o in todas(inicio, registro, saber) {
            let palavras: Vec<&str> = o.split_whitespace().collect();
            let bate = palavras.iter().zip(&ditas).all(|(a, b)| limpo(a) == *b);
            if bate && palavras.len() > ditas.len() && !o.starts_with('"') {
                let fim = if o.ends_with(' ') { " " } else { "" };
                l.push(palavras[ditas.len()..].join(" ") + fim);
            }
        }
    }
    l
}

/// Dada a linha até o cursor, o que pode vir depois.
pub fn completar(texto: &str, registro: &Registro, saber: &Saber) -> Completa {
    let aspas = abertas(texto);
    let de = aspas.unwrap_or_else(|| {
        let da_palavra = |c: char| c.is_alphanumeric() || "_.".contains(c);
        texto.trim_end_matches(da_palavra).len()
    });
    let Ok(mut f) = Fila::nova(&texto[..de]) else {
        return Completa::default();
    };
    let mut a = Andar::novo(registro, saber);
    while let Some(l) = f.letra(0) {
        a.passar(l, f.escrito(0));
        f.i += 1;
    }
    if aspas.is_some() {
        // `camisa + go`: só o último nome da área se completa.
        let aspa = texto[de..].chars().next().map_or(1, char::len_utf8);
        let dentro = &texto[de + aspa..];
        let ultimo = dentro.rfind(['+', ',']).map_or(0, |i| i + 1);
        let pedaco = &dentro[ultimo..];
        let pulou = ultimo + pedaco.len() - pedaco.trim_start().len();
        let quer = limpo(pedaco);
        let serve = |o: &String| {
            let o = miolo(o);
            o.starts_with(&quer) || o.rsplit(" > ").next().is_some_and(|u| u.starts_with(&quer))
        };
        let ordens = das_ordens(&texto[..de], registro, saber);
        let ordens = ordens.into_iter().filter(|o| o.starts_with('"'));
        let mut todas = a.entre_aspas();
        todas.extend(ordens.filter(|o| !todas.contains(o)).collect::<Vec<_>>());
        let l = todas.into_iter().filter(serve);
        return Completa {
            de: de + aspa + pulou,
            opcoes: l.map(|o| o[1..].to_owned()).collect(),
        };
    }
    let quer = limpo(&texto[de..]);
    let mut l = todas(&texto[..de], registro, saber);
    for o in seguindo(&texto[..de], registro, saber) {
        // `com ` não ajuda quem já tem `com partes b onde a `.
        if !l.iter().any(|x| x.starts_with(&o)) {
            l.push(o);
        }
    }
    let mut vistas = Vec::new();
    l.retain(|o| {
        let serve = miolo(o).starts_with(&quer) && !vistas.contains(o);
        vistas.push(o.clone());
        serve
    });
    // Colada no que veio antes, a palavra seguinte precisa do espaço.
    if quer.is_empty() && texto.ends_with(['"', ')']) {
        for o in &mut l {
            if o.starts_with(char::is_alphabetic) {
                o.insert(0, ' ');
            }
        }
    }
    Completa { de, opcoes: l }
}

/// Se a palavra escrita está errada aqui, a que mais se parece com ela.
fn parecida(a: &Andar, escrito: &str, igual_depois: bool) -> Option<String> {
    let livre = match &a.vem {
        Vem::Valor(_) | Vem::FimDoValor(_) | Vem::Campos => !igual_depois,
        Vem::Aceita | Vem::Usa | Vem::Perfil | Vem::Guarda | Vem::Motivo => true,
        _ => false,
    };
    let certas = a.opcoes();
    let certas: Vec<&str> = certas
        .iter()
        .filter(|o| o.ends_with('=') == igual_depois && !o.starts_with('"'))
        .filter_map(|o| o.trim_end_matches('=').split_whitespace().next())
        .filter(|o| o.starts_with(char::is_alphabetic))
        .collect();
    let quer = limpo(escrito);
    let ja_esta = certas.iter().any(|c| limpo(c) == quer) || UNIDADES.contains(&quer.as_str());
    if livre || ja_esta || quer.len() < 2 {
        return None;
    }
    let limpas: Vec<String> = certas.iter().map(|c| limpo(c)).collect();
    // Palavra curta se parece com qualquer uma: tem de começar igual.
    let serve = |c: &&String| quer.len() > 4 || c.chars().next() == quer.chars().next();
    let x = perto(&quer, limpas.iter().filter(serve).map(String::as_str))?;
    let i = limpas.iter().position(|c| c == x)?;
    Some(certas[i].to_owned())
}

/// A área escrita sem aspas ou com o nome quase certo: até onde ela vai e o nome dela.
fn sem_aspas(a: &Andar, f: &Fila) -> Option<(usize, String)> {
    let mut n = 0;
    while f.e_palavra(n) && limpo(f.escrito(n)) != "onde" {
        n += 1;
    }
    let ultima = f.letra(n.checked_sub(1)?)?;
    let quer = limpo(&f.texto[f.letra(0)?.de..ultima.ate]);
    let so = ["tudo", "partes", "bola", "caixa", "regiao"];
    if so.contains(&limpo(f.escrito(0)).as_str()) {
        return None;
    }
    let l: Vec<String> = a.saber.areas.iter().map(|n| limpo(n)).collect();
    let fim = |n: &&String| n.rsplit(" > ").next() == Some(quer.as_str());
    let achado = l.iter().find(fim).map(String::as_str);
    let achado = achado.or_else(|| perto(&quer, l.iter().map(String::as_str)))?;
    let i = l.iter().position(|n| n == achado)?;
    Some((ultima.ate, entre(&a.saber.areas[i])))
}

fn uma_troca(texto: &str, registro: &Registro, saber: &Saber) -> Option<String> {
    let mut f = Fila::nova(texto).ok()?;
    let mut a = Andar::novo(registro, saber);
    while let Some(l) = f.letra(0) {
        let troca = if !f.e_palavra(0) {
            None
        } else if a.vem == Vem::Area {
            sem_aspas(&a, &f)
        } else {
            parecida(&a, f.escrito(0), f.e_sinal(1, "=")).map(|c| (l.ate, c))
        };
        if let Some((ate, certa)) = troca {
            return Some(format!("{}{certa}{}", &texto[..l.de], &texto[ate..]));
        }
        a.passar(l, f.escrito(0));
        f.i += 1;
    }
    None
}

/// A linha que se quis escrever, quando só há palavra trocada ou área sem aspas. Ela sempre
/// se lê sem erro.
pub fn corrigir(texto: &str, registro: &Registro, saber: &Saber) -> Option<String> {
    /// Com mais erros do que isto, é outra linha.
    const TROCAS: usize = 4;
    let mut t = texto.trim().to_owned();
    let antes = t.clone();
    for _ in 0..TROCAS {
        match uma_troca(&t, registro, saber) {
            Some(nova) => t = nova,
            None => break,
        }
    }
    let le = if Pergunta::e_uma(&t) {
        Pergunta::ler(&t).is_ok()
    } else {
        Linha::ler(&t, registro).is_ok()
    };
    (t != antes && le).then_some(t)
}
