//! De onde se olha a figura, e a conta entre ponto da figura e ponto da imagem.

use glam::DVec3;
use serde::{Deserialize, Serialize};

/// Vistas com nome: para onde a câmera olha. O lado é sempre o da figura, que
/// olha para -Y e tem a direita em -X.
pub const VISTAS: [(&str, &str, [f64; 3]); 11] = [
    ("frente", "FRENTE", [0.0, 1.0, 0.0]),
    ("costas", "COSTAS", [0.0, -1.0, 0.0]),
    ("direita", "DIREITA DA FIGURA (-X)", [1.0, 0.0, 0.0]),
    ("esquerda", "ESQUERDA DA FIGURA (+X)", [-1.0, 0.0, 0.0]),
    ("topo", "TOPO (COSTAS EM CIMA)", [0.0, 0.0, -1.0]),
    ("baixo", "BAIXO", [0.0, 0.0, 1.0]),
    ("tq_esq", "3/4 FRENTE-ESQUERDA", [-0.68, 0.68, -0.28]),
    ("tq_dir", "3/4 FRENTE-DIREITA", [0.68, 0.68, -0.28]),
    (
        "tq_costas_esq",
        "3/4 COSTAS-ESQUERDA",
        [-0.68, -0.68, -0.28],
    ),
    ("tq_costas_dir", "3/4 COSTAS-DIREITA", [0.68, -0.68, -0.28]),
    ("sob_frente", "FRENTE DE BAIXO", [0.0, 0.8, 0.6]),
];

/// Câmera reta (sem perspectiva) ou com perspectiva.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Camera {
    pub vista: String,
    /// Ponto da figura que cai no meio da imagem, em mm.
    pub centro: [f64; 3],
    /// Para onde a câmera olha.
    pub frente: [f64; 3],
    pub direita: [f64; 3],
    pub cima: [f64; 3],
    /// Tamanho de um ponto da imagem, em mm, na altura do centro.
    pub mm_por_ponto: f64,
    pub largura: usize,
    pub altura: usize,
    /// Do olho até o centro, em mm. Sem isso a câmera é reta.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distancia: Option<f64>,
}

impl Camera {
    /// Olhando na direção dada, com Z para cima (ou Y, no topo e embaixo).
    pub fn nova(vista: &str, direcao: DVec3, centro: DVec3) -> Result<Self, String> {
        let f = direcao
            .try_normalize()
            .ok_or("a direção da câmera não pode ser zero")?;
        let cima = if f.z.abs() > 0.999 {
            DVec3::Y
        } else {
            DVec3::Z
        };
        let r = f.cross(cima).normalize();
        Ok(Self {
            vista: vista.into(),
            centro: centro.to_array(),
            frente: f.to_array(),
            direita: r.to_array(),
            cima: r.cross(f).to_array(),
            mm_por_ponto: 1.0,
            largura: 1,
            altura: 1,
            distancia: None,
        })
    }

    /// Uma das [`VISTAS`].
    pub fn da_vista(nome: &str, centro: DVec3) -> Result<Self, String> {
        let v = VISTAS.iter().find(|v| v.0 == nome).ok_or_else(|| {
            let nomes: Vec<_> = VISTAS.iter().map(|v| v.0).collect();
            format!("não conheço a vista {nome}. Existem: {}", nomes.join(", "))
        })?;
        Self::nova(nome, DVec3::from(v.2), centro)
    }

    pub fn titulo(&self) -> &str {
        VISTAS
            .iter()
            .find(|v| v.0 == self.vista)
            .map_or("DIREÇÃO LIVRE", |v| v.1)
    }

    /// Os eixos de quem olha: direita da tela, cima e para o olho.
    pub fn base(&self) -> glam::DMat3 {
        let (_, x, y, frente) = self.eixos();
        glam::DMat3::from_cols(x, y, -frente)
    }

    fn eixos(&self) -> (DVec3, DVec3, DVec3, DVec3) {
        (
            self.centro.into(),
            self.direita.into(),
            self.cima.into(),
            self.frente.into(),
        )
    }

