//! Os encaixes: a folga de cada tipo, o pino, o cupom de teste e o rigor da conferência
//! entre peças. Os valores de fábrica estão em `motor/padroes/encaixes.json`.

use super::perfil::Perfil;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Encaixes {
    /// O tipo de quem não disser outro.
    pub padrao: String,
    pub tipos: BTreeMap<String, Tipo>,
    pub pino: Pinos,
    pub conferir: Conferir,
    pub cupom: Cupom,
}

/// Um jeito de duas peças se encaixarem. A folga é sempre por lado.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Tipo {
    #[schemars(range(min = -2.0, max = 20.0))]
    pub folga_mm: f64,
    /// Da menor à maior que a conferência deixa passar.
    pub aceita_mm: [f64; 2],
    /// Onde a folga vale.
    #[serde(default)]
    pub mede: Mede,
    #[serde(default)]
    pub descricao: String,
}

/// O que se confere num encaixe.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Mede {
    /// A folga das paredes ao longo do encaixe: pino, luva, gaveta.
    #[default]
    Paredes,
    /// A de toda face que está de frente para a outra peça: rosca, cone.
    Faces,
    /// Só o volume que as duas dividem: um lugar que precisa ficar vago.
    Volume,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Pinos {
    /// Tipo de encaixe do pino no furo.
    pub tipo: String,
    pub modo: Modo,
    #[schemars(range(min = 0.8, max = 100.0))]
    pub diametro_mm: f64,
    /// Quanto o pino entra em cada peça.
    #[schemars(range(min = 0.4, max = 200.0))]
    pub entra_mm: f64,
    /// Quanto o furo é mais fundo do que o pino entra.
    #[schemars(range(min = 0.0, max = 20.0))]
    pub fundo_mm: f64,
    #[schemars(range(min = 0.0, max = 20.0))]
    pub chanfro_mm: f64,
    /// Quanto se corta de um lado do pino solto, para ele deitar na mesa.
    #[schemars(range(min = 0.0, max = 20.0))]
    pub chato_mm: f64,
    /// Pinos soltos a mais, para perder ou quebrar.
    #[schemars(range(min = 0, max = 100))]
    pub reservas: u32,
    /// Material que precisa sobrar em volta do furo.
    #[schemars(range(min = 0.0, max = 50.0))]
    pub parede_mm: f64,
    /// Quanto o pino fixo entra na peça que o segura.
    #[schemars(range(min = 0.0, max = 50.0))]
    pub raiz_mm: f64,
    /// Grossura do pino que `dividir` deixa preso numa das peças.
    #[schemars(range(min = 0.8, max = 100.0))]
    pub fixo_diametro_mm: f64,
    #[schemars(range(min = 0.8, max = 200.0))]
    pub fixo_comprimento_mm: f64,
    /// Pino impresso em pé mais fino do que isto quebra entre as camadas.
    #[schemars(range(min = 0.0, max = 100.0))]
    pub em_pe_diametro_min_mm: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Modo {
    /// Furo nas duas peças, e o pino impresso deitado, à parte.
    Solto,
    /// O pino nasce numa das peças.
    Fixo,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Conferir {
    /// Volume que duas peças podem dividir sem contar como batida.
    #[schemars(range(min = 0.0, max = 1000.0))]
    pub cruza_max_mm3: f64,
    /// Mais perto do que isto, encosta.
    #[schemars(range(min = 0.0, max = 1.0))]
    pub encosta_mm: f64,
    /// Superfícies mais longe do que isto não fazem parte do encaixe.
    #[schemars(range(min = 0.1, max = 20.0))]
    pub alcance_mm: f64,
    /// Distância entre os pontos testados no caminho da montagem.
    #[schemars(range(min = 0.01, max = 10.0))]
    pub caminho_passo_mm: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Cupom {
    pub folgas_mm: Vec<f64>,
    /// Material em volta do encaixe.
    #[schemars(range(min = 0.5, max = 50.0))]
    pub margem_mm: f64,
    /// Espessura da fatia, de cada lado do encaixe.
    #[schemars(range(min = 0.5, max = 100.0))]
    pub altura_mm: f64,
    /// Altura do número de cada um.
    #[schemars(range(min = 1.0, max = 50.0))]
    pub numero_mm: f64,
    #[schemars(range(min = 0.1, max = 10.0))]
    pub relevo_mm: f64,
    /// Diâmetros do cupom de pinos em pé.
    pub em_pe_mm: Vec<f64>,
}

impl Encaixes {
    pub fn tipo(&self, nome: &str) -> Result<&Tipo, String> {
        self.tipos.get(nome).ok_or_else(|| {
            let l: Vec<&str> = self.tipos.keys().map(String::as_str).collect();
            format!(
                "não conheço o encaixe {nome}. Existem: {}. Um novo entra em encaixes.json",
                l.join(", ")
            )
        })
    }

    /// A folga por lado: a que o cupom calibrou no perfil ou, sem ela, a do tipo.
    pub fn folga(&self, nome: &str, perfil: &Perfil) -> Result<f64, String> {
        let do_tipo = self.tipo(nome)?.folga_mm;
        Ok(perfil.folgas.get(nome).copied().unwrap_or(do_tipo))
    }

    /// A menor e a maior folga aceitas. Calibrada fora da faixa do tipo, a faixa anda junto.
    pub fn aceita(&self, nome: &str, perfil: &Perfil) -> Result<[f64; 2], String> {
        let t = self.tipo(nome)?;
        let anda = self.folga(nome, perfil)? - t.folga_mm;
        Ok(t.aceita_mm.map(|f| f + anda))
    }
}
