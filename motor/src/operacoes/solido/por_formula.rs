//! Peça por fórmula: criar, juntar com a figura, trocar medida, esculpir só a casca e virar
//! malha.

use crate::operacoes::registro::operacao;
use crate::{
    Cena, Malha, Material, Objeto,
    contrato::{Dado, Operacao, Uso},
    formula::{Cota, Faz, Formula, Num, Passo, Valores, gerar::Bloco, mista},
    zona::Zona,
};
use glam::{DAffine3, DVec3};
use schemars::JsonSchema;
use serde::Deserialize;
use std::{
    cmp::Ordering,
    collections::{BTreeMap, HashSet},
};

/// Folga da zona em volta do que a fórmula põe ou tira, em mm: a emenda mexe um nada em volta.
const EM_VOLTA: f64 = 0.5;

fn erro_padrao() -> f64 {
    crate::formula::ERRO
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PecaFormula {
    /// Nome da peça.
    pub nome: String,
    /// Cada medida com nome, em mm: um número, uma conta ou o valor com a origem.
    #[serde(default)]
    pub medidas: BTreeMap<String, Cota>,
    /// O que se põe e o que se tira, na ordem.
    #[schemars(length(min = 1, max = 200))]
    pub passos: Vec<Passo>,
    /// Quanto o triângulo pode se afastar da fórmula, em mm. O erro cai para o lado da folga.
    #[serde(default = "erro_padrao")]
    #[schemars(range(min = 0.0005, max = 1.0))]
    pub erro_mm: f64,
    /// Onde fica o 0,0,0 da fórmula.
    #[serde(default)]
    #[schemars(inner(range(min = -1000.0, max = 1000.0)))]
    pub posicao: [f64; 3],
    /// A peça é feita de partes soltas de propósito, como um jogo de pinos.
    #[serde(default)]
    pub soltas: bool,
    #[serde(skip)]
    #[schemars(skip)]
    formula: Option<Formula>,
}

/// Junta medidas, folgas e letras à fórmula.
fn pronta(mut f: Formula, uso: &Uso) -> Result<Formula, String> {
    f.abastecer(uso)?;
    f.ler_letras()?;
    Valores::novos(&f)?;
    Ok(f)
}

/// Recusa a peça que saiu em pedaços sem ninguém pedir.
fn inteira(f: &Formula, soltas: bool) -> Result<crate::formula::Gerada, String> {
    let g = f.gerar()?;
    if g.partes > 1 && !soltas {
        return Err(format!(
            "a peça saiu em {} partes soltas: alguma não encosta no resto. Se é de propósito, \
             use soltas = true",
            g.partes
        ));
    }
    Ok(g)
}

operacao! {
    PecaFormula: "peca_formula",
    "põe na cena uma peça guardada como fórmula: formas, medidas com nome e contas. Trocar uma \
     medida depois refaz a peça",
    ["fórmula", "construir", "base", "pino", "rosca", "suporte", "peça técnica", "contorno"],
    altera [Dado::Pecas], exige [], ate 1000.0;

    const JA_DIZ_ONDE: bool = true;

    fn configurar(&mut self, uso: &Uso) -> Result<(), String> {
        let f = Formula {
            medidas: self.medidas.clone(),
            erro_mm: self.erro_mm,
            ..Formula::nova(self.passos.clone())
        };
        self.formula = Some(pronta(f, uso)?);
        Ok(())
    }

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, _alvo: &[usize]) -> Result<(), String> {
        let f = self.formula.clone().ok_or("a fórmula não foi preparada")?;
        let mut malha = inteira(&f, self.soltas)?.malha;
        if let Some(m) = cena.neutro() {
            malha.material = vec![m; malha.triangulos.len()];
        }
        let nome = cena.nome_livre(&self.nome);
        cena.objetos.push(Objeto {
            posicao: self.posicao,
            soltas: self.soltas,
            formula: Some(Box::new(f)),
            ..Objeto::novo(nome, malha)
        });
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct JuntarFormula {
    /// A peça que recebe: a figura, ou outra peça por fórmula.
    pub peca: String,
    /// Cada medida com nome, em mm: um número, uma conta ou o valor com a origem.
    #[serde(default)]
    pub medidas: BTreeMap<String, Cota>,
    /// O que se põe e o que se tira da peça, na ordem, nas medidas da cena.
    #[schemars(length(min = 1, max = 200))]
    pub passos: Vec<Passo>,
    /// Quanto o triângulo pode se afastar da fórmula, em mm. O erro cai para o lado da folga.
    #[serde(default = "erro_padrao")]
    #[schemars(range(min = 0.0005, max = 1.0))]
    pub erro_mm: f64,
    #[serde(skip)]
    #[schemars(skip)]
    pronta: Option<(Formula, [DVec3; 2])>,
    /// Quais passos vieram sem nome: o nome final depende do que a peça já tem.
    #[serde(skip)]
    #[schemars(skip)]
    sem_nome: Vec<usize>,
}

/// Todo passo exato precisa de nome, e um só de cada.
fn batizar(passos: &mut [Passo], ja: &[Passo]) -> Result<(), String> {
    let mut nomes: Vec<String> = ja.iter().map(|p| p.nome.clone()).collect();
    for (i, p) in passos.iter_mut().enumerate() {
        if p.nome.is_empty() {
            p.nome = (ja.len() + i + 1..)
                .map(|n| format!("parte {n}"))
                .find(|n| !nomes.contains(n))
                .unwrap_or_default();
        } else if nomes.contains(&p.nome) {
            return Err(format!(
                "a peça já tem uma parte chamada {}: dê outro nome, ou use trocar_medida",
                p.nome
            ));
        }
        nomes.push(p.nome.clone());
    }
    Ok(())
}

operacao! {
    JuntarFormula: "juntar_formula",
    "põe na figura, ou tira dela, uma forma por fórmula: base, pino, furo, encaixe ou texto. A \
     figura fica guardada como era, e trocar uma medida refaz só o encontro",
    ["juntar", "fórmula", "base", "pino", "furo", "encaixe", "logo", "texto"],
    altera [Dado::Forma, Dado::Triangulos, Dado::Abertura, Dado::Cor], exige [], ate 1000.0;

    const JA_DIZ_ONDE: bool = true;

    fn configurar(&mut self, uso: &Uso) -> Result<(), String> {
        let l = self.passos.iter().enumerate();
        self.sem_nome = l.filter(|x| x.1.nome.is_empty()).map(|x| x.0).collect();
        batizar(&mut self.passos, &[])?;
        let f = Formula {
            medidas: self.medidas.clone(),
            erro_mm: self.erro_mm,
            exatos: self.passos.iter().map(|p| p.nome.clone()).collect(),
            ..Formula::nova(self.passos.clone())
        };
        let f = pronta(f, uso)?;
        let v = Valores::novos(&f)?;
        let (mut min, mut max) = (DVec3::INFINITY, DVec3::NEG_INFINITY);
        for b in f.blocos(&v)? {
            let (a, b) = match b {
                // O que fica de fora dela sai: a mudança é na peça toda.
                Bloco::Solido(Faz::Cruzar, _) => (DVec3::splat(-1000.0), DVec3::splat(1000.0)),
                Bloco::Solido(_, m) => {
                    let c = m.bounding_box().ok_or("a fórmula não tem volume")?;
                    (c.min().into(), c.max().into())
                }
                Bloco::Pele(m) => {
                    let (meio, r) = m.bola();
                    (meio - DVec3::splat(r), meio + DVec3::splat(r))
                }
            };
            (min, max) = (min.min(a), max.max(b));
        }
        let folga = DVec3::splat(EM_VOLTA);
        self.pronta = Some((f, [min - folga, max + folga]));
        Ok(())
    }

    fn zona(&self) -> Option<Zona> {
        // A forma pode cair no meio de uma face grande, sem nenhum vértice por perto: quem
        // confere que o resto não andou é a própria operação.
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, _alvo: &[usize]) -> Result<(), String> {
        let (nova, caixa) = self.pronta.clone().ok_or("a fórmula não foi preparada")?;
        let i = cena.peca(&self.peca)?;
        let m = cena.matriz(i);
        let volta = (m != glam::DAffine3::IDENTITY).then(|| m.inverse().to_cols_array());
        let o = &mut cena.objetos[i];
        let antes = o.malha.clone();
        if o.tem_modificador() {
            return Err(format!("{} tem modificadores ligados: aplique antes", o.nome));
        }
        match &mut o.formula {
            None => {
                o.formula = Some(Box::new(Formula { lugar: volta, ..nova }));
                o.casca = Some(Box::new(Objeto {
                    arestas_vivas: std::mem::take(&mut o.arestas_vivas),
                    ..Objeto::novo("casca", o.malha.clone())
                }));
            }
            Some(f) => {
                if f.lugar.map(|l| l.map(|c| (c * 1e6).round()))
                    != volta.map(|l| l.map(|c| (c * 1e6).round()))
                {
                    return Err(format!(
                        "{} saiu do lugar em que a fórmula dela foi feita: leve a peça de volta \
                         antes de juntar mais partes",
                        o.nome
                    ));
                }
                let mut passos = nova.passos;
                self.sem_nome.iter().for_each(|&i| passos[i].nome.clear());
                batizar(&mut passos, &f.passos)?;
                for (n, c) in nova.medidas {
                    if f.medidas.get(&n).is_some_and(|x| *x != c) {
                        return Err(format!(
                            "{} já tem a medida {n} com outro valor: dê outro nome",
                            o.nome
                        ));
                    }
                    f.medidas.insert(n, c);
                }
                if f.e_mista() {
                    f.exatos.extend(passos.iter().map(|p| p.nome.clone()));
                }
                f.passos.extend(passos);
                f.folgas.extend(nova.folgas);
                for (fonte, l) in nova.letras {
                    f.letras.entry(fonte).or_default().extend(l);
                }
                f.erro_mm = f.erro_mm.min(self.erro_mm);
            }
        }
        o.refazer(&mut cena.materiais)?;
        so_na_caixa([&antes, &o.malha], &m, caixa).map_err(|e| format!("{}: {e}", o.nome))
    }
}

/// Fora da caixa da fórmula, nenhum vértice da peça pode sumir nem aparecer.
fn so_na_caixa(
    [a, b]: [&Malha; 2],
    lugar: &DAffine3,
    [min, max]: [DVec3; 2],
) -> Result<(), String> {
    let de = |m: &Malha| -> HashSet<[u32; 3]> {
        m.posicoes.iter().map(|p| p.map(f32::to_bits)).collect()
    };
    let (x, y) = (de(a), de(b));
    let fora = |p: &[u32; 3]| {
        let p = lugar.transform_point3(DVec3::from(p.map(|c| f64::from(f32::from_bits(c)))));
        (p.cmplt(min).any() || p.cmpgt(max).any()).then_some(p)
    };
    let mut l: Vec<DVec3> = x.symmetric_difference(&y).filter_map(fora).collect();
    l.sort_by(|p, q| {
        p.to_array()
            .partial_cmp(&q.to_array())
            .unwrap_or(Ordering::Equal)
    });
    match l.first() {
        None => Ok(()),
        Some(p) => Err(format!(
            "a figura mudou fora do lugar da fórmula em {} pontos, como em {}",
            l.len(),
            mista::em_texto(*p)
        )),
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TrocarMedida {
    /// Em que peça. Sem dizer, em todas as que têm a medida.
    #[serde(default)]
    pub peca: Option<String>,
    /// O valor novo de cada uma: um número ou uma conta. Vazio, só traz do perfil as folgas de
    /// agora.
    #[serde(default)]
    pub medidas: BTreeMap<String, Num>,
    /// Medidas que alguém conferiu na peça de verdade.
    #[serde(default)]
    pub confirmar: Vec<String>,
    #[serde(skip)]
    #[schemars(skip)]
    uso: Option<Uso>,
}

impl TrocarMedida {
    fn uma(&self, o: &mut Objeto, materiais: &mut Vec<Material>) -> Result<(), String> {
        let Some(antes) = o.formula.clone() else {
            return Err(format!("{} não é uma peça por fórmula", o.nome));
        };
        let mut f = antes.clone();
        f.trocar(&self.medidas)
            .map_err(|e| format!("{}: {e}", o.nome))?;
        for n in &self.confirmar {
            match f.medidas.get_mut(n) {
                Some(Cota::Com(c)) => c.confirmada = true,
                Some(Cota::So(_)) => {
                    return Err(format!(
                        "a medida {n} não tem origem: não há o que confirmar"
                    ));
                }
                None => return Err(format!("{} não tem a medida {n}", o.nome)),
            }
        }
        let uso = self.uso.as_ref().ok_or("falta o perfil")?;
        o.com_formula(*f, uso, materiais)
    }
}

operacao! {
    TrocarMedida: "trocar_medida",
    "troca uma ou mais medidas de uma peça por fórmula e refaz a peça. Na peça mista e na \
     figura, refaz só a parte exata",
    ["trocar", "medida", "diâmetro", "altura", "folga", "mudar", "refazer", "fórmula"],
    altera [Dado::Forma, Dado::Triangulos, Dado::Abertura, Dado::Cor, Dado::Arranjo], exige [], ate 1000.0;

    const JA_DIZ_ONDE: bool = true;

    fn configurar(&mut self, uso: &Uso) -> Result<(), String> {
        self.uso = Some(uso.clone());
        Ok(())
    }

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, _alvo: &[usize]) -> Result<(), String> {
        let quais: Vec<usize> = match &self.peca {
            Some(p) => vec![cena.peca(p)?],
            None => {
                let nomes = || self.medidas.keys().chain(&self.confirmar);
                let tem = |o: &Objeto| {
                    let f = o.formula.as_ref();
                    f.is_some_and(|f| nomes().all(|n| f.medidas.contains_key(n)))
                };
                (0..cena.objetos.len()).filter(|&i| tem(&cena.objetos[i])).collect()
            }
        };
        if quais.is_empty() {
            let com: Vec<&str> = (cena.objetos.iter())
                .filter(|o| o.formula.is_some())
                .map(|o| o.nome.as_str())
                .collect();
            return Err(if com.is_empty() {
                "a cena não tem nenhuma peça por fórmula".into()
            } else {
                format!("nenhuma peça tem essas medidas. Por fórmula: {}", com.join(", "))
            });
        }
        quais.into_iter().try_for_each(|i| self.uma(&mut cena.objetos[i], &mut cena.materiais))
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EsculpirCasca {
    /// A peça por fórmula que vai ser esculpida.
    pub peca: String,
    /// Os nomes das partes que continuam exatas: furo, pino, rosca. `apoio` é a face de baixo.
    #[serde(default)]
    pub exato: Vec<String>,
    /// Quanto em volta da parte exata também não se mexe. Sem dizer, o da configuração.
    #[schemars(range(min = 0.0, max = 20.0))]
    pub margem_mm: Option<f64>,
    /// Tamanho dos triângulos da casca, para a escultura ter o que mexer. Sem dizer, o da
    /// configuração.
    #[schemars(range(min = 0.1, max = 20.0))]
    pub aresta_mm: Option<f64>,
}

operacao! {
    EsculpirCasca: "esculpir_casca",
    "libera a casca de uma peça por fórmula para esculpir, e mantém exatos os encaixes que você \
     disser. Sem dizer quais, propõe e pergunta",
    ["esculpir", "casca", "mista", "alisar", "encaixe exato", "base"],
    altera [Dado::Forma, Dado::Triangulos, Dado::Arranjo], exige [], ate 0.05;

    const JA_DIZ_ONDE: bool = true;

    fn configurar(&mut self, uso: &Uso) -> Result<(), String> {
        self.margem_mm.get_or_insert(uso.encaixes.casca.margem_mm);
        self.aresta_mm.get_or_insert(uso.encaixes.casca.aresta_mm);
        Ok(())
    }

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, _alvo: &[usize]) -> Result<(), String> {
        let i = cena.peca(&self.peca)?;
        let o = &mut cena.objetos[i];
        let Some(f) = &mut o.formula else {
            return Err(format!("{} já é malha: esculpa direto", o.nome));
        };
        if o.casca.is_some() {
            return Err(format!(
                "{} já tem a casca livre. Exato: {}",
                o.nome,
                f.exatos.join(", ")
            ));
        }
        if self.exato.is_empty() {
            let l = f.propor_exatos();
            return Err(if l.is_empty() {
                format!(
                    "a fórmula de {} não tem parte com nome para manter exata. Para esculpir \
                     tudo, use virar_malha",
                    o.nome
                )
            } else {
                format!(
                    "o que fica exato em {}? Proponho {}, e o resto se esculpe. Confirme com \
                     exato = {}",
                    o.nome,
                    l.join(", "),
                    serde_json::json!(l)
                )
            });
        }
        f.escolher(&self.exato, &o.malha)?;
        f.margem_mm = self.margem_mm;
        let v = Valores::novos(f)?;
        let malha = f.da_casca(&v)?.ok_or("não sobrou casca para esculpir")?;
        let mut malha = mista::refinar(&malha, self.aresta_mm.unwrap_or(1.0))?;
        if let Some(&m) = o.malha.material.first() {
            malha.material = vec![m; malha.triangulos.len()];
        }
        o.casca = Some(Box::new(Objeto::novo("casca", malha)));
        o.refazer(&mut cena.materiais).map(|_| ())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VirarMalha {
    /// A peça que larga a fórmula.
    pub peca: String,
}

operacao! {
    VirarMalha: "virar_malha",
    "larga a fórmula de uma peça, para esculpir ou alisar tudo. A forma não muda, e a fórmula \
     continua na versão anterior",
    ["malha", "largar a fórmula", "esculpir", "converter"],
    altera [Dado::Arranjo], exige [], ate 0.01;

    const JA_DIZ_ONDE: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, _alvo: &[usize]) -> Result<(), String> {
        let i = cena.peca(&self.peca)?;
        let o = &mut cena.objetos[i];
        if o.formula.take().is_none() {
            return Err(format!("{} já é malha", o.nome));
        }
        o.casca = None;
        Ok(())
    }
}
