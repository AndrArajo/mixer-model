//! A folga entre duas peças: a menor e a típica, por lado, onde elas se encostam, o vão no
//! contato, o volume que dividem e o que ficou solto no meio.

use super::{Amostra, amostras, fatia};
use crate::{
    Arvore, Cena, Malha,
    defeitos::Cascas,
    encaixe::{Conferir, Encaixes, Mede},
    perfil::Perfil,
};
use glam::DVec3;
use rayon::prelude::*;
use serde::Serialize;

/// Que encaixe se espera entre as duas.
#[derive(Clone, Debug, PartialEq)]
pub struct Espera {
    /// Um dos tipos de `encaixes.json`.
    pub tipo: String,
    /// Por onde uma entra na outra. `None`, ninguém disse: vale Z, e o tipo que mede todas as
    /// faces não deixa nenhuma de fora.
    pub eixo: Option<DVec3>,
}

/// O que há entre duas peças, em mm. Folga é sempre por lado.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Entre {
    pub pecas: [String; 2],
    pub tipo: String,
    pub aceita_mm: [f64; 2],
    /// Nas paredes ao longo do encaixe. `None` se não há parede assim.
    pub folga_menor_mm: Option<f64>,
    pub folga_tipica_mm: Option<f64>,
    /// Quanto dessas paredes está uma de frente para a outra.
    pub parede_mm2: f64,
    /// Faces de topo que se tocam.
    pub contato_mm2: f64,
    /// Vão típico entre as faces de topo que não se tocam.
    pub vao_mm: Option<f64>,
    pub vao_mm2: f64,
    pub cruza_mm3: f64,
    /// Cascas soltas entre as duas.
    pub cascas: usize,
    /// Onde a folga é a menor.
    pub onde: Option<[f64; 3]>,
    /// Por que o encaixe é recusado. Vazio: serve.
    pub motivos: Vec<String>,
}

impl Entre {
    /// O par que não foi medido, e por quê.
    pub fn sem_medida(pecas: [String; 2], tipo: &str, aceita_mm: [f64; 2], motivo: &str) -> Self {
        Self {
            pecas,
            tipo: tipo.into(),
            aceita_mm,
            folga_menor_mm: None,
            folga_tipica_mm: None,
            parede_mm2: 0.0,
            contato_mm2: 0.0,
            vao_mm: None,
            vao_mm2: 0.0,
            cruza_mm3: 0.0,
            cascas: 0,
            onde: None,
            motivos: vec![motivo.into()],
        }
    }

    /// As duas não têm face nenhuma uma de frente para a outra.
    pub fn longe(&self) -> bool {
        self.onde.is_none()
    }

    /// Estão perto, mas não há encaixe: nem parede de frente, nem contato, só um vão maior do
    /// que a folga aceita.
    pub fn so_perto(&self) -> bool {
        let vao = self.vao_mm.is_some_and(|v| v > self.aceita_mm[1]);
        self.folga_tipica_mm.is_none() && self.contato_mm2 <= 0.0 && vao
    }

    /// Uma linha para quem lê.
    pub fn em_texto(&self) -> String {
        let mut l = vec![];
        if let (Some(a), Some(b)) = (self.folga_menor_mm, self.folga_tipica_mm) {
            l.push(format!("folga menor {a:.2}, típica {b:.2} mm"));
        }
        l.push(format!("contato {:.0} mm²", self.contato_mm2));
        if let Some(v) = self.vao_mm {
            l.push(format!("vão {v:.2} mm em {:.0} mm²", self.vao_mm2));
        }
        l.push(format!("cruza {:.2} mm³", self.cruza_mm3));
        let [a, b] = &self.pecas;
        let fim = if self.motivos.is_empty() {
            format!("serve ({})", self.tipo)
        } else {
            format!("RECUSADO: {}", self.motivos.join("; "))
        };
        format!("{a} × {b}: {} — {fim}", l.join(" · "))
    }
}

/// A distância de um ponto até a outra peça: negativa quando ele está dentro dela.
struct Medida {
    d: f64,
    /// Se a face é parede do encaixe, e não topo.
    parede: bool,
    /// Se está de frente para uma parede. De frente para um topo, a distância é a da ponta.
    de_parede: bool,
    area: f64,
    p: DVec3,
}

