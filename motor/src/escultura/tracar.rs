//! Do traço escrito até a malha: encosta cada batida na superfície, repete pela simetria e
//! entrega ao barro.

use super::{
    barro::{Barro, Contas},
    caminho::{Batida, CARIMBOS, Traco},
    pincel::{Carimbo, Pincel},
};
use crate::conferencia::PARADO;
use glam::{DAffine3, DVec3};
use rayon::prelude::*;

/// Em outra versão, a superfície pode ter virado até este tanto: o cosseno de 60 graus.
const VIROU: f64 = 0.5;

/// Uma batida que não achou onde encostar.
enum Falta {
    Superficie(DVec3),
    /// A malha tem triângulos deste tamanho, grandes demais para o pincel.
    Malha(DVec3, f64),
    /// Da vista pedida, este lugar está de costas.
    Vista(DVec3),
    /// Cópias da simetria sem superfície por perto.
    Copias(Vec<DVec3>),
}

impl Barro {
    /// Um traço inteiro. Se não couber, a malha fica como estava.
    pub fn tracar(&mut self, p: &Pincel, t: &Traco) -> Result<Contas, String> {
        let j = p.abrir()?;
        let batidas = t.batidas(p)?;
        let copias = match &t.simetria {
            None => vec![DAffine3::IDENTITY],
            Some(s) => s.copias()?,
        };
        let n = batidas.len() * copias.len();
        if n > CARIMBOS {
            return Err(format!(
                "com a simetria o traço dá {n} batidas, e o limite é {CARIMBOS}"
            ));
        }
        self.conferir_lado(p, t)?;
        // Um traço ligado é uma passada só, por mais que volte ao mesmo lugar. Batida solta é,
        // cada uma, a sua: parado no lugar, continua somando.
        let passada = |i: u32| if t.tipo.ligado() { 0 } else { i };
        let l: Vec<Result<Vec<Carimbo>, Falta>> = (batidas.par_iter().zip(0..batidas.len()))
            .map(|(b, i)| self.encostar(b, passada(i as u32), p.raio_mm.max(b.raio), &copias, &j))
            .collect();
        let carimbos = self.juntar(l, p.raio_mm)?;
        let c = self.bater(&carimbos, &j, p.raio_mm)?;
        // Menos do que a conferência chama de mudança é não ter andado.
        if c.maior_mm <= PARADO
            && let Some(e) = self.tudo_preso()
        {
            if c.pontos > 0 {
                self.largar();
            }
            return Err(e);
        }
        if c.pontos == 0 {
            return Err(if c.seguros > 0 {
                format!(
                    "os {} pontos do traço estão todos presos pela área ou por uma trava",
                    c.seguros
                )
            } else {
                "o traço não mexeu em nada".into()
            });
        }
        Ok(c)
    }

    /// A recusa do último traço, quando foram as travas que o seguraram.
    fn tudo_preso(&self) -> Option<String> {
        let travas = self.borda().travas().iter().zip(self.presos());
        let quais: Vec<String> = travas
            .filter(|x| !x.1.is_empty())
            .map(|(t, _)| format!("pela área travada {} ({})", t.nome, t.por))
            .collect();
        let mut n: Vec<u32> = self.presos().iter().flatten().copied().collect();
        n.sort_unstable();
        n.dedup();
        (!quais.is_empty()).then(|| {
            format!(
                "nenhum ponto do traço anda: {} estão presos {}. Para liberar: aceitar-zona",
                n.len(),
                quais.join(" e ")
            )
        })
    }

    /// Os pontos que dizem para onde a superfície olhava ainda precisam olhar para lá.
    fn conferir_lado(&self, p: &Pincel, t: &Traco) -> Result<(), String> {
        for (q, k) in t.pontos.iter().zip(1..) {
            let m = q.medido();
            let Some(olha) = m.olha else { continue };
            let olha = DVec3::from(olha).try_normalize();
            let olha = olha.ok_or_else(|| format!("`olha` do ponto {k} não é uma direção"))?;
            let Some(perto) = self.mais_perto(m.em.into(), p.raio_mm) else {
                return Err(sem_superficie(m.em.into(), p.raio_mm));
            };
            let agora = self.lado(perto.face).dot(olha);
            if agora < VIROU {
                return Err(format!(
                    "no ponto {k} do traço a superfície olha para outro lado: {:.0} graus de \
                     diferença, e o limite é 60",
                    agora.clamp(-1.0, 1.0).acos().to_degrees()
                ));
            }
        }
        Ok(())
    }

