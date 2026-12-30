//! Peça nova a partir de uma forma pronta.

use crate::operacoes::registro::operacao;
use crate::{
    Cena, Malha, Objeto,
    contrato::{Dado, Operacao},
    formas, prontas,
    zona::Zona,
};
use glam::DVec3;
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Criar {
    /// A forma e as medidas dela, em mm.
    pub forma: FormaPronta,
    /// Onde fica o meio da base. Sem dizer, no chão, em 0,0,0. O tubo já diz os pontos.
    #[serde(default)]
    #[schemars(inner(range(min = -1000.0, max = 1000.0)))]
    pub posicao: [f64; 3],
    /// Nome da peça. Sem ele, o da forma.
    pub nome: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, JsonSchema)]
#[serde(tag = "tipo", rename_all = "snake_case", deny_unknown_fields)]
pub enum FormaPronta {
    Plano {
        #[schemars(range(min = 0.01, max = 1000.0))]
        lado: f64,
    },
    Grade {
        #[schemars(inner(range(min = 0.01, max = 1000.0)))]
        lados: [f64; 2],
        #[schemars(inner(range(min = 1, max = 500)))]
        divisoes: [u32; 2],
    },
    Cubo {
        #[schemars(inner(range(min = 0.01, max = 1000.0)))]
        lados: [f64; 3],
    },
    Circulo {
        #[schemars(range(min = 0.01, max = 500.0))]
        raio: f64,
        #[serde(default = "trinta_e_dois")]
        #[schemars(range(min = 3, max = 1000))]
        lados: u32,
    },
    Esfera {
        #[schemars(range(min = 0.01, max = 500.0))]
        raio: f64,
        #[serde(default = "trinta_e_dois")]
        #[schemars(range(min = 3, max = 1000))]
        lados: u32,
        #[serde(default = "dezesseis")]
        #[schemars(range(min = 3, max = 500))]
        aneis: u32,
    },
    Icosfera {
        #[schemars(range(min = 0.01, max = 500.0))]
        raio: f64,
        #[serde(default = "tres")]
        #[schemars(range(min = 1, max = 8))]
        divisoes: u32,
    },
    Cilindro {
        #[schemars(range(min = 0.01, max = 500.0))]
        raio: f64,
        #[schemars(range(min = 0.01, max = 1000.0))]
        altura: f64,
        #[serde(default = "trinta_e_dois")]
        #[schemars(range(min = 3, max = 1000))]
        lados: u32,
    },
    Cone {
        #[schemars(range(min = 0.0, max = 500.0))]
        raio: f64,
        #[serde(default)]
        #[schemars(range(min = 0.0, max = 500.0))]
        raio_topo: f64,
        #[schemars(range(min = 0.01, max = 1000.0))]
        altura: f64,
        #[serde(default = "trinta_e_dois")]
        #[schemars(range(min = 3, max = 1000))]
        lados: u32,
    },
    Anel {
        /// Do meio até o centro do tubo.
        #[schemars(range(min = 0.01, max = 500.0))]
        raio: f64,
        #[schemars(range(min = 0.01, max = 500.0))]
        tubo: f64,
        #[serde(default = "quarenta_e_oito")]
        #[schemars(range(min = 3, max = 1000))]
        lados: u32,
        #[serde(default = "doze")]
        #[schemars(range(min = 3, max = 500))]
        lados_do_tubo: u32,
    },
    Texto {
        #[schemars(length(min = 1, max = 60))]
        texto: String,
        #[schemars(range(min = 1.0, max = 500.0))]
        altura: f64,
        #[schemars(range(min = 0.1, max = 100.0))]
        espessura: f64,
    },
    Tubo {
        #[schemars(length(min = 2, max = 10000))]
        pontos: Vec<[f64; 3]>,
        #[schemars(range(min = 0.01, max = 500.0))]
        raio: f64,
        #[serde(default = "dezesseis")]
        #[schemars(range(min = 3, max = 500))]
        lados: u32,
        /// A ponta emenda no começo.
        #[serde(default)]
        volta: bool,
    },
}

