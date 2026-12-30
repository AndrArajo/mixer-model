//! O encaixe entre peças: pinos soltos ou fixos com o furo deles, face de contato refeita
//! e superfície assentada depois do corte.

use crate::operacoes::{
    furos::{Bola, zona_das},
    registro::operacao,
    solidos::com_nome,
    trocas::solido,
};
use crate::{
    Arvore, Cena, Malha, Mesa, Objeto,
    arquivos::npz::Tabelas,
    contrato::{Dado, Operacao, Uso},
    encaixe::{self, Modo},
    grade::Grade,
    obra::Obra,
    poligono::eixos,
    solidos::{Conta, combinar, cortar},
    zona::Zona,
};
use glam::DVec3;
use schemars::JsonSchema;
use serde::Deserialize;
use std::{collections::BTreeMap, f64::consts::TAU, path::Path};

const LADOS: u32 = 48;

/// Peça redonda em volta de Z, pelos raios em cada altura, de baixo para cima.
pub fn torneada(perfil: &[(f64, f64)]) -> Obra {
    let (mut p, mut t) = (Vec::new(), Vec::new());
    for &(r, z) in perfil {
        for k in 0..LADOS {
            let (s, c) = (TAU * f64::from(k) / f64::from(LADOS)).sin_cos();
            p.push(DVec3::new(r * c, r * s, z));
        }
    }
    let n = perfil.len() as u32;
    let v = |a: u32, k: u32| a * LADOS + k % LADOS;
    for a in 1..n {
        for k in 0..LADOS {
            t.push([v(a - 1, k), v(a - 1, k + 1), v(a, k + 1)]);
            t.push([v(a - 1, k), v(a, k + 1), v(a, k)]);
        }
    }
    let base = p.len() as u32;
    p.push(DVec3::Z * perfil[0].1);
    p.push(DVec3::Z * perfil[perfil.len() - 1].1);
    for k in 0..LADOS {
        t.push([base, v(0, k + 1), v(0, k)]);
        t.push([base + 1, v(n - 1, k), v(n - 1, k + 1)]);
    }
    Obra::feita(p, t)
}

