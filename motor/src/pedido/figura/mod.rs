//! O arquivo da figura: como ela precisa ficar, até onde o motor pode ir sozinho e o que se
//! entrega. É texto, uma coisa por linha, em quatro blocos: `medidas`, `regras`, `limites` e
//! `entrega`. Aqui ele só é lido, somado ao modelo da casa e escrito de volta; quem compara com
//! a figura é `versoes::falta`, e quem faz o que falta, `versoes::cumprir`.

mod escritor;
mod leitor;

use crate::{
    frase::limpo,
    linha::{Area, CAMPOS, Campo, Conta, Lugar, Sinal},
    medida::Fonte,
    zona::Zona,
};
use std::collections::BTreeMap;

/// O nome do arquivo na pasta do trabalho.
pub const ARQUIVO: &str = "figura.txt";
/// A pasta dos modelos da casa, dentro da de configuração.
pub const MODELOS: &str = "figuras";

/// A obrigatória impede a entrega. A desejável o motor tenta e, se não der, diz o que faltou.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Forca {
    #[default]
    Obrigatoria,
    Desejavel,
}

/// `>= 1.2 desejável`.
#[derive(Clone, Debug, PartialEq)]
pub struct Exige {
    pub sinal: Sinal,
    pub valor: Conta,
    pub forca: Forca,
}

