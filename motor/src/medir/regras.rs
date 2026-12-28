//! As medidas que uma regra de impressão pode usar, a conta de cada uma e o que se diz quando
//! ela passa do limite. O limite e a força vêm da configuração, nunca daqui.

use crate::{
    analise::Peca,
    camadas::parecido,
    defeitos::Papel,
    perfil::Perfil,
    regra::{Forca, Regra},
};
use serde::{Deserialize, Serialize};

/// Mancha com menos pontos do que isto é um pontinho, e não uma região.
pub const REGIAO: usize = 8;

/// Uma medida conhecida.
#[derive(Clone, Copy, Debug)]
pub struct Medida {
    pub nome: &'static str,
    /// O limite é o menor valor aceito, e não o maior.
    pub pelo_menos: bool,
    /// Dá para medir só numa área.
    pub por_area: bool,
    /// Protege a malha: a regra de fábrica não fica mais fraca do que isto.
    pub no_minimo: Option<Forca>,
    pub diz: &'static str,
}

const fn uma(nome: &'static str, diz: &'static str) -> Medida {
    Medida {
        nome,
        pelo_menos: false,
        por_area: false,
        no_minimo: None,
        diz,
    }
}

const fn da_malha(nome: &'static str, forca: Forca, diz: &'static str) -> Medida {
    Medida {
        no_minimo: Some(forca),
        ..uma(nome, diz)
    }
}

const fn em_area(nome: &'static str, pelo_menos: bool, diz: &'static str) -> Medida {
    Medida {
        pelo_menos,
        por_area: true,
        ..uma(nome, diz)
    }
}

const fn ao_menos(nome: &'static str, diz: &'static str) -> Medida {
    Medida {
        pelo_menos: true,
        ..uma(nome, diz)
    }
}

/// Todas, na ordem em que o relatório as mostra.
pub const MEDIDAS: [Medida; 30] = [
    da_malha("furos", Forca::Impede, "furos na malha"),
    da_malha(
        "arestas_ruins",
        Forca::Impede,
        "arestas com 3 faces ou mais, ou viradas",
    ),
    da_malha(
        "superficies_encostadas",
        Forca::Impede,
        "arestas que ficam ruins quando o STL junta os pontos",
    ),
    da_malha("avesso", Forca::Impede, "1 se há casca virada do avesso"),
    uma("cascas_no_ar", "cascas soltas, fora as declaradas"),
    uma("paredes_finas", "regiões abaixo da parede mínima do perfil"),
    uma("mesa_errada", "1 se o lado da mesa guardado não é o apoio"),
    uma("tomba", "1 se a peça não para em pé"),
    uma("ponta_abaixo_mm2", "área que desce abaixo do apoio"),
    uma(
        "falta_contato_mm2",
        "quanto falta para o contato mínimo do perfil",
    ),
    da_malha(
        "faces_que_se_cruzam",
        Forca::Avisa,
        "faces que se atravessam",
    ),
    uma("faces_sem_area", "faces sem área"),
    uma("farelos", "cascas soltas quase sem volume"),
    uma("vertices_soltos", "vértices sem face"),
    uma(
        "fios_finos",
        "fios e pontas abaixo do diâmetro mínimo do perfil",
    ),
    uma("balanco_pct", "parte da área em balanço"),
    uma("pontinhos_finos", "pontos isolados de parede fina"),
    uma("degraus", "camadas à vista numa face grande quase deitada"),
    uma(
        "rebaixo_tapado_pct",
        "parte dos rebaixos da primeira camada que o brim tapa",
    ),
    uma(
        "pinos_fracos",
        "pinos em pé mais finos do que o encaixe pede",
    ),
    em_area("parede_mm", true, "a parede mais fina, sem contar quina"),
    em_area("fio_mm", true, "o fio ou a ponta mais fina"),
    em_area("balanco_mm2", false, "área em balanço"),
    uma("altura_mm", "altura deitada na mesa"),
    uma("largura_mm", "tamanho em X deitada na mesa"),
    uma("profundidade_mm", "tamanho em Y deitada na mesa"),
    uma("volume_mm3", "volume de plástico, se fosse maciça"),
    uma("massa_g", "massa estimada"),
    uma("triangulos", "triângulos"),
    ao_menos("contato_mm2", "área que encosta na mesa"),
];

