//! As operações de sólido: somar e tirar formas, juntar e descontar peças inteiras, cortar
//! a figura em duas com pino de encaixe e fundir um sólido calculado fora.

use crate::operacoes::{
    entrada::{faces, uma},
    registro::operacao,
};
use crate::{
    Arvore, Cena, Malha, Objeto, Vizinhanca, alisamento,
    arquivos::npz::Tabelas,
    contrato::{Dado, Operacao, Uso},
    cruzar, formas,
    obra::{Obra, em_f32, lados},
    poligono::eixos,
    prontas, recorte,
    regiao::Forma,
    solidos::{Conta, Feita, combinar, cortar},
    zona::Zona,
};
use glam::{DMat3, DVec3};
use rayon::prelude::*;
use schemars::JsonSchema;
use serde::Deserialize;
use std::{collections::BTreeMap, f64::consts::TAU, path::Path};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Solido {
    Elipsoide,
    Esfera,
    Cilindro,
    Caixa,
    /// Cilindro com as pontas redondas.
    Capsula,
}

/// Um sólido simples posto na cena.
pub(in crate::operacoes) struct Posta {
    solido: Solido,
    centro: DVec3,
    lados: DVec3,
    gira: DMat3,
}

impl Posta {
    pub(in crate::operacoes) fn nova(
        solido: Solido,
        centro: [f64; 3],
        dimensoes: [f64; 3],
        graus: [f64; 3],
    ) -> Self {
        let [x, y, z] = graus.map(f64::to_radians);
        Self {
            solido,
            centro: centro.into(),
            lados: dimensoes.into(),
            gira: DMat3::from_rotation_z(z) * DMat3::from_rotation_y(y) * DMat3::from_rotation_x(x),
        }
    }

    pub(in crate::operacoes) fn obra(&self) -> Obra {
        let l = self.lados;
        let (m, meio, escala) = match self.solido {
            Solido::Elipsoide | Solido::Esfera => (prontas::esfera(0.5, 48, 24), 0.5, l),
            Solido::Cilindro => (prontas::cone(0.5, 0.5, 1.0, 48), 0.5, l),
            Solido::Caixa => (formas::caixa(1.0, 1.0, 1.0), 0.5, l),
            Solido::Capsula => {
                let r = l.x.min(l.y) / 2.0;
                let reto = (l.z - 2.0 * r).max(0.0);
                // Número ímpar de anéis: o meio fica reto, sem anel na linha do meio.
                let mut m = prontas::esfera(r, 48, 25);
                for p in &mut m.posicoes {
                    if f64::from(p[2]) > r {
                        p[2] += reto as f32;
                    }
                }
                let achata = DVec3::new(l.x / (2.0 * r), l.y / (2.0 * r), 1.0);
                (m, r + reto / 2.0, achata)
            }
        };
        let mut o = Obra::de(&m);
        for p in &mut o.p {
            *p = self.centro + self.gira * ((*p - DVec3::Z * meio) * escala);
        }
        o.mexida();
        o
    }

    /// A caixa em volta da forma, com `folga` mm para cada lado.
    fn zona(&self, folga: f64) -> Zona {
        let r = self.gira.abs() * self.lados / 2.0 + DVec3::splat(folga);
        Zona::Forma(Forma::Caixa {
            min: (self.centro - r).to_array(),
            max: (self.centro + r).to_array(),
        })
    }
}

/// A peça em que a forma toca. Se ela alcança mais de uma, quem pediu é que escolhe.
fn a_tocada(cena: &Cena, alvo: &[usize], forma: &Obra) -> Result<usize, String> {
    if let &[i] = alvo {
        return Ok(i);
    }
    let caixa = recorte::caixa_de(forma.p.iter().copied());
    let toca = |i: &usize| !recorte::na_caixa(&Obra::abrir(cena, *i), caixa).is_empty();
    let l: Vec<usize> = alvo.iter().copied().filter(toca).collect();
    match l[..] {
        [i] => Ok(i),
        [] => Err("a forma não encosta em nenhuma peça: confira o centro".into()),
        _ => {
            let nomes: Vec<&str> = l.iter().map(|&i| cena.objetos[i].nome.as_str()).collect();
            Err(format!(
                "a forma encosta em {}: diga qual em objeto",
                nomes.join(", ")
            ))
        }
    }
}

