//! A peça por fórmula: formas, medidas com nome e contas, que só viram triângulos na hora de
//! juntar, conferir ou exportar.
//!
//! Uma peça é uma fila de passos: cada um põe, tira ou cruza uma forma. Todo número pode ser
//! uma conta com o nome das medidas, como `tubo + 2 * folga(deslizante)`.

pub mod apelidos;
pub mod contas;
pub mod contorno;
pub mod fora_da_caixa;
pub mod formas;
pub mod gerar;
pub(crate) mod guarda;
pub mod letras;
mod levadas;
pub(crate) mod lisa;
pub mod lista;
pub mod mista;
mod modelo;
pub(crate) mod mudar;
pub(crate) mod na_pele;
pub(crate) mod qual_peca;
pub mod real;
pub mod rosca;

use crate::{
    Cena,
    medida::{Fonte, Medidas},
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub use contas::Valores;
pub use contorno::{Contorno, Curva, Ponto};
pub use gerar::Gerada;
pub use letras::Letra;
pub use real::Real;

/// Erro máximo entre a fórmula e os triângulos, em mm, para quem não disser outro.
pub const ERRO: f64 = 0.01;

/// Um número, ou uma conta com o nome das medidas.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Num {
    Valor(f64),
    Conta(#[schemars(extend("quer" = "uma conta entre aspas"))] String),
}

impl Default for Num {
    fn default() -> Self {
        Self::Valor(0.0)
    }
}

impl From<f64> for Num {
    fn from(v: f64) -> Self {
        Self::Valor(v)
    }
}

impl From<&str> for Num {
    fn from(v: &str) -> Self {
        Self::Conta(v.into())
    }
}

/// Uma medida com nome: o valor sozinho, ou com a origem dele.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Cota {
    So(Num),
    Com(ComOrigem),
}

/// De onde veio o número e se alguém confirmou, como nas medidas do trabalho.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(extend("exemplo" = r#"{"valor": 25.5, "fonte": "medida", "encaixe": true}"#))]
pub struct ComOrigem {
    /// O número em mm ou a conta.
    pub valor: Num,
    /// `medida`, `foto`, `pesquisa` ou `estimada`.
    pub fonte: Fonte,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub confirmada: bool,
    /// Outra peça precisa entrar nesta medida: sem confirmar, não se exporta.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub encaixe: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub nota: String,
}

impl Cota {
    pub fn num(&self) -> &Num {
        match self {
            Self::So(n) => n,
            Self::Com(c) => &c.valor,
        }
    }

    /// Troca o valor. Número novo de medida confirmada precisa ser confirmado de novo.
    pub fn trocar(&mut self, novo: Num) {
        match self {
            Self::So(n) => *n = novo,
            Self::Com(c) => {
                c.confirmada &= c.valor == novo;
                c.valor = novo;
            }
        }
    }
}

/// O que um passo faz com o que já há.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Faz {
    #[default]
    Unir,
    Tirar,
    /// Fica só o que está nas duas.
    Cruzar,
}

fn e_unir(f: &Faz) -> bool {
    *f == Faz::Unir
}

fn zeros() -> [Num; 3] {
    [Num::default(), Num::default(), Num::default()]
}

fn sem_nada(l: &[Num; 3]) -> bool {
    l.iter().all(|n| *n == Num::Valor(0.0))
}

/// Uma forma posta no lugar.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(transform = apelidos::no_passo)]
pub struct Passo {
    /// Como a pessoa chama esta parte: "furo", "pino". É por ele que se diz o que é exato.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub nome: String,
    /// `unir`, `tirar` ou `cruzar`. Sem dizer, une.
    #[serde(default, skip_serializing_if = "e_unir")]
    pub faz: Faz,
    pub forma: Forma,
    /// Giro em graus em volta de X, depois Y, depois Z. Vem antes da posição.
    #[serde(default = "zeros", skip_serializing_if = "sem_nada")]
    pub giro: [Num; 3],
    /// Para onde vai o ponto 0,0,0 da forma.
    #[serde(default = "zeros", skip_serializing_if = "sem_nada")]
    pub posicao: [Num; 3],
    /// Mais cópias da mesma forma.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repetir: Option<Repetir>,
}

impl Passo {
    pub fn novo(nome: &str, faz: Faz, forma: Forma) -> Self {
        Self {
            nome: nome.into(),
            faz,
            forma,
            giro: zeros(),
            posicao: zeros(),
            repetir: None,
        }
    }

    #[must_use]
    pub fn em(self, x: impl Into<Num>, y: impl Into<Num>, z: impl Into<Num>) -> Self {
        Self {
            posicao: [x.into(), y.into(), z.into()],
            ..self
        }
    }
}

/// Cópias em fila ou em roda.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Repetir {
    /// Quantas ao todo, com a primeira.
    pub vezes: Num,
    /// Quanto cada uma anda em relação à de antes, em mm.
    #[serde(default = "zeros", skip_serializing_if = "sem_nada")]
    pub anda: [Num; 3],
    /// Quanto cada uma gira em volta do eixo Z da peça, em graus.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gira: Option<Num>,
}

