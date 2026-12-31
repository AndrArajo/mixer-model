//! A lasca: a face tão fina que vira do avesso com quase qualquer diferença de caminho entre os
//! cantos. Aqui se acha o menor empurrão que a deixa de pé, sem parar nenhum ponto.
//!
//! O dobro da área da face, medido para o lado em que ela olhava, é `n · (b - a) × (c - a)`. Face
//! virada é valor negativo. Para trazer o valor até o alvo, cada canto anda na direção em que ele
//! mais cresce, que é `n` vezes a aresta da frente. Numa lasca quem anda é o bico, e quase nada: a
//! altura dela. Ficar parado sempre serve, então as faces nunca pedem coisas que se contradizem.

use glam::DVec3;

/// A parte da área de antes que a face conserta para ter. Vai dobrando se ela continua virada.
const SOBRA: f64 = 0.1;
/// Quantos passos do `f32` a altura de uma lasca tem de ter. Cada canto arredonda até meio passo
/// em cada eixo: abaixo disto é o arredondamento que decide o lado dela.
const PASSOS: f64 = 4.0;
/// Quantas vezes a sobra dobra: 64 vezes 4 passos, a 100 mm da origem, são 0,003 mm.
const DOBRA: u32 = 6;

pub(super) struct Lasca {
    pub v: [u32; 3],
    /// Para onde a face olhava antes do traço.
    lado: DVec3,
    /// O dobro da área dela, em mm².
    area: f64,
    /// A menor área que o `f32` não vira, em mm².
    minima: f64,
    vezes: u32,
}

impl Lasca {
    /// A face dos vértices `v`, com os cantos e o vetor que tinha antes do traço.
    pub fn nova(v: [u32; 3], cantos: [DVec3; 3], era: DVec3) -> Self {
        let [a, b, c] = cantos;
        let longa = a.distance(b).max(b.distance(c)).max(c.distance(a));
        let longe = cantos
            .iter()
            .map(|p| p.abs().max_element())
            .fold(0.0, f64::max);
        Self {
            v,
            lado: era.normalize_or_zero(),
            area: era.length(),
            minima: PASSOS * longe * f64::from(f32::EPSILON) * longa,
            vezes: 0,
        }
    }

    /// Continuou virada: da próxima vez, com mais sobra.
    pub fn reforcar(&mut self) {
        self.vezes = (self.vezes + 1).min(DOBRA);
    }

    /// Quanto cada canto anda para a face ficar de pé, com eles agora em `p`. Só anda quem está
    /// solto. `None` quando ela já está bem, ou quando ninguém pode andar.
    pub fn empurrar(&self, p: [DVec3; 3], solto: [bool; 3]) -> Option<[DVec3; 3]> {
        let mais = f64::from(1_u32 << self.vezes);
        let alvo = ((SOBRA * mais).min(1.0) * self.area).max(self.minima * mais);
        let [a, b, c] = p;
        let falta = alvo - self.lado.dot((b - a).cross(c - a));
        let mut cresce = [c - b, a - c, b - a].map(|e| self.lado.cross(e));
        for (g, solto) in cresce.iter_mut().zip(solto) {
            if !solto {
                *g = DVec3::ZERO;
            }
        }
        let soma: f64 = cresce.iter().map(|g| g.length_squared()).sum();
        let passo = falta / soma;
        (falta > 0.0 && passo.is_finite()).then(|| cresce.map(|g| g * passo))
    }
}