/// Leva a peça torneada para `de`, com o eixo dela em `n`.
fn posta(mut o: Obra, de: DVec3, n: DVec3) -> Obra {
    let [x, y] = eixos(n);
    for p in &mut o.p {
        *p = de + x * p.x + y * p.y + n * p.z;
    }
    o.mexida();
    o
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UmPino {
    /// Na face em que as duas peças se encontram.
    pub centro: [f64; 3],
    /// Da peça do pino para a do furo.
    #[serde(default = "para_cima")]
    pub eixo: [f64; 3],
    /// Sem dizer, o de `encaixes.json`.
    #[schemars(range(min = 0.8, max = 100.0))]
    pub diametro: Option<f64>,
    /// Quanto o pino entra na peça do furo. O solto entra o mesmo tanto nas duas.
    #[schemars(range(min = 0.4, max = 200.0))]
    pub comprimento: Option<f64>,
    /// Quanto o furo é maior que o pino, para cada lado.
    #[schemars(range(min = 0.0, max = 2.0))]
    pub folga: Option<f64>,
    /// A peça do pino.
    pub objeto_pino: Option<String>,
    /// A peça do furo.
    pub objeto_furo: Option<String>,
    /// `solto` ou `fixo`.
    pub modo: Option<ModoDoPino>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ModoDoPino {
    /// Furo nas duas peças e pino impresso deitado, à parte.
    Solto,
    /// O pino nasce na peça `objeto_pino`.
    Fixo,
}

fn para_cima() -> [f64; 3] {
    [0.0, 0.0, 1.0]
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Pinos {
    /// Um item por pino.
    pub lista: Vec<UmPino>,
    /// A peça do pino, para quem da lista não disser a sua.
    pub objeto_pino: Option<String>,
    /// A peça do furo, para quem da lista não disser a sua.
    pub objeto_furo: Option<String>,
    /// Quanto o pino fixo entra na peça que o segura.
    #[schemars(range(min = 0.0, max = 50.0))]
    pub embutir_mm: Option<f64>,
    /// `solto` ou `fixo`. Sem dizer, o de `encaixes.json`; o pino grosso, que aguenta ser
    /// impresso em pé, sai fixo.
    pub modo: Option<ModoDoPino>,
    /// Nome da peça com os pinos soltos.
    #[serde(default = "nome_dos_pinos")]
    pub soltos: String,
    /// Pinos soltos a mais.
    #[schemars(range(min = 0, max = 100))]
    pub reservas: Option<u32>,
    #[serde(skip)]
    #[schemars(skip)]
    uso: Option<(encaixe::Pinos, f64, f64)>,
}

fn nome_dos_pinos() -> String {
    "Figura.pinos".into()
}

/// Um pino com as medidas todas e as duas peças achadas.
struct Certo {
    centro: DVec3,
    eixo: DVec3,
    raio: f64,
    entra: f64,
    folga: f64,
    solto: bool,
    pecas: [usize; 2],
}

/// O furo cabe na peça, com parede em volta? `n` vai para dentro dela. Perto da boca não se
/// mede: ali a parede acaba na face do contato.
pub(crate) fn cabe(a: &Arvore, c: DVec3, n: DVec3, raio: f64, fundo: f64, parede: f64) -> bool {
    let [x, y] = eixos(n);
    let de = parede.min(fundo / 2.0);
    (0..=6).all(|i| {
        let meio = c + n * (de + (fundo + parede - de) * f64::from(i) / 6.0);
        (0..16).all(|k| {
            let (s, co) = (TAU * f64::from(k) / 16.0).sin_cos();
            a.dentro(meio + (x * co + y * s) * (raio + parede))
        })
    })
}

/// O furo começa este nada antes da face do contato, para não sobrar película.
const ANTES: f64 = 0.05;

/// A boca do furo sai da peça em toda a volta? Com o centro para dentro, ou o eixo torto em
/// relação à face, sobra material tapando a entrada.
fn boca_livre(a: &Arvore, c: DVec3, n: DVec3, raio: f64) -> bool {
    let [x, y] = eixos(n);
    let c = c - n * (ANTES + 0.01);
    !a.dentro(c)
        && (0..16).all(|k| {
            let (s, co) = (TAU * f64::from(k) / 16.0).sin_cos();
            !a.dentro(c + (x * co + y * s) * raio)
        })
}

impl Pinos {
    fn achar(&self, cena: &Cena) -> Result<Vec<Certo>, String> {
        let (c, folga, _) = self.uso.as_ref().ok_or("falta a configuração dos pinos")?;
        let l = self.lista.iter().map(|p| {
            let peca = |dele: &Option<String>, de_todos: &Option<String>| {
                let n = dele.as_ref().or(de_todos.as_ref());
                cena.peca(n.ok_or("diga objeto_pino e objeto_furo, em cada pino ou para todos")?)
            };
            let pecas = [
                peca(&p.objeto_pino, &self.objeto_pino)?,
                peca(&p.objeto_furo, &self.objeto_furo)?,
            ];
            if pecas[0] == pecas[1] {
                return Err("o pino precisa ligar duas peças diferentes".into());
            }
            let diametro = p.diametro.unwrap_or(c.diametro_mm);
            let solto = match p.modo.or(self.modo) {
                Some(m) => m == ModoDoPino::Solto,
                None => c.modo == Modo::Solto && diametro < c.em_pe_diametro_min_mm,
            };
            Ok(Certo {
                centro: p.centro.into(),
                eixo: DVec3::from(p.eixo)
                    .try_normalize()
                    .ok_or("o eixo do pino é nulo")?,
                raio: diametro / 2.0,
                entra: p.comprimento.unwrap_or(c.entra_mm),
                folga: p.folga.unwrap_or(*folga),
                solto,
                pecas,
            })
        });
        l.collect()
    }
}

/// O pino solto, deitado com o lado chato na mesa, com as duas pontas chanfradas.
pub fn deitado(raio: f64, comprido: f64, c: &encaixe::Pinos) -> Result<Obra, String> {
    let ch = c.chanfro_mm.min(raio * 0.8).min(comprido / 4.0);
    let perfil = if ch > 0.0 {
        vec![
            (raio - ch, 0.0),
            (raio, ch),
            (raio, comprido - ch),
            (raio - ch, comprido),
        ]
    } else {
        vec![(raio, 0.0), (raio, comprido)]
    };
    let mut o = torneada(&perfil);
    // O eixo passa a ser Y; o lado chato fica embaixo.
    for p in &mut o.p {
        *p = DVec3::new(p.x, comprido / 2.0 - p.z, p.y);
    }
    o.mexida();
    let chato = c.chato_mm.min(raio * 0.8);
    let baixo = DVec3::NEG_Z * (raio - chato);
    if chato > 0.0 {
        o = cortar(&o, baixo, DVec3::Z)?.obra;
    }
    o.p.iter_mut().for_each(|p| *p -= baixo);
    o.mexida();
    Ok(o)
}

operacao! {
    Pinos: "pinos",
    "liga duas peças por pinos: soltos, com furo nas duas, ou fixos numa delas",
    ["pinos", "pino", "encaixe", "furo de encaixe", "montar", "prender peças"],
    altera [Dado::Pecas, Dado::Forma, Dado::Triangulos], exige [], ate 500.0;

    fn configurar(&mut self, uso: &Uso) -> Result<(), String> {
        let c = uso.encaixes.pino.clone();
        let folga = uso.encaixes.folga(&c.tipo, &uso.perfil)?;
        self.uso = Some((c, folga, uso.perfil.entre_pecas_mm));
        Ok(())
    }

    const JA_DIZ_ONDE: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, _alvo: &[usize]) -> Result<(), String> {
        let l = self.achar(cena)?;
        let (c, _, entre) = self.uso.as_ref().ok_or("falta a configuração dos pinos")?;
        if l.is_empty() {
            return Err("a lista de pinos está vazia".into());
        }
        let embutir = self.embutir_mm.unwrap_or(c.raiz_mm);
        // O que entra e o que sai de cada peça, para fazer uma conta só em cada uma.
        let mut somam: BTreeMap<usize, Obra> = BTreeMap::new();
        let mut saem: BTreeMap<usize, Obra> = BTreeMap::new();
        for (k, p) in l.iter().enumerate() {
            let furo = |para: DVec3| {
                let fundo = p.entra + c.fundo_mm;
                let r = p.raio + p.folga;
                (posta(torneada(&[(r, -ANTES), (r, fundo)]), p.centro, para), fundo)
            };
            let lados: &[(usize, DVec3)] = &[(p.pecas[1], p.eixo), (p.pecas[0], -p.eixo)];
            for &(i, para) in &lados[..if p.solto { 2 } else { 1 }] {
                let (o, fundo) = furo(para);
                let m = cena.malha_no_lugar(i);
                let a = Arvore::nova(&m);
                if !cabe(&a, p.centro, para, p.raio + p.folga, fundo, c.parede_mm) {
                    return Err(format!(
                        "o furo do pino {} não cabe em {}: falta material em volta dele ({} mm). \
                         Diminua o pino ou mude o centro",
                        k + 1, cena.objetos[i].nome, c.parede_mm
                    ));
                }
                if !boca_livre(&a, p.centro, para, p.raio + p.folga) {
                    return Err(format!(
                        "a boca do furo do pino {} ficaria tapada em {}: ponha o centro na face \
                         em que as peças se encontram, com o eixo reto nela",
                        k + 1, cena.objetos[i].nome
                    ));
                }
                saem.entry(i).or_default().juntar(&o);
            }
            if !p.solto {
                let o = torneada(&[(p.raio, -embutir), (p.raio, p.entra)]);
                somam.entry(p.pecas[0]).or_default().juntar(&posta(o, p.centro, p.eixo));
            }
        }
        for (conta, l) in [(Conta::Unir, somam), (Conta::Subtrair, saem)] {
            for (i, o) in l {
                let f = com_nome(cena, i, combinar(&Obra::abrir(cena, i), &o, conta))?;
                if !f.cortou {
                    let nome = &cena.objetos[i].nome;
                    return Err(format!("o pino não encosta em {nome}: confira o centro e o eixo"));
                }
                f.obra.fechar(cena, i);
            }
        }
        let soltos: Vec<&Certo> = l.iter().filter(|p| p.solto).collect();
        let Some(maior) = soltos.iter().copied().max_by(|a, b| a.raio.total_cmp(&b.raio)) else {
            return Ok(());
        };
        // Os pinos ficam deitados numa fila, ao lado da figura.
        let mut fim = f64::NEG_INFINITY;
        for i in 0..cena.objetos.len() {
            fim = fim.max(cena.malha_no_lugar(i).medir().maximo[0]);
        }
        let mut pilha = Obra::default();
        let reservas = self.reservas.unwrap_or(c.reservas) as usize;
        for p in soltos.iter().copied().chain(std::iter::repeat_n(maior, reservas)) {
            let mut o = deitado(p.raio, p.entra * 2.0, c)?;
            fim += entre + p.raio;
            o.p.iter_mut().for_each(|q| q.x += fim);
            fim += p.raio;
            pilha.juntar(&o);
        }
        pilha.mexida();
        let nome = cena.nome_livre(&self.soltos);
        cena.objetos.push(Objeto {
            soltas: true,
            mesa: Some(Mesa { normal: [0.0, 0.0, -1.0] }),
            ..Objeto::novo(nome, Malha::default())
        });
        let k = cena.objetos.len() - 1;
        // Eles levam a cor da peça de onde sairiam.
        let de = Obra::abrir(cena, maior.pecas[0]);
        let v: Vec<u32> = (0..pilha.p.len() as u32).collect();
        let t: Vec<u32> = (0..pilha.t.len() as u32).collect();
        crate::pintura::repintar(&mut pilha, &de, &v, &t);
        pilha.fechar(cena, k);
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RefazerFaceNpz {
    /// `.npz` com, para cada nome, os sólidos `NOME_fill_v/_f` (entra na peça),
    /// `NOME_corta_v/_f` (sai dela) e `NOME_folga_v/_f` (sai da outra).
    pub arquivo: String,
    /// Os nomes a usar.
    pub nomes: Vec<String>,
    /// A peça do outro lado do contato.
    #[serde(default = "coluna")]
    pub contra: String,
    /// Os lugares do encaixe. Fora deles, nada pode mudar. Sem dizer, a peça inteira.
    #[serde(default)]
    #[schemars(length(max = 100))]
    pub zonas: Vec<Bola>,
}

fn coluna() -> String {
    "Figura.coluna".into()
}

operacao! {
    RefazerFaceNpz: "refazer_face_npz",
    "refaz uma face de contato com sólidos prontos, mantendo a folga com a outra peça",
    ["refazer face", "sola", "contato", "encaixe", "npz"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 500.0;

    const JA_DIZ_ONDE: bool = true;

    fn zona(&self) -> Option<Zona> {
        zona_das(&self.zonas, 0.0).or(Some(Zona::Tudo))
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let k = cena.peca(&self.contra)?;
        let alvo: Vec<usize> = alvo.iter().copied().filter(|&i| i != k).collect();
        let i = crate::operacoes::entrada::uma(&alvo)?;
        let t = Tabelas::ler(Path::new(&self.arquivo))?;
        let mut pecas = [Obra::abrir(cena, i), Obra::abrir(cena, k)];
        for nome in &self.nomes {
            let mut fez = false;
            for (parte, qual, conta) in [
                ("fill", 0, Conta::Unir),
                ("corta", 0, Conta::Subtrair),
                ("folga", 1, Conta::Subtrair),
            ] {
                let (v, f) = (format!("{nome}_{parte}_v"), format!("{nome}_{parte}_f"));
                if !t.tem(&v) {
                    continue;
                }
                let o = solido(&t, &[&v], &[&f])?;
                let r = com_nome(cena, [i, k][qual], combinar(&pecas[qual], &o, conta))?;
                if !r.cortou {
                    return Err(format!(
                        "{nome}_{parte} não encosta em {}",
                        cena.objetos[[i, k][qual]].nome
                    ));
                }
                pecas[qual] = r.obra;
                fez = true;
            }
            if !fez {
                return Err(format!("o arquivo não tem sólidos com o nome {nome}"));
            }
        }
        let [a, b] = pecas;
        a.fechar(cena, i);
        b.fechar(cena, k);
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AssentarSuperficieNpz {
    /// `.npz` com a altura `H` em grade, `d` (distância à borda), o quadro `o` e `R`, o
    /// começo `g0` e o `passo` da grade.
    pub arquivo: String,
    /// A peça encostada: os vértices dela no mesmo lugar andam junto.
    #[serde(default = "proximos")]
    pub contra: String,
    /// Vértice mais longe do que isto da superfície não anda.
    #[serde(default = "trinta_e_cinco")]
    #[schemars(range(min = 0.001, max = 5.0))]
    pub alcance_mm: f64,
    /// Em quantos mm, a partir da borda, a mudança cresce até valer inteira.
    #[serde(default = "quatro_decimos")]
    #[schemars(range(min = 0.001, max = 20.0))]
    pub taper_mm: f64,
}

fn proximos() -> String {
    "Figura.efeitos_proximos".into()
}

fn trinta_e_cinco() -> f64 {
    0.35
}

fn quatro_decimos() -> f64 {
    0.4
}

operacao! {
    AssentarSuperficieNpz: "assentar_superficie_npz",
    "assenta a face da peça numa superfície lisa calculada fora, sem abrir vão com a vizinha",
    ["assentar", "tirar degrau do corte", "alisar contato", "npz"],
    altera [Dado::Forma], exige [], ate 5.0;

    const JA_DIZ_ONDE: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn folga(&self) -> f64 {
        self.alcance_mm
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        /// Até onde, para fora do quadro, ainda é a mesma face.
        const FUNDO: f64 = 6.0;
        let k = cena.peca(&self.contra)?;
        let alvo: Vec<usize> = alvo.iter().copied().filter(|&i| i != k).collect();
        let i = crate::operacoes::entrada::uma(&alvo)?;
        let t = Tabelas::ler(Path::new(&self.arquivo))?;
        let (h, d) = (t.uma(&["H"])?, t.uma(&["d"])?);
        let (o, r) = (t.pontos(&["o"])?, t.pontos(&["R"])?);
        let um = |n: &str| t.uma(&[n])?.numeros.first().copied().ok_or(format!("{n} está vazia"));
        let (g0, passo) = (um("g0")?, um("passo")?);
        let &[linhas, colunas] = h.forma.as_slice() else {
            return Err("H precisa ser uma grade de duas medidas".into());
        };
        if d.forma != h.forma || o.len() != 1 || r.len() != 3 || passo <= 0.0 {
            return Err("H e d precisam ter o mesmo tamanho; o, três números; R, 3 por 3".into());
        }
        // As colunas de R são os eixos do quadro.
        let eixo = |c: usize| DVec3::new(r[0][c], r[1][c], r[2][c]);
        let (o, eixos) = (o[0], [eixo(0), eixo(1), eixo(2)]);
        let ler = |tabela: &[f64], q: [f64; 2]| -> Option<f64> {
            let p = q.map(|x| (x - g0) / passo);
            let dentro = |x: f64, n: usize| x >= 0.0 && x < n as f64 - 1.0;
            if !dentro(p[0], linhas) || !dentro(p[1], colunas) {
                return None;
            }
            let (a, b) = (p[0].floor(), p[1].floor());
            let (fa, fb) = (p[0] - a, p[1] - b);
            let em = |x: usize, y: usize| tabela[(a as usize + x) * colunas + b as usize + y];
            let v = (em(0, 0) * (1.0 - fb) + em(0, 1) * fb) * (1.0 - fa)
                + (em(1, 0) * (1.0 - fb) + em(1, 1) * fb) * fa;
            v.is_finite().then_some(v)
        };
        let mut a = Obra::abrir(cena, i);
        let mut b = Obra::abrir(cena, k);
        let normais = a.normais(&|_| true);
        let mut andam: Vec<(DVec3, DVec3)> = Vec::new();
        for (v, p) in a.p.iter_mut().enumerate() {
            let q = eixos.map(|e| (*p - o).dot(e));
            if q[2].abs() >= FUNDO || normais[v].dot(eixos[2]) <= 0.0 {
                continue;
            }
            let (Some(alto), Some(borda)) = (ler(&h.numeros, [q[0], q[1]]), ler(&d.numeros, [q[0], q[1]])) else {
                continue;
            };
            let peso = (borda / self.taper_mm).clamp(0.0, 1.0);
            let anda = alto - q[2];
            if anda.abs() < self.alcance_mm && peso > 0.0 {
                let passo = eixos[2] * anda * peso;
                andam.push((*p, passo));
                *p += passo;
            }
        }
        if andam.is_empty() {
            return Err(format!("nenhum vértice de {} está perto da superfície", cena.objetos[i].nome));
        }
        // Quem estava no mesmo lugar na outra peça vai junto, e o contato continua sem vão.
        const JUNTO: f64 = 2e-4;
        let era: Vec<DVec3> = andam.iter().map(|x| x.0).collect();
        let g = Grade::nova(&era, JUNTO);
        for p in &mut b.p {
            if let Some(j) = g.perto(*p, JUNTO).min() {
                *p += andam[j as usize].1;
            }
        }
        a.fechar(cena, i);
        b.fechar(cena, k);
        Ok(())
    }
}