/// Que faces são parede do encaixe.
#[derive(Clone, Copy)]
enum Paredes {
    Todas,
    /// As que correm ao longo do eixo.
    AoLongo(DVec3),
    /// Todas, fora as perpendiculares ao eixo: a ponta e o ombro de uma rosca não são a
    /// folga dela.
    MenosTopos(DVec3),
}

impl Paredes {
    fn tem(self, n: DVec3) -> bool {
        /// O cosseno de 5°: o flanco da rosca mais deitada ainda fica longe disto.
        const TOPO: f64 = 0.996;
        match self {
            Self::Todas => true,
            Self::AoLongo(e) => n.dot(e).abs() < 0.5,
            Self::MenosTopos(e) => n.dot(e).abs() <= TOPO,
        }
    }
}

/// Mede as faces de uma peça que têm uma da outra pela frente, a menos de `alcance`.
fn medir(
    de: &[Amostra],
    outra: &Arvore,
    paredes: Paredes,
    alcance: f64,
    c: &Conferir,
) -> Vec<Medida> {
    let uma = |a: &Amostra| {
        let q = outra.mais_perto(a.p, alcance)?;
        let n = outra.normal(q.face);
        // De frente uma para a outra. De costas, é a parede do outro lado do material.
        if a.n.dot(n) > -0.5 {
            return None;
        }
        let fora = (a.p - q.ponto).dot(n);
        // Vista pelo canto, a distância não é a folga: a face está ao lado, e não na frente.
        if q.distancia > c.encosta_mm && fora.abs() < q.distancia * 0.7 {
            return None;
        }
        // Junto de uma quina, a normal de uma face só não diz se o ponto está dentro.
        if fora < 0.0 && q.distancia > c.encosta_mm && !outra.dentro(a.p) {
            return None;
        }
        Some(Medida {
            d: q.distancia * if fora < 0.0 { -1.0 } else { 1.0 },
            parede: paredes.tem(a.n),
            de_parede: !matches!(paredes, Paredes::MenosTopos(_)) || paredes.tem(n),
            area: a.area,
            p: a.p,
        })
    };
    de.par_iter().filter_map(uma).collect()
}

fn caixa(m: &Malha, folga: f64) -> [DVec3; 2] {
    let m = m.medir();
    [
        DVec3::from(m.minimo) - DVec3::splat(folga),
        DVec3::from(m.maximo) + DVec3::splat(folga),
    ]
}

/// Se as caixas das duas peças ficam a menos de `folga` mm uma da outra.
pub fn vizinhas(a: &Malha, b: &Malha, folga: f64) -> bool {
    let ([a0, a1], [b0, b1]) = (caixa(a, folga), caixa(b, 0.0));
    a0.cmple(b1).all() && b0.cmple(a1).all()
}

/// Onde duas peças se encostam.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Contato {
    pub pecas: [String; 2],
    pub area_mm2: f64,
    pub centro_mm: [f64; 3],
    /// Da primeira para a segunda, na média do contato.
    pub direcao: [f64; 3],
}

/// O contato entre as peças `i` e `j`, se há algum: faces de frente uma para a outra a menos
/// de `encosta_mm`.
pub fn contato(cena: &Cena, pecas: [usize; 2], c: &Conferir) -> Option<Contato> {
    let l = toques(cena, pecas, c);
    let area: f64 = l.iter().map(|a| a.area).sum();
    let centro: DVec3 = l.iter().map(|a| a.p * a.area).sum();
    let direcao: DVec3 = l.iter().map(|a| a.n * a.area).sum();
    (area > 0.0).then(|| Contato {
        pecas: pecas.map(|i| cena.objetos[i].nome.clone()),
        area_mm2: area,
        centro_mm: (centro / area).to_array(),
        direcao: direcao.normalize_or_zero().to_array(),
    })
}

