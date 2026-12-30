//! Fechar vão estreito e tirar o que é fino demais, pelo volume, e abrir uma fresta.

use crate::operacoes::{
    entrada::uma,
    furos::{Bola, zona_das},
    parede,
    registro::operacao,
    solidos::alisar_juncao,
};
use crate::{
    Arvore, Cena, Malha,
    campo::{BLOCOS_MAX, Campo, Faixa},
    contrato::{Dado, Operacao, Uso},
    defeitos::{Cascas, Papel},
    obra::Obra,
    onde::{Onde, Volume},
    recorte::{self, na_caixa},
    solidos::{Conta, combinar},
    superficie::frestas,
    zona::Zona,
};
use glam::DVec3;
use schemars::JsonSchema;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FecharSdf {
    /// Onde agir. Sem elas, vale a área do pedido.
    #[serde(default)]
    #[schemars(length(max = 200))]
    pub zonas: Vec<Bola>,
    /// Vão de até o dobro disto fecha. No modo abrir, parede de até o dobro disto some.
    #[schemars(range(min = 0.02, max = 10.0))]
    pub g_mm: f64,
    /// `fechar` enche o vão, `abrir` tira a parede fina e `fechar_abrir` faz os dois.
    #[serde(default)]
    pub modo: Modo,
    /// Lado do quadradinho da conta. Sem dizer, de um quinto a dois quintos de `g_mm`.
    #[schemars(range(min = 0.01, max = 2.0))]
    pub voxel_mm: Option<f64>,
    /// Aceitar que um furo que atravessa a peça seja tapado.
    #[serde(default)]
    pub tunel: bool,
    /// Até quantos mm da emenda a superfície é alisada depois.
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 5.0))]
    pub alisar_mm: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Modo {
    #[default]
    Fechar,
    Abrir,
    FecharAbrir,
}

/// Quantos túneis a peça tem, e quantos vazios fechados por dentro.
fn tuneis(o: &Obra) -> (i64, usize) {
    let mut o = o.clone();
    o.compactar();
    let m = o.malha();
    let arestas = o.vizinhanca().arestas().len() as i64;
    let cascas = Cascas::nova(&Arvore::nova(&m)).lista;
    let euler = o.p.len() as i64 - arestas + o.t.len() as i64;
    let vazios = cascas.iter().filter(|c| c.papel == Papel::Vazio).count();
    (cascas.len() as i64 - euler / 2, vazios)
}

/// Só as faces pedidas, e a caixa em volta delas.
fn so_estas(o: &Obra, quais: impl Fn(u32) -> bool) -> (Malha, (DVec3, DVec3)) {
    let mut m = o.malha();
    let l = (0..o.t.len() as u32).filter(|&f| !o.mortas[f as usize] && quais(f));
    m.triangulos = l.map(|f| o.t[f as usize]).collect();
    let longe = DVec3::INFINITY;
    let l = m.triangulos.iter().flatten().map(|&v| o.p[v as usize]);
    let caixa = l.fold((longe, -longe), |s, p| (s.0.min(p), s.1.max(p)));
    (m, caixa)
}

/// Até onde a área deixa ir: por fora é positivo, em mm, e por dentro é negativo.
enum Limite<'a> {
    Volume(Volume),
    /// Quem está mais perto da pele da área do que do resto da peça.
    Pele(Arvore<'a>, Arvore<'a>),
}

impl Limite<'_> {
    fn fora(&self, p: DVec3) -> f64 {
        let (dentro, resto) = match self {
            Self::Volume(v) => return v.fora(p),
            Self::Pele(dentro, resto) => (dentro, resto),
        };
        let longe = f64::from(f32::MAX);
        let Some(a) = dentro.mais_perto(p, longe) else {
            return longe;
        };
        let Some(b) = resto.mais_perto(p, longe) else {
            return -longe;
        };
        let vao = a.ponto.distance(b.ponto);
        if vao < 1e-6 {
            // Na frente da beira as duas empatam, e quem decide é o próprio vão.
            return -EMPATE;
        }
        // O dobro da distância até o meio do caminho entre as duas.
        (a.distancia * a.distancia - b.distancia * b.distancia) / vao
    }
}

