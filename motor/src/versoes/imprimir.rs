//! O diagnóstico de impressão por área: o que está errado, onde e o conserto de cada coisa,
//! num plano que só mexe onde precisa.

use crate::{
    Mancha,
    analise::{Peca, Relatorio, lugar},
    perfil::Perfil,
    regra::Forca,
    regras::Avaliada,
};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// Um problema num lugar da figura.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Achado {
    pub peca: String,
    pub problema: String,
    /// Onde, em palavras. Vazio quando é da peça inteira.
    pub lugar: String,
    pub centro: Option<[f64; 3]>,
    pub tamanho_mm: Option<f64>,
    /// Impede de imprimir, ou só avisa.
    pub impede: bool,
    /// O que resolve, em palavras.
    pub como: String,
    /// A operação que resolve, pronta para um plano. Vazia quando é escolha de quem imprime.
    pub conserto: Option<Value>,
}

impl Achado {
    pub fn em_texto(&self) -> String {
        let onde = match self.centro {
            Some([x, y, z]) => format!(" em {x:.1},{y:.1},{z:.1} ({})", self.lugar),
            None => String::new(),
        };
        format!("{}: {}{onde} → {}", self.peca, self.problema, self.como)
    }
}

/// Nunca mexe a menos do que isto do problema, em mm.
const RAIO_MIN: f64 = 1.0;

/// Tudo o que atrapalha a impressão, do que impede para o que avisa. `por_peca` limita as
/// áreas de cada problema em cada peça, das maiores para as menores.
pub fn diagnosticar(r: &Relatorio, perfil: &Perfil, por_peca: usize) -> Vec<Achado> {
    let mut l = Vec::new();
    for p in &r.pecas {
        // Regra desligada não vira problema; a força das outras é a de quem configurou.
        let falhou = |a: &&Avaliada| a.peca == p.nome && !a.certo && a.forca != Forca::Desligada;
        let medida = |a: &Avaliada| r.regras.get(&a.regra).map(|x| x.medida.clone());
        let ditas = std::cell::RefCell::new(BTreeSet::new());
        let forca = |quer: &str| {
            let falhas = r.avaliadas.iter().filter(falhou);
            let destas = falhas.filter(|a| medida(a).as_deref() == Some(quer));
            ditas.borrow_mut().insert(quer.to_owned());
            destas.map(|a| a.forca == Forca::Impede).max()
        };
        da_peca(p, perfil, por_peca, &forca, &mut l);
        // Regra que o motor não sabe consertar, como a de quem configurou, também aparece.
        let ditas = ditas.into_inner();
        for a in r.avaliadas.iter().filter(falhou) {
            if medida(a).is_some_and(|m| !ditas.contains(&m)) {
                l.push(Achado {
                    peca: p.nome.clone(),
                    problema: a.diz.join("; "),
                    lugar: String::new(),
                    centro: None,
                    tamanho_mm: None,
                    impede: a.forca == Forca::Impede,
                    como: format!("veja a regra {}", a.regra),
                    conserto: None,
                });
            }
        }
    }
    l.sort_by_key(|a| !a.impede);
    l
}

