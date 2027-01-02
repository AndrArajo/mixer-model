//! Responde às perguntas de uma linha: só as colunas e as linhas pedidas. Nunca muda a figura
//! nem cria versão.

use super::{
    seguir::fica,
    uma::{Uma, com_medidas, da_area, mapa, separar},
};
use crate::{
    Arvore, Cena, Malha,
    frase::limpo,
    guia::Guia,
    linha::{Campo, Coluna, Condicao, Jeito, Lista, Medida, Nomes, Pergunta, Relacao},
    pedir::Atendente,
    problemas::{Lista as Problemas, Problema},
    sessao::Sessao,
    terreno::{Area, Terreno},
    trabalho::Versao,
    zona::Zona,
};
use glam::DVec3;
use rayon::prelude::*;
use std::{
    cell::{OnceCell, RefCell},
    cmp::Ordering,
    collections::BTreeMap,
};

/// Sem `até`, a resposta para aqui: ela cabe em 10 linhas.
const CABEM: usize = 8;
/// Duas partes a menos disto, em mm, encostam: é só o arredondamento da posição.
const ENCOSTA: f64 = 0.01;

/// Um valor da resposta.
#[derive(Clone, Debug, PartialEq)]
pub enum Valor {
    Numero(f64),
    Texto(String),
    /// Medida que não existe ali.
    Nada,
}

impl Valor {
    fn de(n: f64) -> Self {
        if n.is_finite() {
            Self::Numero(n)
        } else {
            Self::Nada
        }
    }

    fn escrito(&self) -> String {
        match self {
            Self::Numero(n) => {
                let t = format!("{n:.2}");
                let t = t.trim_end_matches('0').trim_end_matches('.');
                if t == "-0" { "0".into() } else { t.into() }
            }
            // Vírgula e aspas separam as colunas: com elas, o texto vai entre aspas.
            Self::Texto(t) if t.contains([',', '"', '\n']) => serde_json::json!(t).to_string(),
            Self::Texto(t) => t.clone(),
            Self::Nada => "-".into(),
        }
    }

    /// O que não existe vai para o fim, em qualquer ordem.
    fn comparar(&self, b: &Self, decrescente: bool) -> Ordering {
        let certo = |o: Ordering| if decrescente { o.reverse() } else { o };
        match (self, b) {
            (Self::Numero(a), Self::Numero(b)) => certo(a.total_cmp(b)),
            (Self::Texto(a), Self::Texto(b)) => certo(limpo(a).cmp(&limpo(b))),
            (Self::Nada, Self::Nada) => Ordering::Equal,
            (Self::Nada, _) => Ordering::Greater,
            (_, Self::Nada) => Ordering::Less,
            (Self::Numero(_), _) => Ordering::Less,
            _ => Ordering::Greater,
        }
    }
}

/// A tabela pronta.
#[derive(Clone, Debug, PartialEq)]
pub struct Resposta {
    pub lista: String,
    pub colunas: Vec<String>,
    pub linhas: Vec<Vec<Valor>>,
    /// Quantas haveria sem o limite.
    pub total: usize,
    /// Unidades, medidas lidas em outras áreas e partes sem par.
    pub notas: Vec<String>,
}

impl Resposta {
    /// Os nomes das colunas uma vez só, e uma linha para cada uma.
    pub fn texto(&self) -> String {
        let mut t = format!(
            "{}[{}]{{{}}}:",
            self.lista,
            self.linhas.len(),
            self.colunas.join(",")
        );
        for l in &self.linhas {
            let l: Vec<String> = l.iter().map(Valor::escrito).collect();
            t += &format!("\n  {}", l.join(","));
        }
        let mut notas = self.notas.clone();
        if self.linhas.len() < self.total {
            let (n, total) = (self.linhas.len(), self.total);
            notas.insert(0, format!("{n} de {total}: `até {total}` mostra todas"));
        }
        if !notas.is_empty() {
            t += &format!("\n{}", notas.join(" · "));
        }
        t
    }
}

fn sim_ou_nao(b: bool) -> String {
    if b { "sim" } else { "não" }.into()
}

fn sem_numero(c: &Campo) -> String {
    format!("{} não é um número", c.nome)
}

struct DoProblema<'a> {
    p: &'a Problema,
    t: &'a Terreno<'a>,
    guia: &'a Guia,
    areas: &'a RefCell<BTreeMap<String, Area>>,
}