/// O que uma regra pede.
#[derive(Clone, Debug, PartialEq)]
pub enum Pede {
    /// `parede >= 0.8 em "capa"`.
    Medida {
        campo: &'static Campo,
        lugar: Lugar,
        exige: Vec<Exige>,
    },
    /// `folga entre "cabelo" e "óculos" >= 0.5`.
    Folga {
        entre: [String; 2],
        exige: Vec<Exige>,
    },
    /// `"chapéu" encosta em "cabeça"`.
    Encosta { areas: [String; 2], forca: Forca },
    /// `"olho direito" igual a "olho esquerdo"`: um é o espelho do outro.
    Igual {
        areas: [String; 2],
        cor: bool,
        forca: Forca,
    },
    /// `"base" alinhado com "corpo" em x`: o meio das duas fica no mesmo lugar daquele eixo.
    Alinhado {
        areas: [String; 2],
        eixo: char,
        forca: Forca,
    },
    /// `não mexer em "rosto"`.
    NaoMexer(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Regra {
    pub pede: Pede,
    /// A ação que resolve, escrita depois dos dois-pontos. Sem ela, o motor escolhe.
    pub faz: Option<String>,
    /// O modelo da casa de onde ela veio.
    pub de: Option<String>,
}

/// Uma medida com nome, que as regras e as linhas podem usar.
#[derive(Clone, Debug, PartialEq)]
pub struct Valor {
    pub conta: Conta,
    pub fonte: Fonte,
    pub confirmada: bool,
    pub encaixe: bool,
    pub nota: String,
    pub de: Option<String>,
}

/// Até onde o motor vai sozinho. O que não foi dito não limita.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Limites {
    /// Quanto um ponto pode andar, em mm.
    pub mover_mm: Option<f64>,
    /// Quanto o volume e o número de triângulos podem mudar, em porcentagem.
    pub volume_pct: Option<f64>,
    pub triangulos_pct: Option<f64>,
    /// As únicas áreas em que ele pode mexer.
    pub so_em: Vec<String>,
    pub tentativas: Option<usize>,
    pub segundos: Option<f64>,
    /// O que ele pode aceitar, com o motivo: `parede`.
    pub aceitar: BTreeMap<String, String>,
    /// As ações que ele só faz com o seu sim.
    pub perguntar: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entrega {
    pub arquivos: Vec<String>,
    pub separadas: Option<bool>,
    pub perfil: Option<String>,
    pub bico_mm: Option<f64>,
    pub camada_mm: Option<f64>,
    pub altura_mm: Option<f64>,
    pub pecas: Option<usize>,
    /// Quantos triângulos cabem em cada arquivo.
    pub triangulos: Option<usize>,
    /// O que precisa passar antes de exportar.
    pub conferir: Vec<String>,
}

/// O que se pode pedir em `conferir`.
pub const CONFERENCIAS: [(&str, &str); 3] = [
    ("problemas", "nada na lista de problemas impede a impressão"),
    ("medidas", "toda medida de encaixe está confirmada"),
    ("montagem", "cada peça entra e sai sem bater"),
];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Figura {
    /// Os modelos da casa, do primeiro ao último: o de depois vale mais.
    pub usa: Vec<String>,
    pub medidas: BTreeMap<String, Valor>,
    pub regras: Vec<Regra>,
    /// As do modelo da casa que esta figura não quer.
    pub tirar: Vec<Pede>,
    pub limites: Limites,
    pub entrega: Entrega,
}

impl Pede {
    /// Do que ela trata, sem os valores: duas com a mesma chave são a mesma regra.
    pub fn chave(&self) -> String {
        let par = |t: &str, l: &[String; 2]| format!("{t} {} | {}", limpo(&l[0]), limpo(&l[1]));
        match self {
            Self::Medida { campo, lugar, .. } => {
                format!("{} {}", campo.nome, limpo(&escritor::lugar(lugar)))
            }
            Self::Folga { entre, .. } => par("folga", entre),
            Self::Encosta { areas, .. } => par("encosta", areas),
            Self::Igual { areas, .. } => par("igual", areas),
            Self::Alinhado { areas, eixo, .. } => par(&format!("alinhado {eixo}"), areas),
            Self::NaoMexer(a) => format!("não mexer {}", limpo(a)),
        }
    }

    pub fn escrever(&self) -> String {
        escritor::pede(self)
    }
}

impl Figura {
    /// Lê o texto. O erro diz a linha.
    pub fn ler(texto: &str) -> Result<Self, String> {
        leitor::ler(texto)
    }

    /// O arquivo inteiro. Com `origem`, cada coisa que veio de um modelo da casa diz de qual.
    pub fn escrever(&self, origem: bool) -> String {
        escritor::escrever(self, origem)
    }

    /// Já somada: sem dizer de que modelo cada coisa veio, nem os modelos.
    pub fn sem_origem(&self) -> Self {
        let mut f = self.clone();
        f.usa.clear();
        f.tirar.clear();
        f.medidas.values_mut().for_each(|m| m.de = None);
        f.regras.iter_mut().for_each(|r| r.de = None);
        f
    }

    /// Com o que a entrega pede da forma escrito como regra: a altura final.
    pub fn com_a_entrega(&self) -> Self {
        let mut f = self.clone();
        let Some(a) = self.entrega.altura_mm else {
            return f;
        };
        let altura = |r: &Regra| {
            matches!(&r.pede, Pede::Medida { campo, lugar, .. }
            if campo.nome == "altura" && lugar.area == Area::Zona(Zona::Tudo) && lugar.onde.is_none())
        };
        if let (false, Some(campo)) = (
            f.regras.iter().any(altura),
            CAMPOS.iter().find(|c| c.nome == "altura"),
        ) {
            f.regras.push(Regra {
                pede: Pede::Medida {
                    campo,
                    lugar: Lugar {
                        area: Area::Zona(Zona::Tudo),
                        onde: None,
                        espera: None,
                    },
                    exige: vec![Exige {
                        sinal: Sinal::Igual,
                        valor: Conta::Numero(a),
                        forca: Forca::Obrigatoria,
                    }],
                },
                faz: None,
                de: None,
            });
        }
        f
    }

    /// Esta figura por cima do modelo `nome`: o que ela diz vale mais, e o resto vem dele.
    pub fn sobre(mut self, nome: &str, base: &Self) -> Self {
        let de = |x: &Option<String>| x.clone().or_else(|| Some(nome.to_owned()));
        for (k, v) in &base.medidas {
            let novo = || Valor {
                de: de(&v.de),
                ..v.clone()
            };
            self.medidas.entry(k.clone()).or_insert_with(novo);
        }
        let minhas: Vec<String> = self.regras.iter().map(|r| r.pede.chave()).collect();
        let fora: Vec<String> = self.tirar.iter().map(Pede::chave).collect();
        let dele = base.regras.iter().filter(|r| {
            let c = r.pede.chave();
            !minhas.contains(&c) && !fora.contains(&c)
        });
        let mut regras: Vec<Regra> = dele
            .map(|r| Regra {
                de: de(&r.de),
                ..r.clone()
            })
            .collect();
        regras.append(&mut self.regras);
        self.regras = regras;
        let (l, b) = (&mut self.limites, &base.limites);
        l.mover_mm = l.mover_mm.or(b.mover_mm);
        l.volume_pct = l.volume_pct.or(b.volume_pct);
        l.triangulos_pct = l.triangulos_pct.or(b.triangulos_pct);
        l.tentativas = l.tentativas.or(b.tentativas);
        l.segundos = l.segundos.or(b.segundos);
        for (k, v) in &b.aceitar {
            l.aceitar.entry(k.clone()).or_insert_with(|| v.clone());
        }
        let herda = |l: &mut Vec<String>, b: &Vec<String>| {
            if l.is_empty() {
                l.clone_from(b);
            }
        };
        herda(&mut l.so_em, &b.so_em);
        herda(&mut l.perguntar, &b.perguntar);
        let (e, b) = (&mut self.entrega, &base.entrega);
        herda(&mut e.arquivos, &b.arquivos);
        herda(&mut e.conferir, &b.conferir);
        e.separadas = e.separadas.or(b.separadas);
        e.perfil = e.perfil.take().or_else(|| b.perfil.clone());
        e.bico_mm = e.bico_mm.or(b.bico_mm);
        e.camada_mm = e.camada_mm.or(b.camada_mm);
        e.altura_mm = e.altura_mm.or(b.altura_mm);
        e.pecas = e.pecas.or(b.pecas);
        e.triangulos = e.triangulos.or(b.triangulos);
        self
    }
}
