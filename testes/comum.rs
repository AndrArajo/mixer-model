//! O que os testes do motor e do comando dividem.

#![allow(dead_code)] // cada grupo usa só uma parte

use glam::{DAffine3, DQuat, DVec3};
use motor::{Cena, Malha, Material};
use serde_json::json;
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

/// Pasta própria do teste, que some no fim dele.
pub struct Pasta(pub PathBuf);

impl Pasta {
    pub fn nova(nome: &str) -> Self {
        let p = std::env::temp_dir().join(format!("mixer-{}-{nome}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Self(p)
    }

    pub fn com(&self, nome: &str, dados: impl AsRef<[u8]>) -> PathBuf {
        let p = self.0.join(nome);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, dados).unwrap();
        p
    }

    /// Caminho de um arquivo daqui, em texto.
    pub fn em(&self, nome: &str) -> String {
        self.0.join(nome).to_str().unwrap().to_owned()
    }
}

impl Drop for Pasta {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// O erro precisa dizer isto.
#[track_caller]
pub fn recusou<T>(r: Result<T, String>, diz: &str) {
    match r {
        Ok(_) => panic!("devia recusar com: {diz}"),
        Err(e) => assert!(e.contains(diz), "esperava \"{diz}\", veio \"{e}\""),
    }
}

/// Algum dos textos precisa dizer isto.
#[track_caller]
pub fn consta(l: &[String], diz: &str) {
    assert!(
        l.iter().any(|t| t.contains(diz)),
        "falta \"{diz}\" em {l:?}"
    );
}

/// Grava a cena como o `conversor/converter.py` grava uma versão. Devolve a pasta.
pub fn gravar_versao(casos: &Path, nome: &str, cena: &Cena) -> PathBuf {
    let pasta = casos.join("versoes").join(nome);
    fs::create_dir_all(&pasta).unwrap();
    fs::create_dir_all(casos.join("imagens")).unwrap();
    let mut imagens = Vec::new();
    for (i, img) in cena.imagens.iter().enumerate() {
        let arquivo = format!("{nome}_{i}.png");
        fs::write(casos.join("imagens").join(&arquivo), &img.dados).unwrap();
        imagens.push(json!({"nome": img.nome, "arquivo": arquivo}));
    }
    let materiais: Vec<_> = cena
        .materiais
        .iter()
        .map(|m| {
            let imagem = m.imagem.map(|i| &cena.imagens[i].nome);
            json!({"nome": m.nome, "cor": m.cor, "imagem_cor": imagem})
        })
        .collect();
    let mut objetos = Vec::new();
    for (i, o) in cena.objetos.iter().enumerate() {
        let (m, d) = (&o.malha, o.malha.medir());
        let mut b = Vec::new();
        m.posicoes
            .as_flattened()
            .iter()
            .for_each(|v| b.extend(v.to_le_bytes()));
        m.triangulos
            .as_flattened()
            .iter()
            .for_each(|v| b.extend(v.to_le_bytes()));
        for t in 0..m.triangulos.len() {
            b.extend(m.material.get(t).copied().unwrap_or(0).to_le_bytes());
        }
        let uv = m.uv.as_flattened().as_flattened();
        uv.iter().for_each(|v| b.extend(v.to_le_bytes()));
        fs::write(pasta.join(format!("{i}.bin")), b).unwrap();
        let matriz = DAffine3::from_scale_rotation_translation(
            DVec3::from(o.escala),
            DQuat::from_array(o.rotacao),
            DVec3::from(o.posicao),
        );
        let linha = |l: usize| [0, 1, 2, 3].map(|c| glam::DMat4::from(matriz).col(c)[l]);
        objetos.push(json!({
            "nome": o.nome, "arquivo": format!("{i}.bin"),
            "vertices": m.posicoes.len(), "triangulos": m.triangulos.len(),
            "uv": (!m.uv.is_empty()).then_some("UVMap"),
            "materiais": materiais, "visivel": o.visivel,
            "matriz": [linha(0), linha(1), linha(2), linha(3)],
            "conferencia": {
                "minimo": d.minimo, "maximo": d.maximo, "area": d.area, "volume": d.volume,
            },
        }));
    }
    let versao = json!({"formato": 2, "objetos": objetos, "imagens": imagens});
    fs::write(pasta.join("versao.json"), versao.to_string()).unwrap();
    pasta
}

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
