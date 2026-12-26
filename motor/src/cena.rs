use crate::Malha;
use glam::{DAffine3, DQuat, DVec3};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Tudo que um arquivo guarda: peças, materiais e imagens.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cena {
    pub objetos: Vec<Objeto>,
    pub materiais: Vec<Material>,
    pub imagens: Vec<Imagem>,
}

/// Uma peça. Posição, rotação e escala são em relação ao pai, se houver.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Objeto {
    pub nome: String,
    /// Sem triângulos, o objeto serve só para carregar os filhos.
    #[serde(skip)]
    pub malha: Malha,
    pub posicao: [f64; 3],
    /// Quaternion X, Y, Z, W, com tamanho 1.
    pub rotacao: [f64; 4],
    pub escala: [f64; 3],
    /// Posição do pai em `Cena::objetos`.
    pub pai: Option<usize>,
    pub grupo: Option<String>,
    pub visivel: bool,
    pub travado: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Material {
    pub nome: String,
    /// RGBA linear, de 0 a 1.
    pub cor: [f32; 4],
    /// Imagem da cor: posição em `Cena::imagens`.
    pub imagem: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Imagem {
    pub nome: String,
    /// Bytes do arquivo original (PNG, JPEG...), sem recomprimir.
    #[serde(skip)]
    pub dados: Vec<u8>,
}

impl Objeto {
    /// Peça na origem, sem giro nem escala, visível e destravada.
    pub fn novo(nome: impl Into<String>, malha: Malha) -> Self {
        Self {
            nome: nome.into(),
            malha,
            posicao: [0.0; 3],
            rotacao: [0.0, 0.0, 0.0, 1.0],
            escala: [1.0; 3],
            pai: None,
            grupo: None,
            visivel: true,
            travado: false,
        }
    }

    fn local(&self) -> DAffine3 {
        DAffine3::from_scale_rotation_translation(
            DVec3::from_array(self.escala),
            DQuat::from_array(self.rotacao),
            DVec3::from_array(self.posicao),
        )
    }
}

impl Material {
    pub fn novo(nome: impl Into<String>) -> Self {
        Self {
            nome: nome.into(),
            cor: [1.0; 4],
            imagem: None,
        }
    }
}

impl Imagem {
    /// Extensão certa para os bytes: `png`, `jpg` ou `None` se for outra coisa.
    pub fn tipo(&self) -> Option<&'static str> {
        if self.dados.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some("png")
        } else if self.dados.starts_with(b"\xff\xd8\xff") {
            Some("jpg")
        } else {
            None
        }
    }
}

impl Cena {
    /// Cena com uma peça só.
    pub fn de(nome: impl Into<String>, malha: Malha) -> Self {
        Self {
            objetos: vec![Objeto::novo(nome, malha)],
            ..Self::default()
        }
    }

    pub fn malhas(&self) -> impl Iterator<Item = &Malha> {
        self.objetos.iter().map(|o| &o.malha)
    }

    pub fn triangulos(&self) -> usize {
        self.objetos.iter().map(|o| o.malha.triangulos.len()).sum()
    }

    /// Diz o primeiro defeito que impede a cena de ser usada, se houver.
    pub fn verificar(&self) -> Result<(), String> {
        let mut nomes = HashSet::new();
        for (i, o) in self.objetos.iter().enumerate() {
            let erro = |m: &str| Err(format!("{}: {m}", o.nome));
            if o.nome.is_empty() {
                return Err(format!("objeto {i} está sem nome"));
            }
            if !nomes.insert(&o.nome) {
                return erro("nome repetido");
            }
            o.malha
                .verificar()
                .map_err(|m| format!("{}: {m}", o.nome))?;
            let mut contas = o.posicao.iter().chain(&o.rotacao).chain(&o.escala);
            if contas.any(|c| !c.is_finite()) || o.escala.contains(&0.0) {
                return erro("posição, rotação ou escala inválida");
            }
            if !DQuat::from_array(o.rotacao).is_normalized() {
                return erro("rotação não é um giro puro");
            }
            let limite = self.materiais.len();
            if o.malha.material.iter().any(|&m| usize::from(m) >= limite) {
                return erro("usa material que não existe");
            }
            // Subir mais vezes do que há objetos só acontece em círculo.
            let (mut pai, mut passos) = (o.pai, 0);
            while let Some(p) = pai {
                passos += 1;
                match self.objetos.get(p) {
                    None => return erro("o pai não existe"),
                    Some(_) if passos > self.objetos.len() => {
                        return erro("é pai de si mesmo, direto ou por outro objeto");
                    }
                    Some(q) => pai = q.pai,
                }
            }
        }
        for m in &self.materiais {
            if m.imagem.is_some_and(|i| i >= self.imagens.len()) {
                return Err(format!("material {}: imagem não existe", m.nome));
            }
            if m.cor.iter().any(|c| !(0.0..=1.0).contains(c)) {
                return Err(format!("material {}: cor fora de 0 a 1", m.nome));
            }
        }
        Ok(())
    }

