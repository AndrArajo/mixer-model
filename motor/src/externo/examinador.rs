//! Detector e validador: programas de fora que olham a figura inteira e dizem o que está
//! errado. O detector a recebe como ela é; o validador, com cada peça já deitada na mesa.
//! O que eles acham entra na lista do motor, e o que falha vira erro: nunca "passou".

use super::plugin::{Autorizacao, Plugin, Tipo, pasta_do_pedido};
use crate::{
    Cena,
    analise::lugar,
    arquivos,
    camada::{deitar, para_a_mesa},
    imprimir::Achado,
    perfil::Perfil,
    regra::{Examinador, Regra},
};
use glam::DVec3;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

/// Um problema como o programa conta. Tudo em mm, no lugar em que ele viu a peça.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Visto {
    /// O nome que ele dá a este tipo de problema.
    pub codigo: String,
    pub peca: String,
    #[serde(rename = "texto")]
    pub problema: String,
    /// O que se mediu e o limite, em `unidade`.
    pub valor: f64,
    pub limite: f64,
    pub unidade: String,
    /// Onde. Os dois juntos, ou nenhum quando é da peça inteira.
    #[serde(default, rename = "onde")]
    pub centro: Option<[f64; 3]>,
    #[serde(default)]
    pub raio_mm: Option<f64>,
    pub impede: bool,
    #[serde(default)]
    pub causa: String,
    /// O que resolve, em palavras.
    pub como: String,
    /// A operação que resolve, sem a área: quem põe é o motor.
    #[serde(default)]
    pub conserto: Option<Value>,
}

/// O que o programa fica sabendo além da figura.
pub struct Olhar<'a> {
    /// Onde os pedidos ficam.
    pub pasta: &'a Path,
    pub perfil: &'a Perfil,
    pub regras: &'a [(String, Regra)],
    pub autorizado: Autorizacao,
}

/// Mais problemas do que isto numa resposta é programa descontrolado.
const MAIS: usize = 1000;
/// O raio de uma área, em mm.
const RAIO: std::ops::RangeInclusive<f64> = 0.1..=1000.0;

impl Plugin {
    /// Roda o detector ou o validador na figura, com as peças no lugar.
    pub fn examinar(
        &self,
        vista: &Cena,
        pedido: &Examinador,
        o: &Olhar,
    ) -> Result<Vec<Achado>, String> {
        let nome = self.nome();
        let tipo = self.ficha.tipo;
        if !matches!(tipo, Tipo::Detector | Tipo::Validador) {
            return Err(format!("{nome} não é detector nem validador"));
        }
        let parametros = pedido.parametros.clone().unwrap_or_else(|| json!({}));
        self.liberar(tipo, &parametros, o.autorizado)?;
        let pasta = pasta_do_pedido(o.pasta, &nome)?;
        let mut pecas = Vec::new();
        for (i, p) in vista.objetos.iter().enumerate() {
            let arquivo = format!("peca_{i:02}.ply");
            let malha = match tipo {
                Tipo::Validador => deitar(&p.malha, p.mesa.as_ref()),
                _ => p.malha.clone(),
            };
            let m = malha.medir();
            arquivos::gravar(&Cena::de(&*p.nome, malha), &pasta.join(&arquivo))?;
            pecas.push(json!({
                "nome": p.nome, "arquivo": arquivo, "minimo": m.minimo, "maximo": m.maximo,
                "soltas": p.soltas,
            }));
        }
        let regras: BTreeMap<&str, &Regra> = o.regras.iter().map(|r| (&*r.0, &r.1)).collect();
        let r = self.rodar(
            &pasta,
            &self.com_oferta(json!({
                "plugin": self.ficha.nome, "tipo": tipo, "unidade": "mm",
                "deitadas": tipo == Tipo::Validador, "pecas": pecas,
                "parametros": parametros, "perfil": o.perfil, "regras": regras,
            })),
        )?;
        let l = r.problemas.ok_or(format!(
            "{nome}: a resposta não trouxe problemas (lista vazia é \"olhei, e não há nada\")"
        ))?;
        if l.len() > MAIS {
            return Err(format!(
                "{nome}: respondeu {} problemas, e cabem {MAIS}",
                l.len()
            ));
        }
        l.into_iter()
            .map(|x| self.aceitar(vista, x).map_err(|e| format!("{nome}: {e}")))
            .collect()
    }

    /// Confere um problema e o leva de volta para o lugar da peça na figura.
    fn aceitar(&self, vista: &Cena, x: Visto) -> Result<Achado, String> {
        let serve = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
        if x.codigo.is_empty() || !x.codigo.chars().all(serve) {
            return Err(format!("codigo {:?} não serve de nome", x.codigo));
        }
        let peca = vista.objetos.iter().find(|p| p.nome == x.peca);
        let peca = peca.ok_or(format!("{}: não há a peça {:?}", x.codigo, x.peca))?;
        if !x.valor.is_finite() || !x.limite.is_finite() {
            return Err(format!("{}: valor e limite precisam ser números", x.codigo));
        }
        if x.problema.trim().is_empty() || x.como.trim().is_empty() {
            return Err(format!(
                "{}: diga em texto o problema e, em como, o que o resolve",
                x.codigo
            ));
        }
        let onde = match (x.centro, x.raio_mm) {
            (None, None) => None,
            (Some(c), Some(r)) if RAIO.contains(&r) && c.iter().all(|v| v.is_finite()) => {
                let volta = match self.ficha.tipo {
                    Tipo::Validador => para_a_mesa(&peca.malha, peca.mesa.as_ref()).inverse(),
                    _ => glam::DAffine3::IDENTITY,
                };
                Some((volta.transform_point3(DVec3::from(c)).to_array(), r))
            }
            _ => {
                return Err(format!(
                    "{}: a área é onde e raio_mm juntos, com o raio de {} a {}",
                    x.codigo,
                    RAIO.start(),
                    RAIO.end()
                ));
            }
        };
        let conserto = x.conserto.map(|mut op| {
            let campos = op
                .as_object_mut()
                .filter(|o| o.get("op").is_some_and(Value::is_string));
            let campos = campos.ok_or(format!("{}: o conserto é uma operação", x.codigo))?;
            // A área é a do problema: um conserto não aproveita para mexer em outro lugar.
            if let Some(k) = ["zona", "objeto", "aceitar"]
                .iter()
                .find(|k| campos.contains_key(**k))
            {
                return Err(format!(
                    "{}: o conserto não diz {k}: vale a área e a peça do problema",
                    x.codigo
                ));
            }
            campos.insert("objeto".into(), json!(peca.nome));
            campos.insert(
                "zona".into(),
                onde.map_or(json!("tudo"), |(c, r)| json!({"centro": c, "raio": r})),
            );
            Ok(op)
        });
        let m = peca.malha.medir();
        Ok(Achado {
            peca: peca.nome.clone(),
            com: None,
            regra: format!("{}.{}", self.ficha.nome, x.codigo),
            problema: x.problema,
            valor: Some(x.valor),
            limite: Some(x.limite),
            unidade: x.unidade,
            lugar: onde.map_or(String::new(), |o| lugar(o.0, m.minimo, m.maximo)),
            centro: onde.map(|o| o.0),
            raio_mm: onde.map(|o| o.1),
            tamanho_mm: onde.map(|o| o.1 * 2.0),
            pontos: None,
            impede: x.impede,
            causa: x.causa,
            como: x.como,
            conserto: conserto.transpose()?,
            // O motor não sabe se muda o que se vê: quem decide é gente.
            seguro: false,
            de: self.nome(),
        })
    }
}
