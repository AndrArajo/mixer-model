//! O diagnóstico de impressão por área: o que está errado, onde e o conserto de cada coisa,
//! num plano que só mexe onde precisa.

use crate::{
    Mancha,
    analise::{Peca, Relatorio, lugar},
    perfil::Perfil,
    regra::Forca,
    regras::{Avaliada, REGIAO, unidade},
};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeSet, f64::consts::PI};

/// Um problema num lugar da figura. Quem recebe não precisa escolher área nenhuma: a
/// operação que resolve já vem com ela.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Achado {
    pub peca: String,
    /// A outra peça, quando o problema é entre duas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub com: Option<String>,
    /// A regra que não passou: o código estável, para programa ler.
    #[serde(rename = "codigo")]
    pub regra: String,
    #[serde(rename = "texto")]
    pub problema: String,
    /// O que se mediu e o limite, em `unidade`.
    pub valor: Option<f64>,
    pub limite: Option<f64>,
    pub unidade: String,
    /// Onde, em palavras. Vazio quando é da peça inteira.
    pub lugar: String,
    #[serde(rename = "onde")]
    pub centro: Option<[f64; 3]>,
    /// A área em volta do centro.
    pub raio_mm: Option<f64>,
    pub tamanho_mm: Option<f64>,
    /// Em quantos pontos medidos ele aparece: menos pontos, no mesmo lugar, é menos problema.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pontos: Option<usize>,
    /// Impede de imprimir, ou só avisa.
    pub impede: bool,
    /// De onde costuma vir.
    pub causa: String,
    /// O que resolve, em palavras.
    pub como: String,
    /// A operação que resolve, pronta para um plano. Vazia quando é escolha de quem imprime.
    pub conserto: Option<Value>,
    /// O conserto não muda o que se vê: pode ir sem perguntar.
    pub seguro: bool,
    /// O plug-in que achou. Vazio: o motor.
    pub de: String,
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

/// Em quantos mm, em volta da parede fina, o conserto vai de tudo a nada, para não dar degrau.
const QUEDA: f64 = 2.0;
/// Nunca mexe a menos do que isto do problema, em mm.
const RAIO_MIN: f64 = 1.0;
/// Furo com diâmetro maior do que esta parte da peça pode ser uma abertura de propósito.
const ABERTURA: f64 = 0.1;

/// De onde cada problema costuma vir, pela medida.
fn causa(medida: &str) -> &'static str {
    match medida {
        "furos" => "faces apagadas, ou duas partes que não foram costuradas",
        "arestas_ruins" => "partes coladas uma na outra sem virar uma peça só",
        "superficies_encostadas" => "duas dobras da peça chegam ao mesmo ponto",
        "avesso" => "a parte foi espelhada ou trazida com as faces ao contrário",
        "cascas_no_ar" | "farelos" => "sobra de um corte, ou uma parte que não encosta no resto",
        "paredes_finas" => "a parte foi modelada fina, ou a figura foi reduzida",
        "fios_finos" => "detalhe fino demais para o bico e o material do perfil",
        "pontinhos_finos" => "quina ou ponta: quase sempre some no fatiador",
        "faces_que_se_cruzam" => "duas partes atravessadas sem virar uma peça só",
        "faces_sem_area" | "vertices_soltos" => "sobra de edição",
        "balanco_pct" | "balanco_mm2" => "a parte sai de lado sem nada embaixo",
        "ponta_abaixo_mm2" | "falta_contato_mm2" => "a sola não é plana",
        "tomba" => "o peso cai fora do apoio",
        "mesa_errada" => "a peça mudou depois de o lado da mesa ser escolhido",
        "degraus" => "a face quase deitada pega poucas camadas",
        "pinos_fracos" => "pino em pé quebra entre as camadas",
        "rebaixo_tapado_pct" => "o brim entra nos rebaixos da sola",
        _ => "",
    }
}