/// Os pontos em que as duas se encostam, com a normal da primeira para a segunda. Cada lado
/// conta pela metade.
fn toques(cena: &Cena, [i, j]: [usize; 2], c: &Conferir) -> Vec<Amostra> {
    let malhas = [cena.malha_no_lugar(i), cena.malha_no_lugar(j)];
    if !vizinhas(&malhas[0], &malhas[1], c.encosta_mm) {
        return vec![];
    }
    let arvores = [Arvore::nova(&malhas[0]), Arvore::nova(&malhas[1])];
    let mut todos = Vec::new();
    for k in 0..2 {
        let [a, b] = caixa(&malhas[1 - k], c.encosta_mm);
        let l = no_meio(&arvores[k], a, b);
        let toca = |a: &&Amostra| {
            let q = arvores[1 - k].mais_perto(a.p, c.encosta_mm);
            q.is_some_and(|q| arvores[1 - k].normal(q.face).dot(a.n) < -0.5)
        };
        let sinal = if k == 0 { 1.0 } else { -1.0 };
        let l: Vec<&Amostra> = l.par_iter().filter(toca).collect();
        todos.extend(l.into_iter().map(|a| Amostra {
            p: a.p,
            n: a.n * sinal,
            area: a.area / 2.0,
        }));
    }
    todos
}

/// A face plana em que as duas se encostam, se há uma: os pontos dela, cada um com a área que
/// ele representa, e para onde ela olha, da primeira para a segunda.
pub fn face_plana(
    cena: &Cena,
    pecas: [usize; 2],
    c: &Conferir,
) -> Option<(Vec<(DVec3, f64)>, DVec3)> {
    /// Fora do plano mais do que isto, em mm, é outra face.
    const FORA: f64 = 0.05;
    let l = toques(cena, pecas, c);
    let n = l
        .iter()
        .map(|a| a.n * a.area)
        .sum::<DVec3>()
        .try_normalize()?;
    let mut alturas: Vec<(f64, f64)> = l.iter().map(|a| (a.p.dot(n), a.area)).collect();
    let total: f64 = alturas.iter().map(|a| a.1).sum();
    let meio = fatia(&mut alturas, 0.5);
    let l = l
        .iter()
        .filter(|a| a.n.dot(n) > 0.95 && (a.p.dot(n) - meio).abs() < FORA);
    let l: Vec<(DVec3, f64)> = l.map(|a| (a.p, a.area)).collect();
    // Se quase nada está no plano do meio, o contato é curvo ou são vários.
    (l.iter().map(|a| a.1).sum::<f64>() > total * 0.7).then_some((l, n))
}

/// Distância entre os pontos medidos, em mm.
const PASSO: f64 = 0.25;

/// Os pontos das faces que passam pela caixa.
fn no_meio(arvore: &Arvore, a: DVec3, b: DVec3) -> Vec<Amostra> {
    amostras(arvore, PASSO, |f| {
        let t = arvore.cantos(f);
        let (min, max) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
        min.cmple(b).all() && max.cmpge(a).all()
    })
}

