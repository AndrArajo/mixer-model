//! As medidas da fórmula: cada nome vira um número, e o que não dá certo é recusado aqui, com
//! o nome e o motivo.

use super::{Formula, Num, modelo};
use crate::{camadas::parecido, contrato::Uso, linha::Conta, medida::Medidas};
use std::collections::BTreeMap;

/// Maior medida que uma peça pode ter, em mm.
pub const MAIOR: f64 = 1000.0;

/// Quanto vale cada medida.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Valores {
    pub medidas: BTreeMap<String, f64>,
    folgas: BTreeMap<String, f64>,
    /// Cada rosca vira o cilindro liso dela: é assim que se mede a parede.
    pub(super) sem_fio: bool,
}

/// O tipo de encaixe em `folga(deslizante)`.
pub(crate) fn tipo_da_folga(nome: &str) -> Option<&str> {
    nome.strip_prefix("folga(")?.strip_suffix(')')
}

/// Os nomes que a conta usa.
fn nomes(c: &Conta, l: &mut Vec<String>) {
    match c {
        Conta::Nome(n) => l.push(n.clone()),
        Conta::Menos(c) => nomes(c, l),
        Conta::Dois(a, _, b) => {
            nomes(a, l);
            nomes(b, l);
        }
        Conta::Numero(_) | Conta::De(_) => {}
    }
}

impl Valores {
    /// Faz todas as contas das medidas. Conta em círculo, nome que não existe e resultado que
    /// não é número são recusados.
    pub fn novos(f: &Formula) -> Result<Self, String> {
        let mut v = Self {
            medidas: BTreeMap::new(),
            folgas: f.folgas.clone(),
            sem_fio: false,
        };
        for nome in f.medidas.keys() {
            if !matches!(Conta::ler(nome), Ok(Conta::Nome(n)) if n == *nome) || nome.contains('"') {
                return Err(format!(
                    "{nome:?} não serve de nome de medida: use letras, números e _, como \
                     furo_do_pino"
                ));
            }
            v.fazer(f, nome, &mut vec![])?;
        }
        Ok(v)
    }

    /// As mesmas medidas, com cada rosca lisa.
    pub(super) fn sem_fio(self) -> Self {
        Self {
            sem_fio: true,
            ..self
        }
    }

    /// Quanto valeu a folga de cada tipo de encaixe.
    pub fn folgas(&self) -> &BTreeMap<String, f64> {
        &self.folgas
    }

    fn fazer(&mut self, f: &Formula, nome: &str, fila: &mut Vec<String>) -> Result<f64, String> {
        if let Some(v) = self.medidas.get(nome) {
            return Ok(*v);
        }
        let Some(cota) = f.medidas.get(nome) else {
            return Err(self.falta(f, nome));
        };
        if fila.iter().any(|n| n == nome) {
            fila.push(nome.into());
            return Err(format!("conta em círculo: {}", fila.join(" usa ")));
        }
        fila.push(nome.into());
        let valor = match cota.num() {
            Num::Valor(v) => *v,
            Num::Conta(t) => {
                let c = Conta::ler(t).map_err(|e| format!("medida {nome}: {e}"))?;
                let mut l = Vec::new();
                nomes(&c, &mut l);
                for n in l.iter().filter(|n| tipo_da_folga(n).is_none()) {
                    self.fazer(f, n, fila)?;
                }
                self.conta(&c).map_err(|e| format!("medida {nome}: {e}"))?
            }
        };
        if !valor.is_finite() {
            return Err(format!("medida {nome}: não é um número"));
        }
        fila.pop();
        self.medidas.insert(nome.into(), valor);
        Ok(valor)
    }

    fn falta(&self, f: &Formula, nome: &str) -> String {
        if f.medidas.is_empty() {
            return format!("não há a medida {nome}: a peça não tem medida com nome");
        }
        let perto = parecido(nome, f.medidas.keys().map(String::as_str));
        format!("não há a medida {nome}. {perto}")
    }

    pub(super) fn conta(&self, c: &Conta) -> Result<f64, String> {
        c.valor(&|n| {
            if let Some(t) = tipo_da_folga(n) {
                let v = self.folgas.get(t).copied();
                return v.ok_or_else(|| format!("não sei a folga do encaixe {t}"));
            }
            self.medidas.get(n).copied().ok_or_else(|| {
                let l: Vec<&str> = self.medidas.keys().map(String::as_str).collect();
                format!("não há a medida {n}. {}", parecido(n, l.into_iter()))
            })
        })
    }