/// As formas. As redondas aceitam `diametro` ou `raio`, um dos dois. Todas ficam paradas em
/// Z = 0, com o meio em X = 0 e Y = 0, menos as que dizem os próprios pontos.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "tipo", rename_all = "snake_case", deny_unknown_fields)]
#[schemars(transform = apelidos::nas_formas)]
pub enum Forma {
    Caixa {
        lados: [Num; 3],
        /// Raio das quatro quinas em pé.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        canto: Option<Num>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        canto_topo: Option<Num>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        canto_base: Option<Num>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chanfro_topo: Option<Num>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chanfro_base: Option<Num>,
    },
    Cilindro {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        diametro: Option<Num>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        raio: Option<Num>,
        altura: Num,
        /// Diâmetro de um furo no meio, de um lado ao outro.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        furo: Option<Num>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        canto_topo: Option<Num>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        canto_base: Option<Num>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chanfro_topo: Option<Num>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chanfro_base: Option<Num>,
    },
    /// O que se tira para fazer um furo: aqui canto e chanfro abrem a boca.
    Furo {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        diametro: Option<Num>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        raio: Option<Num>,
        /// Sem ela, atravessa a peça inteira, para os dois lados da posição, e continua
        /// atravessando quando a peça muda.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        altura: Option<Num>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        canto_topo: Option<Num>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        canto_base: Option<Num>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chanfro_topo: Option<Num>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chanfro_base: Option<Num>,
    },
    Cone {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        diametro: Option<Num>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        raio: Option<Num>,
        /// Sem ele e sem `raio_topo`, faz ponta.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        diametro_topo: Option<Num>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        raio_topo: Option<Num>,
        altura: Num,
    },
    Esfera {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        diametro: Option<Num>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        raio: Option<Num>,
    },
    Anel {
        /// Do meio até o centro do tubo. `diametro`, no lugar dele, é o dobro.
        raio: Num,
        /// Raio do tubo. No pedido `construir` com `forma=anel`, `tubo` é a grossura, o dobro
        /// deste.
        tubo: Num,
    },
    /// Um tubo que segue uma linha.
    Tubo {
        #[schemars(length(min = 2, max = 10000))]
        pontos: Vec<[Num; 3]>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        diametro: Option<Num>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        raio: Option<Num>,
        /// A ponta emenda no começo.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        volta: bool,
    },
    Texto {
        /// Até 60 letras. Uma medida entre chaves entra como número, com ponto: `{aro}`,
        /// `{aro:.1f}` ou `{aro + 2 * folga(pino):.2f}`. Para a chave de verdade, `{{` e `}}`.
        #[schemars(length(min = 1, max = 600))]
        texto: String,
        /// O corpo da fonte, em mm, e não a altura do que se vê: um número costuma sair com uns
        /// 3/4 dele. Diga este ou `altura_letra`, um dos dois.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        altura: Option<Num>,
        /// A altura do texto desenhado, de baixo até em cima, em mm: com o mesmo número, "25.5" e
        /// "gol" saem com corpos diferentes.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        altura_letra: Option<Num>,
        /// Quanto a letra tem de fundo.
        espessura: Num,
        /// Arquivo `.ttf` ou `.otf`. Sem ele, a letra do motor.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fonte: Option<String>,
        /// O texto tem medida entre chaves. O motor marca sozinho quando a peça é feita.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        preenche: bool,
    },
    /// Um contorno esticado para cima.
    Esticar {
        contorno: Contorno,
        altura: Num,
        /// Quanto a parede fecha enquanto sobe, em graus. Negativo, abre.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        inclinacao: Option<Num>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        canto_topo: Option<Num>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        canto_base: Option<Num>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chanfro_topo: Option<Num>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chanfro_base: Option<Num>,
    },
    /// Um contorno girado em volta de Z: o X dele é a distância do eixo, e o Y, a altura.
    Girar {
        contorno: Contorno,
        /// Sem dizer, a volta inteira.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        graus: Option<Num>,
    },
    /// Um contorno embaixo e outro em cima, com a parede reta entre os dois.
    Ligar {
        de: Contorno,
        ate: Contorno,
        altura: Num,
    },
    /// Uma barra com rosca. Tirada de uma peça, faz a rosca de dentro.
    Rosca {
        /// Uma da tabela, como `M10x1`. Sem ela, diga `diametro` e `passo`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        norma: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        diametro: Option<Num>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        passo: Option<Num>,
        comprimento: Num,
        #[serde(default, skip_serializing_if = "e_direita")]
        mao: Mao,
        /// Por lado. Afina a barra que se põe e alarga a que se tira.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        folga: Option<Num>,
        /// Chanfro de 45 graus na ponta de cima, para o primeiro fio entrar direito.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        entrada_topo: Option<Num>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        entrada_base: Option<Num>,
    },
    /// Um contorno deitado na pele curva de uma peça que já existe. `tirar` faz sulco, `unir` faz
    /// relevo, e com `cor` só pinta. Na pele, `posicao` vai para a direita e para cima, e o
    /// `giro` é só o Z.
    NaPele {
        curva: Curva,
        /// A linha não fecha: vai do primeiro ponto ao último.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        aberta: bool,
        largura: Num,
        /// Do fundo, ou do alto, até a pele, igual em toda a volta.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        profundidade: Option<Num>,
        /// O ponto da pele em que fica o 0,0 da curva.
        centro: [f64; 3],
        /// Para onde a pele olha ali.
        normal: [f64; 3],
        /// Troca a direita pela esquerda, para o outro lado do rosto.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        espelhada: bool,
        /// Só pinta, com esta cor: RGBA linear, de 0 a 1.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cor: Option<[f32; 4]>,
        /// O nome da área em que ele foi preso.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        area: String,
        /// A beira dessa área, vista de frente: o contorno não sai dela.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        cabe: Vec<[f64; 2]>,
    },
    /// Vários passos que contam como uma forma só.
    Conjunto {
        #[schemars(length(min = 1, max = 200))]
        passos: Vec<Passo>,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Mao {
    #[default]
    Direita,
    Esquerda,
}

fn e_direita(m: &Mao) -> bool {
    *m == Mao::Direita
}

fn erro_padrao() -> f64 {
    ERRO
}

fn e_o_padrao(e: &f64) -> bool {
    *e == ERRO
}

/// A peça por fórmula, como fica guardada.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Formula {
    /// Cada medida com nome, em mm: um número, uma conta ou o valor com a origem.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub medidas: BTreeMap<String, Cota>,
    /// O que se põe e o que se tira, na ordem.
    #[schemars(length(min = 1, max = 200))]
    pub passos: Vec<Passo>,
    /// Quanto o triângulo pode se afastar da fórmula, em mm. O erro cai para o lado da folga.
    #[serde(default = "erro_padrao", skip_serializing_if = "e_o_padrao")]
    #[schemars(range(min = 0.0005, max = 1.0))]
    pub erro_mm: f64,
    /// A folga de cada encaixe que valeu, tirada do perfil quando a peça foi feita.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub folgas: BTreeMap<String, f64>,
    /// O desenho das letras de cada arquivo de fonte: a peça se refaz sem ele.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub letras: BTreeMap<String, BTreeMap<char, Letra>>,
    /// Para onde a peça foi levada depois de pronta: três colunas do giro e a posição.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lugar: Option<[f64; 12]>,
    /// Peça mista: os passos que continuam exatos. O resto é a casca, que se esculpe.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exatos: Vec<String>,
    /// Peça mista: quanto em volta da parte exata também não se mexe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margem_mm: Option<f64>,
    /// Isto é o objeto real em que outra peça encaixa, e não se imprime. Só o motor escreve.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(skip)]
    pub real: Option<Real>,
}

impl Formula {
    pub fn nova(passos: Vec<Passo>) -> Self {
        Self {
            medidas: BTreeMap::new(),
            passos,
            erro_mm: ERRO,
            folgas: BTreeMap::new(),
            letras: BTreeMap::new(),
            lugar: None,
            exatos: vec![],
            margem_mm: None,
            real: None,
        }
    }

