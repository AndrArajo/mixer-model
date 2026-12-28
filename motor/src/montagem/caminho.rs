//! A montagem em movimento: a peça sai pelo caminho do encaixe, em linha reta, e a conta
//! diz onde ela bate. O que sai sem bater também entra.

use super::{Amostra, amostras};
use crate::{Arvore, Cena, Malha, encaixe::Conferir};
use glam::DVec3;
use rayon::prelude::*;
use serde::Serialize;

/// Onde uma peça bate na outra ao andar.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Batida {
    pub em: String,
    /// Quanto ela já tinha saído do lugar.
    pub andou_mm: f64,
    pub ponto: [f64; 3],
    /// Tamanho do que bate.
    pub area_mm2: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Saida {
    pub peca: String,
    /// O caminho testado, trecho por trecho. Vazio quando nenhum serve.
    pub caminho: Vec<[f64; 3]>,
    pub sai: bool,
    pub batidas: Vec<Batida>,
}

impl Saida {
    pub fn em_texto(&self) -> String {
        let passo = |p: &[f64; 3]| format!("[{:.1}, {:.1}, {:.1}]", p[0], p[1], p[2]);
        let l: Vec<String> = self.caminho.iter().map(passo).collect();
        if self.sai {
            return format!("{} entra e sai por {}", self.peca, l.join(" e "));
        }
        let b = self.batidas.first().map_or(String::new(), |b| {
            let [x, y, z] = b.ponto;
            format!(
                ": a que mais andou parou em {:.1} mm, batendo em {} em {x:.1},{y:.1},{z:.1}",
                b.andou_mm, b.em
            )
        });
        format!("{} NÃO dá para instalar em linha reta{b}", self.peca)
    }
}

/// Os pontos de uma peça que podem bater, um nada para dentro dela: encostar não é bater.
struct Movel {
    pontos: Vec<Amostra>,
}

impl Movel {
    fn nova(m: &Malha, c: &Conferir) -> Self {
        let a = Arvore::nova(m);
        // Peça enorme não enche a memória: os pontos ficam mais longe um do outro.
        let area = m.medir().area;
        let passo = c.caminho_passo_mm.max((area / 1.5e6).sqrt());
        let entra = |a: Amostra| Amostra {
            p: a.p - a.n * c.encosta_mm,
            ..a
        };
        let mut pontos: Vec<Amostra> = amostras(&a, passo, |_| true).into_iter().map(entra).collect();
        // Os cantos também: é por eles que uma ponta bate.
        let mut normal = vec![DVec3::ZERO; m.posicoes.len()];
        for (f, t) in m.triangulos.iter().enumerate() {
            let n = a.normal(f as u32);
            t.iter().for_each(|&v| normal[v as usize] += n);
        }
        pontos.extend(m.posicoes.iter().zip(normal).filter_map(|(p, n)| {
            let n = n.try_normalize()?;
            let p = DVec3::from(p.map(f64::from));
            Some(entra(Amostra { p, n, area: 0.0 }))
        }));
        Self { pontos }
    }

    /// O primeiro lugar em que estes pontos, saindo de `de` e andando `passo`, entram na
    /// outra peça.
    fn bate(&self, de: DVec3, passo: DVec3, outra: &Arvore) -> Option<(f64, DVec3, f64)> {
        let mm = passo.length();
        let d = passo / mm;
        let l = self.pontos.par_iter().filter_map(|a| {
            let p = a.p + de;
            // Só a entrada conta: quem já está num vão da outra sai dele sem furar nada.
            let b = outra.raio(p, d, mm).filter(|b| b.normal.dot(d) < -1e-6)?;
            Some((b.distancia, b.ponto, a.area))
        });
        let l: Vec<_> = l.collect();
        let area = l.iter().map(|x| x.2).sum();
        let primeira = l.into_iter().min_by(|a, b| {
            let ponto = |p: DVec3| (p.x, p.y, p.z);
            a.0.total_cmp(&b.0)
                .then_with(|| ponto(a.1).partial_cmp(&ponto(b.1)).unwrap_or(std::cmp::Ordering::Equal))
        })?;
        Some((primeira.0, primeira.1, area))
    }
}

/// Os caminhos retos que se tentam quando ninguém diz por onde a peça entra: os seis lados
/// e as diagonais entre eles, começando pelo eixo dado.
fn tentativas(eixo: DVec3) -> Vec<DVec3> {
    let mut l = vec![eixo, -eixo];
    for soma in 1..=3 {
        for x in -1..=1_i32 {
            for y in -1..=1_i32 {
                for z in -1..=1_i32 {
                    if x.abs() + y.abs() + z.abs() == soma {
                        l.push(DVec3::new(x.into(), y.into(), z.into()).normalize());
                    }
                }
            }
        }
    }
    let mut unicas: Vec<DVec3> = Vec::new();
    for d in l {
        if unicas.iter().all(|u| u.dot(d) < 1.0 - 1e-9) {
            unicas.push(d);
        }
    }
    unicas
}

