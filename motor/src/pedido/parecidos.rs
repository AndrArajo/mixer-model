//! Pedidos que olham para outra área ou outra versão: igualar ao outro lado, trazer como estava
//! numa versão, levar para um ponto exato e aumentar só um pouco.

use super::{
    contrato::{Uso, mais_perto_de},
    simples::{Em, numa_area, simples},
    verbos::{Mesa, Montado, Recusa, Simples},
};
use crate::{Arvore, Cena, Malha, espelho, zona::Zona};
use glam::DVec3;
use rayon::prelude::*;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

fn malha_da(m: &Mesa, zona: &Zona) -> Result<Malha, String> {
    Ok(so_da_area(m.posta, &m.guia.faces(zona, m.posta)?).0)
}

/// Só as faces da área, de todas as peças juntas, e de que peça e face cada uma veio.
pub(crate) fn so_da_area(posta: &Cena, faces: &[Vec<bool>]) -> (Malha, Vec<(usize, u32)>) {
    let (mut l, mut de) = (Malha::default(), Vec::new());
    for (i, (o, serve)) in posta.objetos.iter().zip(faces).enumerate() {
        let mut novo = vec![u32::MAX; o.malha.posicoes.len()];
        let l_t = (0..).zip(&o.malha.triangulos).zip(serve).filter(|x| *x.1);
        for ((f, t), _) in l_t {
            de.push((i, f));
            l.triangulos.push(t.map(|v| {
                let n = &mut novo[v as usize];
                if *n == u32::MAX {
                    *n = l.posicoes.len() as u32;
                    l.posicoes.push(o.malha.posicoes[v as usize]);
                }
                *n
            }));
        }
    }
    (l, de)
}

fn pontos(m: &Malha) -> impl ParallelIterator<Item = DVec3> {
    m.posicoes.par_iter().map(|p| DVec3::from(p.map(f64::from)))
}

/// Quanto o ponto mais afastado da área tem de andar, com uma sobra para a conta fechar.
fn maior_passo(l: &[f64]) -> f64 {
    let maior = l.iter().copied().fold(0.0, f64::max);
    ((maior * 1.1 + 0.1) * 100.0).ceil() / 100.0
}

fn cem(p: DVec3) -> [f64; 3] {
    p.to_array().map(|v| (v * 1000.0).round() / 1000.0)
}

/// O mais que uma área pode mudar para ficar como outra, em mm.
const MAIOR: f64 = 50.0;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Igualar {
    /// A área que muda: palavras, nome ou centro e raio.
    pub em: Em,
    /// Só nesta peça.
    pub peca: Option<String>,
    /// A área que serve de modelo. Ela não muda.
    pub de: String,
    /// Copiar também a cor.
    #[serde(default)]
    pub cor: bool,
}

