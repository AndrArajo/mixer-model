//! Pedidos sobre as peças: passar um pedaço de uma para outra, ligar um pedaço solto ao corpo e
//! dizer que face vai para a mesa da impressora.

use super::{
    conferencia::corta_fora,
    simples::{Em, a_peca, simples, valeu},
    verbos::{Mesa, Montado, Recusa, Simples},
};
use crate::{
    Arvore, Malha,
    corte::{Corte, achar},
    obra::Obra,
    operacoes::destacar,
    pele::{Faces, Pele},
    regiao::Forma,
    zona::Zona,
};
use glam::DVec3;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

/// O meio de uma face.
fn meio(m: &Malha, f: usize) -> DVec3 {
    m.cantos(f).map(DVec3::from).iter().sum::<DVec3>() / 3.0
}

/// As cascas que a área pega inteiras, e se sobrou área fora delas. Um fio de serrilhado para
/// mais ou para menos não conta.
fn cascas_da(m: &Malha, area: &Faces) -> (Vec<u32>, Vec<usize>, bool) {
    const QUASE: f64 = 0.98;
    let pele = Pele::nova(m);
    let (de, tamanho) = pele.cascas();
    let mut pega = vec![0.0; tamanho.len()];
    for f in (0..area.len()).filter(|&f| area[f]) {
        pega[de[f] as usize] += pele.area(f as u32);
    }
    let l = (0..tamanho.len()).filter(|&c| pega[c] > 0.0 && pega[c] >= tamanho[c] * QUASE);
    let inteiras: Vec<usize> = l.collect();
    let resta: f64 = (0..tamanho.len())
        .filter(|c| !inteiras.contains(c))
        .map(|c| pega[c])
        .sum();
    let toda: f64 = pega.iter().sum();
    (de, inteiras, resta > toda * (1.0 - QUASE))
}

