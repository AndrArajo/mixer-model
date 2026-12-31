//! O perfil: a impressora, o bico, a camada e o material, em números. Os valores de fábrica
//! estão em `motor/padroes/perfis.json`; aqui só se diz o que cada campo aceita.

use super::camadas::Config;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// Limites de uma impressora com um material, em mm.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Perfil {
    pub descricao: String,
    #[schemars(range(min = 0.05, max = 5.0))]
    pub bico_mm: f64,
    #[schemars(range(min = 0.01, max = 5.0))]
    pub camada_mm: f64,
    /// Largura de uma linha de plástico.
    #[schemars(range(min = 0.05, max = 10.0))]
    pub linha_mm: f64,
    #[schemars(range(min = 0.0, max = 50.0))]
    pub parede_min_mm: f64,
    #[schemars(range(min = 0.0, max = 50.0))]
    pub parede_recomendada_mm: f64,
    /// Vão mais estreito do que isto a impressora costuma colar.
    #[schemars(range(min = 0.05, max = 10.0))]
    pub vao_min_mm: f64,
    #[schemars(range(min = 0.0, max = 50.0))]
    pub saliencia_min_diametro_mm: f64,
    #[schemars(range(min = 0.0, max = 90.0))]
    pub overhang_graus: f64,
    #[schemars(range(min = 0.0, max = 10.0))]
    pub base_tolerancia_mm: f64,
    #[schemars(range(min = 0.0, max = 100000.0))]
    pub area_contato_min_mm2: f64,
    /// Peça que encosta menos do que o mínimo ainda assenta se ao menos isto deita na mesa.
    #[schemars(range(min = 0.0, max = 100000.0))]
    pub assenta_min_mm2: f64,
    /// Quanto o centro de massa precisa ficar para dentro da borda do apoio.
    #[schemars(range(min = 0.0, max = 100.0))]
    pub tombo_margem_mm: f64,
    /// Casca solta com menos volume do que isto não vira plástico.
    #[schemars(range(min = 0.0, max = 100.0))]
    pub farelo_mm3: f64,
    /// Mais triângulos do que isto não se exportam.
    #[schemars(range(min = 1, max = 100000000))]
    pub triangulos_max: usize,
    /// Vão entre uma peça e outra na mesma mesa.
    #[schemars(range(min = 0.0, max = 200.0))]
    pub entre_pecas_mm: f64,
    #[schemars(range(min = 0.01, max = 30.0))]
    pub densidade_g_cm3: f64,
    #[schemars(range(min = 0.0, max = 50.0))]
    pub parede_fatiador_mm: f64,
    /// Quanto do miolo é plástico, de 0 a 1.
    #[schemars(range(min = 0.0, max = 1.0))]
    pub infill: f64,
    pub primeira_camada: PrimeiraCamada,
    pub compensacao: Compensacao,
    pub brim: Brim,
    pub degrau: LimitesDeDegrau,
    pub logo: LimitesDeLogo,
    pub material: Plastico,
    /// Folga por lado que o cupom mostrou servir nesta impressora com este material, pelo
    /// tipo do encaixe. Vale no lugar da de `encaixes.json`.
    pub folgas: BTreeMap<String, f64>,
    /// Folga por lado que o cupom mostrou não servir, pelo tipo do encaixe.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub nao_serviram: BTreeMap<String, Vec<f64>>,
    /// Arquivos que vão inteiros para dentro do 3MF: caminho lá dentro e conteúdo.
    pub fatiador: BTreeMap<String, Value>,
    /// Do projeto: o motor guarda e entrega, sem interpretar.
    pub extra: Map<String, Value>,
    /// Quanto cabe na impressora: largura, fundo e altura. Sem dizer, o tamanho não conta na
    /// hora de propor cortes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mesa_mm: Option<[f64; 3]>,
    /// O que muda na peça que tem rosca. Sem ele, ela é medida como as outras.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rosca: Option<Rosca>,
    /// Plug-in que faz um pedido no lugar do motor: `{"consertar": "figuras.remendo"}`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub jeitos: BTreeMap<String, String>,
}

