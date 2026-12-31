//! A área permitida: onde um plano pode mexer, e o que nele está travado.

use crate::{
    Arvore, Cena, Malha,
    area::{
        onde::{Onde, Pedaco, Volume},
        pele::Pele,
    },
    grade::Grade,
    regiao::{Forma, Regiao, Regioes, Selecao, medir},
};
use glam::DVec3;
use rayon::prelude::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error as _};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};

/// Folga em volta da zona, em mm, quando o plano não diz outra.
pub const MARGEM: f64 = 1.0;

/// O campo `zona` de um plano.
#[derive(Clone, Debug, PartialEq)]
pub enum Zona {
    /// A figura inteira, dito com todas as letras.
    Tudo,
    /// Área guardada em `regioes.json`.
    Nome(String),
    /// Uma área em palavras, como "camisa + costas - gola". Quem a entende é o
    /// [`Guia`](crate::guia::Guia).
    Area(String),
    Forma(Forma),
}

/// Ponto a menos disto da superfície, em mm, está em cima dela.
const EM_CIMA: f64 = 0.01;

const FORMATOS: &str = "\"tudo\", {\"centro\": [x,y,z], \"raio\": r}, \
    {\"caixa\": [[x,y,z],[x,y,z]]}, {\"pontos\": [...], \"dist_mm\": d} {\"regiao\": \"nome\"} ou {\"area\": \"camisa + costas - gola\"}";

impl Serialize for Zona {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.em_json().serialize(s)
    }
}

impl<'de> Deserialize<'de> for Zona {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Self::ler(&Value::deserialize(d)?).map_err(D::Error::custom)
    }
}

impl Zona {
    /// Aceita os formatos dos planos antigos e a forma das regiões.
    pub fn ler(v: &Value) -> Result<Self, String> {
        let erro = || format!("não entendi a zona {v}. Use {FORMATOS}");
        let forma = |v: Value| {
            serde_json::from_value(v)
                .map(Self::Forma)
                .map_err(|_| erro())
        };
        match v {
            Value::String(t) if t == "tudo" => Ok(Self::Tudo),
            Value::String(t) if !t.is_empty() => Ok(Self::Nome(t.clone())),
            Value::Object(o) => {
                if o.get("tudo") == Some(&Value::Bool(true)) {
                    Ok(Self::Tudo)
                } else if let Some(n) = o.get("regiao") {
                    Self::ler(n)
                } else if let Some(p) = o.get("area") {
                    let p = p.as_str().filter(|p| !p.trim().is_empty());
                    p.map(|p| Self::Area(p.into())).ok_or_else(erro)
                } else if o.contains_key("tipo") {
                    forma(v.clone())
                } else if o.contains_key("raio") {
                    forma(json!({"tipo": "esfera", "centro": v["centro"], "raio": v["raio"]}))
                } else if let Some(c) = o.get("caixa") {
                    forma(json!({"tipo": "caixa", "min": c[0], "max": c[1]}))
                } else if o.contains_key("pontos") {
                    let d = o.get("dist_mm").cloned().unwrap_or(json!(0.6));
                    forma(json!({"tipo": "pontos", "pontos": v["pontos"], "tolerancia": d}))
                } else {
                    Err(erro())
                }
            }
            _ => Err(erro()),
        }
    }

    /// O contrário de [`Zona::ler`].
    pub fn em_json(&self) -> Value {
        match self {
            Self::Tudo => json!("tudo"),
            Self::Nome(n) => json!({ "regiao": n }),
            Self::Area(p) => json!({ "area": p }),
            Self::Forma(f) => json!(f),
        }
    }

    /// A área descrita, ou `None` para a figura inteira.
    pub fn area(&self, regioes: &Regioes) -> Result<Option<Regiao>, String> {
        Ok(match self {
            Self::Tudo => None,
            Self::Forma(f) => Some(Regiao::nova(f.clone())),
            Self::Area(p) => {
                return Err(format!(
                    "a área \"{p}\" está em palavras e só se acha dentro de um trabalho"
                ));
            }
            Self::Nome(n) => {
                let nomes: Vec<&str> = regioes.keys().map(String::as_str).collect();
                let faltou = || format!("não há região {n}. Existem: {}", nomes.join(", "));
                Some(regioes.get(n).cloned().ok_or_else(faltou)?)
            }
        })
    }

