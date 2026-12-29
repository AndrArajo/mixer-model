//! Selecionar à mão: vértices, arestas ou faces, por gesto na imagem ou por critério. O passo
//! escrito está em `passo.rs`, e o grupo guardado, em `grupo.rs`.

pub use super::{
    grupo::Grupo,
    passo::{Fora, PASSOS, PorPalavras},
};

use crate::{
    Arvore, Camera, Cena, Vizinhanca,
    area::{onde::Pedaco, regiao::Forma},
    defeitos::Grupos,
    grade::Grade,
    obra::par,
    regiao::Regiao,
    tela::{Janela, Tela},
};
use glam::DVec3;
use rayon::prelude::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// O que se escolhe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Modo {
    Vertice,
    Aresta,
    Face,
}

impl Modo {
    pub fn ler(t: &str) -> Result<Self, String> {
        match t {
            "vertice" | "vértice" => Ok(Self::Vertice),
            "aresta" => Ok(Self::Aresta),
            "face" => Ok(Self::Face),
            _ => Err(format!(
                "não conheço o modo {t}: use vertice, aresta ou face"
            )),
        }
    }

    pub(super) fn cantos(self) -> usize {
        match self {
            Self::Vertice => 1,
            Self::Aresta => 2,
            Self::Face => 3,
        }
    }
}

/// O que está escolhido, por peça, na ordem dos vértices, das arestas ou das faces.
pub type Escolha = Vec<Vec<bool>>;

/// O gesto na imagem, em pontos da câmera.
#[derive(Clone, Debug, PartialEq)]
pub enum Gesto {
    Clique([f64; 2]),
    /// Dois cantos, em qualquer ordem.
    Caixa([[f64; 2]; 2]),
    /// O meio e o raio.
    Circulo([f64; 2], f64),
    Laco(Vec<[f64; 2]>),
}

impl Gesto {
    /// O mesmo gesto, dado em pontos da imagem, nos pontos da câmera da vista em que ele
    /// está.
    pub(super) fn na_janela<'t>(&self, t: &'t Tela) -> Result<(&'t Janela, Self), String> {
        let mut janela: Option<&Janela> = None;
        let mut leva = |[x, y]: [f64; 2]| -> Result<[f64; 2], String> {
            let fora = format!("{x},{y} não está em nenhuma vista da imagem");
            let (j, x, y) = t.janela_em(x, y).ok_or(fora)?;
            if janela.replace(j).is_some_and(|a| a != j) {
                return Err("o gesto precisa ficar dentro de uma vista só".into());
            }
            Ok([x, y])
        };
        let mut g = match self {
            Self::Clique(p) => Self::Clique(leva(*p)?),
            Self::Caixa([a, b]) => Self::Caixa([leva(*a)?, leva(*b)?]),
            Self::Circulo(c, r) => Self::Circulo(leva(*c)?, *r),
            Self::Laco(l) => Self::Laco(l.iter().map(|p| leva(*p)).collect::<Result<_, String>>()?),
        };
        let j = janela.ok_or("o laço está vazio")?;
        if j.corte.is_some() {
            return Err("esta imagem tem um corte: use uma da figura inteira".into());
        }
        if let Self::Circulo(_, r) = &mut g {
            *r /= j.escala;
        }
        Ok((j, g))
    }

    fn pega(&self, [x, y]: [f64; 2]) -> bool {
        match self {
            Self::Clique(_) => false,
            Self::Caixa([a, b]) => {
                let entre = |v: f64, a: f64, b: f64| a.min(b) <= v && v <= a.max(b);
                entre(x, a[0], b[0]) && entre(y, a[1], b[1])
            }
            Self::Circulo(c, r) => (x - c[0]).hypot(y - c[1]) <= *r,
            Self::Laco(l) => {
                let cruza = |(a, b): (&[f64; 2], &[f64; 2])| {
                    (a[1] > y) != (b[1] > y)
                        && x < a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1])
                };
                let volta = l.iter().zip(l.iter().cycle().skip(1));
                volta.filter(|p| cruza(*p)).count() % 2 == 1
            }
        }
    }
}

/// Em que dois elementos se parecem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parecido {
    /// Olham para o mesmo lado; a tolerância é em graus.
    Normal,
    /// Mesmo comprimento ou mesma área; a tolerância é a parte que pode faltar ou sobrar.
    Tamanho,
    /// Mesma quantidade de vizinhos.
    Vizinhos,
    Material,
}