impl Medida for DoProblema<'_> {
    fn numero(&self, c: &Campo) -> Result<f64, String> {
        let a = &self.p.achado;
        match c.nome {
            "valor" => Ok(a.valor.unwrap_or(f64::NAN)),
            "limite" => Ok(a.limite.unwrap_or(f64::NAN)),
            _ => Err(sem_numero(c)),
        }
    }

    fn texto(&self, c: &Campo) -> String {
        let a = &self.p.achado;
        match c.nome {
            "codigo" => self.p.codigo.clone(),
            "tipo" => a.regra.clone(),
            "peca" => a.peca.clone(),
            "texto" => a.problema.clone(),
            "lugar" => a.lugar.clone(),
            "como" => a.como.clone(),
            "impede" => sim_ou_nao(a.impede),
            _ => sim_ou_nao(a.seguro),
        }
    }

    fn em(&self, area: &str) -> Result<bool, String> {
        let mut l = self.areas.borrow_mut();
        if !l.contains_key(area) {
            let a = self.guia.faces(&Zona::Area(area.into()), self.t.cena)?;
            l.insert(area.into(), a);
        }
        Ok(fica(&self.p.achado, self.t, &l[area]))
    }
}

struct DaVersao<'a> {
    v: &'a Versao,
    atual: bool,
}

impl Medida for DaVersao<'_> {
    fn numero(&self, c: &Campo) -> Result<f64, String> {
        Err(sem_numero(c))
    }

    fn texto(&self, c: &Campo) -> String {
        match c.nome {
            "versao" => self.v.versao.clone(),
            "rotulo" => self.v.rotulo.clone(),
            "base" => self.v.base.clone().unwrap_or_default(),
            "descricao" => self.v.descricao.clone(),
            _ => sim_ou_nao(self.atual),
        }
    }

    fn em(&self, _: &str) -> Result<bool, String> {
        Err("versão não fica numa área".into())
    }
}

/// Uma parte solta do resto, para medir a distância até as outras.
pub(super) struct Solta {
    pub malha: Malha,
    min: DVec3,
    max: DVec3,
}

impl Solta {
    pub fn nova(u: &Uma) -> Self {
        let mut malha = Malha::default();
        let mut novos = BTreeMap::new();
        for (i, f) in u.todas() {
            let p = &u.t.peles[i];
            malha.triangulos.push(p.vertices(f).map(|v| {
                *novos.entry((i, v)).or_insert_with(|| {
                    malha.posicoes.push(p.ponto(v).as_vec3().to_array());
                    malha.posicoes.len() as u32 - 1
                })
            }));
        }
        let c = u.caixa();
        Self {
            malha,
            min: c.min,
            max: c.max,
        }
    }

    /// Da caixa desta ao ponto.
    fn ate(&self, p: DVec3) -> f64 {
        p.distance(p.clamp(self.min, self.max))
    }

    fn longe(&self, b: &Self) -> f64 {
        let vao = (self.min - b.max).max(b.min - self.max).max(DVec3::ZERO);
        vao.length()
    }
}

/// A menor distância entre duas partes, se for até `alcance`.
pub(super) fn folga(
    (a, arv_a): (&Solta, &Arvore),
    (b, arv_b): (&Solta, &Arvore),
    alcance: f64,
) -> f64 {
    if a.longe(b) > alcance {
        return f64::INFINITY;
    }
    // Um ponto qualquer já dá um limite, e a busca para cedo.
    let primeiro = a
        .malha
        .posicoes
        .first()
        .map(|p| DVec3::from(p.map(f64::from)));
    let teto = primeiro.and_then(|p| Some(arv_b.mais_perto(p, f64::from(f32::MAX))?.distancia));
    let teto = teto.unwrap_or(f64::INFINITY);
    let perto = alcance.min(teto) + 1e-6;
    let lado = |a: &Solta, b: &Solta, arv: &Arvore| {
        let l = a
            .malha
            .posicoes
            .par_iter()
            .map(|p| DVec3::from(p.map(f64::from)));
        l.filter(|&p| b.ate(p) <= perto)
            .filter_map(|p| Some(arv.mais_perto(p, perto)?.distancia))
            .reduce(|| f64::INFINITY, f64::min)
    };
    let menor = lado(a, b, arv_b).min(lado(b, a, arv_a));
    // O primeiro ponto pode ser o mais perto e sumir da busca pelo arredondamento.
    if teto <= alcance {
        menor.min(teto)
    } else {
        menor
    }
}