    /// Leva um ponto do objeto para a cena, contando todos os pais.
    ///
    /// # Panics
    /// Se a cena não passar em [`Cena::verificar`].
    pub fn matriz(&self, objeto: usize) -> DAffine3 {
        let mut o = &self.objetos[objeto];
        let mut m = o.local();
        while let Some(p) = o.pai {
            o = &self.objetos[p];
            m = o.local() * m;
        }
        m
    }

    /// Malha do objeto já no lugar dela na cena.
    ///
    /// # Panics
    /// Se a cena não passar em [`Cena::verificar`].
    #[allow(clippy::cast_possible_truncation)]
    pub fn malha_no_lugar(&self, objeto: usize) -> Malha {
        let mut m = self.objetos[objeto].malha.clone();
        let matriz = self.matriz(objeto);
        if matriz == DAffine3::IDENTITY {
            return m;
        }
        for p in &mut m.posicoes {
            let q = matriz.transform_point3(DVec3::from_array(p.map(f64::from)));
            *p = q.to_array().map(|c| c as f32);
        }
        if matriz.matrix3.determinant() < 0.0 {
            // Espelhar vira a peça do avesso; trocar dois cantos desvira.
            m.triangulos.iter_mut().for_each(|t| t.swap(1, 2));
            m.uv.iter_mut().for_each(|t| t.swap(1, 2));
        }
        m
    }

    /// Só as peças visíveis e com triângulos, cada uma já no lugar dela. É a
    /// figura que se mede e se desenha.
    ///
    /// # Panics
    /// Se a cena não passar em [`Cena::verificar`].
    #[must_use]
    pub fn no_lugar(mut self) -> Self {
        let mut pecas = Vec::new();
        for i in 0..self.objetos.len() {
            let o = &self.objetos[i];
            if !o.visivel || o.malha.triangulos.is_empty() {
                continue;
            }
            let malha = if self.matriz(i) == DAffine3::IDENTITY {
                std::mem::take(&mut self.objetos[i].malha)
            } else {
                self.malha_no_lugar(i)
            };
            pecas.push(Objeto::novo(self.objetos[i].nome.clone(), malha));
        }
        self.objetos = pecas;
        self
    }

    /// Todas as peças com triângulos, até as escondidas, já no lugar. É o que a
    /// conferência compara.
    ///
    /// # Panics
    /// Se a cena não passar em [`Cena::verificar`].
    #[must_use]
    pub fn toda_no_lugar(&self) -> Self {
        let com_forma = |i: &usize| !self.objetos[*i].malha.triangulos.is_empty();
        let posta = |i: usize| Objeto {
            visivel: self.objetos[i].visivel,
            travado: self.objetos[i].travado,
            ..Objeto::novo(self.objetos[i].nome.clone(), self.malha_no_lugar(i))
        };
        Self {
            objetos: (0..self.objetos.len())
                .filter(com_forma)
                .map(posta)
                .collect(),
            materiais: self.materiais.clone(),
            imagens: self.imagens.clone(),
        }
    }

    /// Acha a peça pelo nome inteiro ou pelo fim dele, depois do ponto.
    pub fn peca(&self, nome: &str) -> Result<usize, String> {
        let serve = |n: &str| n == nome || n.strip_suffix(nome).is_some_and(|r| r.ends_with('.'));
        let exata = self.objetos.iter().position(|o| o.nome == nome);
        let achadas: Vec<usize> = (0..self.objetos.len())
            .filter(|&i| serve(&self.objetos[i].nome))
            .collect();
        match (exata, &achadas[..]) {
            (Some(i), _) | (None, &[i]) => Ok(i),
            _ => {
                let nomes: Vec<&str> = self.objetos.iter().map(|o| o.nome.as_str()).collect();
                let quantas = if achadas.is_empty() {
                    "não há"
                } else {
                    "há mais de uma"
                };
                Err(format!(
                    "{quantas} peça {nome}. Existem: {}",
                    nomes.join(", ")
                ))
            }
        }
    }

    /// O nome pedido ou, se já existir, ele com `.001`, `.002`...
    pub fn nome_livre(&self, nome: &str) -> String {
        let nome = if nome.trim().is_empty() {
            "objeto"
        } else {
            nome.trim()
        };
        let usado = |n: &str| self.objetos.iter().any(|o| o.nome == n);
        if !usado(nome) {
            return nome.into();
        }
        (1..)
            .map(|i| format!("{nome}.{i:03}"))
            .find(|n| !usado(n))
            .expect("sempre há um número livre")
    }
}