/// Quanto o empate conta como dentro da área, em mm: um nada, só para ter lado.
const EMPATE: f64 = 0.01;

/// O que fazer com o volume perto do vão.
struct Pedido<'a> {
    g: f64,
    /// Sem dizer, o mais fino que a conta aguenta sem demorar.
    passo: Option<f64>,
    tunel: bool,
    alisar: f64,
    /// A caixa que pega toda a área.
    caixa: (DVec3, DVec3),
    vale: &'a (dyn Fn(DVec3) -> bool + Sync),
    /// A área do pedido: as duas paredes do vão são dela, e nada passa daqui.
    limite: Option<&'a Limite<'a>>,
    /// Achou vão com só uma das paredes na área.
    um_lado: AtomicBool,
}

/// Com mais blocos do que isto, a conta passa de alguns segundos.
const RAPIDO: usize = 20_000;

impl Pedido<'_> {
    fn campo(&self, a: &Arvore) -> Result<Campo, String> {
        let com = |passo: f64, blocos: usize| {
            let folga = DVec3::splat(self.g * 2.0 + passo * 8.0);
            let faixa = Faixa {
                passo,
                alcance: self.g + passo * 4.0,
                caixa: Some((self.caixa.0 - folga, self.caixa.1 + folga)),
                blocos,
            };
            Campo::novo(a, faixa)
        };
        match self.passo {
            Some(p) => com(p, BLOCOS_MAX),
            None => (com(self.g / 5.0, RAPIDO))
                .or_else(|_| com(self.g / 3.5, RAPIDO))
                .or_else(|_| com(self.g / 2.5, RAPIDO * 4))
                .map_err(|_| {
                    format!(
                        "a área é grande demais para g_mm = {}: faça uma parte por vez",
                        self.g
                    )
                }),
        }
    }

    /// Fecha o que é estreito, ou com `abrir` tira o que é fino. `None` se não havia nada.
    fn fazer(&self, o: &Obra, abrir: bool) -> Result<Option<Obra>, String> {
        let m = o.malha();
        let a = Arvore::nova(&m);
        let campo = self.campo(&a)?;
        // Tirar o fino é encher o lado de fora.
        let campo = if abrir { campo.avesso() } else { campo };
        // Canto de dentro também arredonda, mas não é vão: no vão há outra parede em frente.
        let largo = self.g * 2.0;
        let estreito = |p: DVec3| {
            let Some(q) = a.mais_perto(p, largo) else {
                return false;
            };
            let Some(n) = (p - q.ponto).try_normalize() else {
                return false;
            };
            let Some(b) = a.raio(p, n, largo - q.distancia) else {
                return false;
            };
            if b.normal.dot(a.normal(q.face)) >= -0.3 {
                return false;
            }
            let da_area = |p: DVec3| self.limite.is_none_or(|l| l.fora(p) <= 0.0);
            let serve = da_area(q.ponto) && da_area(b.ponto);
            if !serve {
                self.um_lado.store(true, Ordering::Relaxed);
            }
            serve
        };
        let vao = campo.pontos(campo.passo * 0.1, self.g, |p| (self.vale)(p) && estreito(p));
        if vao.is_empty() {
            return Ok(None);
        }
        let mut cheio = campo.enchimento(self.g, &vao);
        if let Some(l) = self.limite {
            // Quem já está mais de um quadradinho para fora não precisa da conta.
            cheio = cheio.com(|p, d| if d < campo.passo { d.max(l.fora(p)) } else { d });
        }
        let solido = Obra::de(&cheio.superficie(0.0));
        if solido.t.is_empty() {
            return Ok(None);
        }
        if !solido.arestas_ruins().is_empty() {
            return Err("o vão continua para fora da área: aumente o raio".into());
        }
        let conta = if abrir { Conta::Subtrair } else { Conta::Unir };
        let f = combinar(o, &solido, conta)?;
        if !f.cortou {
            return Ok(None);
        }
        let mut novo = f.obra;
        if novo.mortas.iter().all(|m| *m) {
            return Err("isso apagaria a peça inteira: diminua g_mm".into());
        }
        let ((t0, v0), (t1, v1)) = (tuneis(o), tuneis(&novo));
        if t1 < t0 && !self.tunel {
            return Err(format!(
                "isso taparia {} furo que atravessa a peça. Se é isso mesmo, diga tunel: true",
                t0 - t1
            ));
        }
        if v1 > v0 {
            return Err(
                "sobraria um vazio fechado por dentro: aumente g_mm para encher tudo".into(),
            );
        }
        if self.alisar > 0.0 {
            let vale = |p: DVec3| self.limite.is_none_or(|l| l.fora(p) <= 0.0);
            alisar_juncao(&mut novo, o, &solido, (self.alisar, 6), &vale);
        }
        Ok(Some(novo))
    }
}

