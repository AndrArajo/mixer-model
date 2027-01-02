//! As peças como objetos: duplicar, juntar, separar, arrumar na cena e esconder.

use crate::operacoes::{Eixo, Ponto, Quem, registro::operacao};
use crate::{
    Cena, Objeto,
    contrato::{Dado, Operacao},
    obra::Obra,
    onde::Onde,
    pele::Pele,
    zona::Zona,
};
use glam::{DAffine3, DVec3};
use schemars::JsonSchema;
use serde::Deserialize;
use std::collections::BTreeMap;

const LONGE: f64 = 1000.0;

/// Quem é filho de uma peça mexida fica onde estava.
fn sem_levar_os_filhos(
    cena: &mut Cena,
    i: usize,
    f: impl FnOnce(&mut Cena) -> Result<(), String>,
) -> Result<(), String> {
    let filhos = (0..cena.objetos.len()).filter(|&k| cena.objetos[k].pai == Some(i));
    let filhos: Vec<_> = filhos.map(|k| (k, cena.matriz(k))).collect();
    f(cena)?;
    filhos
        .into_iter()
        .try_for_each(|(k, m)| cena.por_na_cena(k, m))
}

/// Leva a peça para outro lugar da cena, sem mexer na malha.
fn levar(cena: &mut Cena, i: usize, passo: DVec3) -> Result<(), String> {
    let m = DAffine3::from_translation(passo) * cena.matriz(i);
    cena.por_na_cena(i, m)
}