/// Duas partes lado a lado. Sem `b`, é a que ficou sem par.
struct DoPar<'a, 'u, 'c> {
    a: &'a Uma<'u, 'c>,
    b: Option<&'a Uma<'u, 'c>>,
    medir: &'a dyn Fn() -> f64,
    folga: OnceCell<f64>,
}

impl<'u, 'c> DoPar<'_, 'u, 'c> {
    fn de(&self, c: &Campo) -> (Option<&Uma<'u, 'c>>, Campo) {
        let (lado, nome) = c.nome.split_once('.').unwrap_or(("", c.nome));
        let u = if lado == "a" { Some(self.a) } else { self.b };
        (u, Campo { nome, ..*c })
    }
}

impl Medida for DoPar<'_, '_, '_> {
    fn numero(&self, c: &Campo) -> Result<f64, String> {
        if c.nome == "folga" {
            return Ok(*self.folga.get_or_init(self.medir));
        }
        let (u, c) = self.de(c);
        u.map_or(Ok(f64::NAN), |u| u.numero(&c))
    }

    fn texto(&self, c: &Campo) -> String {
        let (u, c) = self.de(c);
        u.map_or_else(|| "sem par".into(), |u| u.texto(&c))
    }

    fn em(&self, _: &str) -> Result<bool, String> {
        Err(
            "entre duas partes, a área vai na condição de cada uma: (partes onde em \"ÁREA\") a"
                .into(),
        )
    }
}

/// O nome do outro lado: "mão direita" vira "mão esquerda".
fn trocado(nome: &str) -> String {
    let l = limpo(nome);
    let l = l.split(' ').map(|p| match p {
        "direita" => "esquerda",
        "direito" => "esquerdo",
        "esquerda" => "direita",
        "esquerdo" => "direito",
        p => p,
    });
    l.collect::<Vec<_>>().join(" ")
}

/// Quanto `b` se parece com `a` vista no espelho: menor é mais parecida.
fn espelhada(a: &Uma, b: &Uma) -> Option<f64> {
    /// O par pode ser menor por estar meio escondido, mas não tanto.
    const MENOR: f64 = 0.4;
    let nome = limpo(&a.nome);
    let outro = trocado(&nome);
    if outro != limpo(&b.nome) {
        return None;
    }
    if outro == nome && (a.lado() == b.lado() || a.lado().oposto() != b.lado()) {
        return None;
    }
    let (ma, mb) = (a.mm2(|_, _| true), b.mm2(|_, _| true));
    if ma.min(mb) < ma.max(mb) * MENOR {
        return None;
    }
    let (ca, cb) = (a.caixa(), b.caixa());
    let mut c = ca.centro;
    c.x = 2.0 * a.t.meio - c.x;
    let d = c.distance(cb.centro);
    // Nome que já diz o lado basta. Sem ele, o lugar tem de bater.
    let maior = (ca.max - ca.min).max(cb.max - cb.min).max_element();
    (outro != nome || d <= maior).then_some(d)
}

type Linhas<'a> = Vec<&'a dyn Medida>;

/// Só as que passam na condição.
fn passam<'a>(
    l: impl Iterator<Item = &'a dyn Medida>,
    c: Option<&Condicao>,
    nomes: &Nomes,
) -> Result<Linhas<'a>, String> {
    let mut sai = Vec::new();
    for m in l {
        if c.map_or(Ok(true), |c| c.vale(m, &|n| nomes.valor(n)))? {
            sai.push(m);
        }
    }
    Ok(sai)
}

fn valor(m: &dyn Medida, c: &Campo) -> Result<Valor, String> {
    if c.texto {
        return Ok(Valor::Texto(m.texto(c)));
    }
    m.numero(c).map(Valor::de)
}