pub fn medida(nome: &str) -> Result<&'static Medida, String> {
    MEDIDAS.iter().find(|m| m.nome == nome).ok_or_else(|| {
        let l = MEDIDAS.iter().map(|m| m.nome);
        format!("não conheço a medida {nome}. {}", parecido(nome, l))
    })
}

/// Uma regra aplicada numa peça.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Avaliada {
    pub regra: String,
    pub peca: String,
    pub valor: f64,
    pub limite: f64,
    pub certo: bool,
    pub forca: Forca,
    /// O que dizer quando não está certo.
    pub diz: Vec<String>,
}

/// O que uma medida por área achou.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NaArea {
    pub valor: f64,
    /// Onde está o pior ponto.
    pub onde: Option<[f64; 3]>,
}

fn regioes(p: &Peca) -> (usize, usize) {
    let l = &p.parede.regioes_finas;
    let n = l.iter().filter(|m| m.pontos >= REGIAO).count();
    (n, l.len() - n)
}

/// O valor de uma medida da peça inteira. As de área são medidas por quem tem a malha.
pub fn conta(medida: &str, p: &Peca, contato_min_mm2: f64) -> f64 {
    let d = &p.defeitos;
    let n = |n: usize| n as f64;
    let sim = |s: bool| f64::from(u8::from(s));
    match medida {
        "furos" => n(d.furos.len()),
        "arestas_ruins" => n(d.arestas_ramificadas + d.arestas_viradas),
        // Com aresta ruim na própria malha, esta conta só repetiria a outra.
        "superficies_encostadas" if d.arestas_ramificadas > 0 => 0.0,
        "superficies_encostadas" => n(d.ramificadas_apos_soldar),
        "avesso" => {
            sim(p.apoio.volume_mm3 < 0.0
                || p.maiores_cascas.iter().any(|c| c.papel == Papel::Avesso))
        }
        "cascas_no_ar" => n(p.cascas_no_ar),
        "paredes_finas" => n(regioes(p).0),
        "pontinhos_finos" => n(regioes(p).1),
        "mesa_errada" => sim(!p.mesa_errada.is_empty()),
        "tomba" => sim(!p.apoio.estavel),
        "ponta_abaixo_mm2" => p.apoio.ponta_abaixo_mm2,
        // Cada parte avulsa encosta sozinha: o mínimo é de uma peça inteira.
        "falta_contato_mm2" if p.soltas => 0.0,
        "falta_contato_mm2" => (contato_min_mm2 - p.apoio.area_mm2).max(0.0),
        "contato_mm2" => p.apoio.area_mm2,
        "faces_que_se_cruzam" => n(p.faces_que_se_cruzam),
        "faces_sem_area" => n(d.faces_sem_area),
        "farelos" => n(p.farelos),
        "vertices_soltos" => n(d.vertices_soltos),
        "fios_finos" => n(p.parede.saliencias_finas.len()),
        "balanco_pct" => p.balanco.pct,
        "balanco_mm2" => p.balanco.area_mm2,
        "degraus" => p.degraus.iter().map(|d| d.linhas).fold(0.0, f64::max),
        "pinos_fracos" => n(p.pinos_fracos.len()),
        "rebaixo_tapado_pct" => 100.0 - p.primeira.aberto_pct,
        "altura_mm" => p.deitada_mm[2],
        "largura_mm" => p.deitada_mm[0],
        "profundidade_mm" => p.deitada_mm[1],
        "volume_mm3" => p.apoio.volume_mm3,
        "massa_g" => p.apoio.massa_g,
        "triangulos" => n(p.triangulos),
        _ => 0.0,
    }
}