/// Só as peças cujo pai não está na lista: o filho já vai junto com ele.
fn de_cima(cena: &Cena, alvo: &[usize]) -> Vec<usize> {
    let sobe = |mut i: usize| {
        while let Some(p) = cena.objetos[i].pai {
            if alvo.contains(&p) {
                return true;
            }
            i = p;
        }
        false
    };
    alvo.iter().copied().filter(|&i| !sobe(i)).collect()
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Duplicar {
    /// Quantas cópias.
    #[serde(default = "um")]
    #[schemars(range(min = 1, max = 100))]
    pub vezes: u32,
    /// Quantos mm cada cópia fica longe da anterior.
    #[serde(default)]
    #[schemars(inner(range(min = -1000.0, max = 1000.0)))]
    pub passo: [f64; 3],
    /// Nome das cópias. Sem ele, o da peça com `.001`, `.002`...
    pub nome: Option<String>,
}

fn um() -> u32 {
    1
}

operacao! {
    Duplicar: "duplicar",
    "faz cópias da peça, cada uma mais adiante",
    ["duplicar", "copiar", "cópia", "repetir"],
    altera [Dado::Pecas], exige [], ate LONGE;

    const JA_DIZ_ONDE: bool = true;
    const PECA_INTEIRA: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        for &i in alvo {
            for n in 1..=self.vezes {
                let o = cena.objetos[i].clone();
                let nome = cena.nome_livre(self.nome.as_deref().unwrap_or(&o.nome));
                cena.objetos.push(Objeto { nome, ..o });
                let k = cena.objetos.len() - 1;
                levar(cena, k, DVec3::from(self.passo) * f64::from(n))?;
            }
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Juntar {
    /// Nome da peça que fica. Sem ele, o da primeira.
    pub nome: Option<String>,
}

operacao! {
    Juntar: "juntar",
    "junta várias peças numa só, sem fundir as superfícies",
    ["juntar", "unir peças", "uma peça só"],
    altera [Dado::Pecas, Dado::Forma, Dado::Triangulos, Dado::Arranjo], exige [], ate LONGE;

    const JA_DIZ_ONDE: bool = true;
    const PECA_INTEIRA: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let [fica, outras @ ..] = alvo else {
            return Err("juntar precisa de duas peças ou mais".into());
        };
        if outras.is_empty() {
            return Err("juntar precisa de duas peças ou mais".into());
        }
        let mut o = Obra::abrir(cena, *fica);
        for &i in outras {
            o.juntar(&Obra::abrir(cena, i));
        }
        o.fechar(cena, *fica);
        let nome = cena.objetos[*fica].nome.clone();
        cena.tirar(outras, Some(*fica))?;
        let i = cena.peca(&nome)?;
        if let Some(n) = &self.nome {
            renomear(cena, i, n)?;
        }
        Ok(())
    }
}

fn renomear(cena: &mut Cena, i: usize, nome: &str) -> Result<(), String> {
    let nome = nome.trim();
    if nome.is_empty() {
        return Err("a peça precisa de um nome".into());
    }
    if cena
        .objetos
        .iter()
        .enumerate()
        .any(|(k, o)| k != i && o.nome == nome)
    {
        return Err(format!("já há uma peça {nome}"));
    }
    let era = std::mem::replace(&mut cena.objetos[i].nome, nome.into());
    // O objeto real continua sendo desta peça.
    for r in cena.objetos.iter_mut().filter_map(|o| o.formula.as_mut()) {
        if let Some(r) = r.real.as_mut().filter(|r| r.de == era) {
            r.de = nome.into();
        }
    }
    Ok(())
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Separar {
    /// O que vira peça: a `area` do pedido, cada casca solta ou cada material.
    #[serde(default)]
    pub por: Separacao,
    /// Nome das peças novas. Sem ele, o da peça com `.001`, `.002`...
    pub nome: Option<String>,
    /// Deixar também na peça de antes o que foi separado.
    #[serde(default)]
    pub copiar: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Separacao {
    #[default]
    Area,
    Cascas,
    Material,
}

operacao! {
    Separar: "separar",
    "tira uma parte da peça e faz dela outra peça",
    ["separar", "soltar", "outra peça", "destacar", "dividir peça"],
    altera [Dado::Pecas, Dado::Forma, Dado::Triangulos, Dado::Abertura], exige [], ate LONGE;

    fn zona(&self) -> Option<Zona> {
        (self.por != Separacao::Area).then_some(Zona::Tudo)
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let mut fez = 0;
        for (i, area) in onde.pedacos(cena, alvo)? {
            let mut o = Obra::abrir(cena, i);
            // De que peça nova é cada face; a 0 é a que fica.
            let de: Vec<u32> = match self.por {
                Separacao::Area if onde.e_tudo() => {
                    return Err("diga a área que vira peça, ou use por: cascas ou material".into());
                }
                Separacao::Area => area.faces.iter().map(|&f| u32::from(f)).collect(),
                Separacao::Cascas => maior_primeiro(Pele::nova(&cena.objetos[i].malha).cascas()),
                Separacao::Material => {
                    let m = |f: usize| o.material.get(f).copied().unwrap_or(0);
                    let mut numero = BTreeMap::new();
                    let l = (0..o.t.len()).map(|f| {
                        let n = numero.len() as u32;
                        *numero.entry(m(f)).or_insert(n)
                    });
                    l.collect()
                }
            };
            let quantas = de.iter().max().map_or(0, |m| m + 1);
            if quantas < 2 || (self.por == Separacao::Area && !de.contains(&0)) {
                continue;
            }
            if quantas > 200 {
                return Err(format!(
                    "seriam {quantas} peças: use antes remover_fragmentos ou separe por área"
                ));
            }
            for n in 1..quantas {
                let mut nova = o.clone();
                nova.mortas = de.iter().map(|&d| d != n).collect();
                let modelo = cena.objetos[i].clone();
                let nome = cena.nome_livre(self.nome.as_deref().unwrap_or(&modelo.nome));
                cena.objetos.push(Objeto { nome, ..modelo });
                let k = cena.objetos.len() - 1;
                nova.fechar(cena, k);
                fez += 1;
            }
            if !self.copiar {
                o.mortas = de.iter().map(|&d| d != 0).collect();
                o.fechar(cena, i);
            }
        }
        if fez == 0 {
            return Err("não há o que separar: seria a peça inteira".into());
        }
        Ok(())
    }
}

/// A maior casca vira a de número 0; as outras seguem na ordem em que aparecem.
fn maior_primeiro((de, tamanho): (Vec<u32>, Vec<f64>)) -> Vec<u32> {
    let maior = (0..tamanho.len()).fold(0, |m, i| if tamanho[i] > tamanho[m] { i } else { m });
    let maior = maior as u32;
    let troca = |c: u32| match c {
        c if c == maior => 0,
        c if c < maior => c + 1,
        c => c,
    };
    de.into_iter().map(troca).collect()
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ApagarPeca {}

operacao! {
    ApagarPeca: "apagar_peca",
    "tira a peça da cena; os filhos dela passam para o pai dela",
    ["apagar peça", "tirar peça", "remover peça", "excluir"],
    altera [Dado::Pecas, Dado::Arranjo], exige [], ate LONGE;

    const JA_DIZ_ONDE: bool = true;
    const PECA_INTEIRA: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        // O objeto real não conta: sem peça que se imprima, não há figura.
        let ficam = |i: usize| !alvo.contains(&i) && !cena.objetos[i].e_real();
        if !(0..cena.objetos.len()).any(ficam) {
            let l: Vec<&Objeto> = cena.objetos.iter().filter(|o| !o.e_real()).collect();
            return Err(match &l[..] {
                [o] => format!(
                    "isso apagaria a figura inteira: {} é a única peça dela, e tem de ficar uma",
                    o.nome
                ),
                l => format!(
                    "isso apagaria a figura inteira: diga qual peça, como objeto={0:?} ou em {0:?}",
                    l[l.len() - 1].nome
                ),
            });
        }
        // Uma de cada vez, da última para a primeira: os números das outras não mudam.
        let mut l = alvo.to_vec();
        l.sort_unstable();
        l.into_iter().rev().try_for_each(|i| {
            let pai = cena.objetos[i].pai;
            cena.tirar(&[i], pai)
        })
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Renomear {
    /// O nome novo.
    pub nome: String,
}

operacao! {
    Renomear: "renomear",
    "troca o nome da peça",
    ["renomear", "nome da peça"],
    altera [Dado::Pecas, Dado::Arranjo], exige [], ate LONGE;

    const JA_DIZ_ONDE: bool = true;
    const PECA_INTEIRA: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let &[i] = alvo else {
            return Err("renomear vale para uma peça só: diga qual em objeto".into());
        };
        renomear(cena, i, &self.nome)
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Parentear {
    /// A peça que passa a carregar esta. Sem ela, a peça fica sem pai.
    pub pai: Option<String>,
}

operacao! {
    Parentear: "parentear",
    "prende a peça em outra, que passa a levá-la junto, sem tirar ninguém do lugar",
    ["pai", "filho", "prender", "soltar do pai", "hierarquia"],
    altera [Dado::Arranjo], exige [], ate LONGE;

    const JA_DIZ_ONDE: bool = true;
    const PECA_INTEIRA: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let pai = self.pai.as_deref().map(|p| cena.peca(p)).transpose()?;
        for &i in alvo {
            let mut sobe = pai;
            while let Some(p) = sobe {
                if p == i {
                    let nome = &cena.objetos[i].nome;
                    return Err(format!("{nome} seria pai de si mesmo: diga em objeto só os filhos"));
                }
                sobe = cena.objetos[p].pai;
            }
            let m = cena.matriz(i);
            cena.objetos[i].pai = pai;
            cena.por_na_cena(i, m)?;
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Agrupar {
    /// Nome do grupo. Sem ele, a peça sai do grupo em que está.
    pub grupo: Option<String>,
}

operacao! {
    Agrupar: "agrupar",
    "põe as peças num grupo com nome",
    ["grupo", "agrupar", "desagrupar", "coleção"],
    altera [Dado::Arranjo], exige [], ate LONGE;

    const JA_DIZ_ONDE: bool = true;
    const PECA_INTEIRA: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let grupo = self.grupo.as_deref().map(str::trim);
        if grupo == Some("") {
            return Err("o grupo precisa de um nome".into());
        }
        for &i in alvo {
            cena.objetos[i].grupo = grupo.map(Into::into);
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MudarOrigem {
    /// Para onde vai a origem da peça: `meio`, `base`, `origem` ou três números.
    pub para: Ponto,
}

operacao! {
    MudarOrigem: "mudar_origem",
    "leva a origem da peça para outro ponto, sem mexer na forma",
    ["origem", "pivô", "ponto de giro"],
    altera [Dado::Arranjo], exige [], ate 0.01;

    const JA_DIZ_ONDE: bool = true;
    const PECA_INTEIRA: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        for &i in alvo {
            let para = self.para.achar(&Quem::todos(), cena, &[i])?;
            sem_levar_os_filhos(cena, i, |cena| {
                let mut o = Obra::abrir(cena, i);
                let passo = para - cena.matriz(i).translation;
                levar(cena, i, passo)?;
                o.mexida();
                o.fechar(cena, i);
                Ok(())
            })?;
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AplicarTransformacao {}

operacao! {
    AplicarTransformacao: "aplicar_transformacao",
    "passa o lugar, o giro e a escala da peça para a malha, sem mexer na forma",
    ["aplicar transformação", "escala 1", "zerar giro"],
    altera [Dado::Arranjo], exige [], ate 0.01;

    const JA_DIZ_ONDE: bool = true;
    const PECA_INTEIRA: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        // De cima para baixo: aplicar no pai antes não mexe no filho.
        for &i in alvo {
            sem_levar_os_filhos(cena, i, |cena| {
                let mut o = Obra::abrir(cena, i);
                // O lado da mesa é guardado nas medidas da peça, e elas acabam de mudar.
                let giro = cena.matriz(i);
                cena.objetos[i].mesa = cena.objetos[i].mesa.map(|m| m.levada(&giro));
                cena.por_na_cena(i, DAffine3::IDENTITY)?;
                o.mexida();
                o.fechar(cena, i);
                Ok(())
            })?;
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Alinhar {
    /// Em que eixo.
    pub eixo: Eixo,
    /// Que lado das peças alinhar.
    #[serde(default)]
    pub lado: LadoDaCaixa,
    /// Peça que serve de régua. Sem ela, vale `em_mm`.
    pub com: Option<String>,
    /// Onde fica a linha, em mm. Sem `com` e sem isto, 0.
    #[schemars(range(min = -1000.0, max = 1000.0))]
    pub em_mm: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LadoDaCaixa {
    Minimo,
    #[default]
    Meio,
    Maximo,
}

operacao! {
    Alinhar: "alinhar",
    "põe as peças na mesma linha, por um lado ou pelo meio",
    ["alinhar", "centralizar", "mesma linha", "encostar"],
    altera [Dado::Forma, Dado::Arranjo], exige [], ate LONGE;

    const JA_DIZ_ONDE: bool = true;
    const PECA_INTEIRA: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let lado = |cena: &Cena, i: usize| {
            let (a, b) = Quem::todos().caixa(cena, &[i]);
            let e = self.eixo as usize;
            match self.lado {
                LadoDaCaixa::Minimo => a[e],
                LadoDaCaixa::Meio => f64::midpoint(a[e], b[e]),
                LadoDaCaixa::Maximo => b[e],
            }
        };
        let regua = match (&self.com, self.em_mm) {
            (Some(_), Some(_)) => return Err("use com ou em_mm, um só".into()),
            (Some(n), None) => lado(cena, cena.peca(n)?),
            (None, mm) => mm.unwrap_or(0.0),
        };
        for i in de_cima(cena, alvo) {
            levar(cena, i, self.eixo.vetor() * (regua - lado(cena, i)))?;
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ApoiarNoChao {
    /// Cada peça desce sozinha até o chão. Sem isto, todas andam juntas.
    #[serde(default)]
    pub cada_uma: bool,
}

operacao! {
    ApoiarNoChao: "apoiar_no_chao",
    "desce ou sobe as peças até encostar em Z = 0",
    ["chão", "apoiar", "encostar no chão", "flutuando", "afundada"],
    altera [Dado::Forma, Dado::Arranjo], exige [], ate LONGE;

    const JA_DIZ_ONDE: bool = true;
    const PECA_INTEIRA: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let base = |cena: &Cena, l: &[usize]| Quem::todos().caixa(cena, l).0.z;
        let juntas = base(cena, alvo);
        for i in de_cima(cena, alvo) {
            let z = if self.cada_uma { base(cena, &[i]) } else { juntas };
            levar(cena, i, DVec3::NEG_Z * z)?;
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Esconder {
    /// `false` mostra de novo.
    #[serde(default = "sim")]
    pub esconder: bool,
}

fn sim() -> bool {
    true
}

operacao! {
    Esconder: "esconder",
    "esconde ou mostra a peça na imagem e na medida",
    ["esconder", "mostrar", "ocultar", "visível"],
    altera [Dado::Arranjo], exige [], ate LONGE;

    const JA_DIZ_ONDE: bool = true;
    const PECA_INTEIRA: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        alvo.iter().for_each(|&i| cena.objetos[i].visivel = !self.esconder);
        if cena.objetos.iter().any(|o| o.visivel && !o.malha.triangulos.is_empty()) {
            Ok(())
        } else {
            Err("não sobraria nenhuma peça à vista: diga em objeto qual esconder".into())
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TravarPeca {
    /// `false` destrava.
    #[serde(default = "sim")]
    pub travar: bool,
}

operacao! {
    TravarPeca: "travar_peca",
    "trava a peça: nenhuma operação mexe nela até destravar",
    ["travar peça", "destravar", "proteger", "bloquear"],
    altera [Dado::Arranjo], exige [], ate LONGE;

    const JA_DIZ_ONDE: bool = true;
    const PECA_INTEIRA: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        alvo.iter().for_each(|&i| cena.objetos[i].travado = self.travar);
        Ok(())
    }
}
