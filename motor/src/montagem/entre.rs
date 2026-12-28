//! A folga entre duas peças: a menor e a típica, por lado, onde elas se encostam, o vão no
//! contato, o volume que dividem e o que ficou solto no meio.

use super::{Amostra, amostras, fatia};
use crate::{
    Arvore, Cena, Malha,
    defeitos::Cascas,
    encaixe::{Conferir, Encaixes},
    obra::Obra,
    perfil::Perfil,
    solidos::{Conta, combinar},
};
use glam::DVec3;
use rayon::prelude::*;
use serde::Serialize;

/// Que encaixe se espera entre as duas.
#[derive(Clone, Debug, PartialEq)]
pub struct Espera {
    /// Um dos tipos de `encaixes.json`.
    pub tipo: String,
    /// Por onde uma entra na outra.
    pub eixo: DVec3,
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
    area: f64,
    p: DVec3,
}

/// Mede as faces de uma peça que têm uma da outra pela frente.
fn medir(de: &[Amostra], outra: &Arvore, eixo: DVec3, c: &Conferir) -> Vec<Medida> {
    let uma = |a: &Amostra| {
        let q = outra.mais_perto(a.p, c.alcance_mm)?;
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
        Some(Medida {
            d: q.distancia * if fora < 0.0 { -1.0 } else { 1.0 },
            parede: a.n.dot(eixo).abs() < 0.5,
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

/// Mede o encaixe entre as peças `i` e `j` e diz se ele serve.
pub fn conferir(
    cena: &Cena,
    [i, j]: [usize; 2],
    espera: &Espera,
    encaixes: &Encaixes,
    perfil: &Perfil,
) -> Result<Entre, String> {
    /// Distância entre os pontos medidos, em mm.
    const PASSO: f64 = 0.25;
    if i == j {
        return Err("são precisas duas peças diferentes".into());
    }
    let aceita = encaixes.aceita(&espera.tipo, perfil)?;
    let eixo = espera.eixo.try_normalize().ok_or("o eixo do encaixe é nulo")?;
    let c = &encaixes.conferir;
    let malhas = [cena.malha_no_lugar(i), cena.malha_no_lugar(j)];
    let arvores = [Arvore::nova(&malhas[0]), Arvore::nova(&malhas[1])];
    let perto = |k: usize| {
        let [a, b] = caixa(&malhas[1 - k], c.alcance_mm);
        amostras(&arvores[k], PASSO, |f| {
            let t = arvores[k].cantos(f);
            let (min, max) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
            min.cmple(b).all() && max.cmpge(a).all()
        })
    };
    let mut l = medir(&perto(0), &arvores[1], eixo, c);
    l.extend(medir(&perto(1), &arvores[0], eixo, c));
    // Cada par de faces foi medido dos dois lados.
    l.iter_mut().for_each(|m| m.area /= 2.0);
    let soma = |f: &dyn Fn(&Medida) -> bool| l.iter().filter(|m| f(m)).map(|m| m.area).sum::<f64>();
    let mut paredes: Vec<(f64, f64)> = l.iter().filter(|m| m.parede).map(|m| (m.d, m.area)).collect();
    let mut vaos: Vec<(f64, f64)> = (l.iter())
        .filter(|m| !m.parede && m.d > c.encosta_mm)
        .map(|m| (m.d, m.area))
        .collect();
    let parede_mm2 = soma(&|m| m.parede);
    let ha_parede = parede_mm2 >= 1.0;
    let menor = ha_parede.then(|| fatia(&mut paredes, 0.01));
    let tipica = ha_parede.then(|| fatia(&mut paredes, 0.5));
    let vao = (!vaos.is_empty()).then(|| fatia(&mut vaos, 0.5));
    let onde = l.iter().filter(|m| m.parede == ha_parede);
    let onde = onde.min_by(|a, b| a.d.total_cmp(&b.d)).map(|m| m.p.to_array());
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
        cruza_mm3: cruza(cena, [i, j], &l)?,
        cascas: entre_as_duas(&arvores, &malhas, c.alcance_mm),
        onde,
        motivos: vec![],
    };
    if l.is_empty() {
        r.motivos.push(format!("as duas não têm faces a menos de {} mm", c.alcance_mm));
    }
    let [a, b] = aceita;
    let em = r.onde.map_or(String::new(), |[x, y, z]| format!(", em {x:.1},{y:.1},{z:.1}"));
    if let Some(m) = menor.filter(|m| *m < a) {
        r.motivos.push(format!("apertado: folga menor {m:.2} mm, mínimo {a}{em}"));
    }
    if let Some(m) = tipica.filter(|m| *m > b) {
        r.motivos.push(format!("frouxo: folga típica {m:.2} mm, máximo {b}"));
    }
    if r.cruza_mm3 > c.cruza_max_mm3 {
        r.motivos.push(format!("as peças dividem {:.2} mm³, máximo {}", r.cruza_mm3, c.cruza_max_mm3));
    }
    if r.cascas > 0 {
        r.motivos.push(format!("{} casca(s) solta(s) entre as peças", r.cascas));
    }
    Ok(r)
}

/// O volume que as duas dividem. Quando a malha não deixa fazer a conta, vale a estimativa
/// pelos pontos que estão dentro da outra.
fn cruza(cena: &Cena, [i, j]: [usize; 2], l: &[Medida]) -> Result<f64, String> {
    let dentro: f64 = l.iter().filter(|m| m.d < 0.0).map(|m| -m.d * m.area).sum();
    if dentro == 0.0 && l.iter().all(|m| m.d > 0.0) {
        // Ainda assim uma pode estar inteira dentro da outra.
        let (a, b) = (cena.malha_no_lugar(i), cena.malha_no_lugar(j));
        let ponto = |m: &Malha| m.posicoes.first().map(|p| DVec3::from(p.map(f64::from)));
        let em = |p: Option<DVec3>, m: &Malha| p.is_some_and(|p| Arvore::nova(m).dentro(p));
        if !em(ponto(&a), &b) && !em(ponto(&b), &a) {
            return Ok(0.0);
        }
    }
    let conta = combinar(&Obra::abrir(cena, i), &Obra::abrir(cena, j), Conta::Intersectar);
    Ok(conta.map_or(dentro, |f| f.obra.malha().medir().volume.abs()))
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