/// Aplica uma regra. `na_area` é o que se mediu na área dela, quando a medida pede.
pub fn avaliar(
    nome: &str,
    r: &Regra,
    p: &Peca,
    perfil: &Perfil,
    na_area: Option<NaArea>,
) -> Result<Avaliada, String> {
    let m = medida(&r.medida)?;
    let achado = na_area.unwrap_or_else(|| NaArea {
        valor: conta(m.nome, p, perfil.area_contato_min_mm2),
        onde: None,
    });
    let valor = achado.valor;
    let certo = if m.pelo_menos {
        valor >= r.limite
    } else {
        valor <= r.limite
    };
    let mut diz = if certo {
        vec![]
    } else if nome == r.medida || DE_FABRICA.contains(&nome) {
        frases(m.nome, p, perfil)
    } else {
        vec![]
    };
    if !certo && (diz.is_empty() || !r.diz.is_empty()) {
        let que = if r.diz.is_empty() { nome } else { &r.diz };
        let sentido = if m.pelo_menos { "mínimo" } else { "máximo" };
        let onde = achado.onde.map_or(String::new(), |[x, y, z]| {
            format!(", em {x:.1},{y:.1},{z:.1}")
        });
        diz = vec![format!(
            "{que}: {} {valor:.2}, {sentido} {}{onde}",
            m.nome, r.limite
        )];
    }
    Ok(Avaliada {
        regra: nome.into(),
        peca: p.nome.clone(),
        valor,
        limite: r.limite,
        certo,
        forca: r.forca,
        diz,
    })
}

/// Regras de fábrica com nome diferente do da medida.
const DE_FABRICA: [&str; 3] = ["ponta_abaixo", "contato_pequeno", "rebaixo_tapado"];

fn frases(medida: &str, p: &Peca, perfil: &Perfil) -> Vec<String> {
    let d = &p.defeitos;
    let a = &p.apoio;
    let uma = match medida {
        "furos" => format!("{} furo(s) na malha", d.furos.len()),
        "arestas_ruins" => {
            let l = [
                (d.arestas_ramificadas, "com 3 ou mais faces"),
                (d.arestas_viradas, "com faces viradas ao contrário"),
            ];
            let l = l.iter().filter(|x| x.0 > 0);
            return l.map(|(n, t)| format!("{n} aresta(s) {t}")).collect();
        }
        "superficies_encostadas" => format!(
            "superfícies encostadas: {} aresta(s) ruim(ns) no STL",
            d.ramificadas_apos_soldar
        ),
        "avesso" => "casca virada do avesso".into(),
        "cascas_no_ar" => format!("{} casca(s) solta(s) no ar", p.cascas_no_ar),
        "paredes_finas" => format!(
            "{} região(ões) com parede abaixo de {} mm",
            regioes(p).0,
            perfil.parede_min_mm
        ),
        "mesa_errada" => p.mesa_errada.clone(),
        "tomba" => format!(
            "tomba: centro de massa {:.1} mm {} do apoio",
            a.margem_mm.abs(),
            if a.margem_mm < 0.0 {
                "fora"
            } else {
                "dentro da borda"
            }
        ),
        "ponta_abaixo_mm2" => format!("ponta de {:.1} mm² abaixo do apoio", a.ponta_abaixo_mm2),
        "falta_contato_mm2" => format!("só {:.1} mm² encostam na mesa", a.area_mm2),
        "faces_que_se_cruzam" => format!("{} faces se cruzam", p.faces_que_se_cruzam),
        "faces_sem_area" => format!("{} faces sem área", d.faces_sem_area),
        "farelos" => format!("{} casca(s) solta(s) quase sem volume", p.farelos),
        "vertices_soltos" => format!("{} vértices soltos", d.vertices_soltos),
        "fios_finos" => format!(
            "{} fio(s) ou ponta(s) com menos de {} mm",
            p.parede.saliencias_finas.len(),
            perfil.saliencia_min_diametro_mm
        ),
        "balanco_pct" => format!("{:.0}% da área em balanço", p.balanco.pct),
        "pontinhos_finos" => format!("{} pontinho(s) fino(s)", regioes(p).1),
        "degraus" => return p.degraus.iter().map(|d| d.em_texto()).collect(),
        "rebaixo_tapado_pct" => format!(
            "o brim tapa os rebaixos da primeira camada: só {:.0}% ficam abertos. Use brim só por fora",
            p.primeira.aberto_pct
        ),
        "pinos_fracos" => {
            let l: Vec<String> = p.pinos_fracos.iter().map(|x| x.em_texto()).collect();
            format!(
                "{} pino(s) em pé fraco(s), que quebram entre as camadas: {}. Use pino solto, \
                 impresso deitado",
                l.len(),
                l.join("; ")
            )
        }
        _ => return vec![],
    };
    vec![uma]
}