    /// Quanto vale um campo de uma forma. `onde` diz qual, para o erro.
    pub fn de(&self, onde: &str, n: &Num) -> Result<f64, String> {
        let v = match n {
            Num::Valor(v) => *v,
            Num::Conta(t) => Conta::ler(t)
                .and_then(|c| self.conta(&c))
                .map_err(|e| format!("{onde}: {e}"))?,
        };
        if v.is_finite() && v.abs() <= MAIOR {
            Ok(v)
        } else {
            Err(format!("{onde} = {v}: precisa ser um número até {MAIOR}"))
        }
    }

    /// Como [`Valores::de`], para medida que só existe maior que zero.
    pub fn positivo(&self, onde: &str, n: &Num) -> Result<f64, String> {
        let v = self.de(onde, n)?;
        if v > 1e-6 {
            return Ok(v);
        }
        let conta = match n {
            Num::Conta(t) => format!(" ({t})"),
            Num::Valor(_) => String::new(),
        };
        Err(format!(
            "medida impossível: {onde} = {v} mm{conta}, e precisa ser maior que zero"
        ))
    }

    /// Medida que pode faltar ou ser zero, mas não negativa.
    pub fn talvez(&self, onde: &str, n: Option<&Num>) -> Result<f64, String> {
        let v = n.map_or(Ok(0.0), |n| self.de(onde, n))?;
        if v < 0.0 {
            return Err(format!("medida impossível: {onde} = {v} mm é negativo"));
        }
        Ok(v)
    }

    pub fn tres(&self, onde: &str, l: &[Num; 3]) -> Result<glam::DVec3, String> {
        let mut v = [0.0; 3];
        for (k, (n, eixo)) in l.iter().zip(["x", "y", "z"]).enumerate() {
            v[k] = self.de(&format!("{onde}, {eixo}"), n)?;
        }
        Ok(v.into())
    }
}

impl Formula {
    /// Todas as contas escritas na fórmula, nas medidas e nas formas.
    fn textos(&self) -> Vec<String> {
        fn andar(v: &serde_json::Value, l: &mut Vec<String>) {
            match v {
                serde_json::Value::String(t) => l.push(t.clone()),
                serde_json::Value::Array(x) => x.iter().for_each(|v| andar(v, l)),
                serde_json::Value::Object(o) => {
                    // O texto só tem conta entre as chaves.
                    if o.get("preenche").is_some_and(|p| *p == true)
                        && let Some(t) = o.get("texto").and_then(|t| t.as_str())
                    {
                        l.extend(modelo::contas(t));
                    }
                    o.iter()
                        // Nestes campos o texto não é conta.
                        .filter(|(k, _)| {
                            !["nome", "texto", "fonte", "tipo", "norma", "nota", "faz"]
                                .contains(&k.as_str())
                        })
                        .for_each(|(_, v)| andar(v, l));
                }
                _ => {}
            }
        }
        let mut l = Vec::new();
        andar(&serde_json::json!(self.passos), &mut l);
        let das_medidas = self.medidas.values().filter_map(|c| match c.num() {
            Num::Conta(t) => Some(t.clone()),
            Num::Valor(_) => None,
        });
        l.extend(das_medidas);
        l
    }

    /// Os nomes que as contas usam.
    pub fn usa(&self) -> Vec<String> {
        let mut l = Vec::new();
        for c in self.textos().iter().filter_map(|t| Conta::ler(t).ok()) {
            nomes(&c, &mut l);
        }
        l.sort();
        l.dedup();
        l
    }

    /// Traz do perfil as folgas que a fórmula usa e, do trabalho, as medidas que ela não tem.
    /// Ficam guardadas: a mesma peça sai igual com outro perfil, até alguém pedir a mudança.
    pub fn abastecer(&mut self, uso: &Uso) -> Result<(), String> {
        self.folgas.clear();
        // Medida trazida do trabalho pode ser conta com outras: por isso mais de uma volta.
        loop {
            let faltam: Vec<String> = self
                .usa()
                .into_iter()
                .filter(|n| tipo_da_folga(n).is_none() && !self.medidas.contains_key(n))
                .filter(|n| uso.medidas.contains_key(n))
                .collect();
            if faltam.is_empty() {
                break;
            }
            for n in faltam {
                let c = do_trabalho(&uso.medidas, &n);
                self.medidas.insert(n, c);
            }
        }
        for n in self.usa() {
            if let Some(t) = tipo_da_folga(&n) {
                let v = uso.encaixes.folga(t, &uso.perfil)?;
                self.folgas.insert(t.into(), v);
            }
        }
        Ok(())
    }
}

fn do_trabalho(l: &Medidas, nome: &str) -> super::Cota {
    let m = &l[nome];
    super::Cota::Com(super::ComOrigem {
        valor: m.valor_mm.into(),
        fonte: m.fonte,
        confirmada: m.confirmada,
        encaixe: m.encaixe,
        nota: m.nota.clone(),
    })
}