simples! {
    Igualar: "igualar",
    "deixa uma área igual à outra, do outro lado do espelho: um olho igual ao outro",
    ["igualar", "simétrico", "simetria", "igual ao outro lado", "olhos iguais"],
    "igualar \"olho direito\" de=\"olho esquerdo\" cor=sim";

    fn montar(&self, m: &Mesa) -> Result<Montado, Recusa> {
        /// O meio dos pontos pode ficar até esta parte do tamanho da área longe do reflexo.
        const PARECIDAS: f64 = 0.12;
        let modelo = Zona::Area(self.de.clone());
        let (a, b) = (malha_da(m, &self.em.zona()?)?, malha_da(m, &modelo)?);
        let e = espelho::achar(&a, &b).ok_or("uma das duas áreas está vazia")?;
        let t = b.medir();
        let lado = (DVec3::from(t.maximo) - DVec3::from(t.minimo)).length();
        if e.longe_mm > lado * PARECIDAS {
            return Err(Recusa {
                motivo: format!(
                    "as duas áreas são diferentes demais para uma ser o espelho da outra: no \
                     melhor encaixe, metade dos pontos fica a mais de {:.1} mm, numa área de \
                     {lado:.1} mm",
                    e.longe_mm
                ),
                saidas: vec!["conferir as duas áreas, com `ver`, e escolher pedaços que combinem".into()],
            });
        }
        let arvore = Arvore::nova(&b);
        let reflexo = |p: DVec3| espelho::refletir((e.ponto, e.normal), p);
        let longe: Vec<f64> = pontos(&a)
            .filter_map(|p| arvore.mais_perto(reflexo(p), 1e6))
            .map(|q| q.distancia)
            .collect();
        let max = maior_passo(&longe);
        if max > MAIOR {
            return Err(format!("há ponto que teria de andar {max:.0} mm, e o limite é {MAIOR}").into());
        }
        let plano = json!({"ponto": cem(e.ponto), "normal": e.normal.to_array()});
        let op = json!({"op": "espelhar_regiao", "plano": plano, "de": self.de, "max_mm": max});
        // Com a forma já igual, só falta a cor.
        let ja_esta = longe.iter().all(|d| *d < 1e-3);
        if ja_esta && !self.cor {
            return Err("as duas áreas já têm a mesma forma. A cor só vai com `com cor`".into());
        }
        let mut plano_todo = numa_area(&self.em, self.peca.as_ref(), op)?;
        if self.cor {
            let mut cor = plano_todo["operacoes"][0].clone();
            cor["op"] = json!("copiar_cor");
            for k in ["regiao", "de"] {
                cor.as_object_mut().map(|o| o.remove(k));
            }
            if let Some(l) = plano_todo["operacoes"].as_array_mut() {
                if ja_esta {
                    l.clear();
                }
                l.push(cor);
            }
        }
        let n = cem(e.normal);
        Ok(Montado {
            plano: Some(plano_todo),
            valores: vec![
                format!(
                    "espelho em {:?} olhando para {n:?}, achado pelas duas áreas",
                    cem(e.ponto)
                ),
                format!(
                    "de \"{}\", {}",
                    self.de,
                    if self.cor { "com a cor" } else { "só a forma: a cor vai com `com cor`" }
                ),
                format!("nenhum ponto anda mais de {max} mm"),
            ],
            ..Montado::default()
        })
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Aumentar {
    /// A área: palavras, nome, "tudo" ou centro e raio.
    pub em: Em,
    /// Só nesta peça.
    pub peca: Option<String>,
    /// Quanto o tamanho muda: 10 deixa 10% maior; negativo diminui.
    #[schemars(range(min = -90.0, max = 900.0))]
    pub porcento: Option<f64>,
    /// Quanto a superfície anda para fora, em cada lado; negativo, para dentro.
    #[schemars(range(min = -50.0, max = 50.0), extend("unidade" = "mm"))]
    pub mm: Option<f64>,
}

simples! {
    Aumentar: "aumentar",
    "deixa uma área maior ou menor, em porcentagem ou em mm para fora",
    ["aumentar", "maior", "diminuir", "menor", "crescer um pouco"],
    "aumentar \"olho direito\" porcento=10";

    fn montar(&self, _m: &Mesa) -> Result<Montado, Recusa> {
        let (op, valor) = match (self.porcento, self.mm) {
            (Some(p), None) if p != 0.0 => (
                json!({"op": "escalar", "fator": ((1.0 + p / 100.0) * 1e6).round() / 1e6}),
                format!("{p}%"),
            ),
            (None, Some(mm)) if mm != 0.0 => {
                (json!({"op": "inflar", "mm": mm}), format!("{mm} mm para fora"))
            }
            _ => return Err("diga quanto, de um jeito só: porcento=10 ou mm=0.5".into()),
        };
        Ok(Montado {
            plano: Some(numa_area(&self.em, self.peca.as_ref(), op)?),
            valores: vec![valor],
            ..Montado::default()
        })
    }

    fn menores(&self, _uso: &Uso) -> Vec<Value> {
        let com = |campo: &str, v: Option<f64>| -> Vec<Value> {
            let l = v.map(|v| mais_perto_de(0.0, v)).unwrap_or_default();
            l.into_iter().map(|v| json!({campo: v})).collect()
        };
        [com("porcento", self.porcento), com("mm", self.mm)].concat()
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IrPara {
    /// A área, ou o ponto da superfície: centro e raio que pegam um vértice só.
    pub em: Em,
    /// Só nesta peça.
    pub peca: Option<String>,
    /// O lugar final do vértice ou do meio da área, em x, y, z.
    pub ponto: [f64; 3],
}

/// O vértice, se a área pega um só; senão, o meio dela.
fn onde_esta(m: &Mesa, zona: &Zona) -> Result<DVec3, String> {
    let achada = m.guia.seguir(zona, &[], m.posta)?;
    let sel = achada.zona.marcar(m.posta, &m.guia.regioes)?;
    let (mut min, mut max) = (DVec3::INFINITY, DVec3::NEG_INFINITY);
    for (o, vertices) in m.posta.objetos.iter().zip(&sel.vertices) {
        for (p, _) in o.malha.posicoes.iter().zip(vertices).filter(|x| *x.1) {
            let p = DVec3::from(p.map(f64::from));
            (min, max) = (min.min(p), max.max(p));
        }
    }
    if min.is_finite() {
        Ok((min + max) / 2.0)
    } else {
        Err("a área está vazia".into())
    }
}

simples! {
    IrPara: "ir_para",
    "leva um vértice, ou o meio de uma área, para um lugar exato",
    ["ir para", "posição exata", "coordenada", "colocar em"],
    "ir_para \"ponta\" ponto=10,5,30";

    fn montar(&self, m: &Mesa) -> Result<Montado, Recusa> {
        let de = onde_esta(m, &self.em.zona()?)?;
        let v = DVec3::from(self.ponto) - de;
        if v.length() < 1e-6 {
            return Err("já está nesse lugar".into());
        }
        let op = json!({"op": "puxar", "vetor": v.to_array()});
        let [x, y, z] = cem(de);
        Ok(Montado {
            plano: Some(numa_area(&self.em, self.peca.as_ref(), op)?),
            valores: vec![format!("estava em {x},{y},{z}, e anda {:.2} mm", v.length())],
            ..Montado::default()
        })
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Como {
    /// A área que muda: palavras, nome ou centro e raio.
    pub em: Em,
    /// Só nesta peça.
    pub peca: Option<String>,
    /// A versão deste trabalho de onde a forma vem, como v03.
    pub versao: String,
}

simples! {
    Como: "como",
    "deixa uma área com a forma que ela tinha em outra versão, e só ela",
    ["como era", "como na versão", "trazer de volta", "restaurar"],
    "como \"queixo\" versao=v03";

    fn montar(&self, m: &Mesa) -> Result<Montado, Recusa> {
        let arquivo = (m.versao)(&self.versao)?;
        let outra: Cena = crate::arquivos::ler(&arquivo, None)?.cena.toda_no_lugar();
        let a = malha_da(m, &self.em.zona()?)?;
        let arvores: Vec<Arvore> = outra.malhas().map(Arvore::nova).collect();
        let longe: Vec<f64> = pontos(&a)
            .map(|p| {
                let l = arvores.iter().filter_map(|a| a.mais_perto(p, 1e6));
                l.map(|q| q.distancia).fold(f64::INFINITY, f64::min)
            })
            .collect();
        let max = maior_passo(&longe);
        if longe.iter().all(|d| *d < 1e-4) {
            return Err(format!("esta área já está como na {}", self.versao).into());
        }
        if max > MAIOR {
            return Err(Recusa {
                motivo: format!(
                    "a área é outra na {}: há ponto que andaria {max:.0} mm, e o limite é {MAIOR}",
                    self.versao
                ),
                saidas: vec!["uma área menor, ou uma versão mais perto desta".into()],
            });
        }
        let op = json!({
            "op": "copiar_superficie", "arquivo": arquivo.to_string_lossy(), "max_mm": max,
        });
        Ok(Montado {
            plano: Some(numa_area(&self.em, self.peca.as_ref(), op)?),
            valores: vec![
                format!("como na {}", self.versao),
                format!("nenhum ponto anda mais de {max} mm"),
            ],
            ..Montado::default()
        })
    }
}
