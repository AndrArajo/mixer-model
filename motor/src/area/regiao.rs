//! Área com nome. Guarda a descrição da área, e não os números dos vértices:
//! assim ela continua valendo quando a malha é trocada.

use crate::{
    Arvore, Cena, Malha,
    area::{
        amostras::Amostras,
        cor::oklab,
        onde::Pedaco,
        pele::Pele,
        selecao::{Grupo, Modo},
        terreno::{Area, Terreno},
    },
    defeitos::Cascas,
    grade::Grade,
    ponto_no_triangulo,
    superficie::percentil,
    textura::{abrir_todas, cores_dos_vertices},
};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io::ErrorKind, path::Path};

/// Duas superfícies com menos do que isto de diferença até o ponto, em mm, empatam:
/// o ponto não diz qual delas é.
pub(crate) const JUNTAS: f64 = 0.15;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Forma {
    Esfera {
        centro: [f64; 3],
        raio: f64,
    },
    Caixa {
        min: [f64; 3],
        max: [f64; 3],
    },
    /// Tudo que tem essa cor, na figura inteira ou só dentro de uma esfera.
    Cor {
        /// sRGB, de 0 a 255.
        cor: [u8; 3],
        /// Diferença aceita: 0,02 mal se vê, 0,1 já é outra cor.
        tolerancia: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        limite: Option<([f64; 3], f64)>,
    },
    /// O pedaço solto que passa por este ponto.
    Casca {
        centro: [f64; 3],
    },
    /// Tudo que está perto de algum destes pontos.
    Pontos {
        pontos: Vec<[f64; 3]>,
        tolerancia: f64,
    },
    /// Um pedaço qualquer da superfície, como o que um pedido descreve.
    Superficie {
        amostras: Amostras,
    },
    /// Vértices, arestas ou faces escolhidos um a um, com o peso de cada.
    Grupo {
        modo: Modo,
        grupo: Grupo,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Regiao {
    #[serde(flatten)]
    pub forma: Forma,
    /// Só nesta peça. Sem isso, vale para todas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peca: Option<String>,
    /// Medida de quando a área foi criada, para notar se ela mudou de lugar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub criada_com: Option<Tamanho>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tamanho {
    pub vertices: usize,
    pub area_mm2: f64,
    pub centro: [f64; 3],
    pub minimo: [f64; 3],
    pub maximo: [f64; 3],
}

/// Os vértices de uma região, por peça.
#[derive(Clone, Debug, PartialEq)]
pub struct Selecao {
    pub vertices: Vec<Vec<bool>>,
    pub tamanho: Tamanho,
    /// Diferença grande para quando a região foi criada.
    pub aviso: Option<String>,
}

impl Regiao {
    pub fn nova(forma: Forma) -> Self {
        Self {
            forma,
            peca: None,
            criada_com: None,
        }
    }

    /// Acha a região na cena, com as peças já no lugar. Área vazia é erro.
    pub fn achar(&self, cena: &Cena) -> Result<Selecao, String> {
        self.forma.verificar()?;
        if let Some(p) = &self.peca
            && !cena.objetos.iter().any(|o| o.nome == *p)
        {
            return Err(format!("a peça {p} não existe nesta figura"));
        }
        let vale = |i: usize| {
            self.peca
                .as_ref()
                .is_none_or(|p| cena.objetos[i].nome == *p)
        };
        let vertices = self.forma.marcar(cena, &vale)?;
        let tamanho = medir(cena, &vertices).ok_or("a área não pegou nenhum vértice")?;
        // O grupo é achado ponto a ponto: se a malha mudou ali, ele já não é achado.
        let confere = !matches!(self.forma, Forma::Grupo { .. });
        let antes = self.criada_com.filter(|_| confere);
        let aviso = antes.and_then(|c| mudou(&c, &tamanho));
        Ok(Selecao {
            vertices,
            tamanho,
            aviso,
        })
    }
}

pub(crate) fn mudou(antes: &Tamanho, agora: &Tamanho) -> Option<String> {
    let lado = (DVec3::from(antes.maximo) - DVec3::from(antes.minimo)).length();
    let andou = DVec3::from(antes.centro).distance(DVec3::from(agora.centro));
    let razao = agora.area_mm2 / antes.area_mm2.max(1e-9);
    if (0.8..=1.25).contains(&razao) && andou <= (lado * 0.1).max(0.5) {
        return None;
    }
    Some(format!(
        "a área tinha {:.1} mm² e agora tem {:.1} mm², e o centro andou {andou:.1} mm: confira",
        antes.area_mm2, agora.area_mm2
    ))
}

fn ponto(m: &Malha, v: usize) -> DVec3 {
    DVec3::from(m.posicoes[v].map(f64::from))
}

pub(crate) fn medir(cena: &Cena, vertices: &[Vec<bool>]) -> Option<Tamanho> {
    let (mut n, mut area, mut soma) = (0, 0.0, DVec3::ZERO);
    let (mut min, mut max) = (DVec3::INFINITY, DVec3::NEG_INFINITY);
    for (o, marcados) in cena.objetos.iter().zip(vertices) {
        for (v, _) in marcados.iter().enumerate().filter(|x| *x.1) {
            let p = ponto(&o.malha, v);
            n += 1;
            soma += p;
            min = min.min(p);
            max = max.max(p);
        }
        for t in &o.malha.triangulos {
            if t.iter().all(|&v| marcados.get(v as usize) == Some(&true)) {
                let [a, b, c] = t.map(|v| ponto(&o.malha, v as usize));
                area += (b - a).cross(c - a).length() / 2.0;
            }
        }
    }
    (n > 0).then(|| Tamanho {
        vertices: n,
        area_mm2: area,
        centro: (soma / n as f64).to_array(),
        minimo: min.to_array(),
        maximo: max.to_array(),
    })
}

/// Os vértices das faces marcadas, por peça.
fn vertices_de(cena: &Cena, faces: &Area) -> Vec<Vec<bool>> {
    let l = cena.malhas().zip(faces);
    l.map(|(m, faces)| {
        let mut v = vec![false; m.posicoes.len()];
        for (t, _) in m.triangulos.iter().zip(faces).filter(|x| *x.1) {
            t.iter().for_each(|&i| v[i as usize] = true);
        }
        v
    })
    .collect()
}

impl Forma {
    /// Guarda uma área já achada, de um jeito que não depende dos vértices.
    pub fn da_area(t: &Terreno, area: &Area) -> Self {
        let rotulos = area
            .iter()
            .map(|a| a.iter().map(|&a| u32::from(a)).collect());
        Self::Superficie {
            amostras: Amostras::tirar(t.cena, &t.peles, &rotulos.collect()),
        }
    }

    /// O que a área guarda além de quais vértices são dela.
    pub(crate) fn escolhidos(&self, malha: &Malha) -> Pedaco {
        match self {
            Self::Grupo { modo, grupo } => grupo.pedaco(*modo, malha),
            _ => Pedaco::default(),
        }
    }

    fn verificar(&self) -> Result<(), String> {
        let certo = match self {
            Self::Esfera { raio, .. } => *raio > 0.0,
            Self::Caixa { min, max } => (0..3).all(|i| min[i] < max[i]),
            Self::Cor {
                tolerancia, limite, ..
            } => *tolerancia > 0.0 && limite.is_none_or(|l| l.1 > 0.0),
            Self::Casca { .. } => true,
            Self::Pontos { pontos, tolerancia } => !pontos.is_empty() && *tolerancia > 0.0,
            Self::Superficie { amostras } => amostras.quantas() > 0,
            Self::Grupo { grupo, .. } => !grupo.pontos.is_empty(),
        };
        certo
            .then_some(())
            .ok_or_else(|| "a área está vazia ou com medida que não é maior que zero".into())
    }

    fn marcar(&self, cena: &Cena, vale: &dyn Fn(usize) -> bool) -> Result<Vec<Vec<bool>>, String> {
        let por_posicao = |f: &dyn Fn(DVec3) -> bool| -> Vec<Vec<bool>> {
            let marca = |(i, o): (usize, &crate::Objeto)| {
                (0..o.malha.posicoes.len())
                    .map(|v| vale(i) && f(ponto(&o.malha, v)))
                    .collect()
            };
            cena.objetos.iter().enumerate().map(marca).collect()
        };
        Ok(match self {
            Self::Esfera { centro, raio } => {
                let c = DVec3::from(*centro);
                por_posicao(&|p| p.distance(c) <= *raio)
            }
            Self::Caixa { min, max } => {
                let (a, b) = (DVec3::from(*min), DVec3::from(*max));
                por_posicao(&|p| p.cmpge(a).all() && p.cmple(b).all())
            }
            Self::Pontos { pontos, tolerancia } => {
                let pontos: Vec<DVec3> = pontos.iter().copied().map(DVec3::from).collect();
                let folga = tolerancia.max(1.5 * espacamento(&pontos));
                let g = Grade::nova(&pontos, folga);
                por_posicao(&|p| g.perto(p, folga).next().is_some())
            }
            Self::Casca { centro } => {
                let c = DVec3::from(*centro);
                let mut perto: Vec<_> = (0..cena.objetos.len())
                    .filter(|&i| vale(i))
                    .filter_map(|i| {
                        let a = Arvore::nova(&cena.objetos[i].malha);
                        let p = a.mais_perto(c, f64::from(f32::MAX))?;
                        let cascas = Cascas::nova(&a);
                        let alvo = cascas.da_face[p.face as usize];
                        let r = DVec3::splat(p.distancia + JUNTAS);
                        let junto = a.na_caixa(c - r, c + r).into_iter().any(|f| {
                            let d = ponto_no_triangulo(c, a.cantos(f)).distance(c);
                            cascas.da_face[f as usize] != alvo && d <= p.distancia + JUNTAS
                        });
                        Some((p.distancia, i, alvo, cascas.dos_vertices(a.malha()), junto))
                    })
                    .collect();
                perto.sort_by(|a, b| a.0.total_cmp(&b.0));
                let outra = perto.get(1).map_or(f64::INFINITY, |p| p.0);
                let primeira = perto.into_iter().next();
                let (d, peca, alvo, casca, junto) =
                    primeira.ok_or("a figura não tem superfície")?;
                if junto || outra <= d + JUNTAS {
                    return Err(
                        "duas cascas se encostam neste ponto: escolha outro, longe da emenda"
                            .into(),
                    );
                }
                let mut v = por_posicao(&|_| false);
                v[peca] = casca.iter().map(|&c| c == alvo).collect();
                v
            }
            Self::Superficie { amostras } => {
                let peles: Vec<Pele> = cena.malhas().map(Pele::nova).collect();
                let mut faces = amostras.dentro(cena, &peles);
                let outras = faces.iter_mut().enumerate().filter(|x| !vale(x.0));
                outras.for_each(|x| x.1.fill(false));
                vertices_de(cena, &faces)
            }
            Self::Grupo { grupo, .. } => {
                let quais = (0..cena.objetos.len()).filter(|&i| vale(i));
                let mut v = por_posicao(&|_| false);
                let mut erro = None;
                let mut achou = false;
                for i in quais {
                    match grupo.vertices(&cena.objetos[i].malha) {
                        Ok(l) => (v[i], achou) = (l, true),
                        Err(e) => erro = Some(e),
                    }
                }
                if let (false, Some(e)) = (achou, erro) {
                    return Err(e);
                }
                v
            }
            Self::Cor {
                cor,
                tolerancia,
                limite,
            } => {
                let alvo = oklab(cor.map(|c| f32::from(c) / 255.0));
                let texturas = abrir_todas(cena)?;
                let perto = |p: DVec3| limite.is_none_or(|(c, r)| p.distance(DVec3::from(c)) <= r);
                (0..cena.objetos.len())
                    .map(|i| {
                        let m = &cena.objetos[i].malha;
                        if !vale(i) {
                            return vec![false; m.posicoes.len()];
                        }
                        cores_dos_vertices(cena, i, &texturas)
                            .into_iter()
                            .enumerate()
                            .map(|(v, c)| {
                                perto(ponto(m, v)) && oklab(c).distance(alvo) <= *tolerancia
                            })
                            .collect()
                    })
                    .collect()
            }
        })
    }
}

/// Distância comum entre um ponto e o vizinho mais próximo, numa amostra.
fn espacamento(p: &[DVec3]) -> f64 {
    let mut d: Vec<f64> = (0..p.len())
        .step_by(p.len().div_ceil(500))
        .filter_map(|i| {
            (0..p.len())
                .filter(|&j| j != i)
                .map(|j| p[i].distance(p[j]))
                .min_by(f64::total_cmp)
        })
        .collect();
    percentil(&mut d, 50.0).unwrap_or(0.0)
}

/// Cor da superfície no ponto mais perto do pedido, em sRGB.
pub fn cor_em(cena: &Cena, p: DVec3) -> Result<[u8; 3], String> {
    let texturas = abrir_todas(cena)?;
    let perto = (0..cena.objetos.len())
        .filter_map(|i| {
            let m = &cena.objetos[i].malha;
            let v = (0..m.posicoes.len()).min_by(|&a, &b| {
                let d = |v: usize| ponto(m, v).distance_squared(p);
                d(a).total_cmp(&d(b))
            })?;
            Some((ponto(m, v).distance_squared(p), i, v))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .ok_or("a figura não tem vértices")?;
    let c = cores_dos_vertices(cena, perto.1, &texturas)[perto.2];
    Ok(c.map(|c| (c * 255.0).round() as u8))
}

/// Pontos da borda da seleção e a direção que sai dela, para medir o degrau.
pub fn borda(m: &Malha, marcados: &[bool]) -> Vec<(DVec3, DVec3)> {
    // A borda corta ao meio cada triângulo que tem um vértice só de um dos lados. A
    // direção é a que cruza esse corte, e não a da aresta, que pode correr ao longo.
    let cruza: Vec<(DVec3, DVec3)> = m
        .triangulos
        .iter()
        .filter_map(|t| {
            let dentro = t.map(|v| marcados[v as usize]);
            let so = (0..3)
                .find(|&k| dentro[k] != dentro[(k + 1) % 3] && dentro[k] != dentro[(k + 2) % 3])?;
            let [a, b, c] = [so, (so + 1) % 3, (so + 2) % 3].map(|k| ponto(m, t[k] as usize));
            let lado = c - b;
            let sai = (b - a).reject_from_normalized(lado.try_normalize()?);
            let sai = sai.try_normalize()? * lado.length();
            Some((
                (a + (b + c) / 2.0) / 2.0,
                if dentro[so] { sai } else { -sai },
            ))
        })
        .collect();
    let meios: Vec<DVec3> = cruza.iter().map(|c| c.0).collect();
    let g = Grade::nova(&meios, 1.0);
    // Um triângulo sozinho aponta torto; a média em volta segue a borda.
    cruza
        .iter()
        .map(|c| {
            let soma: DVec3 = g.perto(c.0, 1.0).map(|i| cruza[i as usize].1).sum();
            (c.0, soma.normalize_or_zero())
        })
        .collect()
}

/// Regiões de um trabalho, por nome.
pub type Regioes = BTreeMap<String, Regiao>;

pub fn ler_regioes(arquivo: &Path) -> Result<Regioes, String> {
    match fs::read(arquivo) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("{}: {e}", arquivo.display())),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Regioes::new()),
        Err(e) => Err(format!("{}: {e}", arquivo.display())),
    }
}

pub fn gravar_regioes(arquivo: &Path, r: &Regioes) -> Result<(), String> {
    let texto = serde_json::to_string_pretty(r).map_err(|e| e.to_string())?;
    let temp = arquivo.with_extension("json.parcial");
    fs::write(&temp, texto)
        .and_then(|()| fs::rename(&temp, arquivo))
        .map_err(|e| format!("{}: {e}", arquivo.display()))
}
