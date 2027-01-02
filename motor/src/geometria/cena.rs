//! A cena: as peças, com lugar, pai, materiais e imagens.

use crate::{
    Malha,
    formula::{Formula, lisa::ComFio},
    operacoes::com_modificadores,
};
use glam::{DAffine3, DQuat, DVec3};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{borrow::Cow, collections::HashSet, sync::Arc};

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
    /// Como a peça é desenhada. Sem dizer, lisa.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sombra: Option<Sombra>,
    /// Arestas em que o desenho faz quina, pelos vértices da malha.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arestas_vivas: Vec<[u32; 2]>,
    /// A pilha de modificadores. A malha guardada é sempre a de antes deles.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modificadores: Vec<Modificador>,
    /// O lado que vai para a mesa. Sem dizer, o de baixo na figura.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mesa: Option<Mesa>,
    /// Feita de partes soltas de propósito, como um jogo de pinos.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub soltas: bool,
    /// Peça por fórmula: a malha é o que ela deu, e se refaz quando uma medida muda.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formula: Option<Box<Formula>>,
    /// Peça mista, ou figura com parte por fórmula: a malha de antes dos passos exatos. O
    /// arquivo guarda como mais um objeto.
    #[serde(skip)]
    pub casca: Option<Box<Objeto>>,
    /// Na cena já no lugar, em que a fórmula não vai: é o objeto real em que outra peça encaixa.
    /// Na guardada quem diz é a fórmula. Ver [`Objeto::e_real`].
    #[serde(skip)]
    pub real: bool,
    /// Na cena já no lugar, como refazer a peça sem o fio das roscas, para medir a parede.
    #[serde(skip)]
    pub com_fio: Option<Arc<ComFio>>,
}

/// O lado da peça que fica na mesa da impressora, nas medidas da própria peça.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mesa {
    /// Da peça para a mesa, com tamanho 1.
    pub normal: [f64; 3],
}