/// Mede o encaixe entre as peças `i` e `j` e diz se ele serve.
pub fn conferir(
    cena: &Cena,
    [i, j]: [usize; 2],
    espera: &Espera,
    encaixes: &Encaixes,
    perfil: &Perfil,
) -> Result<Entre, String> {
    if i == j {
        return Err("são precisas duas peças diferentes".into());
    }
    let aceita = encaixes.aceita(&espera.tipo, perfil)?;
    let eixo = espera
        .eixo
        .unwrap_or(DVec3::Z)
        .try_normalize()
        .ok_or("o eixo do encaixe é nulo")?;
    let c = &encaixes.conferir;
    let alcance = encaixes.alcance(&espera.tipo, perfil)?;
    let mede = encaixes.tipo(&espera.tipo)?.mede;
    let quais = match (mede, espera.eixo) {
        (Mede::Faces, None) => Paredes::Todas,
        (Mede::Faces, Some(_)) => Paredes::MenosTopos(eixo),
        _ => Paredes::AoLongo(eixo),
    };
    let malhas = [cena.malha_no_lugar(i), cena.malha_no_lugar(j)];
    let arvores = [Arvore::nova(&malhas[0]), Arvore::nova(&malhas[1])];
    let perto = |k: usize| {
        let [a, b] = caixa(&malhas[1 - k], alcance);
        no_meio(&arvores[k], a, b)
    };
    let mut l = medir(&perto(0), &arvores[1], quais, alcance, c);
    l.extend(medir(&perto(1), &arvores[0], quais, alcance, c));
    for m in &mut l {
        // Cada par de faces foi medido dos dois lados.
        m.area /= 2.0;
    }
    let soma = |f: &dyn Fn(&Medida) -> bool| l.iter().filter(|m| f(m)).fold(0.0, |s, m| s + m.area);
    let folgas = |vale: &dyn Fn(&&Medida) -> bool| -> Vec<(f64, f64)> {
        let l = l.iter().filter(|m| m.parede).filter(vale);
        l.map(|m| (m.d, m.area)).collect()
    };
    let mut paredes = folgas(&|_| true);
    let mut de_frente = folgas(&|m| m.de_parede);
    let mut vaos: Vec<(f64, f64)> = (l.iter())
        .filter(|m| !m.parede && m.d > c.encosta_mm)
        .map(|m| (m.d, m.area))
        .collect();
    let parede_mm2 = soma(&|m| m.parede);
    let ha_parede = parede_mm2 >= 1.0;
    let menor = ha_parede.then(|| fatia(&mut paredes, 0.01));
    let tipica = (ha_parede && !de_frente.is_empty()).then(|| fatia(&mut de_frente, 0.5));
    let vao = (!vaos.is_empty()).then(|| fatia(&mut vaos, 0.5));
    let onde = l.iter().filter(|m| m.parede == ha_parede);
    let onde = onde
        .min_by(|a, b| a.d.total_cmp(&b.d))
        .map(|m| m.p.to_array());
    let (cruza_mm3, cegas) = cruza(&arvores);
    let mut r = Entre {
        pecas: [i, j].map(|i| cena.objetos[i].nome.clone()),
        tipo: espera.tipo.clone(),
        aceita_mm: aceita,
        folga_menor_mm: menor,
        folga_tipica_mm: tipica,
        parede_mm2,
        contato_mm2: soma(&|m| !m.parede && m.d.abs() <= c.encosta_mm),
        vao_mm: vao,
        vao_mm2: soma(&|m| !m.parede && m.d > c.encosta_mm),
        cruza_mm3,
        cascas: entre_as_duas(&arvores, &malhas, c.em_volta()),
        onde,
        motivos: vec![],
    };
    let so_volume = mede == Mede::Volume;
    if l.is_empty() && !so_volume {
        r.motivos
            .push(format!("as duas não têm faces a menos de {alcance:.2} mm"));
    }
    let [a, b] = aceita;
    let em = r.onde.map_or(String::new(), |[x, y, z]| {
        format!(", em {x:.1},{y:.1},{z:.1}")
    });
    if let Some(m) = menor.filter(|m| *m < a && !so_volume) {
        r.motivos
            .push(format!("apertado: folga menor {m:.2} mm, mínimo {a}{em}"));
    }
    if let Some(m) = tipica.filter(|m| *m > b && !so_volume) {
        r.motivos
            .push(format!("frouxo: folga típica {m:.2} mm, máximo {b}"));
    }
    if let Some(v) = r.vao_mm.filter(|_| r.so_perto() && !so_volume) {
        r.motivos.push(format!(
            "não se encostam: vão de {v:.2} mm, e a folga vai até {b}"
        ));
    }
    for (nome, cega) in r.pecas.iter().zip(cegas) {
        if cega > CEGAS_MAX {
            r.motivos.push(format!(
                "{nome} está aberta ou do avesso: não dá para medir o volume que as duas dividem"
            ));
        }
    }
    // O encaixe que aceita aperto divide volume mesmo: o do aperto maior em toda a parede. Mais
    // do que isso é outra coisa, como o pino que passa do fundo do furo.
    let no_aperto = a < 0.0 && !so_volume && menor.is_some_and(|m| m >= a);
    let do_aperto = if no_aperto { -a * r.parede_mm2 } else { 0.0 };
    let maximo = c.cruza_max_mm3 + do_aperto;
    if r.cruza_mm3 > maximo {
        r.motivos.push(format!(
            "as peças dividem {:.2} mm³, máximo {}",
            r.cruza_mm3,
            (maximo * 100.0).round() / 100.0
        ));
    }
    if r.cascas > 0 && !so_volume {
        r.motivos
            .push(format!("{} casca(s) solta(s) entre as peças", r.cascas));
    }
    Ok(r)
}

/// Um furinho que a coluna atravessa não estraga a conta; uma peça sem tampa, sim.
const CEGAS_MAX: f64 = 0.01;

