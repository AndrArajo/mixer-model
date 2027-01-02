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

/// O caso comum: mede a peça inteira, e o limite é o maior valor aceito.
const UMA: Medida = Medida {
    nome: "",
    pelo_menos: false,
    por_area: false,
    no_minimo: None,
    diz: "",
};
const IMPEDE: Medida = Medida {
    no_minimo: Some(Forca::Impede),
    ..UMA
};
const AVISA: Medida = Medida {
    no_minimo: Some(Forca::Avisa),
    ..UMA
};
const AO_MENOS: Medida = Medida {
    pelo_menos: true,
    ..UMA
};
const NA_AREA: Medida = Medida {
    por_area: true,
    ..UMA
};
const MENOR_NA_AREA: Medida = Medida {
    pelo_menos: true,
    ..NA_AREA
};

/// Cada linha é o tipo da medida, o nome e o que ela diz.
macro_rules! medidas {
    ($($tipo:ident $nome:literal $diz:literal;)*) => {
        [$(Medida { nome: $nome, diz: $diz, ..$tipo }),*]
    };
}

/// As que um arquivo solto não tem: quem diz onde a rosca fica é o projeto, pela contraparte, ou a
/// fórmula da peça.
pub const SO_COM_A_ROSCA: [&str; 2] = [
    "parede_abaixo_do_minimo_fora_da_rosca_pct",
    "parede_abaixo_do_recomendado_fora_da_rosca_pct",
];

/// Todas, na ordem em que o relatório as mostra.
pub const MEDIDAS: [Medida; 36] = medidas! {
    IMPEDE "furos" "furos na malha";
    IMPEDE "arestas_ruins" "arestas com 3 faces ou mais, ou viradas";
    IMPEDE "superficies_encostadas" "arestas que ficam ruins quando o STL junta os pontos";
    IMPEDE "avesso" "1 se há casca virada do avesso";
    UMA "cascas_no_ar" "cascas soltas, fora as declaradas";
    UMA "paredes_finas" "regiões abaixo da parede mínima do perfil";
    UMA "mesa_errada" "1 se o lado da mesa guardado não é o apoio";
    UMA "tomba" "1 se a peça não para em pé";
    UMA "ponta_abaixo_mm2" "área que desce abaixo do apoio";
    UMA "falta_contato_mm2" "quanto falta para o contato mínimo do perfil";
    AVISA "faces_que_se_cruzam" "faces que se atravessam";
    UMA "faces_sem_area" "faces sem área";
    UMA "farelos" "cascas soltas quase sem volume";
    UMA "vertices_soltos" "vértices sem face";
    UMA "fios_finos" "fios e pontas abaixo do diâmetro mínimo do perfil";
    UMA "balanco_pct" "parte da área em balanço";
    UMA "pontinhos_finos" "pontos isolados de parede fina";
    UMA "degraus" "camadas à vista numa face grande quase deitada";
    UMA "rebaixo_tapado_pct" "parte dos rebaixos da primeira camada que o brim tapa";
    UMA "pinos_fracos" "pinos em pé mais finos do que o encaixe pede";
    MENOR_NA_AREA "parede_mm" "a parede mais fina, sem contar quina";
    MENOR_NA_AREA "fio_mm" "o fio ou a ponta mais fina";
    UMA "parede_abaixo_do_minimo_pct" "parte da área com parede abaixo da mínima do perfil";
    UMA "parede_abaixo_do_recomendado_pct" "parte da área com parede abaixo da recomendada do perfil";
    UMA "parede_abaixo_do_minimo_fora_da_rosca_pct" "a mesma parte abaixo da mínima, sem contar o fio das roscas";
    UMA "parede_abaixo_do_recomendado_fora_da_rosca_pct" "a mesma parte abaixo da recomendada, sem contar o fio das roscas";
    NA_AREA "balanco_mm2" "área em balanço";
    UMA "altura_mm" "altura deitada na mesa";
    UMA "largura_mm" "tamanho em X deitada na mesa";
    UMA "profundidade_mm" "tamanho em Y deitada na mesa";
    UMA "volume_mm3" "volume de plástico, se fosse maciça";
    UMA "massa_g" "massa impressa, já com o preenchimento";
    UMA "massa_macica_g" "massa se fosse maciça";
    UMA "massa_impressa_g" "o mesmo que massa_g";
    UMA "triangulos" "triângulos";
    AO_MENOS "contato_mm2" "área que encosta na mesa";
};

