//! A montagem em movimento: a peça sai pelo caminho do encaixe, em linha reta ou girando, e a
//! conta diz onde ela bate. O que sai sem bater também entra.

use super::{Amostra, amostras};
use crate::{Arvore, Cena, Malha, Objeto, encaixe::Conferir};
use glam::{DAffine3, DQuat, DVec3};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

/// Onde uma peça bate na outra ao andar.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Batida {
    pub em: String,
    /// Quanto ela já tinha saído do lugar.
    pub andou_mm: f64,
    pub ponto: [f64; 3],
    /// Tamanho do que bate.
    pub area_mm2: f64,
    /// Quanto ela já tinha girado, se o caminho gira.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub girou_graus: Option<f64>,
}

/// A reta em volta da qual uma peça gira.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eixo {
    pub ponto: DVec3,
    pub direcao: DVec3,
}

/// Um pedaço do caminho de uma peça.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trecho {
    Reta(DVec3),
    /// Gira em volta do eixo, pela regra da mão direita, e avança por igual ao longo dele.
    Giro {
        eixo: Eixo,
        graus: f64,
        avanca_mm: f64,
    },
}

/// O lado para o qual a rosca enrola.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mao {
    Direita,
    Esquerda,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Saida {
    pub peca: String,
    /// O caminho testado, trecho por trecho. Vazio quando nenhum serve.
    pub caminho: Vec<[f64; 3]>,
    pub sai: bool,
    pub batidas: Vec<Batida>,
    /// Quanto gira antes de sair reto. Positivo: pela regra da mão direita, no eixo dado.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub giro_graus: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voltas: Option<f64>,
    /// Para que lado a rosca enrola, achado na prova.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mao: Option<Mao>,
}

impl Saida {
    pub fn em_texto(&self) -> String {
        let passo = |p: &[f64; 3]| format!("[{:.1}, {:.1}, {:.1}]", p[0], p[1], p[2]);
        let l: Vec<String> = self.caminho.iter().map(passo).collect();
        if self.sai {
            let gira = match (self.voltas, self.mao, self.giro_graus) {
                (Some(v), Some(m), _) => {
                    let m = if m == Mao::Direita {
                        "direita"
                    } else {
                        "esquerda"
                    };
                    format!("girando {v:.1} volta(s), rosca {m}, e ")
                }
                (_, _, Some(g)) => format!("girando {g:.0}° e "),
                _ => String::new(),
            };
            return format!("{} entra e sai {gira}por {}", self.peca, l.join(" e "));
        }
        let b = self.batidas.first().map_or(String::new(), |b| {
            let [x, y, z] = b.ponto;
            let girou = b.girou_graus.map_or(String::new(), |g| format!(" e {g:.0}° de giro"));
            format!(
                ": a que mais andou parou em {:.1} mm{girou}, batendo em {} em {x:.1},{y:.1},{z:.1}",
                b.andou_mm, b.em
            )
        });
        let como = if self.giro_graus.is_some() {
            "girando"
        } else {
            "em linha reta"
        };
        format!("{} NÃO dá para instalar {como}{b}", self.peca)
    }
}

