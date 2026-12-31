//! O que os testes do motor e do comando dividem.

#![allow(dead_code)] // cada grupo usa só uma parte

use glam::{DAffine3, DQuat, DVec3};
use motor::Cena;
use serde_json::json;
use std::{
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

/// O texto precisa dizer tudo isto.
#[track_caller]
pub fn diz(texto: &(impl std::fmt::Display + ?Sized), partes: &[&str]) {
    let texto = texto.to_string();
    for p in partes {
        assert!(texto.contains(p), "falta \"{p}\" em:\n{texto}");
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

#[allow(unused_imports)]
pub use motor::boneco::{AZUL, BEGE, VERMELHO, blocos, boneco_pintado, pintar};

/// Um corpo torneado em volta de Z, fechado em cima e embaixo. `perfil` são os cantos dele,
/// `[raio, altura]`, de baixo para cima por fora.
pub fn torneada(perfil: &[[f64; 2]], lados: usize) -> motor::Malha {
    let mut m = motor::Malha::default();
    let n = lados as u32;
    for [r, z] in perfil {
        m.posicoes.extend((0..lados).map(|i| {
            let (s, c) = (i as f64 / lados as f64 * std::f64::consts::TAU).sin_cos();
            [(r * c) as f32, (r * s) as f32, *z as f32]
        }));
    }
    let k = perfil.len() as u32;
    let pontas = [perfil[0], perfil[k as usize - 1]];
    m.posicoes.extend(pontas.map(|p| [0.0, 0.0, p[1] as f32]));
    for i in 0..n {
        let j = (i + 1) % n;
        for a in 0..k - 1 {
            let (b, c) = (a * n, (a + 1) * n);
            let lado = [[b + i, b + j, c + j], [b + i, c + j, c + i]];
            m.triangulos.extend(lado);
        }
        let topo = (k - 1) * n;
        let tampas = [[j, i, k * n], [topo + i, topo + j, k * n + 1]];
        m.triangulos.extend(tampas);
    }
    m
}