/// Onde a malha está ruim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Defeito {
    Ramificada,
    Virada,
    SemArea,
}

/// A figura preparada para se escolher nela.
pub struct Mesa<'a> {
    pub cena: &'a Cena,
    pub modo: Modo,
    viz: Vec<Vizinhanca>,
}

impl<'a> Mesa<'a> {
    /// `cena` com as peças no lugar.
    pub fn nova(cena: &'a Cena, modo: Modo) -> Self {
        Self {
            cena,
            modo,
            viz: cena.malhas().map(Vizinhanca::nova).collect(),
        }
    }

    fn quantos(&self, i: usize) -> usize {
        match self.modo {
            Modo::Vertice => self.cena.objetos[i].malha.posicoes.len(),
            Modo::Aresta => self.viz[i].arestas().len(),
            Modo::Face => self.cena.objetos[i].malha.triangulos.len(),
        }
    }

    /// Os vértices de um elemento.
    fn cantos(&self, i: usize, e: usize) -> Vec<u32> {
        match self.modo {
            Modo::Vertice => vec![e as u32],
            Modo::Aresta => self.viz[i].arestas()[e].vertices.to_vec(),
            Modo::Face => self.cena.objetos[i].malha.triangulos[e].to_vec(),
        }
    }

    fn ponto(&self, i: usize, v: u32) -> DVec3 {
        DVec3::from(self.cena.objetos[i].malha.posicoes[v as usize].map(f64::from))
    }

    fn meio(&self, i: usize, e: usize) -> DVec3 {
        let l = self.cantos(i, e);
        l.iter().map(|&v| self.ponto(i, v)).sum::<DVec3>() / l.len() as f64
    }

    /// O meio de cada um dos escolhidos.
    pub fn meios(&self, e: &Escolha) -> Vec<DVec3> {
        let l = e.iter().enumerate();
        l.flat_map(|(i, l)| (0..l.len()).filter(|&k| l[k]).map(move |k| self.meio(i, k)))
            .collect()
    }

    /// Escolhe quem passa em `serve(peça, elemento)`.
    pub(super) fn quem(&self, serve: impl Fn(usize, usize) -> bool + Sync) -> Escolha {
        let l = (0..self.cena.objetos.len()).map(|i| {
            let l = (0..self.quantos(i)).into_par_iter();
            l.map(|e| serve(i, e)).collect()
        });
        l.collect()
    }

    pub fn nada(&self) -> Escolha {
        self.quem(|_, _| false)
    }

    pub fn tudo(&self) -> Escolha {
        self.quem(|_, _| true)
    }

    pub fn quantas(&self, e: &Escolha) -> usize {
        e.iter().flatten().filter(|x| **x).count()
    }

    /// Quem tem todos os vértices marcados.
    pub fn dos_vertices(&self, v: &[Vec<bool>]) -> Escolha {
        self.quem(|i, e| self.cantos(i, e).iter().all(|&c| v[i][c as usize]))
    }

    /// Os vértices de quem está escolhido.
    pub fn vertices(&self, e: &Escolha) -> Vec<Vec<bool>> {
        let l = e.iter().enumerate().map(|(i, e)| {
            let mut v = vec![false; self.cena.objetos[i].malha.posicoes.len()];
            for (k, _) in e.iter().enumerate().filter(|x| *x.1) {
                self.cantos(i, k).iter().for_each(|&c| v[c as usize] = true);
            }
            v
        });
        l.collect()
    }

    /// Quem encosta em algum vértice marcado.
    fn encosta(&self, v: &[Vec<bool>]) -> Escolha {
        self.quem(|i, e| self.cantos(i, e).iter().any(|&c| v[i][c as usize]))
    }

