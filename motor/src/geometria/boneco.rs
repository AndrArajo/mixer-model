//! O boneco de cubinhos dos testes e do treino: conhecido até o último milímetro, e de ninguém.

use crate::{Cena, Malha, Material, mapa::Mapa, terreno::Terreno};
use glam::DVec3;
use std::collections::HashMap;

/// A superfície de um monte de cubinhos de 1 mm, com os cantos juntos. `cheio` diz
/// se há cubinho no canto dado, de `min` até antes de `max`.
pub fn blocos(min: [i32; 3], max: [i32; 3], cheio: &dyn Fn([i32; 3]) -> bool) -> Malha {
    let mut m = Malha::default();
    let mut numero: HashMap<[i32; 3], u32> = HashMap::new();
    let ha = |c: [i32; 3]| (0..3).all(|i| (min[i]..max[i]).contains(&c[i])) && cheio(c);
    let lugares = (min[2]..max[2])
        .flat_map(|z| (min[1]..max[1]).flat_map(move |y| (min[0]..max[0]).map(move |x| [x, y, z])));
    for c in lugares.filter(|&c| ha(c)) {
        for (eixo, sinal) in [(0, -1), (0, 1), (1, -1), (1, 1), (2, -1), (2, 1)] {
            let mut vizinho = c;
            vizinho[eixo] += sinal;
            if ha(vizinho) {
                continue;
            }
            let canto = |a: i32, b: i32| {
                let mut p = c;
                p[eixo] += i32::from(sinal > 0);
                p[(eixo + 1) % 3] += a;
                p[(eixo + 2) % 3] += b;
                p
            };
            let mut q = [canto(0, 0), canto(1, 0), canto(1, 1), canto(0, 1)];
            if sinal < 0 {
                q.reverse();
            }
            let [a, b, c, d] = q.map(|p| {
                *numero.entry(p).or_insert_with(|| {
                    m.posicoes.push(p.map(|x| x as f32));
                    m.posicoes.len() as u32 - 1
                })
            });
            m.triangulos.extend([[a, b, c], [a, c, d]]);
        }
    }
    m
}

pub const AZUL: [f32; 4] = [0.03, 0.08, 0.6, 1.0];
pub const VERMELHO: [f32; 4] = [0.6, 0.02, 0.02, 1.0];
pub const BEGE: [f32; 4] = [0.8, 0.52, 0.36, 1.0];

/// Pinta cada face com a cor que `qual` escolhe pelo meio dela.
pub fn pintar(cena: &mut Cena, cores: &[[f32; 4]], qual: &dyn Fn(DVec3) -> u16) {
    cena.materiais = (0..)
        .zip(cores)
        .map(|(i, &cor): (usize, _)| Material {
            nome: format!("cor {i}"),
            cor,
            imagem: None,
        })
        .collect();
    for m in cena.objetos.iter_mut().map(|o| &mut o.malha) {
        m.material = (0..m.triangulos.len())
            .map(|f| qual(m.cantos(f).map(DVec3::from).iter().sum::<DVec3>() / 3.0))
            .collect();
    }
}

/// Se o cubinho é de uma mão do boneco: palma de 4 mm e dois dedos de 6 mm, com 1 mm
/// de ar entre eles. A mão da direita da figura fica no -X.
fn da_mao([x, y, z]: [i32; 3]) -> bool {
    let x = if x < 0 { -x - 1 } else { x };
    let palma = (14..18).contains(&x) && (-3..3).contains(&y) && (14..19).contains(&z);
    let dedos = (18..24).contains(&x) && ((-3..-1).contains(&y) || (0..3).contains(&y));
    palma || (dedos && (15..18).contains(&z))
}

/// Um boneco de 27 mm feito de cubinhos, numa peça só, olhando para -Y: calça azul,
/// camisa vermelha de Z 8 a 20, cabeça, braços e mãos beges.
pub fn boneco_pintado() -> Cena {
    let cheio = |c: [i32; 3]| {
        let [x, y, z] = c;
        let bloco = |a: i32, b: i32, z0: i32, z1: i32| {
            (-a..a).contains(&x) && (-b..b).contains(&y) && (z0..z1).contains(&z)
        };
        let braco = (-14..14).contains(&x) && (-1..2).contains(&y) && (15..18).contains(&z);
        bloco(5, 3, 0, 8) || bloco(6, 4, 8, 20) || bloco(3, 3, 20, 27) || braco || da_mao(c)
    };
    let mut c = Cena::de("Figura", blocos([-24, -4, 0], [24, 4, 27], &cheio));
    pintar(&mut c, &[AZUL, VERMELHO, BEGE], &|p| {
        // O degrau de baixo da camisa está em Z = 8, junto da calça.
        let na_camisa = p.x.abs() <= 6.0 && (8.0..=20.0).contains(&p.z);
        let no_pescoco = p.z == 20.0 && p.x.abs() < 3.0 && p.y.abs() < 3.0;
        if na_camisa && !no_pescoco {
            1
        } else if p.z < 8.0 {
            0
        } else {
            2
        }
    });
    c
}

/// O mapa dele, com nome em cada parte. O de dentro vem antes do de fora, e quem já tem dono
/// não muda.
pub fn mapa_do_boneco(cena: &Cena) -> Result<Mapa, String> {
    let camisa = |p: DVec3| {
        let no_pescoco = p.z == 20.0 && p.x.abs() < 3.0 && p.y.abs() < 3.0;
        p.x.abs() <= 6.0 && (8.0..=20.0).contains(&p.z) && !no_pescoco
    };
    // A mão começa em 14 mm do meio, em volta de onde o braço entra nela.
    let mao = |x: f64, p: DVec3| {
        let no_braco = (-1.0..=2.0).contains(&p.y) && (15.0..=18.0).contains(&p.z);
        x > 14.0 || (x == 14.0 && !no_braco)
    };
    let braco = |x: f64| x > 6.0 && x < 14.0;
    type Vale<'a> = &'a (dyn Fn(DVec3) -> bool + Sync);
    let nomes: [(&str, Vale); 9] = [
        ("camisa > gola", &|p| camisa(p) && p.z == 20.0),
        ("camisa", &camisa),
        ("calça", &|p| p.z < 8.0),
        ("cabeça > cabelo", &|p| p.z == 27.0),
        ("cabeça", &|p| p.z > 20.0),
        ("mão direita", &|p| mao(-p.x, p)),
        ("mão esquerda", &|p| mao(p.x, p)),
        ("braço direito", &|p| braco(-p.x)),
        ("braço esquerdo", &|p| braco(p.x)),
    ];
    let t = Terreno::novo(cena);
    let mut mapa = Mapa::novo(&t)?;
    let mut achadas = mapa.achar(&t);
    for (nome, vale) in nomes {
        let area = t.onde(|i, f| vale(t.peles[i].centro(f)));
        mapa.nomear(&t, &mut achadas, nome, &area, "treino", false)
            .map_err(|e| format!("{nome}: {e}"))?;
    }
    Ok(mapa)
}