    #[must_use]
    pub fn com(mut self, nome: &str, valor: impl Into<Num>) -> Self {
        self.medidas.insert(nome.into(), Cota::So(valor.into()));
        self
    }

    /// As medidas de encaixe que ninguém confirmou, com o valor. Conta não se confirma: valem
    /// as de que ela sai.
    fn por_confirmar(&self) -> impl Iterator<Item = (&str, f64, Fonte)> {
        self.medidas.iter().filter_map(|(n, c)| match c {
            Cota::Com(ComOrigem {
                valor: Num::Valor(v),
                fonte,
                confirmada: false,
                encaixe: true,
                ..
            }) => Some((n.as_str(), *v, *fonte)),
            _ => None,
        })
    }

    /// As medidas de encaixe que ninguém confirmou, em palavras.
    pub fn sem_confirmar(&self) -> Vec<String> {
        let l = self.por_confirmar();
        l.map(|(n, v, f)| format!("{n} = {v} mm ({})", f.em_texto()))
            .collect()
    }
}

impl Cena {
    /// As medidas de encaixe das peças por fórmula que ninguém confirmou, nem na peça nem no
    /// trabalho.
    pub fn medidas_sem_confirmar(&self, do_trabalho: &Medidas) -> Vec<String> {
        let mut l = Vec::new();
        for o in &self.objetos {
            let Some(f) = &o.formula else { continue };
            let faltam = f.por_confirmar().filter(|(n, v, _)| {
                let m = do_trabalho.get(*n);
                !m.is_some_and(|m| m.confirmada && (m.valor_mm - v).abs() < 1e-9)
            });
            l.extend(
                faltam.map(|(n, v, fonte)| {
                    format!("{}: {n} = {v} mm ({})", o.nome, fonte.em_texto())
                }),
            );
        }
        l
    }
}