/// Uma peça pronta para andar: a busca dela e os pontos que podem bater, um nada para
/// dentro dela, porque encostar não é bater.
struct Movel<'a> {
    arvore: Arvore<'a>,
    pontos: Vec<Amostra>,
    caixa: [DVec3; 2],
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
        let t = m.medir();
        Self {
            arvore: a,
            pontos,
            caixa: [t.minimo.into(), t.maximo.into()],
        }
    }

    /// De quantos em quantos pontos se olha para descartar um caminho ruim depressa.
    fn salto(&self) -> usize {
        (self.pontos.len() / 20_000).max(1)
    }

    /// Até que ângulo cada ponto precisa ser seguido num giro em volta de `eixo`, andando
    /// `anda` mm por radiano. Os pontos do mesmo filete percorrem a mesma linha: cada um só vai
    /// até onde o seguinte começou, e dali em diante o seguinte já olhou. O ponto da frente vai
    /// até o fim. `erro` é o quanto duas linhas podem diferir e ainda ser a mesma.
    fn no_giro(&self, eixo: &Eixo, sentido: f64, anda: f64, erro: f64) -> Vec<f64> {
        const VOLTA: f64 = std::f64::consts::TAU;
        let d = eixo.direcao.normalize_or_zero();
        let (u, v) = d.any_orthonormal_pair();
        let casa = |c: f64| (c / erro).round() as i64;
        // A linha de cada ponto e em que altura do caminho ele está, em radianos.
        let mut l: Vec<([i64; 2], f64, usize)> = self
            .pontos
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let p = a.p - eixo.ponto;
                let (x, y, z) = (p.dot(u), p.dot(v), p.dot(d));
                // `u`, `v` e o eixo formam uma base direita ou esquerda: o sentido segue ela.
                let gira = sentido * y.atan2(x) * u.cross(v).dot(d).signum();
                let (linha, onde) = if anda == 0.0 {
                    (z, gira.rem_euclid(VOLTA))
                } else {
                    ((z - anda * gira).rem_euclid(VOLTA * anda.abs()), z / anda)
                };
                ([casa(x.hypot(y)), casa(linha)], onde, i)
            })
            .collect();
        l.par_sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
        let mut ate = vec![f64::INFINITY; self.pontos.len()];
        for mesma in l.chunk_by(|a, b| a.0 == b.0) {
            for par in mesma.windows(2) {
                ate[par[0].2] = (par[1].1 - par[0].1).to_degrees();
            }
            // Sem avançar, a linha é um círculo: o último alcança o primeiro.
            if let (true, [a, .., b]) = (anda == 0.0, mesma) {
                ate[b.2] = (a.1 + VOLTA - b.1).to_degrees();
            }
        }
        ate
    }

    /// O primeiro lugar em que estes pontos, indo de um lugar ao outro, entram na outra peça:
    /// a parte do passo já andada, o ponto e a área. Olha um ponto a cada `salto`.
    fn bate(
        &self,
        de: DAffine3,
        ate: DAffine3,
        outra: &Movel,
        (salto, segue): (usize, Option<(&[f64], f64)>),
    ) -> Option<(f64, DVec3, f64)> {
        let [min, max] = outra.caixa;
        let outra = &outra.arvore;
        let l = self.pontos.par_iter().enumerate().step_by(salto);
        let l = l.filter_map(|(i, a)| {
            if segue.is_some_and(|(ate, girou)| girou > ate[i]) {
                return None;
            }
            let (p, q) = (de.transform_point3(a.p), ate.transform_point3(a.p));
            // Quem não passa pela caixa da outra não a encontra.
            if p.max(q).cmplt(min).any() || p.min(q).cmpgt(max).any() {
                return None;
            }
            let mm = p.distance(q);
            let d = (q - p).try_normalize()?;
            // Só a entrada conta: quem já está num vão da outra sai dele sem furar nada.
            let b = outra.raio(p, d, mm).filter(|b| b.normal.dot(d) < -1e-6)?;
            Some((b.distancia / mm, b.ponto, a.area))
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

/// Um lugar da peça no caminho: onde ela está, quanto andou e quanto girou até ali.
#[derive(Clone, Copy)]
struct Lugar {
    pose: DAffine3,
    andou: f64,
    girou: f64,
}

/// O caminho em passos retos. No giro a peça anda pela corda, e não pelo arco: o passo é curto o
/// bastante para a diferença, a `raio` mm do eixo, não passar de `erro`.
fn lugares(l: &[Trecho], raio: impl Fn(&Eixo) -> f64, erro: f64) -> Vec<Lugar> {
    let mut agora = Lugar {
        pose: DAffine3::IDENTITY,
        andou: 0.0,
        girou: 0.0,
    };
    let mut fim = vec![agora];
    for t in l {
        let base = agora;
        match *t {
            Trecho::Reta(d) => {
                agora.pose = DAffine3::from_translation(d) * base.pose;
                agora.andou += d.length();
                fim.push(agora);
            }
            Trecho::Giro {
                eixo,
                graus,
                avanca_mm,
            } => {
                let r = raio(&eixo).max(erro);
                let cada = 2.0 * (1.0 - erro / r).acos();
                let n = (graus.abs().to_radians() / cada).ceil().max(1.0);
                let d = eixo.direcao.normalize_or_zero();
                for k in 1..=n as u32 {
                    // Sempre do ângulo inteiro: os passos não somam erro.
                    let t = f64::from(k) / n;
                    let gira = DQuat::from_axis_angle(d, graus.to_radians() * t);
                    let volta = eixo.ponto - gira * eixo.ponto + d * avanca_mm * t;
                    agora = Lugar {
                        pose: DAffine3::from_rotation_translation(gira, volta) * base.pose,
                        andou: base.andou + avanca_mm.abs() * t,
                        girou: base.girou + graus.abs() * t,
                    };
                    fim.push(agora);
                }
            }
        }
    }
    fim
}

/// As peças de uma figura, prontas uma vez só para todos os caminhos.
struct Patio<'a> {
    nomes: Vec<&'a str>,
    moveis: Vec<Option<Movel<'a>>>,
    eixo: DVec3,
    /// Quanto o giro pode fugir do arco: o mesmo que separa encostar de bater.
    erro: f64,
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
            erro: c.encosta_mm.max(1e-3),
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
        l: &[Trecho],
        rapido: bool,
    ) -> Result<(), Vec<Batida>> {
        let Ok(minha) = self.movel(i) else {
            return Ok(());
        };
        let salto = |m: &Movel| if rapido { m.salto() } else { 1 };
        let raio = |e: &Eixo| {
            let d = e.direcao.normalize_or_zero();
            let alcanca = |m: &Movel| {
                let p = m
                    .pontos
                    .iter()
                    .map(|a| (a.p - e.ponto).reject_from(d).length());
                p.fold(0.0, f64::max)
            };
            // O que gira mais longe do eixo do que a outra peça vai não tem onde bater nela.
            let l = paradas.iter().filter_map(|&k| self.movel(k).ok());
            l.map(alcanca).fold(0.0, f64::max).min(alcanca(minha))
        };
        // Num giro que começa do lugar, até onde seguir cada ponto; as outras giram ao contrário.
        let giro = match l.first() {
            Some(Trecho::Giro {
                eixo,
                graus,
                avanca_mm,
            }) => {
                let anda = avanca_mm / graus.abs().to_radians();
                let segue =
                    |m: &Movel, s: f64| m.no_giro(eixo, graus.signum() * s, anda * s, self.erro);
                let delas = paradas
                    .iter()
                    .map(|&k| self.movel(k).map_or(vec![], |m| segue(m, -1.0)));
                Some((segue(minha, 1.0), delas.collect::<Vec<_>>(), graus.abs()))
            }
            _ => None,
        };
        let lugares = lugares(l, raio, self.erro);
        for par in lugares.windows(2) {
            let [de, ate] = [par[0], par[1]];
            let mut batidas = Vec::new();
            let girando = giro.as_ref().filter(|g| de.girou < g.2);
            for (n, &k) in paradas.iter().enumerate() {
                let Ok(dela) = self.movel(k) else { continue };
                let segue = girando.map(|g| (&g.0[..], de.girou));
                let a = minha.bate(de.pose, ate.pose, dela, (salto(minha), segue));
                // A outra andando ao contrário: assim uma ponta dela também acha a minha face.
                let volta = [de.pose.inverse(), ate.pose.inverse()];
                let segue = girando.map(|g| (&g.1[n][..], de.girou));
                let b = dela.bate(volta[0], volta[1], minha, (salto(dela), segue));
                let area = a.map_or(0.0, |x| x.2).max(b.map_or(0.0, |x| x.2));
                let b = b.map(|(t, p, area)| {
                    let fim = de
                        .pose
                        .transform_point3(p)
                        .lerp(ate.pose.transform_point3(p), t);
                    (t, fim, area)
                });
                let primeira = [a, b].into_iter().flatten();
                let Some((t, p, _)) = primeira.min_by(|a, b| a.0.total_cmp(&b.0)) else {
                    continue;
                };
                batidas.push(Batida {
                    em: self.nomes[k].into(),
                    andou_mm: de.andou + (ate.andou - de.andou) * t,
                    ponto: p.to_array(),
                    area_mm2: area,
                    girou_graus: (ate.girou > 0.0).then_some(de.girou + (ate.girou - de.girou) * t),
                });
            }
            if !batidas.is_empty() {
                batidas.sort_by(|a, b| a.andou_mm.total_cmp(&b.andou_mm));
                return Err(batidas);
            }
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
            giro_graus: None,
            voltas: None,
            mao: None,
        };
        let em_lista = |l: &[DVec3]| l.iter().map(DVec3::to_array).collect::<Vec<_>>();
        if paradas.is_empty() {
            return Ok(fim(vec![], vec![]));
        }
        if let Some(l) = caminho {
            let retas: Vec<Trecho> = l.iter().copied().map(Trecho::Reta).collect();
            return Ok(match self.andar(i, &paradas, &retas, false) {
                Ok(()) => fim(em_lista(l), vec![]),
                Err(b) => fim(vec![], b),
            });
        }
        let longe = self.longe(i, &paradas)?;
        let mut melhor: Option<(f64, Vec<Batida>, DVec3)> = None;
        let retas = tentativas(self.eixo).into_iter().map(|d| d * longe);
        for d in retas {
            let reta = [Trecho::Reta(d)];
            let rapida = self.andar(i, &paradas, &reta, true);
            match rapida.and_then(|()| self.andar(i, &paradas, &reta, false)) {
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
            let reta = [Trecho::Reta(d)];
            self.andar(i, &paradas, &reta, false).err().unwrap_or(b)
        });
        Ok(fim(vec![], batidas))
    }

    /// Quanto andar até uma peça ficar toda fora da caixa da outra.
    fn longe(&self, i: usize, paradas: &[usize]) -> Result<f64, String> {
        let mut caixa = [DVec3::INFINITY, DVec3::NEG_INFINITY];
        for &k in paradas.iter().chain([&i]) {
            let [a, b] = self.movel(k)?.caixa;
            caixa = [caixa[0].min(a), caixa[1].max(b)];
        }
        Ok(caixa[0].distance(caixa[1]) + 1.0)
    }

    /// Gira a peça e a tira reta, provando os dois sentidos do giro e as duas pontas do eixo.
    fn girando(&self, i: usize, outras: &[usize], g: &Giro) -> Result<Saida, String> {
        let paradas: Vec<usize> = outras.iter().copied().filter(|&k| k != i).collect();
        let longe = self.longe(i, &paradas)?;
        let d = g.eixo.direcao.normalize_or_zero();
        let (graus, avanca) = match g.como {
            Como::Rosca { passo_mm, voltas } => (voltas * 360.0, voltas * passo_mm),
            Como::Baioneta { graus } => (graus.abs(), 0.0),
        };
        let mut melhor: Option<Saida> = None;
        for (sai, gira) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
            // Na rosca direita, girar pela regra da mão direita avança no sentido do eixo.
            let mao = (avanca > 0.0).then_some(if gira > 0.0 {
                Mao::Direita
            } else {
                Mao::Esquerda
            });
            if g.mao.is_some() && mao.is_some() && g.mao != mao {
                continue;
            }
            let graus = if mao.is_some() {
                graus * gira * sai
            } else {
                graus * gira
            };
            let l = [
                Trecho::Giro {
                    eixo: g.eixo,
                    graus,
                    avanca_mm: avanca * sai,
                },
                Trecho::Reta(d * sai * longe),
            ];
            // Com poucos pontos a passada rápida já olha todos, e não se repete.
            let inteira = [&[i], &paradas[..]].concat();
            let inteira = inteira
                .iter()
                .all(|&k| self.movel(k).is_ok_and(|m| m.salto() == 1));
            let rapida = self.andar(i, &paradas, &l, true);
            let r = rapida.and_then(|()| {
                if inteira {
                    Ok(())
                } else {
                    self.andar(i, &paradas, &l, false)
                }
            });
            let sai_por = r.is_ok();
            let s = Saida {
                peca: self.nomes[i].into(),
                sai: sai_por,
                caminho: if sai_por {
                    vec![(d * sai * longe).to_array()]
                } else {
                    vec![]
                },
                batidas: r.err().unwrap_or_default(),
                giro_graus: Some(graus),
                voltas: mao.map(|_| graus.abs() / 360.0),
                mao,
            };
            if sai_por {
                return Ok(s);
            }
            let andou = |s: &Saida| {
                s.batidas
                    .first()
                    .map_or(0.0, |b| b.girou_graus.unwrap_or(0.0) + b.andou_mm)
            };
            if melhor.as_ref().is_none_or(|m| andou(&s) > andou(m)) {
                melhor = Some(s);
            }
        }
        melhor.ok_or_else(|| "nenhum giro para provar".into())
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

/// Como a peça se solta girando.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Como {
    /// Avança um passo por volta. As peças já precisam estar na fase certa.
    Rosca { passo_mm: f64, voltas: f64 },
    /// Gira parada, e sai reto depois.
    Baioneta { graus: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Giro {
    pub eixo: Eixo,
    pub como: Como,
    /// Sem ninguém dizer, prova as duas e conta qual saiu.
    pub mao: Option<Mao>,
}

/// Tira a peça `i` girando em volta do eixo e depois reto, com as `outras` paradas.
pub fn sair_girando(
    cena: &Cena,
    i: usize,
    outras: &[usize],
    g: &Giro,
    c: &Conferir,
) -> Result<Saida, String> {
    let certo = match g.como {
        Como::Rosca { passo_mm, voltas } => passo_mm > 0.0 && voltas > 0.0 && voltas <= 200.0,
        Como::Baioneta { graus } => graus.abs() > 0.0 && graus.abs() <= 360.0,
    };
    if !certo {
        return Err(
            "o giro precisa ter algum tamanho: baioneta até 360°, rosca até 200 voltas".into(),
        );
    }
    let m = malhas(cena, &[outras, &[i]].concat());
    Patio::novo(cena, &m, g.eixo.direcao, c)?.girando(i, outras, g)
}

/// Tira a segunda malha da primeira girando. Sem `centro`, vale o da peça que for redonda.
/// `None` quando nenhuma é: aí alguém precisa dizer onde fica o eixo.
pub fn soltar(
    nomes: [&str; 2],
    malhas: [&Malha; 2],
    direcao: DVec3,
    centro: Option<DVec3>,
    (como, mao): (Como, Option<Mao>),
    c: &Conferir,
) -> Result<Option<Saida>, String> {
    let achado = || centro_de(malhas[1], direcao).or_else(|| centro_de(malhas[0], direcao));
    let Some(ponto) = centro.or_else(achado) else {
        return Ok(None);
    };
    let mut cena = Cena::de(nomes[0], malhas[0].clone());
    cena.objetos.push(Objeto::novo(nomes[1], malhas[1].clone()));
    let g = Giro {
        eixo: Eixo { ponto, direcao },
        como,
        mao,
    };
    sair_girando(&cena, 1, &[0], &g, c).map(Some)
}

/// Quanto o contorno pode fugir do círculo para o centro dele servir de eixo.
const REDONDO_MM: f64 = 0.05;

/// O centro do contorno da peça, vista ao longo do eixo; `None` se ela não é redonda.
pub fn centro_de(m: &Malha, eixo: DVec3) -> Option<DVec3> {
    /// Fatias do contorno, e quantas precisam ter algum canto.
    const FATIAS: usize = 36;
    const MINIMO: usize = 8;
    let d = eixo.try_normalize()?;
    let (u, v) = d.any_orthonormal_pair();
    let l: Vec<[f64; 2]> = m
        .posicoes
        .iter()
        .map(|p| {
            let p = DVec3::from(p.map(f64::from));
            [p.dot(u), p.dot(v)]
        })
        .collect();
    let borda = |k: usize, f: fn(f64, f64) -> f64, de: f64| l.iter().map(|p| p[k]).fold(de, f);
    let meio = |k| {
        f64::midpoint(
            borda(k, f64::min, f64::INFINITY),
            borda(k, f64::max, f64::NEG_INFINITY),
        )
    };
    let mut c = [meio(0), meio(1)];
    let longe = |p: &[f64; 2], c: &[f64; 2]| (p[0] - c[0]).hypot(p[1] - c[1]);
    for _ in 0..8 {
        // O canto mais de fora em cada fatia.
        let mut fora: [Option<[f64; 2]>; FATIAS] = [None; FATIAS];
        for p in &l {
            let volta = (p[1] - c[1]).atan2(p[0] - c[0]) / std::f64::consts::TAU + 0.5;
            let k = ((volta * FATIAS as f64) as usize).min(FATIAS - 1);
            if fora[k].is_none_or(|q| longe(p, &c) > longe(&q, &c)) {
                fora[k] = Some(*p);
            }
        }
        let fora: Vec<[f64; 2]> = fora.into_iter().flatten().collect();
        if fora.len() < MINIMO {
            return None;
        }
        let r = fora.iter().map(|p| longe(p, &c)).sum::<f64>() / fora.len() as f64;
        let pior = fora
            .iter()
            .map(|p| (longe(p, &c) - r).abs())
            .fold(0.0, f64::max);
        if pior <= REDONDO_MM {
            return Some(u * c[0] + v * c[1]);
        }
        // Anda para onde sobra: o centro do círculo mais perto destes cantos.
        let n = fora.len() as f64;
        for k in 0..2 {
            c[k] += 2.0 / n
                * fora
                    .iter()
                    .map(|p| (longe(p, &c) - r) * (p[k] - c[k]) / longe(p, &c).max(1e-9))
                    .sum::<f64>();
        }
    }
    None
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
