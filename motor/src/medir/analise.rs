//! A análise completa de uma figura, peça por peça.

use crate::{
    Arvore, Cena, Mancha, Vizinhanca,
    defeitos::{Casca, Cascas, Defeitos, Grupos, Papel, cruzamentos},
    grade::manchas,
    impressao::{Apoio, Balanco, Espessura, Parede, Perfil, balanco_e_apoio},
};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Muda quando a conta muda, para a análise guardada não valer mais.
pub const VERSAO: u32 = 2;

/// Casca solta com menos volume que isto, em mm³, não vira plástico: um cubinho de
/// 0,2 mm tem 0,008.
const FARELO: f64 = 0.01;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Relatorio {
    pub versao: u32,
    pub perfil: String,
    pub pecas: Vec<Peca>,
    /// O que impede de imprimir.
    pub impede: Vec<String>,
    pub avisos: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Peca {
    pub nome: String,
    pub vertices: usize,
    pub triangulos: usize,
    pub minimo: [f64; 3],
    pub maximo: [f64; 3],
    pub area_mm2: f64,
    pub defeitos: Defeitos,
    pub cascas: usize,
    /// As doze maiores.
    pub maiores_cascas: Vec<Casca>,
    /// Cascas que não encostam no resto da peça nem estão dentro dela.
    pub cascas_no_ar: usize,
    /// Cascas soltas pequenas demais para imprimir.
    pub farelos: usize,
    pub faces_que_se_cruzam: usize,
    pub cruzamentos: Vec<Mancha>,
    pub parede: Parede,
    pub balanco: Balanco,
    pub apoio: Apoio,
}

/// O que a imagem de problemas precisa e o relatório não guarda, por peça.
#[derive(Clone, Debug)]
pub struct Detalhe {
    /// Em cada vértice, em mm.
    pub espessura: Vec<f32>,
    /// Faces que se cruzam.
    pub cruzam: Vec<u32>,
}

impl Detalhe {
    pub fn medir(m: &crate::Malha) -> Self {
        let arvore = Arvore::nova(m);
        let mut cruzam = cruzamentos(&arvore).into_flattened();
        cruzam.sort_unstable();
        cruzam.dedup();
        let cascas = Cascas::nova(&arvore);
        Self {
            espessura: Espessura::nova(&arvore, &cascas).em_todos(),
            cruzam,
        }
    }
}

/// `cena` precisa estar com as peças no lugar ([`Cena::no_lugar`]).
pub fn analisar(cena: &Cena, perfil: &str) -> Result<(Relatorio, Vec<Detalhe>), String> {
    let limites = Perfil::de(perfil)?;
    if cena.objetos.is_empty() {
        return Err("não há peça para analisar".into());
    }
    let mut r = Relatorio {
        versao: VERSAO,
        perfil: perfil.into(),
        pecas: Vec::new(),
        impede: Vec::new(),
        avisos: Vec::new(),
    };
    let mut detalhes = Vec::new();
    for o in &cena.objetos {
        let (p, d) = peca(&o.nome, &o.malha, &limites);
        detalhes.push(d);
        julgar(&p, &limites, cena.objetos.len() > 1, &mut r);
        r.pecas.push(p);
    }
    Ok((r, detalhes))
}

fn peca(nome: &str, m: &crate::Malha, perfil: &Perfil) -> (Peca, Detalhe) {
    let arvore = Arvore::nova(m);
    let vizinhanca = Vizinhanca::nova(m);
    let cascas = Cascas::nova(&arvore);
    let pares = cruzamentos(&arvore);
    let cruzam: BTreeSet<u32> = pares.iter().flatten().copied().collect();
    let centros: Vec<DVec3> = cruzam
        .iter()
        .map(|&f| arvore.cantos(f).iter().sum::<DVec3>() / 3.0)
        .collect();
    let espessura = Espessura::nova(&arvore, &cascas);
    let em_todos = espessura.em_todos();
    let (balanco, apoio) = balanco_e_apoio(m, &cascas, perfil);
    let medidas = m.medir();
    let (cascas_no_ar, farelos) = no_ar(&arvore, &cascas, &pares);
    let peca = Peca {
        nome: nome.into(),
        vertices: m.posicoes.len(),
        triangulos: m.triangulos.len(),
        minimo: medidas.minimo,
        maximo: medidas.maximo,
        area_mm2: medidas.area,
        defeitos: Defeitos::achar(m, &vizinhanca),
        cascas: cascas.lista.len(),
        maiores_cascas: cascas.lista.iter().take(12).cloned().collect(),
        cascas_no_ar,
        farelos,
        faces_que_se_cruzam: cruzam.len(),
        cruzamentos: manchas(&centros, &vec![0.0; centros.len()], 2.0, 1),
        parede: Parede::medir(&espessura, &em_todos, &vizinhanca, perfil),
        balanco,
        apoio,
    };
    let detalhe = Detalhe {
        espessura: em_todos,
        cruzam: cruzam.into_iter().collect(),
    };
    (peca, detalhe)
}

/// Cascas que ficam soltas: não se cruzam com o grupo da maior casca nem estão
/// dentro de outra. O segundo número é o das que não têm volume para imprimir.
fn no_ar(arvore: &Arvore, cascas: &Cascas, pares: &[[u32; 2]]) -> (usize, usize) {
    let mut g = Grupos::novo(cascas.lista.len());
    for p in pares {
        let [a, b] = p.map(|f| cascas.da_face[f as usize]);
        g.unir(a, b);
    }
    let mut primeira = vec![None; cascas.lista.len()];
    for (f, &c) in cascas.da_face.iter().enumerate() {
        primeira[c as usize].get_or_insert(f as u32);
    }
    let principal = g.raiz(0);
    let mut solto = vec![true; cascas.lista.len()];
    for c in 0..cascas.lista.len() as u32 {
        let dentro = || {
            primeira[c as usize].is_some_and(|f| {
                let p = arvore.cantos(f)[0];
                arvore.voltas_de(p, |f| cascas.da_face[f as usize] != c) > 0
            })
        };
        let raiz = g.raiz(c);
        // Basta uma casca do grupo encostar para o grupo inteiro estar preso.
        if raiz == principal || cascas.lista[c as usize].papel == Papel::Vazio || dentro() {
            solto[raiz as usize] = false;
        }
    }
    let soltas = (0..cascas.lista.len() as u32).filter(|&c| solto[g.raiz(c) as usize]);
    let (farelos, no_ar): (Vec<_>, Vec<_>) =
        soltas.partition(|&c| cascas.lista[c as usize].volume.abs() < FARELO);
    (no_ar.len(), farelos.len())
}

fn julgar(p: &Peca, perfil: &Perfil, varias: bool, r: &mut Relatorio) {
    let nome = if varias {
        format!("{}: ", p.nome)
    } else {
        String::new()
    };
    let mut impede = |t: String| r.impede.push(format!("{nome}{t}"));
    let mut avisa = |t: String| r.avisos.push(format!("{nome}{t}"));
    let d = &p.defeitos;
    if !d.furos.is_empty() {
        impede(format!("{} furo(s) na malha", d.furos.len()));
    }
    if d.arestas_ramificadas > 0 {
        impede(format!(
            "{} aresta(s) com 3 ou mais faces",
            d.arestas_ramificadas
        ));
    } else if d.ramificadas_apos_soldar > 0 {
        impede(format!(
            "superfícies encostadas: {} aresta(s) ruim(ns) no STL",
            d.ramificadas_apos_soldar
        ));
    }
    if d.arestas_viradas > 0 {
        impede(format!(
            "{} aresta(s) com faces viradas ao contrário",
            d.arestas_viradas
        ));
    }
    if p.apoio.volume_mm3 < 0.0 || p.maiores_cascas.iter().any(|c| c.papel == Papel::Avesso) {
        impede("casca virada do avesso".into());
    }
    if p.cascas_no_ar > 0 {
        impede(format!("{} casca(s) solta(s) no ar", p.cascas_no_ar));
    }
    let (finas, pontos): (Vec<_>, Vec<_>) =
        p.parede.regioes_finas.iter().partition(|m| m.pontos >= 8);
    if !finas.is_empty() {
        impede(format!(
            "{} região(ões) com parede abaixo de {} mm",
            finas.len(),
            perfil.parede_min_mm
        ));
    }
    let a = &p.apoio;
    if !a.estavel {
        impede(format!(
            "tomba: centro de massa {:.1} mm {} do apoio",
            a.margem_mm.abs(),
            if a.margem_mm < 0.0 {
                "fora"
            } else {
                "dentro da borda"
            }
        ));
    }
    if a.ponta_abaixo_mm2 >= 0.5 {
        impede(format!(
            "ponta de {:.1} mm² abaixo do apoio",
            a.ponta_abaixo_mm2
        ));
    }
    if a.area_mm2 < perfil.area_contato_min_mm2 {
        avisa(format!("só {:.1} mm² encostam na mesa", a.area_mm2));
    }
    if p.faces_que_se_cruzam > 0 {
        avisa(format!("{} faces se cruzam", p.faces_que_se_cruzam));
    }
    if d.faces_sem_area > 0 {
        avisa(format!("{} faces sem área", d.faces_sem_area));
    }
    if p.farelos > 0 {
        avisa(format!("{} casca(s) solta(s) quase sem volume", p.farelos));
    }
    if d.vertices_soltos > 0 {
        avisa(format!("{} vértices soltos", d.vertices_soltos));
    }
    if !p.parede.saliencias_finas.is_empty() {
        avisa(format!(
            "{} fio(s) ou ponta(s) com menos de {} mm",
            p.parede.saliencias_finas.len(),
            perfil.saliencia_min_diametro_mm
        ));
    }
    if p.balanco.pct > 15.0 {
        avisa(format!("{:.0}% da área em balanço", p.balanco.pct));
    }
    if !pontos.is_empty() {
        avisa(format!("{} pontinho(s) fino(s)", pontos.len()));
    }
}

/// Onde fica o ponto, em palavras. O lado é sempre o da figura.
pub fn lugar(p: [f64; 3], minimo: [f64; 3], maximo: [f64; 3]) -> String {
    let t = [0, 1, 2].map(|i| (p[i] - minimo[i]) / (maximo[i] - minimo[i]).max(1e-9));
    let lado = match t[0] {
        x if x < 0.38 => ", direita da figura",
        x if x > 0.62 => ", esquerda da figura",
        _ => "",
    };
    let frente = match t[1] {
        y if y < 0.38 => ", frente",
        y if y > 0.62 => ", costas",
        _ => "",
    };
    format!("{:.0}% da altura{lado}{frente}", t[2] * 100.0)
}