/// O que falta dizer de um problema: o resto sai da regra.
#[derive(Default)]
struct Novo<'a> {
    problema: String,
    /// O meio e o raio da área.
    onde: Option<([f64; 3], f64)>,
    tamanho: Option<f64>,
    pontos: Option<usize>,
    /// O que se mediu ali e a unidade. Sem isto, valem os números da regra.
    valor: Option<(f64, f64, &'static str)>,
    como: &'a str,
    conserto: Option<Value>,
    seguro: bool,
}

/// Tudo o que atrapalha a impressão, do que impede para o que avisa. `por_peca` limita as
/// áreas de cada problema em cada peça, das maiores para as menores.
pub fn diagnosticar(r: &Relatorio, perfil: &Perfil, por_peca: usize) -> Vec<Achado> {
    let mut l = Vec::new();
    for p in &r.pecas {
        // Regra desligada não vira problema; a força das outras é a de quem configurou.
        let falhou = |a: &&Avaliada| a.peca == p.nome && !a.certo && a.forca != Forca::Desligada;
        let medida = |a: &Avaliada| r.regras.get(&a.regra).map(|x| x.medida.clone());
        let ditas = std::cell::RefCell::new(BTreeSet::new());
        let regra = |quer: &str| -> Option<Avaliada> {
            let falhas = r.avaliadas.iter().filter(falhou);
            let destas = falhas.filter(|a| medida(a).as_deref() == Some(quer));
            ditas.borrow_mut().insert(quer.to_owned());
            // Com mais de uma regra na mesma medida, vale a que impede.
            let mut destas: Vec<&Avaliada> = destas.collect();
            destas.sort_by_key(|a| a.forca != Forca::Impede);
            destas.first().map(|a| (*a).clone())
        };
        da_peca(p, perfil, por_peca, &regra, &mut l);
        // Regra que o motor não sabe consertar, como a de quem configurou, também aparece.
        let ditas = ditas.into_inner();
        for a in r.avaliadas.iter().filter(falhou) {
            if let Some(m) = medida(a).filter(|m| !ditas.contains(m)) {
                l.push(Achado {
                    peca: p.nome.clone(),
                    regra: a.regra.clone(),
                    problema: a.diz.join("; "),
                    valor: Some(a.valor),
                    limite: Some(a.limite),
                    unidade: unidade(&m).into(),
                    impede: a.forca == Forca::Impede,
                    causa: causa(&m).into(),
                    como: format!("veja a regra {}", a.regra),
                    ..Achado::default()
                });
            }
        }
    }
    l.extend(r.achados.iter().cloned());
    l.sort_by_key(|a| !a.impede);
    l
}