/// Como se imprime uma peça com rosca, e quanto dela precisa engatar.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Rosca {
    /// A camada da peça inteira, mais fina para o filete sair.
    #[schemars(range(min = 0.01, max = 5.0))]
    pub camada_mm: f64,
    /// Passo menor do que isto é avisado.
    #[schemars(range(min = 0.0, max = 20.0))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passo_min_mm: Option<f64>,
    /// Menos fios engajados do que isto é recusado.
    #[schemars(range(min = 0.0, max = 100.0))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fios_min: Option<f64>,
    /// Menos fios engajados do que isto é avisado.
    #[schemars(range(min = 0.0, max = 100.0))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fios_recomendado: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PrimeiraCamada {
    #[schemars(range(min = 0.01, max = 5.0))]
    pub altura_mm: f64,
    #[schemars(range(min = 0.05, max = 10.0))]
    pub linha_mm: f64,
}

/// Quanto o fatiador muda o desenho de cada camada.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Compensacao {
    /// Positiva: o contorno de fora cresce, para cada lado.
    #[schemars(range(min = -2.0, max = 2.0))]
    pub contorno_mm: f64,
    /// Positiva: o furo cresce, para cada lado.
    #[schemars(range(min = -2.0, max = 2.0))]
    pub furo_mm: f64,
    /// Quanto a primeira camada encolhe, contra o pé de elefante.
    #[schemars(range(min = 0.0, max = 2.0))]
    pub primeira_camada_mm: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Brim {
    pub lugar: LugarDoBrim,
    #[schemars(range(min = 0.0, max = 100.0))]
    pub largura_mm: f64,
    /// Vão entre o brim e a peça.
    #[schemars(range(min = 0.0, max = 10.0))]
    pub distancia_mm: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LugarDoBrim {
    Nenhum,
    Fora,
    Dentro,
    ForaEDentro,
}

impl LugarDoBrim {
    /// Se ele fica em volta da peça.
    pub fn sai(self) -> bool {
        matches!(self, Self::Fora | Self::ForaEDentro)
    }

    /// Se ele entra nos furos e rebaixos da primeira camada.
    pub fn entra(self) -> bool {
        matches!(self, Self::Dentro | Self::ForaEDentro)
    }
}

/// Quando uma face quase deitada mostra a escada das camadas.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LimitesDeDegrau {
    #[schemars(range(min = 0.0, max = 45.0))]
    pub inclinacao_min_graus: f64,
    #[schemars(range(min = 0.0, max = 45.0))]
    pub inclinacao_max_graus: f64,
    #[schemars(range(min = 0.0, max = 100000.0))]
    pub area_min_mm2: f64,
    /// Desnível menor do que tantas camadas não aparece.
    #[schemars(range(min = 0.0, max = 100.0))]
    pub camadas_min: f64,
}

/// O que uma marca gravada precisa para sair, em linhas do bico.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LimitesDeLogo {
    #[schemars(range(min = 0.0, max = 100.0))]
    pub traco_linhas: f64,
    #[schemars(range(min = 0.0, max = 100.0))]
    pub vao_linhas: f64,
    #[schemars(range(min = 0.01, max = 50.0))]
    pub profundidade_mm: f64,
    /// Material que precisa sobrar entre o fundo do logo e o que há acima dele.
    #[schemars(range(min = 0.0, max = 50.0))]
    pub sobra_min_mm: f64,
}

/// O plástico, para quem faz conta de esforço fora do motor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Plastico {
    pub nome: String,
    /// Ao longo da camada.
    #[schemars(range(min = 0.0, max = 10000.0))]
    pub resistencia_mpa: f64,
    /// Entre uma camada e a de cima: é por onde a peça abre.
    #[schemars(range(min = 0.0, max = 10000.0))]
    pub resistencia_entre_camadas_mpa: f64,
    #[schemars(range(min = 0.0, max = 1000000.0))]
    pub rigidez_mpa: f64,
    /// De onde veio cada número, pelo nome do campo. Sem fonte, é estimado.
    pub fontes: BTreeMap<String, String>,
}

impl Perfil {
    /// Um dos perfis de fábrica.
    pub fn de(nome: &str) -> Result<Self, String> {
        Config::padrao().perfil(nome)
    }

    /// O valor de um campo do material com a fonte dele, ou marcado como estimado.
    pub fn com_fonte(&self, campo: &str, valor: f64) -> Value {
        let fonte = self.material.fontes.get(campo);
        serde_json::json!({
            "valor": valor,
            "fonte": fonte.map_or("estimado", String::as_str),
            "estimado": fonte.is_none(),
        })
    }
}
