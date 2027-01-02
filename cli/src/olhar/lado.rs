//! A imagem de antes e depois: as mesmas vistas de cada figura, uma linha para cada uma. Mudança
//! pequena ganha um close, e peça separada aparece também afastada. Quando a cor muda, as duas
//! aparecem com a cor delas.

use super::ver::{enquadrar, rotulo, so_forma};
use glam::DVec3;
use motor::{
    Camera, Cena, Malha,
    conferencia::onde_mudou_a_cor,
    desenho::{Desenhista, Pedido, Pintura},
    formas::juntar,
    tela::{Tela, montar as juntar_imagens},
};
use std::{collections::BTreeSet, path::Path};

const VISTAS: usize = 3;
const LADO: usize = super::lado_padrao(500);
/// Mudança menor do que esta parte da figura quase não se vê nela inteira.
const PEQUENA: f64 = 0.25;
/// Mudança mais longe do meio do que esta parte da figura é de um lado só.
const DE_UM_LADO: f64 = 0.03;
/// Quanto cada peça se afasta do meio da figura, em parte do tamanho dela.
const AFASTA: f64 = 0.35;

/// Como desenhar.
#[derive(Clone, Copy, Debug, Default)]
pub struct Jeito {
    /// Sem a sombra que uma parte joga na outra.
    pub sem_sombra: bool,
    /// Com o que ajuda a ver a mudança: o close e as peças afastadas.
    pub ajudar: bool,
}

impl Jeito {
    /// O do antes e depois de um pedido.
    pub fn de_pedido(sem_sombra: bool) -> Self {
        Self {
            sem_sombra,
            ajudar: true,
        }
    }
}

/// Desenha o antes e o depois de um pedido, e diz onde ficou.
pub fn antes_e_depois(
    [antes, depois]: [Cena; 2],
    destino: &Path,
    sem_sombra: bool,
) -> Result<String, String> {
    let l = vec![("antes".into(), antes), ("depois".into(), depois)];
    lado_a_lado(l, destino, Jeito::de_pedido(sem_sombra))?;
    Ok(format!("imagem {}", destino.display()))
}

/// Cada ponto da figura, para achar os que só uma das duas tem.
fn pontos(c: &Cena) -> BTreeSet<[u32; 3]> {
    let l = c.malhas().flat_map(|m| &m.posicoes);
    l.map(|p| p.map(f32::to_bits)).collect()
}

/// Dois cantos opostos da caixa em volta de tudo.
type Caixa = [DVec3; 2];

fn em_volta(l: impl Iterator<Item = DVec3>) -> Option<Caixa> {
    l.fold(None, |c: Option<Caixa>, p| {
        Some(c.map_or([p, p], |[a, b]| [a.min(p), b.max(p)]))
    })
}

fn inteira(c: &Cena) -> Option<Caixa> {
    let l = c.malhas().map(Malha::medir);
    em_volta(l.flat_map(|t| [DVec3::from(t.minimo), DVec3::from(t.maximo)]))
}

/// O que mudou de uma figura para a outra.
#[derive(Default)]
struct Mudou {
    onde: Option<Caixa>,
    cor: bool,
}

impl Mudou {
    fn achar(antes: &Cena, depois: &Cena) -> Result<Self, String> {
        let (a, b) = (pontos(antes), pontos(depois));
        let forma = a.symmetric_difference(&b);
        let forma = forma.map(|p| DVec3::from(p.map(|x| f64::from(f32::from_bits(x)))));
        let cor = onde_mudou_a_cor(antes, depois)?;
        Ok(Self {
            cor: !cor.is_empty(),
            onde: em_volta(forma.chain(cor)),
        })
    }

    /// O meio e o raio da mudança, se ela for pequena perto da figura.
    fn pequena(&self, figura: Caixa) -> Option<(DVec3, f64)> {
        let [min, max] = self.onde?;
        let (mudou, inteira) = (
            (max - min).max_element(),
            (figura[1] - figura[0]).max_element(),
        );
        let raio = (mudou * 0.75).max(inteira * 0.05);
        (mudou < inteira * PEQUENA).then(|| ((min + max) / 2.0, raio))
    }

