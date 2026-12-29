//! O corpo de cada peça para quem faz conta de queda e de esforço: massa, centro, inércia,
//! apoio e onde as peças se encostam. O motor não calcula esforço.

use crate::{
    Arvore, Cena, Malha, Vizinhanca,
    defeitos::Cascas,
    encaixe::Conferir,
    entre::{Contato, contato},
    impressao::{balanco_e_apoio, contorno_convexo},
    perfil::Perfil,
};
use glam::DVec3;
use serde::Serialize;

/// Um corpo com a massa espalhada por igual no volume.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Corpo {
    pub volume_mm3: f64,
    pub massa_g: f64,
    pub centro_de_massa_mm: [f64; 3],
    /// Em volta do centro de massa, nos eixos da cena.
    pub inercia_g_mm2: [[f64; 3]; 3],
}

/// Onde o corpo toca o chão, com ele como está na cena.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Chao {
    pub z_mm: f64,
    pub area_mm2: f64,
    /// O contorno que segura a figura: passou dele o centro de massa, ela tomba.
    pub contorno_mm: Vec<[f64; 2]>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Peca {
    pub nome: String,
    /// Sem furo e sem aresta com três faces: só assim o volume vale.
    pub fechada: bool,
    #[serde(flatten)]
    pub corpo: Corpo,
    pub apoio: Chao,
    /// Para onde a impressora sobe, com a peça no lugar dela na cena. Entre uma camada e
    /// outra o plástico é mais fraco.
    pub sentido_das_camadas: [f64; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Fisica {
    pub pecas: Vec<Peca>,
    /// Todas juntas, como uma coisa só.
    pub figura: Corpo,
    pub apoio: Chao,
    pub contatos: Vec<Contato>,
}

type M3 = [[f64; 3]; 3];

fn soma(a: M3, b: M3) -> M3 {
    [0, 1, 2].map(|i| [0, 1, 2].map(|j| a[i][j] + b[i][j]))
}

/// A inércia de uma massa pontual a `d` do eixo de cada direção.
fn no_ponto(massa: f64, d: DVec3) -> M3 {
    let (q, d) = (d.length_squared(), d.to_array());
    [0, 1, 2].map(|i| [0, 1, 2].map(|j| massa * (if i == j { q } else { 0.0 } - d[i] * d[j])))
}

/// A soma dos tetraedros que cada face faz com um ponto de dentro.
fn corpo(m: &Malha, massa_g: f64) -> Corpo {
    let d = m.medir();
    // Perto da peça, a conta não perde casas.
    let o = (DVec3::from(d.minimo) + DVec3::from(d.maximo)) / 2.0;
    let (mut volume, mut momento, mut segundo) = (0.0, DVec3::ZERO, [[0.0; 3]; 3]);
    for f in 0..m.triangulos.len() {
        let c = m.cantos(f).map(|p| DVec3::from(p) - o);
        let v = c[0].dot(c[1].cross(c[2])) / 6.0;
        let s = c[0] + c[1] + c[2];
        volume += v;
        momento += s / 4.0 * v;
        for (i, linha) in segundo.iter_mut().enumerate() {
            for (j, x) in linha.iter_mut().enumerate() {
                let l: f64 = c.iter().map(|p| p[i] * p[j]).sum();
                *x += v / 20.0 * (l + s[i] * s[j]);
            }
        }
    }
    if volume.abs() < 1e-9 {
        return Corpo {
            volume_mm3: 0.0,
            massa_g: 0.0,
            centro_de_massa_mm: o.to_array(),
            inercia_g_mm2: [[0.0; 3]; 3],
        };
    }
    let centro = momento / volume;
    let densidade = massa_g / volume;
    let traco = segundo[0][0] + segundo[1][1] + segundo[2][2];
    let em_o = [0, 1, 2]
        .map(|i| [0, 1, 2].map(|j| densidade * (if i == j { traco } else { 0.0 } - segundo[i][j])));
    Corpo {
        volume_mm3: volume,
        massa_g,
        centro_de_massa_mm: (centro + o).to_array(),
        inercia_g_mm2: soma(em_o, no_ponto(-massa_g, centro)),
    }
}

fn juntos(l: &[Peca]) -> Corpo {
    let massa: f64 = l.iter().map(|p| p.corpo.massa_g).sum();
    let centro = |p: &Peca| DVec3::from(p.corpo.centro_de_massa_mm);
    let meio = l.iter().map(|p| centro(p) * p.corpo.massa_g).sum::<DVec3>() / massa.max(1e-12);
    Corpo {
        volume_mm3: l.iter().map(|p| p.corpo.volume_mm3).sum(),
        massa_g: massa,
        centro_de_massa_mm: meio.to_array(),
        inercia_g_mm2: l.iter().fold([[0.0; 3]; 3], |s, p| {
            let longe = no_ponto(p.corpo.massa_g, centro(p) - meio);
            soma(s, soma(p.corpo.inercia_g_mm2, longe))
        }),
    }
}

fn chao(malhas: &[&Malha], z: f64, area_mm2: f64, tolerancia: f64) -> Chao {
    let pontos = malhas.iter().flat_map(|m| &m.posicoes);
    let pontos = pontos.filter(|p| (f64::from(p[2]) - z).abs() <= tolerancia);
    let pontos = pontos.map(|p| [f64::from(p[0]), f64::from(p[1])]).collect();
    Chao {
        z_mm: z,
        area_mm2,
        contorno_mm: contorno_convexo(pontos),
    }
}

/// `cena` só com as peças que contam, já no lugar delas.
pub fn fisica(cena: &Cena, perfil: &Perfil, c: &Conferir) -> Result<Fisica, String> {
    if cena.objetos.is_empty() {
        return Err("nenhuma peça visível para medir".into());
    }
    let medir = |o: &crate::Objeto| {
        let m = &o.malha;
        let (_, a) = balanco_e_apoio(m, &Cascas::nova(&Arvore::nova(m)), perfil);
        let v = Vizinhanca::nova(m);
        let sobe = o.mesa.map_or(DVec3::Z, |m| -DVec3::from(m.normal));
        Peca {
            nome: o.nome.clone(),
            fechada: !v.arestas().iter().any(|a| a.e_borda() || a.e_ramificada()),
            corpo: corpo(m, a.massa_g),
            apoio: chao(&[m], a.z_mm, a.area_mm2, perfil.base_tolerancia_mm),
            sentido_das_camadas: sobe.to_array(),
        }
    };
    let pecas: Vec<Peca> = cena.objetos.iter().map(medir).collect();
    let mut contatos = Vec::new();
    for i in 0..pecas.len() {
        for j in i + 1..pecas.len() {
            contatos.extend(contato(cena, [i, j], c));
        }
    }
    // No chão ficam as peças mais baixas.
    let z = pecas
        .iter()
        .map(|p| p.apoio.z_mm)
        .fold(f64::INFINITY, f64::min);
    let perto = |p: &&Peca| p.apoio.z_mm - z <= perfil.base_tolerancia_mm;
    let area = pecas.iter().filter(perto).map(|p| p.apoio.area_mm2).sum();
    let malhas: Vec<&Malha> = cena.malhas().collect();
    Ok(Fisica {
        figura: juntos(&pecas),
        apoio: chao(&malhas, z, area, perfil.base_tolerancia_mm),
        pecas,
        contatos,
    })
}
