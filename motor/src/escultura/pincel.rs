//! O pincel, como se escreve e se salva, e o carimbo, que é uma batida dele na superfície.

use super::queda::{Aberta, Queda};
use glam::DVec3;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// O menor raio que faz sentido, em mm. A pressão não leva o pincel abaixo dele.
const RAIO: f64 = 0.1;

/// O mais que um traço leva um ponto, em mm: é o que a operação `traco` promete não passar. Vale
/// para uma batida só e para a soma das batidas soltas.
pub const TETO_MM: f64 = 10.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Pincel {
    #[schemars(range(min = 0.1, max = 50.0))]
    pub raio_mm: f64,
    pub efeito: Efeito,
    #[serde(default)]
    pub queda: Queda,
    /// De quanto em quanto ele bate ao andar, em parte do raio.
    #[serde(default = "espacamento")]
    #[schemars(range(min = 0.05, max = 4.0))]
    pub espacamento: f64,
    /// Em traço de `pontos` ou `aerografo`, cada batida soma com as outras, até 10 mm por traço: se
    /// um ponto fosse passar disso, o traço é recusado inteiro. Em `continuo`, `linha`, `curva` e
    /// `ancorado` não muda nada: um traço sobe no máximo o pedido, mesmo voltando ao mesmo
    /// lugar. Para somar, mande outro traço.
    #[serde(default)]
    pub acumular: bool,
    /// Não mexe em quem olha para o outro lado. Em superfície áspera pode rachar o relevo: o
    /// avesso de uma aba já fica de fora com `so_ligado`.
    #[serde(default)]
    pub so_frente: bool,
    /// Só mexe em quem se alcança pela superfície a partir do centro, sem sair do carimbo.
    #[serde(default = "sim")]
    pub so_ligado: bool,
    /// O que a pressão da caneta muda.
    #[serde(default)]
    pub pressao: Pressao,
}

fn espacamento() -> f64 {
    0.2
}

fn sim() -> bool {
    true
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Pressao {
    Nada,
    #[default]
    Forca,
    Raio,
    Ambos,
}

/// Para onde cada ponto anda. Os pincéis novos entram aqui.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "tipo", rename_all = "snake_case", deny_unknown_fields)]
pub enum Efeito {
    /// Sobe tantos mm para onde a superfície olha ali. Negativo desce.
    Relevo {
        #[schemars(range(min = -TETO_MM, max = TETO_MM))]
        mm: f64,
    },
}

impl Efeito {
    /// O caminho de um ponto onde a superfície olha para `normal`, com o peso inteiro.
    pub fn andar(self, normal: DVec3) -> DVec3 {
        match self {
            Self::Relevo { mm } => normal * mm,
        }
    }

    /// O mais que ele leva um ponto com o peso inteiro, em mm.
    pub fn altura(self) -> f64 {
        match self {
            Self::Relevo { mm } => mm.abs(),
        }
    }

    fn conferir(self) -> Result<(), String> {
        match self {
            Self::Relevo { mm } if mm != 0.0 && (-TETO_MM..=TETO_MM).contains(&mm) => Ok(()),
            Self::Relevo { mm } => Err(format!(
                "relevo de {mm} mm, e vai de -{TETO_MM} a {TETO_MM}, sem ser zero"
            )),
        }
    }
}

impl Pincel {
    /// Confere os limites e deixa pronto para a conta.
    pub fn abrir(&self) -> Result<Jeito, String> {
        if !(RAIO..=50.0).contains(&self.raio_mm) {
            return Err(format!("raio_mm = {}, e vai de 0,1 a 50", self.raio_mm));
        }
        if !(0.05..=4.0).contains(&self.espacamento) {
            return Err(format!(
                "espacamento = {}, e vai de 0,05 a 4 raios",
                self.espacamento
            ));
        }
        self.efeito.conferir()?;
        Ok(Jeito {
            efeito: self.efeito,
            queda: self.queda.abrir()?,
            acumular: self.acumular,
            so_frente: self.so_frente,
            so_ligado: self.so_ligado,
        })
    }

    /// O raio com a pressão `q`.
    pub fn raio_com(&self, q: f64) -> f64 {
        match self.pressao {
            Pressao::Nada | Pressao::Forca => self.raio_mm,
            Pressao::Raio | Pressao::Ambos => (self.raio_mm * q).max(RAIO),
        }
    }

    /// A parte da força com a pressão `q`.
    pub fn forca_com(&self, q: f64) -> f64 {
        match self.pressao {
            Pressao::Nada | Pressao::Raio => 1.0,
            Pressao::Forca | Pressao::Ambos => q,
        }
    }
}

/// Uma batida do pincel, com o centro já em cima da superfície.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Carimbo {
    pub centro: DVec3,
    /// A face em que o centro está.
    pub face: u32,
    pub raio: f64,
    /// De 0 a 1: a pressão da caneta.
    pub forca: f64,
    /// O número da passada, que não desce ao longo da lista. Dentro de uma vale o carimbo mais
    /// forte em cada ponto, e só passadas diferentes somam. A cópia da simetria leva o número
    /// da batida que ela copia.
    pub passo: u32,
    /// Para o olho, na queda projetada. A cópia da simetria olha do lado dela.
    pub olho: Option<DVec3>,
}

/// O pincel conferido, pronto para a conta.
#[derive(Clone, Debug, PartialEq)]
pub struct Jeito {
    pub efeito: Efeito,
    pub queda: Aberta,
    pub acumular: bool,
    pub so_frente: bool,
    pub so_ligado: bool,
}