    /// As vistas: a do meio olha do lado em que a mudança está.
    fn cameras(&self, figura: Option<Caixa>) -> Result<Vec<Camera>, String> {
        let na_direita = self.onde.zip(figura).is_some_and(|(m, f)| {
            let meio = |c: Caixa| (c[0].x + c[1].x) / 2.0;
            meio(m) < meio(f) - (f[1] - f[0]).max_element() * DE_UM_LADO
        });
        let lado = if na_direita { "tq_dir" } else { "tq_esq" };
        let l = ["frente", lado, "costas"].into_iter();
        l.map(|v| Camera::da_vista(v, DVec3::ZERO)).collect()
    }
}

/// As mesmas peças, longe umas das outras.
fn afastadas(c: &Cena) -> Cena {
    let mut c = c.clone();
    let meio = |m: &Malha| {
        let t = m.medir();
        (DVec3::from(t.minimo) + DVec3::from(t.maximo)) / 2.0
    };
    let l: Vec<DVec3> = c.malhas().map(meio).collect();
    let todas = l.iter().sum::<DVec3>() / l.len().max(1) as f64;
    let tamanho = c.malhas().map(Malha::medir).fold(0.0_f64, |m, t| {
        m.max((DVec3::from(t.maximo) - DVec3::from(t.minimo)).max_element())
    });
    for (o, m) in c.objetos.iter_mut().zip(l) {
        let anda = (m - todas).normalize_or(DVec3::Z) * tamanho * AFASTA;
        for p in &mut o.malha.posicoes {
            *p = (DVec3::from(p.map(f64::from)) + anda).as_vec3().to_array();
        }
    }
    c
}

/// Uma linha de vistas da mesma figura.
fn linha(nome: &str, cena: &Cena, l: &[Camera], pedido: &Pedido) -> Result<Vec<Tela>, String> {
    let d = Desenhista::novo(cena, pedido)?;
    let uma = |c: &Camera| {
        let mut t = d.desenhar(c, pedido, "")?;
        // Sem arquivo por trás, o comando `ponto` não teria o que abrir.
        t.janelas.clear();
        rotulo(&mut t, &format!("{nome} · {}", c.titulo()));
        Ok(t)
    };
    l.iter().map(uma).collect()
}

pub fn lado_a_lado(cenas: Vec<(String, Cena)>, destino: &Path, j: Jeito) -> Result<(), String> {
    let postas = cenas.into_iter().map(|(n, c)| (n, c.no_lugar()));
    let mut postas: Vec<(String, Cena)> = postas.collect();
    // Quem começou do zero não tem um antes para desenhar.
    if postas.iter().any(|c| c.1.triangulos() > 0) {
        postas.retain(|c| c.1.triangulos() > 0);
    }
    let mudou = match &postas[..] {
        [(_, antes), (_, depois)] if j.ajudar => Mudou::achar(antes, depois)?,
        _ => Mudou::default(),
    };
    let pedido = Pedido {
        sem_sombra: j.sem_sombra,
        pintura: if mudou.cor {
            Pintura::Textura
        } else {
            Pintura::Cinza
        },
        ..Pedido::default()
    };
    let figura = postas.last().and_then(|c| inteira(&c.1));
    // A câmera precisa caber todas: uma delas pode ser maior que a primeira.
    let mut longe = mudou.cameras(figura)?;
    let todas = postas.iter().flat_map(|c| c.1.malhas());
    let todas: Vec<Malha> = todas.map(|m| so_forma(m.clone())).collect();
    enquadrar(
        &mut longe,
        &Cena::de("todas", juntar(&todas)),
        None,
        None,
        LADO,
    );
    drop(todas);
    let mut l = Vec::new();
    for (nome, cena) in &postas {
        l.extend(linha(nome, cena, &longe, &pedido)?);
    }
    if let ([(_, antes), (_, depois)], true) = (&postas[..], j.ajudar) {
        if let Some(perto) = figura.and_then(|f| mudou.pequena(f)) {
            let mut c = mudou.cameras(figura)?;
            enquadrar(&mut c, depois, Some(perto), None, LADO);
            l.extend(linha("antes, de perto", antes, &c, &pedido)?);
            l.extend(linha("depois, de perto", depois, &c, &pedido)?);
        }
        if depois.objetos.len() > antes.objetos.len() {
            let abertas = afastadas(depois);
            let mut c = mudou.cameras(figura)?;
            enquadrar(&mut c, &abertas, None, None, LADO);
            l.extend(linha("peças afastadas", &abertas, &c, &pedido)?);
        }
    }
    juntar_imagens(&l, VISTAS)?.gravar(destino)
}