fn da_peca(
    p: &Peca,
    perfil: &Perfil,
    por_peca: usize,
    regra: &dyn Fn(&str) -> Option<Avaliada>,
    l: &mut Vec<Achado>,
) {
    let nome = &p.nome;
    let op = |mut v: Value| {
        v["objeto"] = json!(nome);
        Some(v)
    };
    let mut por = |medida: &str, n: Novo| {
        if let Some(a) = regra(medida) {
            let da_regra = (a.valor, a.limite, unidade(medida));
            let (valor, limite, em) = n.valor.unwrap_or(da_regra);
            l.push(Achado {
                peca: nome.clone(),
                regra: a.regra,
                problema: n.problema,
                valor: Some(valor),
                limite: Some(limite),
                unidade: em.into(),
                lugar: n
                    .onde
                    .map_or(String::new(), |c| lugar(c.0, p.minimo, p.maximo)),
                centro: n.onde.map(|c| c.0),
                raio_mm: n.onde.map(|c| c.1),
                tamanho_mm: n.tamanho.or(n.onde.map(|c| c.1 * 2.0)),
                pontos: n.pontos,
                impede: a.forca == Forca::Impede,
                causa: causa(medida).into(),
                como: n.como.into(),
                conserto: n.conserto,
                seguro: n.seguro,
                ..Achado::default()
            });
        }
    };
    let raio = |m: &Mancha| {
        let t = m.tamanho.iter().map(|t| t * t).sum::<f64>().sqrt();
        ((t / 2.0 + RAIO_MIN) * 10.0).ceil() / 10.0
    };
    let diagonal = DVec3::from(p.maximo).distance(DVec3::from(p.minimo));
    for f in p.defeitos.furos.iter().take(por_peca) {
        let r = (f.perimetro / 2.0 + RAIO_MIN).min(100.0);
        por(
            "furos",
            Novo {
                pontos: None,
                problema: format!("furo de {:.1} mm em volta", f.perimetro),
                onde: Some((f.centro, r)),
                tamanho: Some(f.perimetro),
                valor: Some((f.perimetro, 0.0, "mm")),
                como: "reparar_furos",
                conserto: op(
                    json!({"op": "reparar_furos", "zonas": [{"centro": f.centro, "raio": r}],
                    "max_perimetro_mm": (f.perimetro * 1.1).clamp(1.0, 5000.0)}),
                ),
                seguro: f.perimetro / PI <= diagonal * ABERTURA,
            },
        );
    }
    let ruins = p.defeitos.arestas_ramificadas + p.defeitos.arestas_viradas;
    if ruins > 0 {
        por(
            "arestas_ruins",
            Novo {
                problema: format!("{ruins} aresta(s) com três faces ou viradas"),
                como: "reparar_furos",
                conserto: op(json!({"op": "reparar_furos", "zona": "tudo"})),
                seguro: true,
                ..Novo::default()
            },
        );
    }
    let encostadas = p.defeitos.ramificadas_apos_soldar;
    if ruins == 0 && encostadas > 0 {
        por(
            "superficies_encostadas",
            Novo {
                problema: format!(
                    "encosta nela mesma em {encostadas} aresta(s), e o STL sairia aberto"
                ),
                como: "desencostar",
                conserto: op(json!({"op": "desencostar", "zona": "tudo"})),
                seguro: true,
                ..Novo::default()
            },
        );
    }
    por(
        "avesso",
        Novo {
            problema: "casca virada do avesso".into(),
            como: "normais",
            conserto: op(json!({"op": "normais", "zona": "tudo"})),
            seguro: true,
            ..Novo::default()
        },
    );
    for m in p.cruzamentos.iter().take(por_peca) {
        por(
            "faces_que_se_cruzam",
            Novo {
                problema: format!("{} faces que se cruzam", m.pontos),
                onde: Some((m.centro, raio(m))),
                valor: Some((m.pontos as f64, 0.0, "faces")),
                como: "limpar_intersecoes",
                conserto: op(json!({"op": "limpar_intersecoes", "centro": m.centro,
                    "raio_mm": raio(m).min(100.0)})),
                seguro: true,
                ..Novo::default()
            },
        );
    }
    // Pedaço com volume pode ser uma parte que devia estar presa: quem decide é gente.
    let soltas = [("cascas_no_ar", p.cascas_no_ar), ("farelos", p.farelos)];
    for (medida, n) in soltas {
        let farelo = medida == "farelos";
        let menor = if farelo { perfil.farelo_mm3 } else { 0.0 };
        por(
            medida,
            Novo {
                problema: format!("{n} pedaço(s) solto(s)"),
                como: "remover_fragmentos",
                conserto: op(json!({"op": "remover_fragmentos", "volume_min_mm3": menor,
                    "zona": "tudo"})),
                seguro: farelo,
                ..Novo::default()
            },
        );
    }
    let sobras = [
        (
            "faces_sem_area",
            p.defeitos.faces_sem_area,
            "face(s) sem área",
        ),
        (
            "vertices_soltos",
            p.defeitos.vertices_soltos,
            "ponto(s) sem face",
        ),
    ];
    for (medida, n, que) in sobras {
        por(
            medida,
            Novo {
                problema: format!("{n} {que}"),
                como: "limpar",
                conserto: op(json!({"op": "limpar", "mesclar_mm": 0, "zona": "tudo"})),
                seguro: true,
                ..Novo::default()
            },
        );
    }
    let parede = |m: &Mancha, quer: f64, que: &str| Novo {
        problema: format!("{que}{:.2} mm, mínimo {quer}", m.menor),
        onde: Some((m.centro, raio(m))),
        valor: Some((m.menor, quer, "mm")),
        pontos: Some(m.pontos),
        como: "engrossar",
        // A zona só limita: quem diz para agir nela é a região. A queda fica fora da mancha.
        conserto: op(
            json!({"op": "engrossar", "minimo_mm": quer, "regiao": {"queda_mm": QUEDA},
            "zona": {"centro": m.centro, "raio": raio(m) + QUEDA}}),
        ),
        ..Novo::default()
    };
    // Pontinho isolado tem a regra dele.
    let regioes = p.parede.regioes_finas.iter().filter(|m| m.pontos >= REGIAO);
    for m in regioes.take(por_peca) {
        por(
            "paredes_finas",
            parede(m, perfil.parede_min_mm, "parede de "),
        );
    }
    for m in p.parede.saliencias_finas.iter().take(por_peca) {
        let quer = perfil.saliencia_min_diametro_mm;
        por("fios_finos", parede(m, quer, "fio ou ponta de Ø"));
    }
    // Balanço se resolve no fatiador: o motor diz onde o suporte vai.
    for m in p.balanco.regioes.iter().take(por_peca) {
        por(
            "balanco_pct",
            Novo {
                problema: format!("{:.0} mm² em balanço", m.soma),
                onde: Some((m.centro, raio(m))),
                valor: Some((m.soma, 0.0, "mm²")),
                como: "suporte aqui, no fatiador",
                ..Novo::default()
            },
        );
    }
    let base = || op(json!({"op": "achatar_base", "zona": "tudo"}));
    por(
        "ponta_abaixo_mm2",
        Novo {
            problema: format!("{:.1} mm² abaixo do apoio", p.apoio.ponta_abaixo_mm2),
            como: "achatar_base",
            conserto: base(),
            ..Novo::default()
        },
    );
    por(
        "falta_contato_mm2",
        Novo {
            problema: format!("só {:.0} mm² na mesa", p.apoio.area_mm2),
            como: "achatar_base, ou brim por fora",
            conserto: base(),
            ..Novo::default()
        },
    );
    por(
        "tomba",
        Novo {
            problema: format!("não para em pé: margem {:.1} mm", p.apoio.margem_mm),
            como: "uma base maior, ou outro lado na mesa (operação mesa)",
            ..Novo::default()
        },
    );
    por(
        "mesa_errada",
        Novo {
            problema: p.mesa_errada.clone(),
            como: "escolha o lado de novo com a operação mesa",
            ..Novo::default()
        },
    );
    for e in &p.degraus {
        por(
            "degraus",
            Novo {
                problema: e.em_texto(),
                como: "deixe a face paralela à mesa",
                ..Novo::default()
            },
        );
    }
    for f in &p.pinos_fracos {
        por(
            "pinos_fracos",
            Novo {
                problema: format!("pino em pé Ø{:.1} × {:.1} mm", f.diametro_mm, f.altura_mm),
                onde: Some((f.ponta, f.diametro_mm / 2.0)),
                como: "use pino solto (operação pinos)",
                ..Novo::default()
            },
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
        Some("normais") => 1,
        Some("remover_fragmentos") => 2,
        Some("limpar") => 3,
        Some("limpar_intersecoes") => 4,
        Some("engrossar") => 5,
        Some("desencostar") => 7,
        _ => 6,
    };
    l.sort_by_key(|v| ordem(v));
    (!l.is_empty()).then(|| json!({"rotulo": "consertar para imprimir", "operacoes": l}))
}