    /// `cena` com as peças no lugar. Área que não se acha com certeza é erro.
    pub fn achar(&self, cena: &Cena, regioes: &Regioes, margem: f64) -> Result<Alcance, String> {
        match self.area(regioes)? {
            None => Ok(Alcance::tudo()),
            Some(a) => Alcance::novo(&a, cena, margem).map_err(|e| format!("zona: {e}")),
        }
    }

    /// Os vértices da zona, por peça.
    pub fn marcar(&self, cena: &Cena, regioes: &Regioes) -> Result<Selecao, String> {
        let s = match self.area(regioes)? {
            Some(a) => a.achar(cena).map_err(|e| format!("zona: {e}"))?,
            None => {
                let todos = cena.malhas().map(|m| vec![true; m.posicoes.len()]);
                let vertices: Vec<Vec<bool>> = todos.collect();
                Selecao {
                    tamanho: medir(cena, &vertices).ok_or("a figura está vazia")?,
                    vertices,
                    aviso: None,
                }
            }
        };
        match s.aviso {
            Some(a) => Err(format!("zona: {a}")),
            None => Ok(s),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Contorno {
    Tudo,
    Esfera(DVec3, f64),
    Caixa(DVec3, DVec3, f64),
    /// Perto de algum destes pontos ou das faces entre eles, por peça.
    Perto(Vec<DVec3>, Vec<(String, Malha)>, f64),
    /// Em cima desta superfície, por peça, ou no ar a até tantos mm dela.
    Pele(Vec<(String, [Malha; 2])>, f64),
}

/// Uma área já achada na figura, que responde se um ponto está dentro.
#[derive(Clone, Debug, PartialEq)]
pub struct Alcance {
    contorno: Contorno,
    peca: Option<String>,
    /// A área sem a margem, por peça. `None` na figura inteira.
    pecas: Option<BTreeMap<String, Pedaco>>,
    /// Quantos mm o próprio pedido leva a superfície da área para longe.
    folga: f64,
    /// A bola ou a caixa do pedido, sem a margem.
    volume: Option<Volume>,
}

impl Alcance {
    /// O tamanho da área em `cena`, em mm, se ela ainda tem os mesmos vértices.
    pub fn tamanho(&self, cena: &Cena) -> Option<DVec3> {
        let (mut a, mut b) = (DVec3::INFINITY, DVec3::NEG_INFINITY);
        for (nome, p) in self.pecas.as_ref()? {
            let m = &cena.objetos.iter().find(|o| o.nome == *nome)?.malha;
            if m.posicoes.len() != p.vertices.len() {
                return None;
            }
            for (q, _) in m.posicoes.iter().zip(&p.vertices).filter(|x| *x.1) {
                let q = DVec3::from(q.map(f64::from));
                (a, b) = (a.min(q), b.max(q));
            }
        }
        a.is_finite().then(|| b - a)
    }

    pub fn tudo() -> Self {
        Self {
            contorno: Contorno::Tudo,
            peca: None,
            pecas: None,
            folga: 0.0,
            volume: None,
        }
    }

    pub fn e_tudo(&self) -> bool {
        matches!(self.contorno, Contorno::Tudo)
    }

    /// Recusa a área que não pega nada ou que mudou desde que foi criada.
    pub fn novo(area: &Regiao, cena: &Cena, margem: f64) -> Result<Self, String> {
        let s = area.achar(cena)?;
        if let Some(a) = s.aviso {
            return Err(a);
        }
        let mut faces = None;
        let contorno = match &area.forma {
            Forma::Esfera { centro, raio } => Contorno::Esfera(DVec3::from(*centro), raio + margem),
            Forma::Caixa { min, max } => {
                Contorno::Caixa(DVec3::from(*min), DVec3::from(*max), margem)
            }
            Forma::Superficie { amostras } => {
                let peles: Vec<Pele> = cena.malhas().map(Pele::nova).collect();
                let mut l = amostras.dentro(cena, &peles);
                let outras = cena.objetos.iter().zip(&mut l);
                outras
                    .filter(|x| area.peca.as_ref().is_some_and(|p| *p != x.0.nome))
                    .for_each(|x| x.1.fill(false));
                let pele = pela_pele(&l, cena, &peles, margem);
                faces = Some(l);
                Contorno::Pele(pele, margem.max(EM_CIMA))
            }
            // Cor, casca e pontos valem pelos vértices que pegaram.
            _ => {
                let pontos = cena.objetos.iter().zip(&s.vertices).flat_map(|(o, v)| {
                    let p = o.malha.posicoes.iter().zip(v).filter(|p| *p.1);
                    p.map(|p| DVec3::from(p.0.map(f64::from)))
                });
                // O meio de uma face grande fica longe dos cantos dela.
                let faces = cena.objetos.iter().zip(&s.vertices).map(|(o, v)| {
                    let inteira = |t: &&[u32; 3]| t.iter().all(|&i| v[i as usize]);
                    let m = Malha {
                        posicoes: o.malha.posicoes.clone(),
                        triangulos: o.malha.triangulos.iter().filter(inteira).copied().collect(),
                        ..Malha::default()
                    };
                    (o.nome.clone(), m)
                });
                let faces = faces.filter(|f| !f.1.triangulos.is_empty());
                Contorno::Perto(pontos.collect(), faces.collect(), margem.max(0.01))
            }
        };
        let pecas = cena.objetos.iter().zip(s.vertices).enumerate();
        let pecas = pecas.map(|(i, (o, vertices))| {
            let inteira = |t: &[u32; 3]| t.iter().all(|&v| vertices[v as usize]);
            let faces = match &mut faces {
                Some(l) => std::mem::take(&mut l[i]),
                None => o.malha.triangulos.iter().map(inteira).collect(),
            };
            // Um grupo de faces diz quais são: três vértices escolhidos não bastam.
            let vale = area.peca.as_ref().is_none_or(|p| *p == o.nome);
            let escolhidos = vale.then(|| area.forma.escolhidos(&o.malha));
            let escolhidos = escolhidos.unwrap_or_default();
            let p = Pedaco {
                faces: if escolhidos.faces.is_empty() {
                    faces
                } else {
                    escolhidos.faces
                },
                vertices,
                ..escolhidos
            };
            (o.nome.clone(), p)
        });
        let volume = match &area.forma {
            Forma::Esfera { centro, raio } => Some(Volume::Bola(DVec3::from(*centro), *raio)),
            Forma::Caixa { min, max } => Some(Volume::Caixa(DVec3::from(*min), DVec3::from(*max))),
            _ => None,
        };
        Ok(Self {
            contorno,
            peca: area.peca.clone(),
            pecas: Some(pecas.collect()),
            folga: 0.0,
            volume,
        })
    }

    /// O que a operação avisa em [`Operacao::folga`](crate::contrato::Operacao::folga).
    pub fn dar_folga(&mut self, mm: f64) {
        self.folga = mm;
    }

    pub fn folga(&self) -> f64 {
        self.folga
    }

    /// A área para a operação agir nela. `dita` como em [`Onde::nova`].
    pub fn onde(&self, dita: bool) -> Onde {
        match &self.pecas {
            None => Onde::tudo(),
            Some(l) => Onde::nova(l.clone(), dita).com_volume(self.volume),
        }
    }

    /// Para cada ponto da peça, se ele está na área.
    pub fn dentro(&self, peca: &str, pontos: &[DVec3]) -> Vec<bool> {
        self.ate(peca, pontos, 0.0)
    }

    /// Quantos mm cada ponto da peça está da área: zero para quem [`Alcance::dentro`] diz que é
    /// dela, e infinito para quem está a mais de `ate`.
    pub fn distancias(&self, peca: &str, pontos: &[DVec3], ate: f64) -> Vec<f64> {
        if self.peca.as_deref().is_some_and(|p| p != peca) {
            return vec![f64::INFINITY; pontos.len()];
        }
        let fora = |superficie: Option<Malha>, r: f64| -> Vec<f64> {
            let Some(m) = superficie.filter(|m| !m.triangulos.is_empty()) else {
                return vec![f64::INFINITY; pontos.len()];
            };
            let a = Arvore::nova(&m);
            let mm = |p: &DVec3| a.mais_perto(*p, ate + r).map(|q| q.distancia - r);
            let l = pontos.par_iter().map(|p| mm(p).unwrap_or(f64::INFINITY));
            l.collect()
        };
        let mm: Vec<f64> = match &self.contorno {
            Contorno::Tudo => vec![0.0; pontos.len()],
            Contorno::Esfera(c, r) => pontos.iter().map(|p| p.distance(*c) - r).collect(),
            Contorno::Caixa(a, b, m) => {
                let mm = |p: &DVec3| p.distance(p.clamp(*a, *b)) - m;
                pontos.iter().map(mm).collect()
            }
            Contorno::Perto(l, faces, r) => {
                let faces = faces.iter().find(|f| f.0 == peca).map(|f| &f.1);
                fora(Some(com_os_soltos(l, faces)), *r)
            }
            Contorno::Pele(l, r) => {
                let dela = l.iter().find(|x| x.0 == peca);
                fora(dela.map(|x| x.1[0].clone()), *r)
            }
        };
        let l = mm.into_iter().zip(self.dentro(peca, pontos));
        l.map(|(mm, dentro)| match mm.max(0.0) {
            _ if dentro => 0.0,
            mm if mm > ate => f64::INFINITY,
            mm => mm,
        })
        .collect()
    }

    /// Como [`Alcance::dentro`], para o lugar novo da superfície: no ar, a folga
    /// também vale.
    pub fn chegou(&self, peca: &str, pontos: &[DVec3]) -> Vec<bool> {
        self.ate(peca, pontos, self.folga)
    }

    fn ate(&self, peca: &str, pontos: &[DVec3], folga: f64) -> Vec<bool> {
        if self.peca.as_deref().is_some_and(|p| p != peca) {
            return vec![false; pontos.len()];
        }
        let todos = |f: &dyn Fn(DVec3) -> bool| pontos.iter().map(|&p| f(p)).collect();
        match &self.contorno {
            Contorno::Tudo => todos(&|_| true),
            Contorno::Esfera(c, r) => todos(&|p| p.distance(*c) <= *r + folga),
            Contorno::Caixa(a, b, m) => todos(&|p| p.distance(p.clamp(*a, *b)) <= *m + folga),
            Contorno::Perto(l, faces, r) => {
                let r = *r + folga;
                let g = Grade::nova(l, r);
                let faces = faces.iter().find(|f| f.0 == peca);
                let faces = faces.map(|f| Arvore::nova(&f.1));
                let na_face = |p| faces.as_ref().is_some_and(|a| a.mais_perto(p, r).is_some());
                todos(&|p| g.perto(p, r).next().is_some() || na_face(p))
            }
            Contorno::Pele(l, r) => {
                let r = *r + folga;
                let Some((_, malhas)) = l.iter().find(|x| x.0 == peca) else {
                    return vec![false; pontos.len()];
                };
                let [dentro, fora] = malhas.each_ref().map(Arvore::nova);
                todos(&|p| match dentro.mais_perto(p, r) {
                    None => false,
                    // No ar vale a distância; em cima da superfície, só a de dentro. É o
                    // que separa o dedo do vizinho e um lado da parede do outro.
                    Some(d) => d.distancia <= EM_CIMA || fora.mais_perto(p, EM_CIMA).is_none(),
                })
            }
        }
    }
}

/// As faces e, como triângulo sem área, cada ponto que não é canto de nenhuma delas.
fn com_os_soltos(pontos: &[DVec3], faces: Option<&Malha>) -> Malha {
    let mut m = faces.cloned().unwrap_or_default();
    let cantos = m.triangulos.iter().flatten();
    let nas_faces: HashSet<[u32; 3]> = cantos
        .map(|&v| m.posicoes[v as usize].map(f32::to_bits))
        .collect();
    // Os pontos vieram de `f32`: voltam sem perder nada.
    for p in pontos.iter().map(|p| p.as_vec3().to_array()) {
        if !nas_faces.contains(&p.map(f32::to_bits)) {
            m.triangulos.push([m.posicoes.len() as u32; 3]);
            m.posicoes.push(p);
        }
    }
    m
}

/// A superfície da área com a margem, medida andando por cima dela, e o resto da peça.
fn pela_pele(
    faces: &[Vec<bool>],
    cena: &Cena,
    peles: &[Pele],
    margem: f64,
) -> Vec<(String, [Malha; 2])> {
    let l = cena.objetos.iter().zip(peles).zip(faces);
    l.filter(|(_, a)| a.contains(&true))
        .map(|((o, pele), a)| {
            let a = pele.crescer(a, margem, &|_| true);
            let parte = |quer: bool| Malha {
                posicoes: o.malha.posicoes.clone(),
                triangulos: (o.malha.triangulos.iter().zip(&a))
                    .filter(|x| *x.1 == quer)
                    .map(|x| *x.0)
                    .collect(),
                ..Malha::default()
            };
            (o.nome.clone(), [parte(true), parte(false)])
        })
        .collect()
}
