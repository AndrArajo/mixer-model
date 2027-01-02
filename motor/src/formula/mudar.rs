//! Trocar medida, levar a peça de um lugar para outro e dizer em mm o que mudou.

use super::{Formula, Num, Valores, apelidos::Ditos, mista};
use crate::{Malha, Material, Objeto, camadas::parecido, contrato::Uso};
use glam::{DAffine3, DMat3, DVec3};
use std::collections::BTreeMap;

pub(super) fn mm(v: f64) -> String {
    let t = format!("{v:.3}");
    let t = t.trim_end_matches('0').trim_end_matches('.');
    if t == "-0" {
        "0".into()
    } else {
        t.replace('.', ",")
    }
}

impl Formula {
    /// Lê a fórmula que alguém escreveu: só `passos` é preciso.
    pub fn escrita(texto: &str) -> Result<Self, String> {
        Self::com_ditos(texto).map(|x| x.0)
    }

    /// O mesmo, com os nomes da linha que a pessoa usou, para os erros que vierem depois.
    pub fn com_ditos(texto: &str) -> Result<(Self, Ditos), String> {
        let ler = || -> Result<(Self, Ditos), String> {
            let mut v = serde_json::from_str(texto).map_err(|e| e.to_string())?;
            let d = Ditos::nos_passos(&mut v)?;
            // Sem nome da linha, vale o texto como veio: o erro diz o lugar nele.
            let f = if d.nenhum() {
                serde_json::from_str(texto)
            } else {
                serde_json::from_value(v)
            };
            Ok((f.map_err(|e| e.to_string())?, d))
        };
        let (f, d) = ler().map_err(|e| format!("fórmula: {e}"))?;
        if f.real.is_some() {
            return Err("fórmula: o objeto real se faz com contraparte_de, no construir".into());
        }
        if f.passos.is_empty() {
            return Err("fórmula: falta dizer os passos".into());
        }
        Ok((f, d))
    }

    /// Troca medidas pelo nome. A que não existe é recusada, com a parecida.
    pub fn trocar(&mut self, novas: &BTreeMap<String, Num>) -> Result<(), String> {
        for (nome, v) in novas {
            let nomes: Vec<String> = self.medidas.keys().cloned().collect();
            let Some(c) = self.medidas.get_mut(nome) else {
                if nomes.is_empty() {
                    return Err("a peça não tem medida com nome para trocar".into());
                }
                let perto = parecido(nome, nomes.iter().map(String::as_str));
                return Err(format!("a peça não tem a medida {nome}. {perto}"));
            };
            c.trocar(v.clone());
        }
        Ok(())
    }
}

/// A unidade de uma medida, pelo nome: ângulo e contagem não são mm.
pub(crate) fn unidade(nome: &str) -> &'static str {
    match nome.rsplit('_').next() {
        Some("giro" | "angulo" | "graus") => " graus",
        Some("vezes") => "",
        _ => " mm",
    }
}

/// Cada medida que mudou, com o antes e o depois, e o tamanho da peça.
pub(crate) fn mudancas([a, b]: [&Valores; 2], [antes, depois]: [&Malha; 2]) -> Vec<String> {
    let mut l: Vec<String> = Vec::new();
    for (t, v) in b.folgas() {
        if let Some(x) = a.folgas().get(t).filter(|x| (*x - v).abs() > 1e-9) {
            l.push(format!("folga({t}): de {} para {} mm", mm(*x), mm(*v)));
        }
    }
    for (n, v) in &b.medidas {
        match a.medidas.get(n) {
            Some(x) if (x - v).abs() > 1e-9 => {
                l.push(format!("{n}: de {} para {}{}", mm(*x), mm(*v), unidade(n)));
            }
            None => l.push(format!("{n}: {}{}, medida nova", mm(*v), unidade(n))),
            Some(_) => {}
        }
    }
    let lado = |m: &Malha| {
        let c = m.medir();
        DVec3::from(c.maximo) - DVec3::from(c.minimo)
    };
    let (x, y) = (lado(antes), lado(depois));
    if (x - y).abs().max_element() > 5e-4 {
        let t = |v: DVec3| v.to_array().map(mm).join(" × ");
        l.push(format!("tamanho: de {} para {} mm", t(x), t(y)));
    }
    l
}