    fn encostar(
        &self,
        b: &Batida,
        passo: u32,
        alcance: f64,
        copias: &[DAffine3],
        j: &super::pincel::Jeito,
    ) -> Result<Vec<Carimbo>, Falta> {
        let achar = |p| self.mais_perto(p, alcance);
        let mut q = achar(b.em).ok_or(Falta::Superficie(b.em))?;
        if let Some([longe, para]) = b.foge {
            let n = self.vetor(q.face).normalize_or(DVec3::Z);
            let (x, y) = n.any_orthonormal_pair();
            let p = q.ponto + (x * para.cos() + y * para.sin()) * longe;
            q = achar(p).ok_or(Falta::Superficie(p))?;
        }
        // O lado do triângulo de lados iguais com a mesma área: uma lasca não engana.
        let lado = (self.vetor(q.face).length() * 2.0 / 3_f64.sqrt()).sqrt();
        if alcance < 2.0 * lado {
            return Err(Falta::Malha(q.ponto, lado));
        }
        let mut l = Vec::with_capacity(copias.len());
        let mut faltam = Vec::new();
        for (m, i) in copias.iter().zip(0..) {
            let p = m.transform_point3(q.ponto);
            // O próprio traço já encostou.
            let achou = if i == 0 { Some(q) } else { achar(p) };
            let Some(r) = achou else {
                faltam.push(p);
                continue;
            };
            let olho = j.queda.olho().map(|o| m.transform_vector3(o));
            if olho.is_some_and(|o| self.lado(r.face).dot(o) <= 0.0) {
                return Err(Falta::Vista(r.ponto));
            }
            l.push(Carimbo {
                centro: r.ponto,
                face: r.face,
                raio: b.raio,
                forca: b.forca,
                passo,
                olho,
            });
        }
        if faltam.is_empty() {
            Ok(l)
        } else {
            Err(Falta::Copias(faltam))
        }
    }

    /// Todos os carimbos, ou o que faltou, sempre o primeiro da ordem.
    fn juntar(
        &self,
        l: Vec<Result<Vec<Carimbo>, Falta>>,
        raio: f64,
    ) -> Result<Vec<Carimbo>, String> {
        let mut carimbos = Vec::new();
        let mut faltam = Vec::new();
        for x in l {
            match x {
                Ok(l) => carimbos.extend(l),
                Err(Falta::Copias(l)) => faltam.extend(l),
                Err(Falta::Superficie(p)) => return Err(sem_superficie(p, raio)),
                Err(Falta::Vista(p)) => {
                    return Err(format!(
                        "a superfície em {} não se vê da vista pedida",
                        lugar(p)
                    ));
                }
                Err(Falta::Malha(p, lado)) => {
                    return Err(format!(
                        "perto de {} a malha tem triângulos de {lado:.2} mm, grandes demais para \
                         um pincel de raio {raio}. Aumente o raio ou subdivida antes",
                        lugar(p)
                    ));
                }
            }
        }
        if faltam.is_empty() {
            return Ok(carimbos);
        }
        let ate = |p: &DVec3| self.mais_perto(*p, f64::INFINITY).map(|q| q.distancia);
        let longe = faltam.par_iter().filter_map(ate).collect::<Vec<_>>();
        Err(format!(
            "{} batidas da simetria não têm superfície a até {raio} mm; a pior está a {:.2} mm. \
             Confira o centro da simetria",
            faltam.len(),
            longe.into_iter().fold(0.0, f64::max)
        ))
    }
}

pub(super) fn lugar(p: DVec3) -> String {
    format!("({:.2}, {:.2}, {:.2})", p.x, p.y, p.z)
}

fn sem_superficie(p: DVec3, raio: f64) -> String {
    format!("não há superfície a até {raio} mm de {}", lugar(p))
}