pub(in crate::operacoes) fn com_nome<T>(
    cena: &Cena,
    i: usize,
    r: Result<T, String>,
) -> Result<T, String> {
    r.map_err(|e| format!("{}: {e}", cena.objetos[i].nome))
}

/// Alisa a emenda: quanto mais perto das duas superfícies de antes, mais ele anda. Só anda
/// quem está onde `vale`.
pub(in crate::operacoes) fn alisar_juncao(
    o: &mut Obra,
    antes: &Obra,
    forma: &Obra,
    (mm, vezes): (f64, u32),
    vale: &(dyn Fn(DVec3) -> bool + Sync),
) {
    // Só perto da forma: longe dela nada anda.
    let folga = DVec3::splat(mm * 2.0);
    let (min, max) = recorte::caixa_de(forma.p.iter().copied());
    let (min, max) = (min - folga, max + folga);
    let quais = recorte::na_caixa(antes, (min, max));
    if quais.is_empty() {
        return;
    }
    let ((a, _), b) = (recorte::so_estas(antes, &quais), forma.malha());
    let (a, b) = (Arvore::nova(&a), Arvore::nova(&b));
    let longe = |p: DVec3| {
        if p.cmplt(min).any() || p.cmpgt(max).any() || !vale(p) {
            return mm;
        }
        let d = |x: &Arvore| x.mais_perto(p, mm).map_or(mm, |l| l.distancia);
        d(&b).max(d(&a))
    };
    // Face grande na emenda não tem com que dobrar: ela é cortada antes.
    for _ in 0..8 {
        let perto: Vec<bool> = o.p.par_iter().map(|&p| longe(p) < mm).collect();
        let vivas = (0..o.t.len()).filter(|&f| !o.mortas[f]);
        let vivas = vivas.filter(|&f| o.t[f].iter().any(|&v| perto[v as usize]));
        let l = vivas.flat_map(|f| lados(&o.t[f])).filter(|e| {
            let [p, q] = e.map(|v| o.p[v as usize]);
            e.iter().any(|&v| perto[v as usize]) && p.distance(q) > mm / 2.0
        });
        let l: std::collections::BTreeSet<[u32; 2]> = l.collect();
        if l.is_empty() {
            break;
        }
        let l: BTreeMap<[u32; 2], u32> = l
            .into_iter()
            .map(|e| (e, o.entre(e[0], e[1], 0.5)))
            .collect();
        o.partir(&l);
    }
    let pesos: Vec<f64> = o.p.par_iter().map(|&p| 1.0 - longe(p) / mm).collect();
    let toca = |f: &u32| {
        let t = o.t[*f as usize];
        !o.mortas[*f as usize] && t.iter().any(|&v| pesos[v as usize] > 0.0)
    };
    let quais: Vec<u32> = (0..o.t.len() as u32).into_par_iter().filter(toca).collect();
    // O pedaço que anda, com uma volta de faces em torno: quem está na beira dele não sai do
    // lugar.
    let (m, era) = recorte::so_estas(o, &quais);
    let viz = Vizinhanca::nova(&m);
    let mut so = Obra::de(&m);
    so.p = era.iter().map(|&v| o.p[v as usize]).collect();
    let pesos = (0..).zip(&era).map(|(k, &v)| (k, pesos[v as usize]));
    let pesos: BTreeMap<u32, f64> = pesos.filter(|x| x.1 > 0.0).collect();
    alisamento::passadas(&mut so, &viz, &pesos, vezes, 0.5, true);
    let parado = o.p.clone();
    for k in pesos.into_keys() {
        o.p[era[k as usize] as usize] = so.p[k as usize];
    }
    // Numa dobra apertada, alisar pode fazer uma face entrar na outra: ali ela volta.
    cruzar::recuar(o, &parado);
}