fn tres() -> u32 {
    3
}

fn doze() -> u32 {
    12
}

fn dezesseis() -> u32 {
    16
}

fn trinta_e_dois() -> u32 {
    32
}

fn quarenta_e_oito() -> u32 {
    48
}

impl FormaPronta {
    fn nome(&self) -> &'static str {
        match self {
            Self::Plano { .. } => "Plano",
            Self::Grade { .. } => "Grade",
            Self::Cubo { .. } => "Cubo",
            Self::Circulo { .. } => "Círculo",
            Self::Esfera { .. } => "Esfera",
            Self::Icosfera { .. } => "Icosfera",
            Self::Cilindro { .. } => "Cilindro",
            Self::Cone { .. } => "Cone",
            Self::Anel { .. } => "Anel",
            Self::Texto { .. } => "Texto",
            Self::Tubo { .. } => "Tubo",
        }
    }

    fn malha(&self) -> Result<Malha, String> {
        Ok(match self {
            Self::Plano { lado } => prontas::grade(*lado, *lado, [1, 1]),
            Self::Grade { lados, divisoes } => prontas::grade(lados[0], lados[1], *divisoes),
            Self::Cubo { lados } => formas::caixa(lados[0], lados[1], lados[2]),
            Self::Circulo { raio, lados } => prontas::circulo(*raio, *lados),
            Self::Esfera { raio, lados, aneis } => prontas::esfera(*raio, *lados, *aneis),
            Self::Icosfera { raio, divisoes } => prontas::icosfera(*raio, *divisoes),
            Self::Cilindro {
                raio,
                altura,
                lados,
            } => prontas::cone(*raio, *raio, *altura, *lados),
            Self::Cone {
                raio, raio_topo, ..
            } if *raio == 0.0 && *raio_topo == 0.0 => {
                return Err("o cone precisa de raio embaixo ou em cima".into());
            }
            Self::Cone {
                raio,
                raio_topo,
                altura,
                lados,
            } => prontas::cone(*raio, *raio_topo, *altura, *lados),
            Self::Anel { raio, tubo, .. } if tubo >= raio => {
                return Err(format!(
                    "o tubo de {tubo} mm não cabe num anel de raio {raio}: ele se cruzaria no meio"
                ));
            }
            Self::Anel {
                raio,
                tubo,
                lados,
                lados_do_tubo,
            } => prontas::rosca(*raio, *tubo, *lados, *lados_do_tubo),
            Self::Texto {
                texto,
                altura,
                espessura,
            } => prontas::texto(texto, *altura, *espessura)?,
            Self::Tubo {
                pontos,
                raio,
                lados,
                volta,
            } => {
                let l: Vec<DVec3> = pontos.iter().copied().map(DVec3::from).collect();
                prontas::tubo_na_linha(&l, *raio, *lados, *volta)?
            }
        })
    }
}

operacao! {
    Criar: "criar",
    "põe na cena uma peça nova: plano, grade, cubo, círculo, esfera, icosfera, cilindro, \
     cone, anel, texto ou tubo",
    ["criar", "adicionar", "forma", "cubo", "esfera", "cilindro", "cone", "anel", "texto",
     "tubo", "pino"],
    altera [Dado::Pecas], exige [], ate 1000.0;

    const JA_DIZ_ONDE: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, _alvo: &[usize]) -> Result<(), String> {
        let mut malha = self.forma.malha()?;
        if let Some(m) = cena.neutro() {
            malha.material = vec![m; malha.triangulos.len()];
        }
        let nome = cena.nome_livre(self.nome.as_deref().unwrap_or(self.forma.nome()));
        cena.objetos.push(Objeto {
            posicao: self.posicao,
            ..Objeto::novo(nome, malha)
        });
        Ok(())
    }
}