/// A conta de uma coluna sobre um grupo de linhas.
fn junta(c: &Coluna, l: &[&dyn Medida]) -> Result<Valor, String> {
    let Some(campo) = c.campo else {
        return Ok(Valor::Numero(l.len() as f64));
    };
    if c.jeito.is_none() {
        return l.first().map_or(Ok(Valor::Nada), |m| valor(*m, campo));
    }
    let mut n = Vec::new();
    for m in l {
        n.extend(Some(m.numero(campo)?).filter(|n| n.is_finite()));
    }
    let soma: f64 = n.iter().sum();
    Ok(Valor::de(match c.jeito {
        _ if n.is_empty() => f64::NAN,
        Some(Jeito::Somar) => soma,
        Some(Jeito::Menor) => n.iter().copied().fold(f64::INFINITY, f64::min),
        Some(Jeito::Maior) => n.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        _ => soma / n.len() as f64,
    }))
}

/// Junta, põe em ordem e corta.
fn montar(p: &Pergunta, l: &Linhas) -> Result<Resposta, String> {
    let mut grupos: Vec<(Valor, Linhas)> = Vec::new();
    let junto = p.colunas.iter().any(|c| c.jeito.is_some());
    for &m in l {
        let chave = p.por.map_or(Ok(Valor::Nada), |c| valor(m, c))?;
        match grupos.iter_mut().find(|g| junto && g.0 == chave) {
            Some(g) => g.1.push(m),
            None => grupos.push((chave, vec![m])),
        }
    }
    if grupos.is_empty() && junto && p.por.is_none() {
        // Contar nada dá zero, e não uma tabela vazia.
        grupos.push((Valor::Nada, Vec::new()));
    }
    if let Some(o) = &p.ordem {
        let mut com = Vec::new();
        for g in grupos {
            com.push((junta(o, &g.1)?, g));
        }
        com.sort_by(|a, b| a.0.comparar(&b.0, p.decrescente));
        grupos = com.into_iter().map(|c| c.1).collect();
    }
    let total = grupos.len();
    grupos.truncate(p.ate.unwrap_or(CABEM));
    let mut linhas = Vec::new();
    for (_, g) in &grupos {
        let l = p.colunas.iter().map(|c| junta(c, g));
        linhas.push(l.collect::<Result<Vec<_>, _>>()?);
    }
    let mut unidades: Vec<String> = Vec::new();
    for c in p.colunas.iter().filter_map(|c| c.campo) {
        let t = format!("{} em {}", c.nome, c.unidade);
        if !c.unidade.is_empty() && !unidades.contains(&t) {
            unidades.push(t);
        }
    }
    let notas = if unidades.is_empty() {
        Vec::new()
    } else {
        vec![unidades.join(", ")]
    };
    Ok(Resposta {
        lista: String::new(),
        colunas: p.colunas.iter().map(Coluna::to_string).collect(),
        linhas,
        total,
        notas,
    })
}