fn somar_ou_tirar(
    cena: &mut Cena,
    alvo: &[usize],
    forma: &Obra,
    conta: Conta,
    (mm, vezes): (f64, u32),
) -> Result<(), String> {
    let i = a_tocada(cena, alvo, forma)?;
    let antes = Obra::abrir(cena, i);
    let mut f = com_nome(cena, i, combinar(&antes, forma, conta))?;
    let vazio = f.obra.mortas.iter().all(|m| *m);
    if !f.cortou || vazio {
        let m = antes.malha();
        let a = Arvore::nova(&m);
        let dentro = a.dentro(forma.p[0]);
        let nome = &cena.objetos[i].nome;
        return Err(match (conta, vazio, dentro) {
            (_, true, _) => format!("isso apagaria {nome} inteira"),
            (Conta::Subtrair, _, true) => format!(
                "a forma está toda dentro de {nome}: ficaria um vazio escondido. Leve a forma \
                 até a superfície"
            ),
            (_, _, true) => format!("a forma já está toda dentro de {nome}: não muda nada"),
            _ => format!("a forma não encosta em {nome}: confira o centro e as dimensões"),
        });
    }
    if mm > 0.0 && vezes > 0 {
        alisar_juncao(&mut f.obra, &antes, forma, (mm, vezes), &|_| true);
    }
    f.obra.fechar(cena, i);
    Ok(())
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AdicionarForma {
    /// O sólido que entra.
    #[serde(default = "elipsoide")]
    pub forma: Solido,
    /// Onde fica o meio dele, em mm.
    pub centro: [f64; 3],
    /// Lados da forma antes de girar, em mm.
    #[serde(default = "cinco_mm")]
    #[schemars(inner(range(min = 0.05, max = 500.0)))]
    pub dimensoes: [f64; 3],
    /// Giro em X, depois em Y, depois em Z.
    #[serde(default)]
    #[schemars(inner(range(min = -360.0, max = 360.0)))]
    pub rotacao_graus: [f64; 3],
    /// Até quantos mm da emenda a superfície é alisada. Com 0, fica a quina.
    #[serde(default = "um")]
    #[schemars(range(min = 0.0, max = 5.0))]
    pub suavizar_juncao_mm: f64,
    /// Passadas desse alisamento.
    #[serde(default = "seis")]
    #[schemars(range(min = 0, max = 50))]
    pub iteracoes_juncao: u32,
}

fn elipsoide() -> Solido {
    Solido::Elipsoide
}

fn cinco_mm() -> [f64; 3] {
    [5.0; 3]
}

fn um() -> f64 {
    1.0
}

fn seis() -> u32 {
    6
}

fn quatro() -> u32 {
    4
}

fn seis_decimos() -> f64 {
    0.6
}

operacao! {
    AdicionarForma: "adicionar_forma",
    "funde na peça uma forma simples: elipsoide, esfera, cilindro, caixa ou cápsula",
    ["adicionar", "somar", "unir", "pino", "reforço", "calombo", "forma"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 500.0;

    const JA_DIZ_ONDE: bool = true;

    fn zona(&self) -> Option<Zona> {
        let p = Posta::nova(self.forma, self.centro, self.dimensoes, self.rotacao_graus);
        Some(p.zona(self.suavizar_juncao_mm))
    }

    fn folga(&self) -> f64 {
        self.dimensoes.into_iter().fold(0.0, f64::max)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let p = Posta::nova(self.forma, self.centro, self.dimensoes, self.rotacao_graus);
        let alisar = (self.suavizar_juncao_mm, self.iteracoes_juncao);
        somar_ou_tirar(cena, alvo, &p.obra(), Conta::Unir, alisar)
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoverForma {
    /// O sólido que sai.
    #[serde(default = "elipsoide")]
    pub forma: Solido,
    /// Onde fica o meio dele, em mm.
    pub centro: [f64; 3],
    /// Lados da forma antes de girar, em mm.
    #[serde(default = "cinco_mm")]
    #[schemars(inner(range(min = 0.05, max = 500.0)))]
    pub dimensoes: [f64; 3],
    /// Giro em X, depois em Y, depois em Z.
    #[serde(default)]
    #[schemars(inner(range(min = -360.0, max = 360.0)))]
    pub rotacao_graus: [f64; 3],
    /// Até quantos mm da emenda a superfície é alisada. Com 0, fica a quina.
    #[serde(default = "seis_decimos")]
    #[schemars(range(min = 0.0, max = 5.0))]
    pub suavizar_juncao_mm: f64,
    /// Passadas desse alisamento.
    #[serde(default = "quatro")]
    #[schemars(range(min = 0, max = 50))]
    pub iteracoes_juncao: u32,
}

operacao! {
    RemoverForma: "remover_forma",
    "tira da peça o que está dentro de uma forma simples: furo, rebaixo ou corte",
    ["remover", "subtrair", "furar", "furo", "rebaixo", "cavar", "tirar"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 500.0;

    const JA_DIZ_ONDE: bool = true;

    fn zona(&self) -> Option<Zona> {
        let p = Posta::nova(self.forma, self.centro, self.dimensoes, self.rotacao_graus);
        Some(p.zona(self.suavizar_juncao_mm))
    }

    fn folga(&self) -> f64 {
        self.dimensoes.into_iter().fold(0.0, f64::max)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let p = Posta::nova(self.forma, self.centro, self.dimensoes, self.rotacao_graus);
        let alisar = (self.suavizar_juncao_mm, self.iteracoes_juncao);
        somar_ou_tirar(cena, alvo, &p.obra(), Conta::Subtrair, alisar)
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Booleana {
    /// `unir`, `subtrair` ou `intersectar`.
    pub conta: Qual,
    /// A outra peça. O resultado fica na peça de `objeto`.
    pub com: String,
    /// Deixar a outra peça na cena.
    #[serde(default)]
    pub manter: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Qual {
    Unir,
    Subtrair,
    Intersectar,
}

operacao! {
    Booleana: "booleana",
    "conta entre duas peças: unir numa só, descontar uma da outra ou ficar com o que há em comum",
    ["booleana", "unir peças", "fundir", "subtrair", "descontar", "intersectar"],
    altera [Dado::Pecas, Dado::Forma, Dado::Triangulos, Dado::Arranjo], exige [], ate 500.0;

    const JA_DIZ_ONDE: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let i = uma(alvo)?;
        let k = cena.peca(&self.com)?;
        if i == k {
            return Err("a peça de com precisa ser outra, e não a de objeto".into());
        }
        let (a, b) = (Obra::abrir(cena, i), Obra::abrir(cena, k));
        let conta = match self.conta {
            Qual::Unir => Conta::Unir,
            Qual::Subtrair => Conta::Subtrair,
            Qual::Intersectar => Conta::Intersectar,
        };
        let nomes = format!("{} e {}", cena.objetos[i].nome, cena.objetos[k].nome);
        let Feita { obra, cortou, .. } =
            combinar(&a, &b, conta).map_err(|e| format!("{nomes}: {e}"))?;
        if obra.mortas.iter().all(|m| *m) {
            return Err(format!("{nomes}: não sobraria nada"));
        }
        if !cortou {
            return Err(format!("{nomes} não se encostam: a conta não mudaria nada"));
        }
        obra.fechar(cena, i);
        if !self.manter {
            cena.tirar(&[k], Some(i))?;
        }
        Ok(())
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Dividir {
    /// Um ponto por onde o corte passa.
    pub ponto: [f64; 3],
    /// Para onde o corte olha. A primeira peça fica desse lado.
    #[serde(default = "para_cima")]
    pub normal: [f64; 3],
    /// O fim do nome das duas peças.
    #[serde(default = "nomes")]
    pub nomes: [String; 2],
    /// Pino na segunda peça e furo na primeira, para encaixar depois de impresso.
    pub pino: Option<Pino>,
    /// Aceitar o corte inclinado de leve, que sai da impressora em degraus.
    #[serde(default)]
    pub aceitar_degrau: bool,
    #[serde(skip)]
    #[schemars(skip)]
    medido: Option<Medido>,
    #[serde(skip)]
    #[schemars(skip)]
    limites: [f64; 2],
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Pino {
    /// A grossura do pino, em mm. Sem dizer, a de `encaixes.json`.
    #[schemars(range(min = 0.8, max = 100.0))]
    pub diametro: Option<f64>,
    /// Quanto o pino sai da peça que o segura e entra na outra, em mm.
    #[schemars(range(min = 0.8, max = 200.0))]
    pub comprimento: Option<f64>,
    /// Quanto o furo é maior que o pino, para cada lado. Sem dizer, a do tipo de encaixe.
    #[schemars(range(min = 0.0, max = 1.0))]
    pub folga: Option<f64>,
    /// Onde ele fica no corte. Sem dizer, no meio.
    pub centro: Option<[f64; 3]>,
}

fn para_cima() -> [f64; 3] {
    [0.0, 0.0, 1.0]
}

fn nomes() -> [String; 2] {
    ["superior".into(), "inferior".into()]
}

/// Um pino com todas as medidas, já com o que a configuração preencheu.
struct Medido {
    diametro: f64,
    comprimento: f64,
    folga: f64,
    /// Quanto o pino entra na peça que o segura.
    raiz: f64,
    /// Material que precisa sobrar em volta do furo.
    parede: f64,
}

impl Medido {
    fn cilindro(&self, folga: f64, de: DVec3, n: DVec3, altura: f64) -> Obra {
        let r = self.diametro / 2.0 + folga;
        let [x, y] = eixos(n);
        let mut o = Obra::de(&prontas::cone(r, r, altura, 48));
        for p in &mut o.p {
            *p = de + x * p.x + y * p.y + n * p.z;
        }
        o.mexida();
        o
    }

    /// O pino e o furo dele cabem dentro da peça, com parede em volta?
    fn cabe(&self, a: &Arvore, c: DVec3, n: DVec3) -> Result<(), String> {
        let [x, y] = eixos(n);
        let fundo = self.comprimento + self.folga;
        for (r, de, ate, parede) in [
            (self.diametro / 2.0 + self.folga, 0.0, fundo, self.parede),
            (self.diametro / 2.0, 0.0, -self.raiz, 0.0),
        ] {
            for i in 0..=8 {
                let meio = c + n * (de + (ate - de) * f64::from(i) / 8.0);
                for k in 0..24 {
                    let (s, co) = (TAU * f64::from(k) / 24.0).sin_cos();
                    let p = meio + (x * co + y * s) * r;
                    let perto = parede > 0.0 && a.mais_perto(p, parede).is_some();
                    if !a.dentro(p) || perto {
                        return Err(format!(
                            "o pino de {} x {} mm não cabe: em {:.1}, {:.1}, {:.1} ele sai da \
                             peça ou deixa menos de {} mm de parede. Diminua o pino ou \
                             diga o centro",
                            self.diametro, self.comprimento, p.x, p.y, p.z, self.parede
                        ));
                    }
                }
            }
        }
        Ok(())
    }
}

/// O meio do corte, pela área das tampas.
fn meio_do_corte(o: &Obra, c: DVec3, n: DVec3) -> Option<DVec3> {
    let (mut soma, mut area) = (DVec3::ZERO, 0.0);
    for f in (0..o.t.len() as u32).filter(|&f| !o.mortas[f as usize]) {
        let l = o.cantos(f);
        if l.iter().all(|p| (*p - c).dot(n).abs() < 1e-6) {
            let a = o.vetor(f).length();
            soma += l.iter().sum::<DVec3>() / 3.0 * a;
            area += a;
        }
    }
    (area > 0.0).then(|| soma / area)
}

operacao! {
    Dividir: "dividir",
    "corta a peça em duas por um plano, com tampa e pino de encaixe. Para dar nome às partes \
     de uma área sem cortar nada, o comando é mixer dividir",
    ["dividir", "cortar em duas", "partir", "pino", "encaixe", "separar em peças"],
    altera [Dado::Pecas, Dado::Forma, Dado::Triangulos], exige [], ate 500.0;

    fn configurar(&mut self, uso: &Uso) -> Result<(), String> {
        let d = uso.perfil.degrau;
        self.limites = [d.inclinacao_min_graus, d.inclinacao_max_graus];
        let c = &uso.encaixes.pino;
        let Some(p) = &self.pino else { return Ok(()) };
        self.medido = Some(Medido {
            diametro: p.diametro.unwrap_or(c.fixo_diametro_mm),
            comprimento: p.comprimento.unwrap_or(c.fixo_comprimento_mm),
            folga: match p.folga {
                Some(f) => f,
                None => uso.encaixes.folga(&c.tipo, &uso.perfil)?,
            },
            raiz: c.raiz_mm,
            parede: c.parede_mm,
        });
        Ok(())
    }

    const JA_DIZ_ONDE: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let i = uma(alvo)?;
        let n = DVec3::from(self.normal).try_normalize().ok_or("a normal do corte é nula")?;
        crate::operacoes::trocas::sem_degrau(n, self.limites, self.aceitar_degrau)?;
        let c = DVec3::from(self.ponto);
        if self.nomes[0] == self.nomes[1] || self.nomes.iter().any(|n| n.trim().is_empty()) {
            return Err("as duas peças precisam de nomes diferentes".into());
        }
        let antes = Obra::abrir(cena, i);
        let mut cima = com_nome(cena, i, cortar(&antes, c, n))?.obra;
        let mut baixo = com_nome(cena, i, cortar(&antes, c, -n))?.obra;
        if [&cima, &baixo].iter().any(|o| o.mortas.iter().all(|m| *m)) {
            return Err(format!("o corte não passa em {}: um lado ficaria vazio", cena.objetos[i].nome));
        }
        if let (Some(q), Some(p)) = (&self.pino, &self.medido) {
            let m = antes.malha();
            let a = Arvore::nova(&m);
            let meio = meio_do_corte(&cima, c, n).unwrap_or(c);
            let meio = q.centro.map_or(meio, DVec3::from);
            // O centro dito vale só ao longo do corte.
            let meio = meio - n * (meio - c).dot(n);
            p.cabe(&a, meio, n)?;
            let macho = p.cilindro(0.0, meio - n * p.raiz, n, p.comprimento + p.raiz);
            baixo = combinar(&baixo, &macho, Conta::Unir)?.obra;
            // O furo começa um nada antes do corte, para não sobrar película.
            let furo = p.cilindro(p.folga, meio - n * 0.01, n, p.comprimento + p.folga + 0.01);
            cima = combinar(&cima, &furo, Conta::Subtrair)?.obra;
        }
        let base = cena.objetos[i].nome.clone();
        let mut outra = Objeto { nome: String::new(), ..cena.objetos[i].clone() };
        outra.nome = cena.nome_livre(&format!("{base}.{}", self.nomes[1]));
        cena.objetos[i].nome = cena.nome_livre(&format!("{base}.{}", self.nomes[0]));
        cima.fechar(cena, i);
        cena.objetos.push(outra);
        let k = cena.objetos.len() - 1;
        baixo.fechar(cena, k);
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FecharNpz {
    /// `.npz` com `v` (pontos) e `f` (triângulos) de um sólido fechado.
    pub arquivo: String,
}

operacao! {
    FecharNpz: "fechar_npz",
    "funde na peça um sólido calculado fora, como o enchimento de um vão",
    ["fechar", "vão", "enchimento", "npz", "fundir"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 50.0;

    fn folga(&self) -> f64 {
        50.0
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let i = uma(alvo)?;
        let t = Tabelas::ler(Path::new(&self.arquivo))?;
        let p = t.pontos(&["v", "V"])?;
        let f = faces(&t, &["f", "F"], p.len())?;
        let m = Malha {
            posicoes: p.iter().map(|p| em_f32(*p)).collect(),
            triangulos: f,
            ..Malha::default()
        };
        let mut o = Obra::de(&m);
        if m.medir().volume < 0.0 {
            o.avesso();
        }
        let furos = o.furos().len();
        if furos > 0 {
            return Err(format!("o sólido do arquivo tem {furos} furos: ele precisa ser fechado"));
        }
        somar_ou_tirar(cena, &[i], &o, Conta::Unir, (0.0, 0))
    }
}