/// O movimento sem deformação que leva `a` em `b`, se houver. As duas têm os mesmos vértices,
/// na mesma ordem.
pub(crate) fn rigido(a: &Malha, b: &Malha) -> Option<DAffine3> {
    if a.posicoes.len() != b.posicoes.len() || a.triangulos != b.triangulos {
        return None;
    }
    let p = |m: &Malha, i: usize| DVec3::from(m.posicoes[i].map(f64::from));
    let n = a.posicoes.len();
    // Três pontos bem longe um do outro dão o giro com menos arredondamento.
    let longe = |f: &dyn Fn(usize) -> f64| (0..n).max_by(|x, y| f(*x).total_cmp(&f(*y)));
    let i = 0;
    let j = longe(&|k| p(a, k).distance(p(a, i)))?;
    let u = (p(a, j) - p(a, i)).try_normalize()?;
    let k = longe(&|k| (p(a, k) - p(a, i)).cross(u).length())?;
    let base = |m: &Malha| -> Option<DMat3> {
        let x = (p(m, j) - p(m, i)).try_normalize()?;
        let z = x.cross(p(m, k) - p(m, i)).try_normalize()?;
        Some(DMat3::from_cols(x, z.cross(x), z))
    };
    let mut giro = base(b)? * base(a)?.transpose();
    if giro.abs_diff_eq(DMat3::IDENTITY, 1e-6) {
        giro = DMat3::IDENTITY;
    }
    let meio = |m: &Malha| (0..n).map(|k| p(m, k)).sum::<DVec3>() / n as f64;
    // Num passeio de números redondos, o meio dá a conta certa até a nona casa.
    let anda = (meio(b) - giro * meio(a)).to_array();
    let anda = DVec3::from(anda.map(|c| (c * 1e5).round() / 1e5));
    let m = DAffine3::from_mat3_translation(giro, anda);
    let maior = (0..n)
        .map(|k| p(b, k).abs().max_element())
        .fold(1.0, f64::max);
    let folga = 2e-5 + 1e-6 * maior;
    (0..n)
        .all(|k| m.transform_point3(p(a, k)).distance(p(b, k)) <= folga)
        .then_some(m)
}

impl Objeto {
    /// Troca a fórmula inteira por `nova` e refaz a peça. A casca já esculpida não pode mudar:
    /// o motor não estica escultura sozinho. Devolve em quantas partes a peça saiu.
    pub(crate) fn com_formula(
        &mut self,
        mut nova: Formula,
        uso: &Uso,
        materiais: &mut Vec<Material>,
    ) -> Result<usize, String> {
        let Some(antes) = &self.formula else {
            return Err(format!("{} não é uma peça por fórmula", self.nome));
        };
        nova.abastecer(uso)?;
        nova.ler_letras()?;
        if self.casca.is_some() {
            let (a, b) = (Valores::novos(antes)?, Valores::novos(&nova)?);
            if antes.da_casca(&a)? != nova.da_casca(&b)? {
                return Err(format!(
                    "{}: esta medida muda a casca, que já foi esculpida, e o motor não estica \
                     escultura sozinho. Volte à versão de antes de esculpir_casca, troque a \
                     medida lá e esculpa de novo",
                    self.nome
                ));
            }
        }
        self.formula = Some(Box::new(nova));
        let r = self.refazer(materiais);
        r.map_err(|e| format!("{}: {e}", self.nome))
    }

    /// Refaz a malha pela fórmula e pela casca guardadas. Contorno pintado põe a cor dele em
    /// `materiais`. Devolve em quantas partes ela saiu; com casca, que não se sabe, é 1.
    pub(crate) fn refazer(&mut self, materiais: &mut Vec<Material>) -> Result<usize, String> {
        let Some(f) = &self.formula else {
            return Err(format!("{} não é uma peça por fórmula", self.nome));
        };
        let v = Valores::novos(f)?;
        self.refazer_com(&v, materiais)
    }

    /// Como [`Objeto::refazer`], com as medidas dadas.
    pub(super) fn refazer_com(
        &mut self,
        v: &Valores,
        materiais: &mut Vec<Material>,
    ) -> Result<usize, String> {
        let Some(f) = &self.formula else {
            return Err(format!("{} não é uma peça por fórmula", self.nome));
        };
        let mut partes = 1;
        if let Some(casca) = &self.casca {
            let o = mista::montar(casca, f, v, materiais)?;
            self.malha = o.malha;
            self.arestas_vivas = o.arestas_vivas;
        } else {
            let g = f.gerar_com(v.clone())?;
            partes = g.partes;
            let mut m = g.malha;
            // Peça nova numa cena pintada usa um material só: ele continua.
            if let Some(&cor) = self.malha.material.first() {
                m.material = vec![cor; m.triangulos.len()];
            }
            self.malha = m;
            self.arestas_vivas.clear();
        }
        Ok(partes)
    }

    /// Anota na fórmula que a peça foi para outro lugar, casca junto.
    pub(crate) fn levar(&mut self, m: &DAffine3) {
        if let Some(f) = &mut self.formula {
            f.lugar = Some((*m * f.matriz()).to_cols_array());
        }
        if let Some(c) = &mut self.casca {
            for p in &mut c.malha.posicoes {
                let q = m.transform_point3(DVec3::from(p.map(f64::from)));
                *p = crate::obra::em_f32(q);
            }
        }
    }
}