impl Mesa {
    /// O mesmo lado depois de a peça ir para onde `m` manda.
    #[must_use]
    pub fn levada(&self, m: &DAffine3) -> Self {
        let n = DVec3::from_array(self.normal);
        let normal = (m.matrix3.inverse().transpose() * n).normalize_or(n);
        Self {
            normal: normal.to_array(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sombra {
    Liso,
    Facetado,
    /// Quina onde as duas faces fazem mais do que tantos graus.
    Angulo(f64),
}

/// Uma operação que vale enquanto estiver na pilha, sem mexer na malha guardada.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Modificador {
    pub op: String,
    pub parametros: Value,
    pub ligado: bool,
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
            sombra: None,
            arestas_vivas: vec![],
            modificadores: vec![],
            mesa: None,
            soltas: false,
            formula: None,
            casca: None,
            real: false,
            com_fio: None,
        }
    }

    /// A peça sem os triângulos: só o nome, o lugar e o arranjo dela.
    #[must_use]
    pub fn sem_malha(&self) -> Self {
        Self {
            nome: self.nome.clone(),
            malha: Malha::default(),
            grupo: self.grupo.clone(),
            arestas_vivas: self.arestas_vivas.clone(),
            modificadores: self.modificadores.clone(),
            formula: self.formula.clone(),
            casca: None,
            com_fio: None,
            ..*self
        }
    }

    pub fn tem_modificador(&self) -> bool {
        self.modificadores.iter().any(|m| m.ligado)
    }

    /// Põe a peça onde `m` manda, em relação ao pai. Matriz que entorta é erro.
    pub fn por_em(&mut self, m: DAffine3) -> Result<(), String> {
        let (escala, giro, lugar) = m.to_scale_rotation_translation();
        let volta = DAffine3::from_scale_rotation_translation(escala, giro.normalize(), lugar);
        let folga = 1e-6 * (1.0 + m.matrix3.x_axis.abs().max_element());
        if !volta.abs_diff_eq(m, folga) {
            return Err(format!(
                "{} ficaria torta em relação ao pai: use antes aplicar_transformacao no pai",
                self.nome
            ));
        }
        self.escala = escala.to_array();
        self.rotacao = giro.normalize().to_array();
        self.posicao = lugar.to_array();
        Ok(())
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
            let vertices = o.malha.posicoes.len() as u32;
            if o.arestas_vivas.iter().flatten().any(|&v| v >= vertices) {
                return erro("aresta viva com vértice que não existe");
            }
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
            if let Some(c) = &o.casca {
                c.malha
                    .verificar()
                    .map_err(|m| format!("{}, casca: {m}", o.nome))?;
                if o.formula.is_none() {
                    return erro("tem casca, e falta a fórmula");
                }
                if c.malha.material.iter().any(|&m| usize::from(m) >= limite) {
                    return erro("a casca usa material que não existe");
                }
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

    /// Põe a peça onde `m` manda na cena, qualquer que seja o pai dela.
    pub fn por_na_cena(&mut self, objeto: usize, m: DAffine3) -> Result<(), String> {
        let pai = self.objetos[objeto].pai.map(|p| self.matriz(p));
        let local = pai.map_or(m, |p| p.inverse() * m);
        self.objetos[objeto].por_em(local)
    }

    /// Tira peças. Os filhos delas passam para `herda`, sem sair do lugar.
    pub fn tirar(&mut self, quais: &[usize], herda: Option<usize>) -> Result<(), String> {
        for i in 0..self.objetos.len() {
            if self.objetos[i].pai.is_some_and(|p| quais.contains(&p)) && !quais.contains(&i) {
                let m = self.matriz(i);
                self.objetos[i].pai = herda.filter(|&h| h != i);
                self.por_na_cena(i, m)?;
            }
        }
        let mut novo = Vec::new();
        let mut n = 0;
        for i in 0..self.objetos.len() {
            novo.push(n);
            n += usize::from(!quais.contains(&i));
        }
        let mut i = 0;
        self.objetos.retain(|_| {
            i += 1;
            !quais.contains(&(i - 1))
        });
        for o in &mut self.objetos {
            o.pai = o.pai.map(|p| novo[p]);
        }
        Ok(())
    }

    /// Malha do objeto já no lugar dela na cena.
    ///
    /// # Panics
    /// Se a cena não passar em [`Cena::verificar`].
    #[allow(clippy::cast_possible_truncation)]
    pub fn malha_no_lugar(&self, objeto: usize) -> Malha {
        self.levar_ao_lugar(objeto, self.objetos[objeto].malha.clone())
    }

    /// Leva para o lugar da peça uma malha que está nas medidas dela.
    pub(crate) fn levar_ao_lugar(&self, objeto: usize, mut m: Malha) -> Malha {
        levar_malha(&self.matriz(objeto), &mut m);
        m
    }

    /// Só as peças visíveis e com triângulos, cada uma já no lugar dela. É a
    /// figura que se mede, se desenha e se imprime: o objeto real em que ela encaixa fica fora.
    ///
    /// # Panics
    /// Se a cena não passar em [`Cena::verificar`].
    #[must_use]
    pub fn no_lugar(self) -> Self {
        let mut c = self.no_lugar_com_reais();
        c.largar_reais();
        c
    }

    /// Como [`Cena::no_lugar`], com os objetos reais, marcados.
    ///
    /// # Panics
    /// Se a cena não passar em [`Cena::verificar`].
    #[must_use]
    pub fn no_lugar_com_reais(mut self) -> Self {
        // A pilha já aplicada muda a peça depois da fórmula: o fio dela não sai refazendo a conta.
        let com_pilha: Vec<bool> = (self.objetos.iter()).map(Objeto::tem_modificador).collect();
        if let Ok(Cow::Owned(pronta)) = com_modificadores(&self) {
            self = pronta;
        }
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
            let real = self.objetos[i].e_real();
            let matriz = self.matriz(i);
            let tira = !real && com_pilha.get(i) == Some(&false);
            pecas.push(Objeto {
                com_fio: tira
                    .then(|| ComFio::tirar(&mut self.objetos[i], matriz))
                    .flatten(),
                sombra: self.objetos[i].sombra,
                arestas_vivas: self.objetos[i].arestas_vivas.clone(),
                mesa: self.objetos[i].mesa.map(|x| x.levada(&matriz)),
                soltas: self.objetos[i].soltas,
                real,
                ..Objeto::novo(self.objetos[i].nome.clone(), malha)
            });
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
        // Pilha que não dá certo é recusada antes de entrar na figura.
        if let Ok(Cow::Owned(pronta)) = com_modificadores(self) {
            return pronta.so_no_lugar();
        }
        self.so_no_lugar()
    }

    fn so_no_lugar(&self) -> Self {
        let com_forma = |i: &usize| !self.objetos[*i].malha.triangulos.is_empty();
        let posta = |i: usize| Objeto {
            visivel: self.objetos[i].visivel,
            travado: self.objetos[i].travado,
            mesa: self.objetos[i].mesa.map(|x| x.levada(&self.matriz(i))),
            soltas: self.objetos[i].soltas,
            real: self.objetos[i].e_real(),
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

    /// Material sem cor nem imagem, para peça nova não sair com a pintura das outras.
    /// `None` se a cena não tem materiais: aí não há o que confundir.
    pub fn neutro(&mut self) -> Option<u16> {
        if self.materiais.is_empty() {
            return None;
        }
        let novo = Material::novo("neutro");
        let ja = self.materiais.iter().position(|m| *m == novo);
        let i = ja.unwrap_or_else(|| {
            self.materiais.push(novo);
            self.materiais.len() - 1
        });
        u16::try_from(i).ok()
    }

    /// Tira os materiais e as imagens que nenhuma peça usa.
    pub fn so_o_usado(&mut self) {
        let mut usados = vec![false; self.materiais.len()];
        let cascas = self.objetos.iter().filter_map(|o| o.casca.as_deref());
        for o in self.objetos.iter().chain(cascas) {
            o.malha
                .material
                .iter()
                .for_each(|&m| usados[usize::from(m)] = true);
            if let (true, Some(u)) = (o.malha.material.is_empty(), usados.first_mut()) {
                *u = true;
            }
        }
        let novo = |usados: &[bool]| -> Vec<usize> {
            let mut n = 0;
            let l = usados.iter().map(|&u| (n, n += usize::from(u)).0);
            l.collect()
        };
        let para = novo(&usados);
        let trocar = |m: &mut u16| *m = para[usize::from(*m)] as u16;
        for o in &mut self.objetos {
            o.malha.material.iter_mut().for_each(trocar);
            if let Some(c) = &mut o.casca {
                c.malha.material.iter_mut().for_each(trocar);
            }
        }
        let mut l = usados.iter();
        self.materiais.retain(|_| *l.next().unwrap_or(&true));
        let mut usadas = vec![false; self.imagens.len()];
        self.materiais
            .iter()
            .filter_map(|m| m.imagem)
            .for_each(|i| usadas[i] = true);
        let para = novo(&usadas);
        for m in &mut self.materiais {
            m.imagem = m.imagem.map(|i| para[i]);
        }
        let mut l = usadas.iter();
        self.imagens.retain(|_| *l.next().unwrap_or(&true));
    }

    /// Acha a peça pelo nome inteiro ou pelo fim dele, depois do ponto.
    pub fn peca(&self, nome: &str) -> Result<usize, String> {
        if self.objetos.is_empty() {
            return Err(crate::arquivos::SEM_PECA.into());
        }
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

/// Põe a malha onde `matriz` manda.
pub(crate) fn levar_malha(matriz: &DAffine3, m: &mut Malha) {
    if *matriz == DAffine3::IDENTITY {
        return;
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
}