    /// O gesto feito numa vista. Sem `atravessar`, só pega o que se vê dali.
    ///
    /// `pecas` são as desenhadas; vazio, todas.
    pub fn na_tela(
        &self,
        camera: &Camera,
        pecas: &[String],
        gesto: &Gesto,
        atravessar: bool,
    ) -> Result<Escolha, String> {
        let aparece = |i: usize| {
            let o = &self.cena.objetos[i];
            o.visivel && (pecas.is_empty() || pecas.contains(&o.nome))
        };
        let quais = (0..self.cena.objetos.len()).filter(|&i| aparece(i));
        let arvores: Vec<(usize, Arvore)> = quais
            .map(|i| (i, Arvore::nova(&self.cena.objetos[i].malha)))
            .collect();
        let na_tela = |p: DVec3| camera.projetar(p).map(|q| [q.x, q.y]);
        if let Gesto::Clique([x, y]) = *gesto {
            let (de, d) = camera.raio(x, y);
            let l = arvores.iter();
            let l = l.filter_map(|(i, a)| Some((*i, a.raio(de, d, f64::from(f32::MAX))?)));
            let (i, b) = l
                .min_by(|a, b| a.1.distancia.total_cmp(&b.1.distancia))
                .ok_or(format!("o clique em {x},{y} caiu fora da figura"))?;
            let quais: Vec<usize> = match self.modo {
                Modo::Face => vec![b.face as usize],
                Modo::Aresta => self.viz[i]
                    .arestas_da_face(b.face)
                    .iter()
                    .map(|&a| a as usize)
                    .collect(),
                Modo::Vertice => {
                    let t = self.cena.objetos[i].malha.triangulos[b.face as usize];
                    t.iter().map(|&v| v as usize).collect()
                }
            };
            let longe = |&e: &usize| {
                let l: Vec<DVec3> = self
                    .cantos(i, e)
                    .iter()
                    .map(|&v| self.ponto(i, v))
                    .collect();
                let perto = match l[..] {
                    [a, b2] => crate::operacoes::na_reta(b.ponto, a, b2),
                    _ => l[0],
                };
                perto.distance(b.ponto)
            };
            let e = quais
                .into_iter()
                .min_by(|a, b| longe(a).total_cmp(&longe(b)));
            let mut saida = self.nada();
            saida[i][e.unwrap_or(0)] = true;
            return Ok(saida);
        }
        if let Gesto::Laco(l) = gesto
            && l.len() < 3
        {
            return Err("o laço precisa de três pontos ou mais".into());
        }
        let se_ve = |p: DVec3| {
            let Some([x, y]) = na_tela(p) else {
                return false;
            };
            let (de, d) = camera.raio(x, y);
            let ate = (p - de).dot(d);
            // Um pouco antes do ponto: a própria face dele não o esconde.
            let folga = 0.01 + ate.abs() * 1e-6;
            !arvores
                .iter()
                .any(|(_, a)| a.raio(de, d, ate - folga).is_some())
        };
        // A face vale pelo meio dela; o vértice e a aresta, por inteiro.
        let saida = self.quem(|i, e| {
            if !aparece(i) {
                return false;
            }
            let cantos = match self.modo {
                Modo::Face => vec![self.meio(i, e)],
                _ => self
                    .cantos(i, e)
                    .iter()
                    .map(|&v| self.ponto(i, v))
                    .collect(),
            };
            cantos
                .iter()
                .all(|&p| na_tela(p).is_some_and(|q| gesto.pega(q)))
                && (atravessar || se_ve(self.meio(i, e)))
        });
        Ok(saida)
    }

    /// O elemento mais perto de um ponto da cena.
    pub fn no_ponto(&self, p: DVec3) -> Result<Escolha, String> {
        let l =
            (0..self.cena.objetos.len()).flat_map(|i| (0..self.quantos(i)).map(move |e| (i, e)));
        let perto = l
            .map(|(i, e)| (self.meio(i, e).distance_squared(p), i, e))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let (_, i, e) = perto.ok_or("a figura está vazia")?;
        let mut saida = self.nada();
        saida[i][e] = true;
        Ok(saida)
    }

    /// Mais uma volta de vizinhos.
    pub fn crescer(&self, e: &Escolha) -> Escolha {
        let mut v = self.vertices(e);
        if self.modo == Modo::Vertice {
            // O vizinho de um vértice é quem divide uma face com ele.
            for ((m, velho), v) in self.cena.malhas().zip(e).zip(&mut v) {
                for t in &m.triangulos {
                    if t.iter().any(|&i| velho[i as usize]) {
                        t.iter().for_each(|&i| v[i as usize] = true);
                    }
                }
            }
        }
        self.encosta(&v)
    }

    /// Uma volta a menos.
    pub fn encolher(&self, e: &Escolha) -> Escolha {
        let fora = self.crescer(&inverter(e));
        cruzar(e, &inverter(&fora))
    }