    /// Onde o ponto cai: coluna, linha e profundidade em mm a partir do centro.
    /// `None` quando ele está atrás do olho.
    pub fn projetar(&self, p: DVec3) -> Option<DVec3> {
        let (c, r, u, f) = self.eixos();
        let v = p - c;
        let z = v.dot(f);
        let escala = match self.distancia {
            None => 1.0,
            Some(d) if z + d > d * 1e-3 => d / (z + d),
            Some(_) => return None,
        } / self.mm_por_ponto;
        Some(DVec3::new(
            v.dot(r) * escala + self.largura as f64 / 2.0,
            self.altura as f64 / 2.0 - v.dot(u) * escala,
            z,
        ))
    }

    /// Ponto do espaço numa coluna, linha e profundidade: o contrário de
    /// [`Camera::projetar`].
    pub fn ponto(&self, x: f64, y: f64, profundidade: f64) -> DVec3 {
        let (c, r, u, f) = self.eixos();
        let escala = self.distancia.map_or(1.0, |d| (profundidade + d) / d) * self.mm_por_ponto;
        c + f * profundidade
            + r * ((x - self.largura as f64 / 2.0) * escala)
            + u * ((self.altura as f64 / 2.0 - y) * escala)
    }

    /// Origem e direção do raio que passa por um ponto da imagem.
    pub fn raio(&self, x: f64, y: f64) -> (DVec3, DVec3) {
        const LONGE: f64 = 1e4;
        match self.distancia {
            None => (self.ponto(x, y, -LONGE), self.frente.into()),
            Some(d) => {
                let olho = DVec3::from(self.centro) - DVec3::from(self.frente) * d;
                (olho, (self.ponto(x, y, 0.0) - olho).normalize())
            }
        }
    }
}

impl Camera {
    /// Mostra a figura inteira numa imagem de `largura` × `altura`, com folga em
    /// volta. Com `graus` a câmera tem perspectiva, com esse ângulo de abertura.
    pub fn enquadrar(
        &mut self,
        cena: &crate::Cena,
        largura: usize,
        altura: usize,
        graus: Option<f64>,
    ) {
        const FOLGA: f64 = 1.08;
        (self.largura, self.altura) = (largura, altura);
        self.distancia = None;
        self.mm_por_ponto = 1.0;
        // Com perspectiva o tamanho depende da distância: duas voltas resolvem.
        for volta in 0..if graus.is_some() { 4 } else { 1 } {
            let (mut min, mut max) = (DVec3::INFINITY, DVec3::NEG_INFINITY);
            for p in cena.objetos.iter().flat_map(|o| &o.malha.posicoes) {
                if let Some(q) = self.projetar(DVec3::from(p.map(f64::from))) {
                    min = min.min(q);
                    max = max.max(q);
                }
            }
            if !min.is_finite() {
                return;
            }
            let meio = (min + max) / 2.0;
            let fundo = if volta == 0 { meio.z } else { 0.0 };
            self.centro = self.ponto(meio.x, meio.y, fundo).to_array();
            let tamanho = (max - min) * FOLGA;
            self.mm_por_ponto *= (tamanho.x / largura as f64)
                .max(tamanho.y / altura as f64)
                .max(1e-9);
            self.distancia = graus.map(|g| {
                let lado = self.mm_por_ponto * largura.max(altura) as f64;
                lado / 2.0 / (g.to_radians() / 2.0).tan()
            });
        }
    }

    /// Largura e altura da figura nesta vista, em mm.
    pub fn tamanho_visto(&self, cena: &crate::Cena) -> [f64; 2] {
        let (_, r, u, _) = self.eixos();
        let mut l = [[f64::INFINITY, f64::NEG_INFINITY]; 2];
        for p in cena.objetos.iter().flat_map(|o| &o.malha.posicoes) {
            let p = DVec3::from(p.map(f64::from));
            for (l, v) in l.iter_mut().zip([p.dot(r), p.dot(u)]) {
                *l = [l[0].min(v), l[1].max(v)];
            }
        }
        l.map(|l| l[1] - l[0])
    }
}
