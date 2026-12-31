//! A conferência de duas peças que acabaram de ser separadas ou encaixadas: fechadas, com o
//! mesmo volume somado, com a folga pedida e com caminho para montar.

use super::{amostras, caminho::sair, entre::cruza, fatia};
use crate::{Arvore, Cena, Malha, Vizinhanca, contrato::Uso, verbos::Par};
use glam::DVec3;
use rayon::prelude::*;
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Conjunto {
    pub pecas: [String; 2],
    /// Volume de tudo, antes e depois, em mm³.
    pub volume_mm3: [f64; 2],
    /// O vão típico entre as faces em que as duas se encontram. `None` quando nenhuma se encara.
    pub vao_mm: Option<f64>,
    pub contato_mm2: f64,
    pub cruza_mm3: f64,
    /// Para onde a segunda sai.
    pub sai_por: Option<[f64; 3]>,
    /// O que está errado. Vazio: serve.
    pub motivos: Vec<String>,
}

impl Conjunto {
    pub fn em_texto(&self) -> String {
        let [a, b] = self.volume_mm3.map(|v| v / 1000.0);
        let mut l = vec![
            "2 peças fechadas".to_owned(),
            format!("volume somado {b:.2} de {a:.2} cm³"),
        ];
        if let Some(v) = self.vao_mm {
            l.push(format!("vão {v:.2} mm em {:.0} mm²", self.contato_mm2));
        }
        if let Some([x, y, z]) = self.sai_por {
            l.push(format!("{} sai por {x:.2},{y:.2},{z:.2}", self.pecas[1]));
        }
        l.join(" · ")
    }
}

/// Quanto o volume somado pode fugir do esperado, como parte da peça menor.
const FOGE: f64 = 0.01;
/// Ponto a menos disto da superfície de antes, em mm, já existia.
const JA_HAVIA: f64 = 0.02;
/// Distância entre os pontos medidos nas faces novas, em mm.
const PASSO: f64 = 0.5;

fn volume(c: &Cena) -> f64 {
    let l = c.objetos.iter().filter(|o| !o.soltas);
    l.map(|o| o.malha.medir().volume).sum()
}

fn abertas(m: &Malha) -> usize {
    let v = Vizinhanca::nova(m);
    v.arestas().iter().filter(|a| a.e_borda()).count()
}

/// Os vãos das faces de `de` que não havia em `antes` até a peça `para`, com a área de cada
/// ponto.
fn vaos(de: &Arvore, para: &Arvore, antes: &[Arvore], alcance: f64) -> Vec<(f64, f64)> {
    let l = amostras(de, PASSO, |_| true);
    let um = |p: &super::Amostra| {
        if antes.iter().any(|a| a.mais_perto(p.p, JA_HAVIA).is_some()) {
            return None;
        }
        let q = para.mais_perto(p.p, alcance)?;
        (para.normal(q.face).dot(p.n) < -0.5).then_some((q.distancia, p.area))
    };
    l.par_iter().filter_map(um).collect()
}

/// Confere o par. As duas cenas vêm de [`Cena::toda_no_lugar`].
pub fn conferir(antes: &Cena, depois: &Cena, par: &Par, uso: &Uso) -> Result<Conjunto, String> {
    let [i, j] = [depois.peca(&par.pecas[0])?, depois.peca(&par.pecas[1])?];
    let malhas = [&depois.objetos[i].malha, &depois.objetos[j].malha];
    let mut motivos = Vec::new();
    let havia: usize = antes.malhas().map(abertas).sum();
    for (nome, m) in par.pecas.iter().zip(malhas) {
        let n = abertas(m);
        if n > havia {
            motivos.push(format!("{nome} ficou aberta em {n} arestas"));
        }
    }
    let arvores = malhas.map(Arvore::nova);
    let velhas = antes.malhas().filter(|_| par.cortado);
    let velhas: Vec<Arvore> = velhas.map(Arvore::nova).collect();
    let c = &uso.encaixes.conferir;
    let alcance = c.em_volta().max(par.vao_mm * 2.0);
    let mut l = vaos(&arvores[1], &arvores[0], &velhas, alcance);
    let contato_mm2: f64 = l.iter().map(|x| x.1).sum();
    let vao_mm = (!l.is_empty()).then(|| fatia(&mut l, 0.5));
    if vao_mm.is_none() {
        motivos.push(format!(
            "não achei as faces do corte a menos de {alcance:.1} mm uma da outra"
        ));
    }
    // A faixa do tipo anda junto com o vão pedido.
    let anda = par.vao_mm - uso.encaixes.folga(&par.tipo, &uso.perfil)?;
    let [menor, maior] = uso
        .encaixes
        .aceita(&par.tipo, &uso.perfil)?
        .map(|f| f + anda);
    if let Some(v) = vao_mm.filter(|v| *v < menor || *v > maior) {
        motivos.push(format!(
            "o vão entre as faces ficou com {v:.2} mm, e o pedido foi {} (aceita de {menor:.2} a \
             {maior:.2})",
            par.vao_mm
        ));
    }
    let (cruza_mm3, _) = cruza(arvores.each_ref());
    if cruza_mm3 > c.cruza_max_mm3 {
        motivos.push(format!(
            "as duas dividem {cruza_mm3:.1} mm³, e o máximo é {}",
            c.cruza_max_mm3
        ));
    }
    let volume_mm3 = [volume(antes), volume(depois)];
    let falta = volume_mm3[0] - volume_mm3[1];
    let espera = par.tirado_mm3 + contato_mm2 * par.vao_mm;
    let menor = malhas
        .map(|m| m.medir().volume.abs())
        .into_iter()
        .fold(f64::MAX, f64::min);
    if (falta - espera).abs() > (menor * FOGE).max(1.0) {
        motivos.push(format!(
            "o volume somado mudou {falta:.0} mm³, e o corte explica {espera:.0}"
        ));
    }
    let s = sair(depois, j, &[i], par.eixo, None, c)?;
    if !s.sai {
        motivos.push(s.em_texto());
    }
    Ok(Conjunto {
        pecas: par.pecas.clone(),
        volume_mm3,
        vao_mm,
        contato_mm2,
        cruza_mm3,
        sai_por: s.sai.then(|| {
            let fim = s.caminho.last().map_or(DVec3::ZERO, |p| DVec3::from(*p));
            fim.normalize_or_zero().to_array()
        }),
        motivos,
    })
}