    /// Tudo que está preso no que já foi escolhido.
    pub fn ligados(&self, e: &Escolha) -> Escolha {
        let v = self.vertices(e);
        let l: Vec<Vec<bool>> = (self.cena.malhas().zip(v))
            .map(|(m, v)| {
                let mut g = Grupos::novo(m.posicoes.len());
                for t in &m.triangulos {
                    g.unir(t[0], t[1]);
                    g.unir(t[1], t[2]);
                }
                let vale: BTreeSet<u32> = (0..v.len() as u32)
                    .filter(|&i| v[i as usize])
                    .map(|i| g.raiz(i))
                    .collect();
                (0..v.len() as u32)
                    .map(|i| vale.contains(&g.raiz(i)))
                    .collect()
            })
            .collect();
        self.encosta(&l)
    }

    fn normal(&self, i: usize, e: usize) -> DVec3 {
        let m = &self.cena.objetos[i].malha;
        let da_face = |f: u32| {
            let [a, b, c] = m.cantos(f as usize).map(DVec3::from);
            (b - a).cross(c - a)
        };
        let l = match self.modo {
            Modo::Vertice => self.viz[i].faces_do_vertice(e as u32).to_vec(),
            Modo::Aresta => self.viz[i].faces_da_aresta(e as u32).to_vec(),
            Modo::Face => vec![e as u32],
        };
        l.into_iter()
            .map(|f| da_face(f).normalize_or_zero())
            .sum::<DVec3>()
            .normalize_or_zero()
    }

    fn tamanho(&self, i: usize, e: usize) -> f64 {
        let l: Vec<DVec3> = self
            .cantos(i, e)
            .iter()
            .map(|&v| self.ponto(i, v))
            .collect();
        match l[..] {
            [a, b] => a.distance(b),
            [a, b, c] => (b - a).cross(c - a).length() / 2.0,
            _ => 0.0,
        }
    }

    fn vizinhos(&self, i: usize, e: usize) -> f64 {
        let n = match self.modo {
            Modo::Vertice => self.viz[i]
                .vertices_vizinhos(&self.cena.objetos[i].malha, e as u32)
                .len(),
            Modo::Aresta => self.viz[i].arestas()[e].faces(),
            Modo::Face => self.viz[i].faces_vizinhas(e as u32).len(),
        };
        n as f64
    }

    /// Todos que se parecem com algum dos escolhidos.
    pub fn parecidos(&self, e: &Escolha, em: Parecido, folga: f64) -> Result<Escolha, String> {
        let material = |i: usize, e: usize| {
            f64::from(
                self.cena.objetos[i]
                    .malha
                    .material
                    .get(e)
                    .copied()
                    .unwrap_or(0),
            )
        };
        let certo = match em {
            Parecido::Tamanho => self.modo != Modo::Vertice,
            Parecido::Material => self.modo == Modo::Face,
            _ => true,
        };
        if !certo {
            return Err(
                "esse parecido não vale neste modo: vértice não tem tamanho, e só face \
                        tem material"
                    .into(),
            );
        }
        let modelos: Vec<(usize, usize)> = (e.iter().enumerate())
            .flat_map(|(i, l)| (0..l.len()).filter(|&k| l[k]).map(move |k| (i, k)))
            .collect();
        if modelos.is_empty() {
            return Err("escolha antes o modelo do que se quer parecido".into());
        }
        if em == Parecido::Normal {
            let mut l: Vec<DVec3> = Vec::new();
            for &(i, k) in &modelos {
                let n = self.normal(i, k);
                if !l.iter().any(|m| m.dot(n) > 0.999_999) {
                    l.push(n);
                }
            }
            let limite = folga.to_radians().cos() - 1e-9;
            return Ok(self.quem(|i, k| {
                let n = self.normal(i, k);
                l.iter().any(|m| m.dot(n) >= limite)
            }));
        }
        let valor = |i: usize, k: usize| match em {
            Parecido::Tamanho => self.tamanho(i, k),
            Parecido::Vizinhos => self.vizinhos(i, k),
            _ => material(i, k),
        };
        let mut l: Vec<f64> = modelos.iter().map(|&(i, k)| valor(i, k)).collect();
        l.sort_by(f64::total_cmp);
        l.dedup();
        Ok(self.quem(|i, k| {
            let v = valor(i, k);
            let folga = if em == Parecido::Tamanho {
                v * folga + 1e-9
            } else {
                0.0
            };
            let j = l.partition_point(|&x| x < v - folga);
            l.get(j).is_some_and(|&x| x <= v + folga)
        }))
    }