operacao! {
    FecharSdf: "fechar_sdf",
    "enche os vãos estreitos de uma área, ou tira dela o que é fino demais, sem mexer no resto",
    ["fechar vão", "fenda", "buraco estreito", "encher", "vão", "tirar rebarba"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 20.0;

    fn zona(&self) -> Option<Zona> {
        zona_das(&self.zonas, self.g_mm)
    }

    fn folga(&self) -> f64 {
        self.g_mm * 2.0
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        if let Some(passo) = self.voxel_mm.filter(|p| *p > self.g_mm / 2.0) {
            return Err(format!(
                "voxel de {passo} mm é grosso demais para g_mm = {}: use até {}",
                self.g_mm, self.g_mm / 2.0
            ));
        }
        if self.zonas.is_empty() && onde.e_tudo() {
            return Err("diga onde está o vão: zonas, ou uma área".into());
        }
        let (mut mexeu, mut um_lado) = (false, false);
        for (i, area) in onde.pedacos(cena, alvo)? {
            let mut o = Obra::abrir(cena, i);
            let (pele, mut caixa) = so_estas(&o, |f| area.faces[f as usize]);
            if !self.zonas.is_empty() {
                let longe = DVec3::INFINITY;
                caixa = self.zonas.iter().fold((longe, -longe), |s, b| {
                    let (c, r) = (DVec3::from(b.centro), DVec3::splat(b.raio));
                    (s.0.min(c - r), s.1.max(c + r))
                });
            } else if let Some(v) = onde.volume() {
                caixa = v.caixa();
            }
            let (resto, _) = so_estas(&o, |f| !area.faces[f as usize]);
            let limite = match onde.volume() {
                Some(v) => Limite::Volume(v),
                None => Limite::Pele(Arvore::nova(&pele), Arvore::nova(&resto)),
            };
            let vale = |p: DVec3| {
                if self.zonas.is_empty() {
                    limite.fora(p) <= 0.0
                } else {
                    self.zonas.iter().any(|z| z.tem(p))
                }
            };
            let pedido = Pedido {
                g: self.g_mm, passo: self.voxel_mm, tunel: self.tunel, alisar: self.alisar_mm,
                caixa, vale: &vale, limite: self.zonas.is_empty().then_some(&limite),
                um_lado: AtomicBool::new(false),
            };
            let nome = &cena.objetos[i].nome;
            for abrir in [false, true] {
                let faz = match self.modo {
                    Modo::Fechar => !abrir,
                    Modo::Abrir => abrir,
                    Modo::FecharAbrir => true,
                };
                if !faz {
                    continue;
                }
                if let Some(n) = pedido.fazer(&o, abrir).map_err(|e| format!("{nome}: {e}"))? {
                    o = n;
                    mexeu = true;
                }
            }
            um_lado |= pedido.um_lado.into_inner();
            o.fechar(cena, i);
        }
        if !mexeu {
            let (g, um_so) = (self.g_mm * 2.0, "a área só pega um lado: ela precisa pegar os dois");
            return Err(match (self.modo, um_lado) {
                (Modo::Abrir, false) => format!("nada com menos de {g} mm de espessura aqui"),
                (Modo::Abrir, true) => format!("da parede de até {g} mm daqui, {um_so}"),
                (_, false) => format!("nenhum vão de até {g} mm aqui: aumente g_mm"),
                (_, true) => format!("do vão de até {g} mm daqui, {um_so}. Para vão maior, aumente g_mm"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Fresta {
    /// `fechar` enche o vão, `abrir` afasta a superfície da área e `auto` fecha o que está
    /// quase fechado e abre o resto.
    #[serde(default)]
    pub acao: Acao,
    /// Vão mais largo do que isto não é fresta.
    #[serde(default = "oito_decimos")]
    #[schemars(range(min = 0.02, max = 5.0))]
    pub max_mm: f64,
    /// Ao abrir, a largura que o vão deve ter. Sem isto, a do perfil.
    #[serde(default)]
    #[schemars(range(min = 0.05, max = 10.0))]
    pub alvo_mm: Option<f64>,
    /// Passadas de alisamento ao abrir.
    #[serde(default = "uma_vez")]
    #[schemars(range(min = 0, max = 50))]
    pub suavizar: u32,
    /// Ao abrir, a parede que recua precisa continuar com isto. Sem isto, a parede
    /// recomendada do perfil.
    #[serde(default)]
    #[schemars(range(min = 0.1, max = 20.0))]
    pub espessura_fina_mm: Option<f64>,
    /// Em `auto`, vão até isto é fechado.
    #[serde(default = "tres_decimos")]
    #[schemars(range(min = 0.0, max = 5.0))]
    pub quase_fechada_mm: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Acao {
    Fechar,
    Abrir,
    #[default]
    Auto,
}

fn oito_decimos() -> f64 {
    0.8
}

fn uma_vez() -> u32 {
    1
}

fn tres_decimos() -> f64 {
    0.3
}

operacao! {
    Fresta: "fresta",
    "resolve a fresta fina entre duas partes: enche, ou abre até uma largura que imprime",
    ["fresta", "vão fino", "roupa colada", "encostando", "separar", "colar"],
    altera [Dado::Forma, Dado::Triangulos], exige [crate::contrato::Exigencia::ZonaLocal], ate 10.0;

    fn configurar(&mut self, uso: &Uso) -> Result<(), String> {
        self.alvo_mm.get_or_insert(uso.perfil.vao_min_mm);
        self.espessura_fina_mm.get_or_insert(uso.perfil.parede_recomendada_mm);
        Ok(())
    }

    fn folga(&self) -> f64 {
        self.alvo_mm.unwrap_or(0.0).max(self.max_mm)
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let i = uma(alvo)?;
        let area = onde.pedacos(cena, alvo)?.remove(0).1;
        let mut o = Obra::abrir(cena, i);
        let (vaos, normais) = vaos(&o, self.max_mm);
        // Cada vértice da área que tem outra superfície logo em frente.
        let achados: BTreeMap<u32, f64> = (0..).zip(&vaos)
            .filter(|(v, w)| area.vertices[*v as usize] && w.is_finite())
            .map(|(v, w)| (v, *w))
            .collect();
        if achados.is_empty() {
            return Err(format!("nenhuma fresta de até {} mm nesta área", self.max_mm));
        }
        let fecha = |w: f64| match self.acao {
            Acao::Fechar => true,
            Acao::Abrir => false,
            Acao::Auto => w <= self.quase_fechada_mm,
        };
        let (fechar, abrir): (Vec<_>, Vec<_>) = achados.iter().map(|(v, w)| (*v, *w)).partition(|x| fecha(x.1));
        if !abrir.is_empty() {
            self.abrir(&mut o, &abrir, &normais, &area.vertices)?;
        }
        if !fechar.is_empty() {
            let quem: BTreeSet<u32> = fechar.iter().map(|x| x.0).collect();
            let (pele, caixa) = so_estas(&o, |f| o.t[f as usize].iter().any(|v| quem.contains(v)));
            let pele = Arvore::nova(&pele);
            let largo = fechar.iter().map(|x| x.1).fold(0.0, f64::max);
            // O que está mais perto de uma face de fora da área fica aberto: encher ali
            // cobriria quem o pedido não deixa mexer.
            let folga = DVec3::splat(largo * 2.0);
            let perto = na_caixa(&o, (caixa.0 - folga, caixa.1 + folga));
            let (volta, _) = recorte::so_estas(&o, &perto);
            let volta = Arvore::nova(&volta);
            let da_area = |p: DVec3| {
                let f = volta.mais_perto(p, largo).map(|q| perto[q.face as usize]);
                f.is_some_and(|f| o.t[f as usize].iter().all(|&v| area.vertices[v as usize]))
            };
            let g = (largo * 0.6).max(0.03);
            let em_frente = |x: &&(u32, f64)| da_area(o.p[x.0 as usize] + normais[x.0 as usize] * x.1);
            if fechar.iter().filter(em_frente).count() * 2 < fechar.len() {
                return Err("a área pega só um lado da fresta: para fechar, ela precisa pegar os dois".into());
            }
            let vale = |p: DVec3| pele.mais_perto(p, largo).is_some() && da_area(p);
            let pedido = Pedido {
                g, passo: None, tunel: true, alisar: 0.0, caixa, vale: &vale,
                limite: None, um_lado: AtomicBool::new(false),
            };
            match pedido.fazer(&o, false)? {
                Some(n) => o = n,
                None => return Err("a fresta não fechou: tente fechar_sdf com g_mm maior".into()),
            }
        }
        o.fechar(cena, i);
        Ok(())
    }
}

/// A largura do vão na frente de cada vértice, e para onde ele olha.
fn vaos(o: &Obra, max: f64) -> (Vec<f64>, Vec<DVec3>) {
    let m = o.malha();
    let a = Arvore::nova(&m);
    let f = frestas(&a, &Cascas::nova(&a), 0.0, max);
    (
        f.largura.into_iter().map(f64::from).collect(),
        o.normais(&|_| true),
    )
}

impl Fresta {
    /// Recua a superfície da área até o vão ter a largura pedida.
    fn abrir(
        &self,
        o: &mut Obra,
        quem: &[(u32, f64)],
        n: &[DVec3],
        area: &[bool],
    ) -> Result<(), String> {
        let (Some(alvo), Some(fina)) = (self.alvo_mm, self.espessura_fina_mm) else {
            return Err("a fresta ficou sem a configuração".into());
        };
        let recuo: BTreeMap<u32, f64> = (quem.iter())
            .map(|(v, w)| (*v, (alvo - w).max(0.0)))
            .filter(|x| x.1 > 0.0)
            .collect();
        if recuo.is_empty() {
            return Err(format!("o vão já tem {alvo} mm ou mais"));
        }
        let quais: Vec<u32> = recuo.keys().copied().collect();
        let fica = parede::espessuras(o, &quais);
        let fino = (quais.iter().zip(&fica)).filter(|(v, e)| **e - recuo[v] < fina);
        if let Some((v, e)) = fino.min_by(|a, b| a.1.total_cmp(b.1)) {
            let p = o.p[*v as usize];
            return Err(format!(
                "a parede que recuaria tem {e:.2} mm em {:.1}, {:.1}, {:.1}, e precisa ficar com \
                 {fina}. Feche a fresta ou diminua alvo_mm",
                p.x, p.y, p.z
            ));
        }
        // Quem está em volta acompanha um pouco, para não abrir degrau.
        let viz = o.vizinhanca();
        let mut anda = recuo.clone();
        for _ in 0..3 {
            let quem: BTreeSet<u32> = anda.keys().copied().collect();
            let l: Vec<u32> = crate::alisamento::crescer(o, &viz, &quem, 1)
                .into_iter()
                .collect();
            let volta = crate::alisamento::vizinhos(o, &viz, &l);
            let novo = l
                .iter()
                .zip(volta)
                .filter(|x| area[*x.0 as usize])
                .map(|(v, w)| {
                    let soma: f64 = w.iter().map(|w| anda.get(w).copied().unwrap_or(0.0)).sum();
                    let meio = soma / w.len().max(1) as f64;
                    (*v, anda.get(v).map_or(meio / 2.0, |x| x.max(meio)))
                });
            anda = novo.collect();
        }
        let antes = o.p.clone();
        for (v, mm) in &anda {
            o.p[*v as usize] -= n[*v as usize] * *mm;
        }
        let pesos = anda.keys().map(|v| (*v, 0.5)).collect();
        crate::alisamento::passadas(o, &viz, &pesos, self.suavizar, 0.3, true);
        crate::cruzar::recuar(o, &antes);
        Ok(())
    }
}