/// Se o corte reto solta a área `area` da peça `i` sem mexer fora da zona. `margem` e `raio`
/// são os que o plano leva: é a mesma conta que depois confere o corte.
fn reto_serve(
    m: &Mesa,
    zona: &Zona,
    (i, area): (usize, &Faces),
    c: &Corte,
    (margem, raio): (f64, f64),
) -> Result<bool, String> {
    let o = &m.posta.objetos[i];
    // O corte que nem se consegue fazer também não serve.
    let Ok(feita) = destacar(&Obra::de(&o.malha), area, c, 0.0) else {
        return Ok(false);
    };
    let [resto, nova] = [feita.resto, feita.nova].map(|mut o| {
        o.compactar();
        o.malha()
    });
    let achada = m.guia.seguir(zona, &[], m.posta)?;
    let mut alcance = (achada.zona).achar(m.posta, &m.guia.regioes, margem)?;
    if matches!(
        zona,
        Zona::Nome(_) | Zona::Area(_) | Zona::Forma(Forma::Grupo { .. })
    ) {
        alcance.dar_folga(raio);
    }
    Ok(!corta_fora(&o.nome, &o.malha, (&resto, nova), &alcance))
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Passar {
    /// O pedaço: palavras, nome ou centro e raio.
    pub em: Em,
    /// A peça que tem o pedaço hoje.
    pub peca: Option<String>,
    /// A peça que recebe o pedaço.
    pub para: String,
}

simples! {
    Passar: "passar",
    "tira um pedaço de uma peça e junta em outra, sem mudar o que se vê",
    ["passar para", "mudar de peça", "transferir", "outra peça"],
    "passar \"lâmina do meio\" para=Figura.base";

    fn montar(&self, m: &Mesa) -> Result<Montado, Recusa> {
        let zona = self.em.zona()?;
        if zona == Zona::Tudo {
            return Err("diga o pedaço que muda de peça, e não a figura inteira".into());
        }
        m.cena.peca(&self.para)?;
        let (i, area) = a_peca(m, &zona, self.peca.as_ref()).map_err(|mut e| {
            if e.motivo.contains("não divide peça") {
                e.saidas.push(format!("para juntar peças inteiras: `unir pecas=PEÇA,{}`", self.para));
            }
            e
        })?;
        let de = m.cena.objetos[i].nome.clone();
        if de == self.para {
            return Err(format!("esse pedaço já é de {de}").into());
        }
        let malha = &m.posta.objetos[i].malha;
        let (casca, inteiras, sobra) = cascas_da(malha, &area);
        let mut valores = vec![format!("de {de} para {}", self.para)];
        if !inteiras.is_empty() && !sobra {
            let pontos: Vec<[f64; 3]> = (inteiras.iter())
                .filter_map(|&c| casca.iter().position(|x| *x as usize == c))
                .map(|f| meio(malha, f).to_array())
                .collect();
            valores.push(format!("{} pedaço(s) solto(s), sem corte", inteiras.len()));
            return Ok(Montado {
                plano: Some(json!({"operacoes": [{
                    "op": "transferir_volume", "objeto": de, "para": self.para,
                    "cascas_pontos": pontos,
                }]})),
                valores,
                ..Montado::default()
            });
        }
        // Preso no resto: corta na emenda e funde na outra, sem vão.
        let nome = m.cena.nome_livre(&format!("{de}.pedaco"));
        let mut op = json!({"op": "destacar", "objeto": de, "nome": nome, "folga_mm": 0});
        let mut reto = None;
        if let Ok(c) = achar(malha, &area)
            && c.desvio_mm + 1.0 <= 10.0
        {
            let (margem, raio) = (c.desvio_mm + 1.0, (c.raio_mm + 1.0).ceil().min(500.0));
            if reto_serve(m, &zona, (i, &area), &c, (margem, raio))? {
                reto = Some((margem, raio));
            } else {
                valores.push("o corte reto pegaria coisa de fora da área".into());
            }
        }
        let margem = if let Some((margem, raio)) = reto {
            op["raio_mm"] = json!(raio);
            valores.push("corte reto na emenda".into());
            margem
        } else {
            let t = malha.medir();
            let t = DVec3::from(t.maximo).distance(DVec3::from(t.minimo));
            op["corte"] = json!("curvo");
            op["raio_mm"] = json!(t.ceil().clamp(1.0, 500.0));
            valores.push("corte pela borda da área".into());
            10.0
        };
        let une = json!({"op": "booleana", "conta": "unir", "objeto": self.para, "com": nome,
                         "zona": "tudo"});
        Ok(Montado {
            plano: Some(json!({
                "zona": zona.em_json(), "zona_margem_mm": margem, "operacoes": [op, une],
            })),
            valores,
            ..Montado::default()
        })
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Ligar {
    /// O pedaço solto: palavras, nome ou centro e raio.
    pub em: Em,
    /// A peça que tem o pedaço.
    pub peca: Option<String>,
    /// A peça em que ele vai ficar preso.
    pub a: String,
    /// Grossura da ligação. Sem dizer, a parede mínima do perfil.
    #[schemars(range(min = 0.1, max = 100.0), extend("unidade" = "mm"))]
    pub diametro: Option<f64>,
    /// Até que distância ligar.
    #[serde(default = "dez")]
    #[schemars(range(min = 0.1, max = 100.0), extend("unidade" = "mm"))]
    pub ate: f64,
}

fn dez() -> f64 {
    10.0
}

/// Só as faces de `m` que servem.
fn so_faces(m: &Malha, serve: impl Fn(usize) -> bool) -> Malha {
    Malha {
        posicoes: m.posicoes.clone(),
        triangulos: (m.triangulos.iter().enumerate())
            .filter(|x| serve(x.0))
            .map(|x| *x.1)
            .collect(),
        ..Malha::default()
    }
}

/// Os dois pontos em que as superfícies ficam mais perto uma da outra. Quando é uma face
/// inteira que está perto, vale o meio dela: no canto, a ligação ficaria metade no ar.
pub(crate) fn mais_perto(a: &Malha, b: &Malha, ate: f64) -> Option<(DVec3, DVec3)> {
    let (ta, tb) = (Arvore::nova(a), Arvore::nova(b));
    /// Diferença, em mm, que ainda conta como a mesma distância.
    const EMPATE: f64 = 0.02;
    let l = (0..a.triangulos.len()).filter_map(|f| {
        let p = meio(a, f);
        let q = tb.mais_perto(p, ate + 5.0)?;
        Some((q.distancia, q.ponto))
    });
    let l: Vec<(f64, DVec3)> = l.collect();
    let menor = l.iter().map(|x| x.0).fold(f64::INFINITY, f64::min);
    let l: Vec<DVec3> = (l.iter().filter(|x| x.0 <= menor + EMPATE))
        .map(|x| x.1)
        .collect();
    let centro = l.iter().sum::<DVec3>() / l.len() as f64;
    let ate_o_centro = |p: &DVec3| p.distance_squared(centro);
    let mut q = (l.into_iter()).min_by(|x, y| ate_o_centro(x).total_cmp(&ate_o_centro(y)))?;
    let mut p = ta.mais_perto(q, f64::from(f32::MAX))?.ponto;
    // Do meio da face até o lugar certo dela.
    for _ in 0..8 {
        q = tb.mais_perto(p, f64::from(f32::MAX))?.ponto;
        p = ta.mais_perto(q, f64::from(f32::MAX))?.ponto;
    }
    Some((p, q))
}

simples! {
    Ligar: "ligar",
    "prende um pedaço solto no corpo com um cilindro fino, no lugar em que os dois ficam mais perto",
    ["ligar", "prender", "pedaço solto", "flutuando", "ponte"],
    "ligar \"fio solto\" a=Figura.base diametro=0.8";

    fn montar(&self, m: &Mesa) -> Result<Montado, Recusa> {
        let zona = self.em.zona()?;
        let corpo = m.cena.peca(&self.a)?;
        let faces = m.guia.faces(&zona, m.posta)?;
        let tem: Vec<usize> = match &self.peca {
            Some(p) => vec![m.cena.peca(p)?],
            None => (0..faces.len()).filter(|&i| faces[i].contains(&true)).collect(),
        };
        let &[i] = &tem[..] else {
            return Err(Recusa {
                motivo: match tem.len() {
                    0 => "a área está vazia".into(),
                    n => format!("a área passa por {n} peças: ligue uma de cada vez"),
                },
                saidas: tem.iter().map(|&i| format!("peca={}", m.cena.objetos[i].nome)).collect(),
            });
        };
        let malha = &m.posta.objetos[i].malha;
        let (casca, inteiras, sobra) = cascas_da(malha, &faces[i]);
        if inteiras.is_empty() || sobra {
            return Err("a área não é um pedaço solto inteiro: ela já está presa em alguma coisa".into());
        }
        if inteiras.len() > 1 {
            return Err(format!(
                "são {} pedaços soltos: ligue um de cada vez, para cada um ficar preso",
                inteiras.len()
            ).into());
        }
        let dele = |f: usize| casca[f] as usize == inteiras[0];
        let solto = so_faces(malha, dele);
        let resto = if i == corpo {
            so_faces(malha, |f| !dele(f))
        } else {
            m.posta.objetos[corpo].malha.clone()
        };
        if resto.triangulos.is_empty() {
            return Err(format!("{} não tem mais nada além deste pedaço", self.a).into());
        }
        let perfil = &m.uso.perfil;
        let mut valores = Vec::new();
        let d = valeu(&mut valores, "diâmetro", self.diametro, (perfil.parede_min_mm, "perfil"));
        let longe = || format!("o pedaço fica a mais de {} mm de {}", self.ate, self.a);
        let par = mais_perto(&solto, &resto, self.ate).filter(|(p, q)| p.distance(*q) <= self.ate);
        let (p, q) = par.ok_or_else(|| Recusa {
            motivo: longe(),
            saidas: vec!["um valor maior em ate, se a ligação comprida servir".into()],
        })?;
        // Encostados, a direção é a de quem olha para fora do pedaço.
        let a = Arvore::nova(&solto);
        let fora = a.mais_perto(p, 1.0).map_or(DVec3::Z, |x| a.normal(x.face));
        let para = (q - p).try_normalize().unwrap_or(fora);
        // A ponta entra no sólido sem sair do outro lado dele.
        let entra = |m: &Malha, p: DVec3, d_: DVec3| {
            let atravessa = Arvore::nova(m).raio(p + d_ * 1e-3, d_, d * 4.0);
            atravessa.map_or(d, |b| (b.distancia * 0.5).min(d))
        };
        let (dentro, no_corpo) = (entra(&solto, p, -para), entra(&resto, q, para));
        const POUCO: f64 = 0.05;
        if dentro < POUCO || no_corpo < POUCO {
            return Err("o lugar mais perto é fino demais para a ligação entrar dos dois lados".into());
        }
        let nome = m.cena.nome_livre("ligacao");
        let pontos = [p - para * dentro, q + para * no_corpo].map(|p| p.to_array());
        let mut ops = vec![
            json!({"op": "criar", "nome": nome, "forma": {
                "tipo": "tubo", "pontos": pontos, "raio": d / 2.0, "lados": 24,
            }}),
            json!({"op": "booleana", "conta": "unir", "objeto": self.a, "com": nome}),
        ];
        if i != corpo {
            let com = &m.cena.objetos[i].nome;
            ops.push(json!({"op": "booleana", "conta": "unir", "objeto": self.a, "com": com}));
            valores.push(format!("{com} passa a ser parte de {}", self.a));
        }
        valores.push(format!(
            "ligação de {:.2} mm, de {:.1},{:.1},{:.1} a {:.1},{:.1},{:.1}",
            p.distance(q), p.x, p.y, p.z, q.x, q.y, q.z
        ));
        Ok(Montado {
            plano: Some(json!({"operacoes": ops})),
            valores,
            ..Montado::default()
        })
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Deitar {
    /// A peça.
    pub peca: String,
    /// A área dela que vai para a mesa. Sem dizer, o lado de baixo, como está montada.
    pub face: Option<String>,
}

simples! {
    Deitar: "deitar",
    "diz que lado da peça vai para a mesa da impressora; exportar já deita a peça nele",
    ["deitar", "na mesa", "orientação de impressão", "lado de baixo"],
    "deitar peca=Figura.base face=\"fundo\"";

    fn montar(&self, m: &Mesa) -> Result<Montado, Recusa> {
        let i = m.cena.peca(&self.peca)?;
        let malha = &m.posta.objetos[i].malha;
        let lado = match &self.face {
            None => -DVec3::Z,
            Some(f) => {
                let faces = m.guia.faces(&Zona::Area(f.clone()), m.posta)?;
                let o = Obra::de(malha);
                let l = (0..faces[i].len()).filter(|&f| faces[i][f]);
                let (soma, toda) = l.fold((DVec3::ZERO, 0.0), |s, f| {
                    let v = o.vetor(f as u32);
                    (s.0 + v, s.1 + v.length())
                });
                if toda == 0.0 {
                    return Err(format!("\"{f}\" não pega nada de {}", self.peca).into());
                }
                /// Uma área que dá a volta na peça não tem um lado só.
                const DE_UM_LADO: f64 = 0.5;
                if soma.length() < toda * DE_UM_LADO {
                    return Err(format!(
                        "\"{f}\" olha para vários lados: diga só a face que encosta na mesa"
                    ).into());
                }
                soma.normalize()
            }
        };
        let op: Value = json!({"op": "mesa", "objeto": self.peca, "lado": lado.to_array()});
        Ok(Montado {
            plano: Some(json!({"operacoes": [op]})),
            valores: vec![match &self.face {
                Some(f) => format!("{} deita em \"{f}\"", self.peca),
                None => format!("{} fica em pé, como está montada", self.peca),
            }],
            ..Montado::default()
        })
    }
}