    /// Quem está em arestas que passam em `serve(peça, aresta)`.
    fn nas_arestas(&self, serve: impl Fn(usize, u32) -> bool) -> Escolha {
        if self.modo == Modo::Aresta {
            let l = (0..self.viz.len())
                .map(|i| (0..self.quantos(i) as u32).map(|a| serve(i, a)).collect());
            return l.collect();
        }
        let l: Vec<Vec<bool>> = (0..self.viz.len())
            .map(|i| {
                let mut v = vec![false; self.cena.objetos[i].malha.posicoes.len()];
                for (a, e) in self.viz[i].arestas().iter().enumerate() {
                    if serve(i, a as u32) {
                        e.vertices.iter().for_each(|&x| v[x as usize] = true);
                    }
                }
                v
            })
            .collect();
        self.encosta(&l)
    }

    /// A borda aberta da malha.
    pub fn bordas(&self) -> Escolha {
        self.nas_arestas(|i, a| self.viz[i].arestas()[a as usize].e_borda())
    }

    /// As arestas com mais de tantos graus entre as faces e as marcadas como vivas.
    pub fn vivas(&self, graus: f64) -> Escolha {
        let marcadas: Vec<BTreeSet<[u32; 2]>> = (self.cena.objetos.iter())
            .map(|o| o.arestas_vivas.iter().map(|e| par(e[0], e[1])).collect())
            .collect();
        let normal = |i: usize, f: u32| {
            let [a, b, c] = self.cena.objetos[i]
                .malha
                .cantos(f as usize)
                .map(DVec3::from);
            (b - a).cross(c - a).normalize_or_zero()
        };
        self.nas_arestas(|i, a| {
            let dobra = match self.viz[i].faces_da_aresta(a) {
                &[f, g] => {
                    let (m, n) = (normal(i, f), normal(i, g));
                    m.cross(n).length().atan2(m.dot(n)).to_degrees()
                }
                _ => 0.0,
            };
            dobra > graus || marcadas[i].contains(&self.viz[i].arestas()[a as usize].vertices)
        })
    }

    /// Quem está do outro lado do espelho X = `x`, no lugar de cada escolhido.
    pub fn espelhados(&self, e: &Escolha, x: f64) -> Escolha {
        const EM_CIMA: f64 = 0.05;
        let l = e.iter().enumerate().map(|(i, e)| {
            let meios: Vec<DVec3> = (0..e.len()).map(|k| self.meio(i, k)).collect();
            let g = Grade::nova(&meios, EM_CIMA);
            let mut saida = vec![false; e.len()];
            for (k, _) in e.iter().enumerate().filter(|x| *x.1) {
                let p = meios[k];
                let q = p.with_x(2.0 * x - p.x);
                let d = |j: &u32| meios[*j as usize].distance_squared(q);
                if let Some(j) = g.perto(q, EM_CIMA).min_by(|a, b| d(a).total_cmp(&d(b))) {
                    saida[j as usize] = true;
                }
            }
            saida
        });
        l.collect()
    }

    pub fn do_material(&self, nome: &str) -> Result<Escolha, String> {
        let m = self
            .cena
            .materiais
            .iter()
            .position(|m| m.nome == nome)
            .ok_or_else(|| {
                let l: Vec<&str> = self
                    .cena
                    .materiais
                    .iter()
                    .map(|m| m.nome.as_str())
                    .collect();
                format!("não há o material {nome}. Existem: {}", l.join(", "))
            })?;
        let faces = |i: usize, f: usize| {
            usize::from(
                self.cena.objetos[i]
                    .malha
                    .material
                    .get(f)
                    .copied()
                    .unwrap_or(0),
            ) == m
        };
        Ok(self.das_faces(faces))
    }

    fn das_faces(&self, serve: impl Fn(usize, usize) -> bool + Sync) -> Escolha {
        if self.modo == Modo::Face {
            return self.quem(serve);
        }
        let l: Vec<Vec<bool>> = (self.cena.malhas().enumerate())
            .map(|(i, m)| {
                let mut v = vec![false; m.posicoes.len()];
                for (f, t) in m.triangulos.iter().enumerate() {
                    if serve(i, f) {
                        t.iter().for_each(|&x| v[x as usize] = true);
                    }
                }
                v
            })
            .collect();
        self.dos_vertices(&l)
    }