/// As partes de cada lado da relação, e as que ficaram sem o outro lado.
fn cruzar<'l, 'u, 'c>(
    p: &Pergunta,
    (a, b, relacao): (&[&'l Uma<'u, 'c>], &[&'l Uma<'u, 'c>], Relacao),
    nomes: &Nomes,
) -> Result<Resposta, String> {
    let todas: BTreeMap<u32, &'l Uma<'u, 'c>> = a
        .iter()
        .chain(b)
        .filter_map(|u| Some((u.codigo?, *u)))
        .collect();
    let soltas: BTreeMap<u32, Solta> = todas.iter().map(|(&c, u)| (c, Solta::nova(u))).collect();
    let arvores: BTreeMap<u32, Arvore> = soltas
        .iter()
        .map(|(&c, s)| (c, Arvore::nova(&s.malha)))
        .collect();
    let mede = |x: u32, y: u32, alcance: f64| {
        folga(
            (&soltas[&x], &arvores[&x]),
            (&soltas[&y], &arvores[&y]),
            alcance,
        )
    };
    let codigos = |l: &[&Uma]| l.iter().filter_map(|u| u.codigo).collect::<Vec<u32>>();
    let (de_a, de_b) = (codigos(a), codigos(b));
    let mut achados: Vec<(u32, Option<u32>, Option<f64>)> = Vec::new();
    let melhor = |x: u32, l: &[u32]| {
        let l = l.iter().filter(|&&y| y != x);
        let l = l.filter_map(|&y| Some((espelhada(todas[&x], todas[&y])?, y)));
        l.min_by(|p, q| p.0.total_cmp(&q.0)).map(|m| m.1)
    };
    let peca = Campo::ler("peca", Lista::Partes.campos())?;
    for &x in &de_a {
        if relacao == Relacao::Par {
            let y = melhor(x, &de_b).filter(|&y| melhor(y, &de_a) == Some(x));
            // O mesmo par não sai duas vezes, uma de cada lado.
            if !y.is_some_and(|y| achados.contains(&(y, Some(x), None))) {
                achados.push((x, y, None));
            }
            continue;
        }
        for &y in de_b.iter().filter(|&&y| y != x) {
            if y < x && de_a.contains(&y) && de_b.contains(&x) {
                continue;
            }
            let ate = match relacao {
                Relacao::Perto(mm) => mm,
                Relacao::MesmaPeca => {
                    if todas[&x].texto(peca) == todas[&y].texto(peca) {
                        achados.push((x, Some(y), None));
                    }
                    continue;
                }
                _ => ENCOSTA,
            };
            let mm = mede(x, y, ate);
            if mm <= ate {
                achados.push((x, Some(y), Some(mm)));
            }
        }
    }
    let sozinhas = de_a.iter().filter(|&&x| {
        !achados
            .iter()
            .any(|l| l.0 == x && l.1.is_some() || l.1 == Some(x))
    });
    let sozinhas = sozinhas.count();
    let medir: Vec<Box<dyn Fn() -> f64 + '_>> = achados
        .iter()
        .map(|&(x, y, mm)| {
            let mede = &mede;
            let f = move || {
                mm.unwrap_or_else(|| y.map_or(f64::NAN, |y| mede(x, y, f64::from(f32::MAX))))
            };
            Box::new(f) as Box<dyn Fn() -> f64 + '_>
        })
        .collect();
    let l: Vec<DoPar> = achados
        .iter()
        .zip(&medir)
        .map(|(l, medir)| DoPar {
            a: todas[&l.0],
            b: l.1.map(|y| todas[&y]),
            medir,
            folga: OnceCell::new(),
        })
        .collect();
    let l = passam(l.iter().map(|l| l as &dyn Medida), p.onde.as_ref(), nomes)?;
    let mut r = montar(p, &l)?;
    if sozinhas > 0 {
        r.notas
            .push(format!("{sozinhas} de {} sem par", de_a.len()));
    }
    Ok(r)
}

/// O que as listas precisam para ser feitas.
pub struct Fontes<'a> {
    /// A figura com as peças no lugar.
    pub posta: &'a Cena,
    pub guia: &'a Guia,
    pub nomes: &'a Nomes,
    /// Só chamada quando a pergunta é dos problemas: medir a figura demora.
    pub problemas: &'a dyn Fn() -> Result<Vec<Problema>, String>,
    pub versoes: Vec<&'a Versao>,
    pub atual: &'a str,
}

