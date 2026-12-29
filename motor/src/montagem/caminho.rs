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

/// Uma peça pronta para andar: a busca dela e os pontos que podem bater, um nada para
/// dentro dela, porque encostar não é bater.
struct Movel<'a> {
    arvore: Arvore<'a>,
    pontos: Vec<Amostra>,
}

impl<'a> Movel<'a> {
    fn nova(m: &'a Malha, c: &Conferir) -> Self {
        let a = Arvore::nova(m);
        // Peça enorme não enche a memória: os pontos ficam mais longe um do outro.
        let area = m.medir().area;
        let passo = c.caminho_passo_mm.max((area / 1.5e6).sqrt());
        let entra = |a: Amostra| Amostra {
            p: a.p - a.n * c.encosta_mm,
            ..a
        };
        let mut pontos: Vec<Amostra> = amostras(&a, passo, |_| true)
            .into_iter()
            .map(entra)
            .collect();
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
        Self { arvore: a, pontos }
    }

    /// De quantos em quantos pontos se olha para descartar um caminho ruim depressa.
    fn salto(&self) -> usize {
        (self.pontos.len() / 20_000).max(1)
    }

    /// O primeiro lugar em que estes pontos, saindo de `de` e andando `passo`, entram na
    /// outra peça. Olha um ponto a cada `salto`.
    fn bate(
        &self,
        de: DVec3,
        passo: DVec3,
        outra: &Arvore,
        salto: usize,
    ) -> Option<(f64, DVec3, f64)> {
        let mm = passo.length();
        let d = passo / mm;
        let l = self.pontos.par_iter().step_by(salto).filter_map(|a| {
            let p = a.p + de;
            // Só a entrada conta: quem já está num vão da outra sai dele sem furar nada.
            let b = outra.raio(p, d, mm).filter(|b| b.normal.dot(d) < -1e-6)?;
            Some((b.distancia, b.ponto, a.area))
        });
        let l: Vec<_> = l.collect();
        let area = l.iter().map(|x| x.2).sum();
        let primeira = l.into_iter().min_by(|a, b| {
            let ponto = |p: DVec3| (p.x, p.y, p.z);
            a.0.total_cmp(&b.0).then_with(|| {
                ponto(a.1)
                    .partial_cmp(&ponto(b.1))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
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

/// As peças de uma figura, prontas uma vez só para todos os caminhos.
struct Patio<'a> {
    nomes: Vec<&'a str>,
    moveis: Vec<Option<Movel<'a>>>,
    eixo: DVec3,
}

impl<'a> Patio<'a> {
    fn novo(
        cena: &'a Cena,
        malhas: &'a [Option<Malha>],
        eixo: DVec3,
        c: &Conferir,
    ) -> Result<Self, String> {
        let eixo = eixo.try_normalize().ok_or("o eixo da montagem é nulo")?;
        let movel = |m: &'a Option<Malha>| m.as_ref().map(|m| Movel::nova(m, c));
        Ok(Self {
            nomes: cena.objetos.iter().map(|o| o.nome.as_str()).collect(),
            moveis: malhas.iter().map(movel).collect(),
            eixo,
        })
    }

    fn movel(&self, i: usize) -> Result<&Movel<'a>, String> {
        let m = self.moveis.get(i).and_then(Option::as_ref);
        m.ok_or_else(|| format!("a peça {i} não está na montagem"))
    }

    /// A primeira batida em cada peça parada ao longo do caminho; `Ok` se não há nenhuma.
    /// Com `rapido`, só parte dos pontos é olhada: serve para descartar, e não para aceitar.
    fn andar(
        &self,
        i: usize,
        paradas: &[usize],
        l: &[DVec3],
        rapido: bool,
    ) -> Result<(), Vec<Batida>> {
        let Ok(minha) = self.movel(i) else {
            return Ok(());
        };
        let salto = |m: &Movel| if rapido { m.salto() } else { 1 };
        let (mut de, mut andou) = (DVec3::ZERO, 0.0);
        for &passo in l {
            let mut batidas = Vec::new();
            for &k in paradas {
                let Ok(dela) = self.movel(k) else { continue };
                let a = minha.bate(de, passo, &dela.arvore, salto(minha));
                // A outra andando ao contrário: assim uma ponta dela também acha a minha face.
                let b = dela.bate(-de, -passo, &minha.arvore, salto(dela));
                let area = a.map_or(0.0, |x| x.2).max(b.map_or(0.0, |x| x.2));
                let b = b.map(|(t, p, area)| (t, p + de + passo.normalize() * t, area));
                let primeira = [a, b].into_iter().flatten();
                let Some((t, p, _)) = primeira.min_by(|a, b| a.0.total_cmp(&b.0)) else {
                    continue;
                };
                batidas.push(Batida {
                    em: self.nomes[k].into(),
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
    }

    fn sair(&self, i: usize, outras: &[usize], caminho: Option<&[DVec3]>) -> Result<Saida, String> {
        if caminho.is_some_and(|l| l.is_empty() || l.iter().any(|p| p.length() < 1e-6)) {
            return Err("o caminho precisa de trechos com algum tamanho".into());
        }
        let paradas: Vec<usize> = outras.iter().copied().filter(|&k| k != i).collect();
        let fim = |caminho: Vec<[f64; 3]>, batidas: Vec<Batida>| Saida {
            peca: self.nomes[i].into(),
            sai: batidas.is_empty(),
            caminho,
            batidas,
        };
        let em_lista = |l: &[DVec3]| l.iter().map(DVec3::to_array).collect::<Vec<_>>();
        if paradas.is_empty() {
            return Ok(fim(vec![], vec![]));
        }
        if let Some(l) = caminho {
            return Ok(match self.andar(i, &paradas, l, false) {
                Ok(()) => fim(em_lista(l), vec![]),
                Err(b) => fim(vec![], b),
            });
        }
        // Até uma peça ficar toda fora da caixa da outra.
        let mut caixa = [DVec3::INFINITY, DVec3::NEG_INFINITY];
        for &k in paradas.iter().chain([&i]) {
            let m = self.movel(k)?.arvore.malha().medir();
            caixa = [caixa[0].min(m.minimo.into()), caixa[1].max(m.maximo.into())];
        }
        let longe = caixa[0].distance(caixa[1]) + 1.0;
        let mut melhor: Option<(f64, Vec<Batida>, DVec3)> = None;
        let retas = tentativas(self.eixo).into_iter().map(|d| d * longe);
        for d in retas {
            let rapida = self.andar(i, &paradas, &[d], true);
            match rapida.and_then(|()| self.andar(i, &paradas, &[d], false)) {
                Ok(()) => return Ok(fim(em_lista(&[d]), vec![])),
                Err(b) => {
                    if melhor.as_ref().is_none_or(|m| b[0].andou_mm > m.0) {
                        melhor = Some((b[0].andou_mm, b, d));
                    }
                }
            }
        }
        // A que mais andou, agora com todos os pontos: é esse o lugar que se mostra.
        let batidas = melhor.map_or(vec![], |(_, b, d)| {
            self.andar(i, &paradas, &[d], false).err().unwrap_or(b)
        });
        Ok(fim(vec![], batidas))
    }
}

/// As malhas das peças que entram na montagem, no lugar delas; as outras ficam de fora.
fn malhas(cena: &Cena, quais: &[usize]) -> Vec<Option<Malha>> {
    let l = 0..cena.objetos.len();
    l.map(|i| quais.contains(&i).then(|| cena.malha_no_lugar(i)))
        .collect()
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
    let m = malhas(cena, &[outras, &[i]].concat());
    Patio::novo(cena, &m, eixo, c)?.sair(i, outras, caminho)
}

/// Desmonta a figura na ordem contrária à da montagem: cada peça precisa sair com as que
/// foram postas antes dela ainda no lugar.
pub fn montar(
    cena: &Cena,
    ordem: &[usize],
    eixo: DVec3,
    c: &Conferir,
) -> Result<Vec<Saida>, String> {
    let m = malhas(cena, ordem);
    let p = Patio::novo(cena, &m, eixo, c)?;
    (1..ordem.len())
        .map(|k| p.sair(ordem[k], &ordem[..k], None))
        .collect()
}

/// A desmontagem inteira: tira uma peça por vez, sempre uma que sai com todas as outras
/// ainda no lugar. Devolve a ordem de montar, e as que ficaram presas umas nas outras.
/// Tirar uma peça só abre espaço: se há um jeito, este o acha.
pub fn desmontar(
    cena: &Cena,
    pecas: &[usize],
    eixo: DVec3,
    c: &Conferir,
) -> Result<(Vec<Saida>, Vec<Saida>), String> {
    let m = malhas(cena, pecas);
    let p = Patio::novo(cena, &m, eixo, c)?;
    let (mut ficam, mut ordem) = (pecas.to_vec(), Vec::new());
    while ficam.len() > 1 {
        let (mut saiu, mut presas) = (None, Vec::new());
        // As últimas da lista costumam ser as que se põem por último.
        for k in (0..ficam.len()).rev() {
            let s = p.sair(ficam[k], &ficam, None)?;
            if s.sai {
                saiu = Some((k, s));
                break;
            }
            presas.push(s);
        }
        let Some((k, s)) = saiu else {
            ordem.reverse();
            return Ok((ordem, presas));
        };
        ficam.remove(k);
        ordem.push(s);
    }
    ordem.reverse();
    Ok((ordem, vec![]))
}