/// O volume que as duas dividem: a soma de colunas finas em pé, cada uma com o trecho em que
/// está dentro das duas. Serve para malha de qualquer tamanho, e que se cruze consigo mesma.
/// Junto, em que parte das colunas não deu para saber onde é dentro de cada peça.
pub(super) fn cruza(arvores: &[Arvore; 2]) -> (f64, [f64; 2]) {
    /// A coluna mais fina, e quantas no máximo.
    const LADO: f64 = 0.05;
    const COLUNAS: f64 = 5e5;
    let [[a0, a1], [b0, b1]] = [0, 1].map(|k| caixa(arvores[k].malha(), 0.0));
    let (min, max) = (a0.max(b0), a1.min(b1));
    let t = max - min;
    if t.min_element() <= 0.0 {
        return (0.0, [0.0; 2]);
    }
    let lado = LADO.max((t.x * t.y / COLUNAS).sqrt());
    let n = [t.x, t.y].map(|c| (c / lado).ceil().max(1.0));
    let (dx, dy) = (t.x / n[0], t.y / n[1]);
    let z = a0.z.min(b0.z) - 1.0;
    let coluna = |i: u32| {
        // Fora do meio exato: assim a coluna não passa bem em cima de uma aresta.
        let (x, y) = (f64::from(i % n[0] as u32), f64::from(i / n[0] as u32));
        let p = DVec3::new(min.x + (x + 0.5071) * dx, min.y + (y + 0.4937) * dy, z);
        let mut l: Vec<(f64, usize, i32)> = Vec::new();
        let (mut fora, mut cega) = (false, [false; 2]);
        for (k, a) in arvores.iter().enumerate() {
            let de = l.len();
            l.extend(a.cruzadas(p, DVec3::Z).map(|c| (c.1, k, -c.2)));
            fora |= l.len() == de;
            // Passou por um furo da malha: não dá para saber onde é dentro.
            cega[k] = l[de..].iter().map(|c| c.2).sum::<i32>() != 0;
        }
        l.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        let (mut voltas, mut antes, mut soma) = ([0_i32; 2], 0.0, 0.0);
        for (d, k, lado) in l {
            // Sair antes de entrar é estar do avesso. Faces no mesmo lugar não contam.
            if d - antes > 1e-4 {
                (0..2).for_each(|k| cega[k] |= voltas[k] < 0);
            }
            if voltas[0] > 0 && voltas[1] > 0 {
                soma += d - antes;
            }
            voltas[k] += lado;
            antes = d;
        }
        let serve = !fora && cega == [false; 2];
        (if serve { soma } else { 0.0 }, cega)
    };
    let l: Vec<(f64, [bool; 2])> = (0..(n[0] * n[1]) as u32)
        .into_par_iter()
        .map(coluna)
        .collect();
    let cegas = [0, 1].map(|k| l.iter().filter(|c| c.1[k]).count() as f64 / l.len() as f64);
    (l.iter().map(|c| c.0).sum::<f64>() * dx * dy, cegas)
}

/// Cascas soltas de uma peça, fora a maior, que ficam a menos de `alcance` da outra.
fn entre_as_duas(arvores: &[Arvore; 2], malhas: &[Malha; 2], alcance: f64) -> usize {
    (0..2)
        .map(|k| {
            let c = Cascas::nova(&arvores[k]);
            let [a, b] = caixa(&malhas[1 - k], alcance);
            let mut perto = vec![false; c.lista.len()];
            for (t, &de) in malhas[k].triangulos.iter().zip(&c.da_face) {
                let lista = &c.lista[de as usize];
                let toca = DVec3::from(lista.minimo).cmple(b).all()
                    && DVec3::from(lista.maximo).cmpge(a).all();
                if de == 0 || perto[de as usize] || !toca || lista.volume < 0.0 {
                    continue;
                }
                let p = DVec3::from(malhas[k].posicoes[t[0] as usize].map(f64::from));
                // Do tamanho de uma lasca, e não uma parte avulsa da figura.
                let lados = DVec3::from(lista.maximo) - DVec3::from(lista.minimo);
                perto[de as usize] = lados.max_element() < alcance * 2.0
                    && arvores[1 - k].mais_perto(p, alcance).is_some();
            }
            perto.into_iter().filter(|p| *p).count()
        })
        .sum()
}
