//! A área permitida: onde um plano pode mexer, e o que nele está travado.

use crate::{
    Cena,
    grade::Grade,
    regiao::{Forma, Regiao, Regioes, Selecao, medir},
};
use glam::DVec3;
use serde_json::{Value, json};

/// Folga em volta da zona, em mm, quando o plano não diz outra.
pub const MARGEM: f64 = 1.0;

/// O campo `zona` de um plano.
#[derive(Clone, Debug, PartialEq)]
pub enum Zona {
    /// A figura inteira, dito com todas as letras.
    Tudo,
    /// Área guardada em `regioes.json`.
    Nome(String),
    Forma(Forma),
}

const FORMATOS: &str = "\"tudo\", {\"centro\": [x,y,z], \"raio\": r}, \
    {\"caixa\": [[x,y,z],[x,y,z]]}, {\"pontos\": [...], \"dist_mm\": d} ou {\"regiao\": \"nome\"}";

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
            Self::Forma(f) => json!(f),
        }
    }

    /// A área descrita, ou `None` para a figura inteira.
    pub fn area(&self, regioes: &Regioes) -> Result<Option<Regiao>, String> {
        Ok(match self {
            Self::Tudo => None,
            Self::Forma(f) => Some(Regiao::nova(f.clone())),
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

#[derive(Clone, Debug)]
enum Contorno {
    Tudo,
    Esfera(DVec3, f64),
    Caixa(DVec3, DVec3, f64),
    /// Perto de algum destes pontos.
    Perto(Vec<DVec3>, f64),
}

/// Uma área já achada na figura, que responde se um ponto está dentro.
#[derive(Clone, Debug)]
pub struct Alcance {
    contorno: Contorno,
    peca: Option<String>,
}

impl Alcance {
    pub fn tudo() -> Self {
        Self {
            contorno: Contorno::Tudo,
            peca: None,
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
        let contorno = match &area.forma {
            Forma::Esfera { centro, raio } => Contorno::Esfera(DVec3::from(*centro), raio + margem),
            Forma::Caixa { min, max } => {
                Contorno::Caixa(DVec3::from(*min), DVec3::from(*max), margem)
            }
            // Cor, casca e pontos valem pelos vértices que pegaram.
            _ => {
                let pontos = cena.objetos.iter().zip(&s.vertices).flat_map(|(o, v)| {
                    let p = o.malha.posicoes.iter().zip(v).filter(|p| *p.1);
                    p.map(|p| DVec3::from(p.0.map(f64::from)))
                });
                Contorno::Perto(pontos.collect(), margem.max(0.01))
            }
        };
        Ok(Self {
            contorno,
            peca: area.peca.clone(),
        })
    }

    /// Para cada ponto da peça, se ele está na área.
    pub fn dentro(&self, peca: &str, pontos: &[DVec3]) -> Vec<bool> {
        if self.peca.as_deref().is_some_and(|p| p != peca) {
            return vec![false; pontos.len()];
        }
        let todos = |f: &dyn Fn(DVec3) -> bool| pontos.iter().map(|&p| f(p)).collect();
        match &self.contorno {
            Contorno::Tudo => todos(&|_| true),
            Contorno::Esfera(c, r) => todos(&|p| p.distance(*c) <= *r),
            Contorno::Caixa(a, b, m) => todos(&|p| p.distance(p.clamp(*a, *b)) <= *m),
            Contorno::Perto(l, r) => {
                let g = Grade::nova(l, *r);
                todos(&|p| g.perto(p, *r).next().is_some())
            }
        }
    }
}