pub fn medida(nome: &str) -> Result<&'static Medida, String> {
    MEDIDAS.iter().find(|m| m.nome == nome).ok_or_else(|| {
        let l = MEDIDAS.iter().map(|m| m.nome);
        format!("não conheço a medida {nome}. {}", parecido(nome, l))
    })
}

/// Em que unidade a medida está, pelo fim do nome. Vazio quando é contagem.
pub fn unidade(medida: &str) -> &'static str {
    let l = [
        ("_mm2", "mm²"),
        ("_mm3", "mm³"),
        ("_mm", "mm"),
        ("_pct", "%"),
        ("_g", "g"),
    ];
    let certa = l.iter().find(|x| medida.ends_with(x.0));
    certa.map_or("", |x| x.1)
}

/// O número medido, com as casas que mostram a diferença até o limite: de 2 a 4.
pub fn com_casas(valor: f64, limite: f64) -> String {
    let falta = (valor - limite).abs();
    let escrito = |casas: usize| format!("{valor:.casas$}");
    let serve = |t: &String| {
        let lido: f64 = t.parse().unwrap_or(f64::NAN);
        // Um décimo da diferença: 0,075 contra 0,08 não pode virar 0,07.
        (lido - valor).abs() <= falta * 0.1
    };
    let t = (2..4)
        .map(escrito)
        .find(serve)
        .unwrap_or_else(|| escrito(4));
    // Perto do zero, o sinal sozinho não diz nada.
    if t.parse() == Ok(0.0) {
        "0.00".into()
    } else {
        t
    }
}

/// O número medido ao lado do limite que ele não respeita, como em `0.075 mm, mínimo 0.08`.
/// `sentido` é o do limite, `mínimo` ou `máximo`. Diferença pequena demais para caber em 4
/// casas sai por extenso.
pub fn fora_do_limite(valor: f64, limite: f64, unidade: &str, sentido: &str) -> String {
    // Limite somado em conta traz rabo: 0,08 e não 0,08000000000000002.
    let limite = (limite * 1e6).round() / 1e6 + 0.0;
    let u = if unidade.is_empty() {
        String::new()
    } else {
        format!(" {unidade}")
    };
    let t = com_casas(valor, limite);
    if (t.parse::<f64>().unwrap_or(valor) - limite).abs() < 5e-5 {
        let lado = if valor < limite { "abaixo" } else { "acima" };
        return format!("menos de 0.0001{u} {lado} do {sentido} {limite}");
    }
    format!("{t}{u}, {sentido} {limite}")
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
        "parede_abaixo_do_minimo_pct" => p.parede.area_abaixo_do_minimo_pct,
        "parede_abaixo_do_recomendado_pct" => p.parede.area_abaixo_do_recomendado_pct,
        "parede_abaixo_do_minimo_fora_da_rosca_pct" => {
            let w = &p.parede;
            w.fora_da_rosca
                .map_or(w.area_abaixo_do_minimo_pct, |f| f.abaixo_do_minimo_pct)
        }
        "parede_abaixo_do_recomendado_fora_da_rosca_pct" => {
            let w = &p.parede;
            let toda = w.area_abaixo_do_recomendado_pct;
            w.fora_da_rosca
                .map_or(toda, |f| f.abaixo_do_recomendado_pct)
        }
        "balanco_pct" => p.balanco.pct,
        "balanco_mm2" => p.balanco.area_mm2,
        "degraus" => p.degraus.iter().map(|d| d.linhas).fold(0.0, f64::max),
        "pinos_fracos" => n(p.pinos_fracos.len()),
        "rebaixo_tapado_pct" => 100.0 - p.primeira.aberto_pct,
        "altura_mm" => p.deitada_mm[2],
        "largura_mm" => p.deitada_mm[0],
        "profundidade_mm" => p.deitada_mm[1],
        "volume_mm3" => p.apoio.volume_mm3,
        "massa_g" | "massa_impressa_g" => p.apoio.massa_g,
        "massa_macica_g" => p.apoio.massa_macica_g,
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
            "{que}: {} {}{onde}",
            m.nome,
            fora_do_limite(valor, r.limite, "", sentido)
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
        "falta_contato_mm2" => format!("só {:.1} mm² encostam na mesa: use brim", a.area_mm2),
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