fn da_peca(
    p: &Peca,
    perfil: &Perfil,
    por_peca: usize,
    forca: &dyn Fn(&str) -> Option<bool>,
    l: &mut Vec<Achado>,
) {
    let nome = &p.nome;
    let op = |mut v: Value| {
        v["objeto"] = json!(nome);
        Some(v)
    };
    let mut por = |medida: &str,
                   problema: String,
                   centro: Option<[f64; 3]>,
                   tamanho,
                   como: &str,
                   conserto| {
        if let Some(impede) = forca(medida) {
            l.push(Achado {
                peca: nome.clone(),
                problema,
                lugar: centro.map_or(String::new(), |c| lugar(c, p.minimo, p.maximo)),
                centro,
                tamanho_mm: tamanho,
                impede,
                como: como.into(),
                conserto,
            });
        }
    };
    let raio = |m: &Mancha| {
        let t = m.tamanho.iter().map(|t| t * t).sum::<f64>().sqrt();
        ((t / 2.0 + RAIO_MIN) * 10.0).ceil() / 10.0
    };
    for f in p.defeitos.furos.iter().take(por_peca) {
        let r = (f.perimetro / 2.0 + RAIO_MIN).min(100.0);
        por(
            "furos",
            format!("furo de {:.1} mm em volta", f.perimetro),
            Some(f.centro),
            Some(f.perimetro),
            "reparar_furos",
            op(
                json!({"op": "reparar_furos", "zonas": [{"centro": f.centro, "raio": r}],
                "max_perimetro_mm": (f.perimetro * 1.1).clamp(1.0, 5000.0)}),
            ),
        );
    }
    let ruins = p.defeitos.arestas_ramificadas + p.defeitos.arestas_viradas;
    if ruins > 0 {
        por(
            "arestas_ruins",
            format!("{ruins} aresta(s) com três faces ou viradas"),
            None,
            None,
            "reparar_furos",
            op(json!({"op": "reparar_furos", "zona": "tudo"})),
        );
    }
    let encostadas = p.defeitos.ramificadas_apos_soldar;
    if ruins == 0 && encostadas > 0 {
        por(
            "superficies_encostadas",
            format!("encosta nela mesma em {encostadas} aresta(s), e o STL sairia aberto"),
            None,
            None,
            "desencostar",
            op(json!({"op": "desencostar", "zona": "tudo"})),
        );
    }
    for m in p.cruzamentos.iter().take(por_peca) {
        por(
            "faces_que_se_cruzam",
            format!("{} faces que se cruzam", m.pontos),
            Some(m.centro),
            Some(raio(m) * 2.0),
            "limpar_intersecoes",
            op(json!({"op": "limpar_intersecoes", "centro": m.centro,
                "raio_mm": raio(m).min(100.0)})),
        );
    }
    let soltas = [("cascas_no_ar", p.cascas_no_ar), ("farelos", p.farelos)];
    for (medida, n) in soltas {
        por(
            medida,
            format!("{n} pedaço(s) solto(s)"),
            None,
            None,
            "remover_fragmentos",
            op(
                json!({"op": "remover_fragmentos", "volume_min_mm3": if medida == "farelos" {
                perfil.farelo_mm3
            } else {
                0.0
            }, "zona": "tudo"}),
            ),
        );
    }
    for m in p.parede.regioes_finas.iter().take(por_peca) {
        let quer = perfil.parede_min_mm;
        por(
            "paredes_finas",
            format!("parede de {:.2} mm, mínimo {quer}", m.menor),
            Some(m.centro),
            Some(raio(m) * 2.0),
            "engrossar",
            op(json!({"op": "engrossar", "minimo_mm": quer,
                "zona": {"centro": m.centro, "raio": raio(m)}})),
        );
    }
    for m in p.parede.saliencias_finas.iter().take(por_peca) {
        let quer = perfil.saliencia_min_diametro_mm;
        por(
            "fios_finos",
            format!("fio ou ponta de Ø{:.2} mm, mínimo {quer}", m.menor),
            Some(m.centro),
            Some(raio(m) * 2.0),
            "engrossar",
            op(json!({"op": "engrossar", "minimo_mm": quer,
                "zona": {"centro": m.centro, "raio": raio(m)}})),
        );
    }
    // Balanço se resolve no fatiador: o motor diz onde o suporte vai.
    for m in p.balanco.regioes.iter().take(por_peca) {
        por(
            "balanco_pct",
            format!("{:.0} mm² em balanço", m.soma),
            Some(m.centro),
            Some(raio(m) * 2.0),
            "suporte aqui, no fatiador",
            None,
        );
    }
    let base = || op(json!({"op": "achatar_base", "zona": "tudo"}));
    por(
        "ponta_abaixo_mm2",
        format!("{:.1} mm² abaixo do apoio", p.apoio.ponta_abaixo_mm2),
        None,
        None,
        "achatar_base",
        base(),
    );
    por(
        "falta_contato_mm2",
        format!("só {:.0} mm² na mesa", p.apoio.area_mm2),
        None,
        None,
        "achatar_base, ou brim por fora",
        base(),
    );
    por(
        "tomba",
        format!("não para em pé: margem {:.1} mm", p.apoio.margem_mm),
        None,
        None,
        "uma base maior, ou outro lado na mesa (operação mesa)",
        None,
    );
    por(
        "mesa_errada",
        p.mesa_errada.clone(),
        None,
        None,
        "escolha o lado de novo com a operação mesa",
        None,
    );
    for e in &p.degraus {
        por(
            "degraus",
            e.em_texto(),
            None,
            None,
            "deixe a face paralela à mesa",
            None,
        );
    }
    for f in &p.pinos_fracos {
        por(
            "pinos_fracos",
            format!("pino em pé Ø{:.1} × {:.1} mm", f.diametro_mm, f.altura_mm),
            Some(f.ponta),
            Some(f.diametro_mm),
            "use pino solto (operação pinos)",
            None,
        );
    }
}

/// Um plano com os consertos que têm operação, cada um na sua área.
pub fn plano(achados: &[Achado]) -> Option<Value> {
    let mut l: Vec<&Value> = Vec::new();
    for c in achados.iter().filter_map(|a| a.conserto.as_ref()) {
        if !l.contains(&c) {
            l.push(c);
        }
    }
    // A malha fecha antes de alguém medir parede nela, a base se corta no fim, e só
    // então se desencosta: qualquer conta depois podia encostar de novo.
    let ordem = |v: &Value| match v["op"].as_str() {
        Some("reparar_furos") => 0,
        Some("remover_fragmentos") => 1,
        Some("limpar_intersecoes") => 2,
        Some("engrossar") => 3,
        Some("desencostar") => 5,
        _ => 4,
    };
    l.sort_by_key(|v| ordem(v));
    (!l.is_empty()).then(|| json!({"rotulo": "consertar para imprimir", "operacoes": l}))
}
