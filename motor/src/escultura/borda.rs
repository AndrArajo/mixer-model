//! A borda das áreas travadas perto do pincel: quem não anda, quem anda menos e por causa de
//! qual trava. Depende só da malha de antes, da trava e do raio do pincel, e não do caminho do
//! traço.

use crate::onde::suave;
use glam::DVec3;

/// O mais que um ponto anda para longe de onde estava, em parte da distância dele até a trava.
/// Abaixo de 1 ele nunca entra nela, nem com vários traços somados. Metade também deixa a
/// ladeira do limite, de 0,5 mm por mm, abaixo da que o barro já aceita entre vizinhos.
const ATE: f64 = 0.5;

/// Uma área travada perto do traço.
#[derive(Clone, Debug, PartialEq)]
pub struct Trava {
    pub nome: String,
    /// Quem travou e por quê, como `aprovada: motivo`.
    pub por: String,
    /// A quantos mm dela está cada vértice, em ordem de vértice. Quem falta está longe.
    pub mm: Vec<(u32, f64)>,
}

/// O vértice, a quantos mm está da trava mais perto e onde ele estava ao abrir a peça.
type Perto = (u32, f64, [f32; 3]);

/// Todas as travas perto do traço numa peça.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Borda {
    travas: Vec<Trava>,
    perto: Vec<Perto>,
}

impl Borda {
    /// `posicoes` são as da peça aberta, antes de qualquer traço.
    pub fn nova(travas: Vec<Trava>, posicoes: &[[f32; 3]]) -> Self {
        let mut l: Vec<(u32, f64)> = travas.iter().flat_map(|t| &t.mm).copied().collect();
        l.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        // Fica a primeira de cada vértice, que é a menor.
        l.dedup_by_key(|x| x.0);
        let casa = |v: u32| posicoes.get(v as usize).copied();
        let perto = l.into_iter().filter_map(|(v, mm)| Some((v, mm, casa(v)?)));
        Self {
            perto: perto.collect(),
            travas,
        }
    }

    pub fn travas(&self) -> &[Trava] {
        &self.travas
    }

    fn de(&self, v: u32) -> Option<&Perto> {
        let i = self.perto.binary_search_by_key(&v, |x| x.0).ok()?;
        self.perto.get(i)
    }

    /// Se há trava ao alcance deste vértice.
    pub(super) fn alcanca(&self, v: u32) -> bool {
        self.de(v).is_some()
    }

    /// Quanto o vértice pode andar, de 0 na trava a 1 a um raio dela.
    pub(super) fn livre(&self, v: u32, raio: f64) -> f64 {
        self.de(v).map_or(1.0, |x| suave(x.1 / raio))
    }

    /// `p`, ou o mais longe que o vértice pode ir naquela direção. `lugar` leva da peça para a
    /// cena.
    pub(super) fn segurar(&self, v: u32, p: DVec3, lugar: impl Fn([f32; 3]) -> DVec3) -> DVec3 {
        let Some(&(_, mm, casa)) = self.de(v) else {
            return p;
        };
        let casa = lugar(casa);
        let anda = p - casa;
        // Quem cabe volta com os mesmos bits.
        if anda.length() <= ATE * mm {
            p
        } else {
            casa + anda.clamp_length_max(ATE * mm)
        }
    }

    /// As travas que seguram o vértice, sabendo o que a zona deixa e para onde ele iria sem elas.
    pub(super) fn donas(
        &self,
        v: u32,
        (raio, zona): (f64, f64),
        iria: DVec3,
        lugar: impl Fn([f32; 3]) -> DVec3,
    ) -> Vec<usize> {
        let Some(&(_, _, casa)) = self.de(v) else {
            return vec![];
        };
        let anda = iria.distance(lugar(casa));
        let segura = |t: &Trava| {
            let i = t.mm.binary_search_by_key(&v, |x| x.0);
            i.is_ok_and(|i| {
                let mm = t.mm[i].1;
                suave(mm / raio) < zona || ATE * mm < anda
            })
        };
        let l = self.travas.iter().enumerate().filter(|x| segura(x.1));
        l.map(|x| x.0).collect()
    }
}