    /// Quem tem a cor dada, em sRGB. A tolerância é a mesma das regiões por cor.
    pub fn da_cor(&self, cor: [u8; 3], tolerancia: f64) -> Result<Escolha, String> {
        let r = Regiao::nova(Forma::Cor {
            cor,
            tolerancia,
            limite: None,
        });
        Ok(self.dos_vertices(&r.achar(self.cena)?.vertices))
    }

    pub fn com_defeito(&self, d: Defeito) -> Escolha {
        match d {
            Defeito::Ramificada => {
                self.nas_arestas(|i, a| self.viz[i].arestas()[a as usize].e_ramificada())
            }
            Defeito::Virada => self.nas_arestas(|i, a| {
                let m = &self.cena.objetos[i].malha;
                let [p, q] = self.viz[i].arestas()[a as usize].vertices;
                let vai = |f: &u32| {
                    let t = m.triangulos[*f as usize];
                    (0..3).any(|k| t[k] == p && t[(k + 1) % 3] == q)
                };
                let l = self.viz[i].faces_da_aresta(a);
                l.len() == 2 && l.iter().filter(|f| vai(f)).count() != 1
            }),
            Defeito::SemArea => self.das_faces(|i, f| {
                let [a, b, c] = self.cena.objetos[i].malha.cantos(f).map(DVec3::from);
                (b - a).cross(c - a).length() < 2e-12
            }),
        }
    }

    /// A escolha pronta para `regioes.json`, com a peça em que ela está.
    pub fn guardar(&self, e: &Escolha, peso: f64) -> Result<Regiao, String> {
        let com: Vec<usize> = (0..e.len()).filter(|&i| e[i].contains(&true)).collect();
        let [i] = com[..] else {
            return Err(match com.len() {
                0 => "não há nada escolhido".into(),
                _ => "o grupo precisa ficar numa peça só: tire as outras da escolha".to_owned(),
            });
        };
        let quais = (0..e[i].len()).filter(|&k| e[i][k]);
        let cantos = quais.flat_map(|k| self.cantos(i, k));
        let m = &self.cena.objetos[i].malha;
        let grupo = Grupo {
            pontos: cantos
                .map(|v| (m.posicoes[v as usize], peso as f32))
                .collect(),
        };
        let mut r = Regiao::nova(Forma::Grupo {
            modo: self.modo,
            grupo,
        });
        r.peca = Some(self.cena.objetos[i].nome.clone());
        r.criada_com = Some(r.achar(self.cena)?.tamanho);
        Ok(r)
    }

    /// O que está num grupo guardado, no modo desta mesa.
    pub fn do_grupo(&self, r: &Regiao) -> Result<Escolha, String> {
        let s = r.achar(self.cena)?;
        let Forma::Grupo { modo, grupo } = &r.forma else {
            return Ok(self.dos_vertices(&s.vertices));
        };
        if *modo != self.modo || *modo == Modo::Vertice {
            return Ok(self.dos_vertices(&s.vertices));
        }
        let achados: Vec<Pedaco> = (self.cena.objetos.iter())
            .map(|o| {
                let vale = r.peca.as_ref().is_none_or(|p| *p == o.nome);
                if vale {
                    grupo.pedaco(*modo, &o.malha)
                } else {
                    Pedaco::default()
                }
            })
            .collect();
        let arestas: Vec<BTreeSet<[u32; 2]>> = achados
            .iter()
            .map(|p| p.arestas.iter().copied().collect())
            .collect();
        Ok(self.quem(|i, e| match modo {
            Modo::Aresta => arestas[i].contains(&self.viz[i].arestas()[e].vertices),
            _ => achados[i].faces.get(e) == Some(&true),
        }))
    }
}

pub fn inverter(e: &Escolha) -> Escolha {
    e.iter().map(|l| l.iter().map(|x| !x).collect()).collect()
}

fn juntos(a: &Escolha, b: &Escolha, f: fn(bool, bool) -> bool) -> Escolha {
    let l = a.iter().zip(b);
    l.map(|(a, b)| a.iter().zip(b).map(|(a, b)| f(*a, *b)).collect())
        .collect()
}

pub fn somar(a: &Escolha, b: &Escolha) -> Escolha {
    juntos(a, b, |a, b| a || b)
}

pub fn tirar(a: &Escolha, b: &Escolha) -> Escolha {
    juntos(a, b, |a, b| a && !b)
}

pub fn cruzar(a: &Escolha, b: &Escolha) -> Escolha {
    juntos(a, b, |a, b| a && b)
}