pub fn mostrar(p: &Pergunta, f: &Fontes) -> Result<Resposta, String> {
    let condicoes = match &p.lista {
        Lista::Pares { a, b, .. } => vec![a, b, &p.onde],
        _ => vec![&p.onde],
    };
    let mut medidas = Vec::new();
    condicoes
        .into_iter()
        .flatten()
        .for_each(|c| c.medidas(&mut medidas));
    let (nomes, lidas) = com_medidas(f.nomes, &medidas, f.posta, f.guia)?;
    let onde = p.onde.as_ref();
    let t = Terreno::novo(f.posta);
    let areas = RefCell::default();
    let uma = |nome: String, codigo: Option<u32>, faces| Uma {
        t: &t,
        guia: f.guia,
        nome,
        codigo,
        faces,
        areas: &areas,
        medidas: RefCell::default(),
    };
    let partes = || -> Result<Vec<Uma>, String> {
        let m = mapa(f.guia)?;
        let l = separar(&m.achar(&t), &t.tudo()).into_iter();
        Ok(l.map(|(c, (faces, _))| uma(m.chamar(c), Some(c), faces))
            .collect())
    };
    let (lista, mut r) = match &p.lista {
        Lista::Partes => {
            let l = partes()?;
            let l = passam(l.iter().map(|u| u as &dyn Medida), onde, &nomes)?;
            ("partes", montar(p, &l)?)
        }
        Lista::Pecas => {
            let l: Vec<Uma> = f
                .posta
                .objetos
                .iter()
                .enumerate()
                .filter(|x| !x.1.e_real())
                .map(|(i, o)| {
                    let faces = (0..o.malha.triangulos.len() as u32).collect();
                    uma(o.nome.clone(), None, BTreeMap::from([(i, faces)]))
                })
                .collect();
            let l = passam(l.iter().map(|u| u as &dyn Medida), onde, &nomes)?;
            ("pecas", montar(p, &l)?)
        }
        Lista::Area(a) => {
            let faces = da_area(&f.guia.faces(&Zona::Area(a.clone()), f.posta)?);
            if faces.is_empty() {
                return Err(format!("a área \"{a}\" está vazia"));
            }
            let u = uma(a.clone(), None, faces);
            let l = passam([&u as &dyn Medida].into_iter(), onde, &nomes)?;
            ("area", montar(p, &l)?)
        }
        Lista::Problemas => {
            let l = (f.problemas)()?;
            let l: Vec<DoProblema> = l
                .iter()
                .map(|p| DoProblema {
                    p,
                    t: &t,
                    guia: f.guia,
                    areas: &areas,
                })
                .collect();
            let l = passam(l.iter().map(|u| u as &dyn Medida), onde, &nomes)?;
            ("problemas", montar(p, &l)?)
        }
        Lista::Versoes => {
            let l: Vec<DaVersao> = f
                .versoes
                .iter()
                .map(|v| DaVersao {
                    v,
                    atual: v.versao == f.atual,
                })
                .collect();
            let l = passam(l.iter().map(|u| u as &dyn Medida), onde, &nomes)?;
            ("versoes", montar(p, &l)?)
        }
        Lista::Pares { a, b, relacao } => {
            let l = partes()?;
            let lado = |c: &Option<Condicao>| -> Result<Vec<&Uma>, String> {
                let mut sai = Vec::new();
                for u in &l {
                    if c.as_ref()
                        .map_or(Ok(true), |c| c.vale(u, &|n| nomes.valor(n)))?
                    {
                        sai.push(u);
                    }
                }
                Ok(sai)
            };
            (
                "pares",
                cruzar(p, (&lado(a)?, &lado(b)?, *relacao), &nomes)?,
            )
        }
    };
    r.lista = lista.into();
    r.notas.extend(lidas);
    Ok(r)
}

impl Atendente<'_> {
    /// Os códigos dos problemas que passam na condição, na figura da sessão.
    pub fn problemas_onde(
        &self,
        s: &Sessao,
        c: &Condicao,
        nomes: &Nomes,
    ) -> Result<Vec<String>, String> {
        let posta = s.cena().toda_no_lugar();
        let ditos = crate::linha::da_condicao(c);
        let guia = s.trabalho.guia_com(&ditos, &posta, nomes)?;
        let (guia, _) = guia.map_err(|e| e.motivo)?;
        let mut medidas = Vec::new();
        c.medidas(&mut medidas);
        let (nomes, _) = com_medidas(nomes, &medidas, &posta, &guia)?;
        let (t, areas) = (Terreno::novo(&posta), RefCell::default());
        let mut l = Vec::new();
        for p in &self.agora(s)?.1.itens {
            let u = DoProblema {
                p,
                t: &t,
                guia: &guia,
                areas: &areas,
            };
            if c.vale(&u, &|n| nomes.valor(n))? {
                l.push(p.codigo.clone());
            }
        }
        Ok(l)
    }

    /// A lista de problemas da figura como a sessão está agora.
    pub fn problemas(&self, s: &Sessao) -> Result<Problemas, String> {
        Ok(self.agora(s)?.1)
    }

    /// Responde sobre a figura da sessão, com o que ela já mudou e ainda não gravou.
    pub fn mostrar(&self, s: &Sessao, p: &Pergunta, nomes: &Nomes) -> Result<Resposta, String> {
        let t = &s.trabalho;
        let posta = s.cena().toda_no_lugar();
        let (guia, notas) = t
            .guia_com(&p.areas(), &posta, nomes)?
            .map_err(|e| e.motivo)?;
        let mut r = mostrar(
            p,
            &Fontes {
                posta: &posta,
                guia: &guia,
                nomes,
                problemas: &|| Ok(self.agora(s)?.1.itens),
                versoes: t.versoes().collect(),
                atual: &t.estado.atual,
            },
        )?;
        r.notas.extend(notas);
        Ok(r)
    }
}