/// Tira a peça `i` do lugar pelo `caminho`, com as `outras` paradas. Sem caminho, procura
/// uma reta que sirva, começando por `eixo`.
pub fn sair(
    cena: &Cena,
    i: usize,
    outras: &[usize],
    eixo: DVec3,
    caminho: Option<&[DVec3]>,
    c: &Conferir,
) -> Result<Saida, String> {
    let eixo = eixo.try_normalize().ok_or("o eixo da montagem é nulo")?;
    if caminho.is_some_and(|l| l.is_empty() || l.iter().any(|p| p.length() < 1e-6)) {
        return Err("o caminho precisa de trechos com algum tamanho".into());
    }
    let minha = cena.malha_no_lugar(i);
    let paradas: Vec<(usize, Malha)> = (outras.iter())
        .filter(|&&k| k != i)
        .map(|&k| (k, cena.malha_no_lugar(k)))
        .collect();
    let nome = cena.objetos[i].nome.clone();
    if paradas.is_empty() {
        return Ok(Saida { peca: nome, caminho: vec![], sai: true, batidas: vec![] });
    }
    let arvore = Arvore::nova(&minha);
    let movel = Movel::nova(&minha, c);
    let paradas: Vec<(usize, Arvore, Movel)> = (paradas.iter())
        .map(|(k, m)| (*k, Arvore::nova(m), Movel::nova(m, c)))
        .collect();
    // Até uma peça ficar toda fora da caixa da outra.
    let tamanho = |m: &Malha| {
        let m = m.medir();
        [DVec3::from(m.minimo), DVec3::from(m.maximo)]
    };
    let todas = paradas.iter().map(|p| tamanho(p.1.malha()));
    let todas = todas.reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])]);
    let [a, b] = todas.unwrap_or_default();
    let [p, q] = tamanho(&minha);
    let longe = (a.min(p)).distance(b.max(q)) + 1.0;
    // A maior batida de cada peça ao longo de um caminho; `Ok` se não há nenhuma.
    let andar = |l: &[DVec3]| -> Result<(), Vec<Batida>> {
        let (mut de, mut andou) = (DVec3::ZERO, 0.0);
        for &passo in l {
            let mut batidas = Vec::new();
            for (k, dela, pontos) in &paradas {
                let a = movel.bate(de, passo, dela);
                // A outra andando ao contrário: assim uma ponta dela também acha a minha face.
                let b = pontos.bate(-de, -passo, &arvore);
                let area = a.map_or(0.0, |x| x.2).max(b.map_or(0.0, |x| x.2));
                let b = b.map(|(t, p, area)| (t, p + de + passo.normalize() * t, area));
                let Some((t, p, _)) = [a, b].into_iter().flatten().min_by(|a, b| a.0.total_cmp(&b.0))
                else {
                    continue;
                };
                batidas.push(Batida {
                    em: cena.objetos[*k].nome.clone(),
                    andou_mm: andou + t,
                    ponto: p.to_array(),
                    area_mm2: area,
                });
            }
            if !batidas.is_empty() {
                batidas.sort_by(|a, b| a.andou_mm.total_cmp(&b.andou_mm));
                return Err(batidas);
            }
            de += passo;
            andou += passo.length();
        }
        Ok(())
    };
    let lista: Vec<Vec<DVec3>> = match caminho {
        Some(l) => vec![l.to_vec()],
        None => tentativas(eixo).into_iter().map(|d| vec![d * longe]).collect(),
    };
    let mut melhor: Vec<Batida> = Vec::new();
    for l in lista {
        match andar(&l) {
            Ok(()) => {
                return Ok(Saida {
                    peca: nome,
                    caminho: l.iter().map(DVec3::to_array).collect(),
                    sai: true,
                    batidas: vec![],
                });
            }
            Err(b) => {
                if melhor.first().is_none_or(|m| b[0].andou_mm > m.andou_mm) {
                    melhor = b;
                }
            }
        }
    }
    Ok(Saida {
        peca: nome,
        caminho: vec![],
        sai: false,
        batidas: melhor,
    })
}

/// Desmonta a figura na ordem contrária à da montagem: cada peça precisa sair com as que
/// foram postas antes dela ainda no lugar.
pub fn montar(
    cena: &Cena,
    ordem: &[usize],
    eixo: DVec3,
    c: &Conferir,
) -> Result<Vec<Saida>, String> {
    (1..ordem.len())
        .map(|k| sair(cena, ordem[k], &ordem[..k], eixo, None, c))
        .collect()
}
