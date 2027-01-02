//! Compara a figura com o arquivo dela: regra por regra, o que passa, o que falta, quanto,
//! onde e as linhas que consertam. Não muda nada; quem faz o que falta é o `cumprir`.

use super::{
    escolher::escolher,
    mostrar::{Solta, folga},
    uma::{Uma, com_medidas, da_area},
};
use crate::{
    Arvore, Cena, Mancha, Vizinhanca,
    defeitos::Cascas,
    espelho,
    figura::{Exige, Figura, Forca, Pede, Regra},
    guia::Guia,
    impressao::{Espessura, NaFace, Parede},
    linha::{Area, CAMPOS, Campo, Conta, De, Lugar, Medida, Nomes, Sinal, area_escrita},
    pedido::{de_pecas::mais_perto, parecidos::so_da_area},
    pele::Faces,
    perfil::Perfil,
    terreno::Terreno,
    textura::{abrir_todas, cores_das_faces},
    zona::Zona,
};
use glam::DVec3;
use rayon::prelude::*;
use serde::Serialize;
use serde_json::json;
use std::cell::RefCell;

/// Distância, em mm, em que duas áreas ainda contam como encostadas.
const ENCOSTA: f64 = 0.05;
/// Duas áreas são iguais quando metade dos pontos fica a menos disto do reflexo, em mm.
const IGUAIS: f64 = 0.05;
/// E têm a mesma cor quando ela muda menos do que isto, de 0 a 1.
const MESMA_COR: f64 = 0.04;
/// Dois meios mais perto do que isto, em mm, estão alinhados.
const ALINHADOS: f64 = 0.1;

/// Um valor pedido e o que a figura tem.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Item {
    /// A regra, como se escreve.
    pub regra: String,
    /// Só o que este valor pede: `parede >= 0.8 mm`.
    pub pede: String,
    pub obrigatoria: bool,
    pub passa: bool,
    /// O que se mediu, em palavras.
    pub tem: String,
    /// Quanto falta, na unidade da medida. Serve para saber se melhorou.
    pub falta: f64,
    pub onde: Option<[f64; 3]>,
    /// As linhas que consertam, na ordem em que se tenta. Vazia: é escolha de quem pede.
    pub linhas: Vec<String>,
    /// O que fazer quando o motor não tem conserto.
    pub como: String,
    /// O modelo da casa de onde a regra veio.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub de: Option<String>,
}

impl Item {
    pub fn texto(&self) -> String {
        let marca = match (self.passa, self.obrigatoria) {
            (true, _) => "ok",
            (false, true) => "falta",
            (false, false) => "desejável",
        };
        let mut t = format!("{marca}: {} · {}", self.pede, self.tem);
        if let Some([x, y, z]) = self.onde.filter(|_| !self.passa) {
            t += &format!(", em {x:.1},{y:.1},{z:.1}");
        }
        if !self.passa && self.linhas.is_empty() && !self.como.is_empty() {
            t += &format!(" → {}", self.como);
        }
        t
    }
}

/// O que é preciso para medir uma figura.
pub struct Olhar<'a> {
    /// Com as peças no lugar.
    pub posta: &'a Cena,
    pub guia: &'a Guia,
    pub perfil: &'a Perfil,
    pub nomes: &'a Nomes,
}

/// Os nomes que valem nas contas: os da figura e, por cima, as medidas do arquivo.
pub fn com_as_medidas(f: &Figura, nomes: &Nomes) -> Result<Nomes, String> {
    let mut nomes = nomes.clone();
    let mut faltam: Vec<_> = f.medidas.iter().collect();
    // Uma medida pode usar outra, escrita antes ou depois dela.
    loop {
        let antes = faltam.len();
        let mut erro = String::new();
        faltam.retain(|(n, v)| match v.conta.valor(&|x| nomes.valor(x)) {
            Ok(x) => {
                nomes.por(n, x);
                false
            }
            Err(e) => {
                erro = format!("medida {n}: {e}");
                true
            }
        });
        if faltam.is_empty() {
            return Ok(nomes);
        }
        if faltam.len() == antes {
            return Err(erro);
        }
    }
}

/// Um número sem casas à toa.
pub(super) fn curto(n: f64) -> String {
    let t = format!("{n:.2}");
    let t = t.trim_end_matches('0').trim_end_matches('.');
    if t == "-0" { "0".into() } else { t.into() }
}

/// O que cada peça tem de parede fina. Medir é caro, e várias regras usam o mesmo.
struct Fina<'a> {
    arvore: Arvore<'a>,
    espessura: Vec<f32>,
    nas_faces: Vec<NaFace>,
}

struct Medidor<'a, 'o> {
    o: &'o Olhar<'a>,
    t: Terreno<'a>,
    /// A maior parede que alguma regra pede.
    parede_ate: f64,
    finas: RefCell<Vec<Option<Fina<'a>>>>,
}

/// O que uma regra achou numa área.
struct Achou {
    valor: f64,
    onde: Option<DVec3>,
    /// Os pedaços finos, quando a medida é a parede.
    manchas: Vec<Mancha>,
    /// Entre duas áreas: o caminho mais curto da primeira até a segunda.
    ate: DVec3,
}

impl<'a> Medidor<'a, '_> {
    fn faces(&self, z: &Zona) -> Result<Vec<Faces>, String> {
        let l = self.o.guia.faces(z, self.o.posta)?;
        if l.iter().any(|f| f.contains(&true)) {
            return Ok(l);
        }
        Err(format!("a área está vazia: {}", z.em_json()))
    }

    fn em_palavras(&self, area: &str) -> Result<Vec<Faces>, String> {
        self.faces(&Zona::Area(area.into()))
    }

    fn uma<'x>(&'x self, faces: &Vec<Faces>, areas: &'x RefCell<super::uma::Areas>) -> Uma<'x, 'a> {
        Uma {
            t: &self.t,
            guia: self.o.guia,
            nome: String::new(),
            codigo: None,
            faces: da_area(faces),
            areas,
            medidas: RefCell::default(),
        }
    }

    fn numero(&self, faces: &Vec<Faces>, campo: &Campo) -> Result<Achou, String> {
        let areas = RefCell::default();
        let u = self.uma(faces, &areas);
        let valor = u.numero(campo)?;
        if !valor.is_finite() {
            return Err(match campo.nome {
                "diametro" => "a área não é um tubo, pino ou furo redondo".into(),
                n => format!("não há {n} para medir ali"),
            });
        }
        Ok(Achou {
            valor,
            onde: Some(u.caixa().centro),
            manchas: vec![],
            ate: DVec3::ZERO,
        })
    }

    /// Os pedaços da área com parede menor do que `minimo`, sem contar quina viva: a mesma
    /// conta do `problemas`.
    fn parede(&self, faces: &[Faces], minimo: f64) -> Result<Achou, String> {
        let perfil = Perfil {
            parede_min_mm: minimo,
            ..self.o.perfil.clone()
        };
        let mut manchas: Vec<Mancha> = Vec::new();
        let mut guardadas = self.finas.borrow_mut();
        guardadas.resize_with(faces.len(), || None);
        for (i, f) in faces.iter().enumerate().filter(|x| x.1.contains(&true)) {
            let m = &self.o.posta.objetos[i].malha;
            let x = guardadas[i].get_or_insert_with(|| {
                let arvore = Arvore::nova(m);
                let cascas = Cascas::nova(&arvore);
                let e = Espessura::nova(&arvore, &cascas);
                let espessura = e.em_todos();
                let nas_faces = e.nas_faces(&espessura, self.parede_ate);
                Fina {
                    espessura,
                    nas_faces,
                    arvore,
                }
            });
            let mut dela = vec![false; m.posicoes.len()];
            let l = m.triangulos.iter().zip(f).filter(|x| *x.1);
            l.for_each(|(t, _)| t.iter().for_each(|&v| dela[v as usize] = true));
            let so_dela = x.espessura.iter().zip(&dela);
            let so_dela: Vec<f32> = so_dela
                .map(|(e, d)| if *d { *e } else { f32::INFINITY })
                .collect();
            let nas_faces: Vec<_> = x
                .nas_faces
                .iter()
                .filter(|x| f[x.face as usize])
                .cloned()
                .collect();
            let cascas = Cascas::nova(&x.arvore);
            let e = Espessura::nova(&x.arvore, &cascas);
            let p = Parede::medir_com(&e, &so_dela, &nas_faces, &Vizinhanca::nova(m), &perfil);
            manchas.extend(p.regioes_finas);
        }
        manchas.sort_by(|a, b| a.menor.total_cmp(&b.menor));
        Ok(Achou {
            valor: manchas.first().map_or(f64::INFINITY, |m| m.menor),
            onde: manchas.first().map(|m| m.centro.into()),
            manchas,
            ate: DVec3::ZERO,
        })
    }

    fn folga(&self, [a, b]: &[String; 2]) -> Result<Achou, String> {
        let (fa, fb) = (self.em_palavras(a)?, self.em_palavras(b)?);
        let areas = RefCell::default();
        let l = [&fa, &fb].map(|f| Solta::nova(&self.uma(f, &areas)));
        let [aa, ab] = [&l[0], &l[1]].map(|s| Arvore::nova(&s.malha));
        let valor = folga((&l[0], &aa), (&l[1], &ab), f64::from(f32::MAX));
        let perto = mais_perto(&l[0].malha, &l[1].malha, valor);
        Ok(Achou {
            valor,
            onde: perto.map(|p| p.0),
            manchas: vec![],
            ate: perto.map_or(DVec3::ZERO, |(p, q)| q - p),
        })
    }

    /// Quanto uma área está longe do reflexo da outra, e quanto a cor muda entre as duas.
    fn iguais(&self, [a, b]: &[String; 2], cor: bool) -> Result<(Achou, f64), String> {
        let (fa, fb) = (self.em_palavras(a)?, self.em_palavras(b)?);
        let (ma, _) = so_da_area(self.o.posta, &fa);
        let (mb, de_b) = so_da_area(self.o.posta, &fb);
        let e = espelho::achar(&ma, &mb).ok_or("uma das duas áreas está vazia")?;
        let areas = RefCell::default();
        let achou = Achou {
            valor: e.longe_mm,
            onde: Some(self.uma(&fa, &areas).caixa().centro),
            manchas: vec![],
            ate: DVec3::ZERO,
        };
        if !cor {
            return Ok((achou, 0.0));
        }
        let texturas = abrir_todas(self.o.posta)?;
        let cores: Vec<Vec<[f32; 3]>> = (0..self.o.posta.objetos.len())
            .map(|i| match fa[i].contains(&true) || fb[i].contains(&true) {
                true => cores_das_faces(self.o.posta, i, &texturas),
                false => vec![],
            })
            .collect();
        let arvore = Arvore::nova(&mb);
        let (_, de_a) = so_da_area(self.o.posta, &fa);
        let longe = |(f, &(i, g)): (usize, &(usize, u32))| {
            let c = ma.cantos(f).map(DVec3::from);
            let p = espelho::refletir((e.ponto, e.normal), (c[0] + c[1] + c[2]) / 3.0);
            let (j, h) = de_b[arvore.mais_perto(p, f64::from(f32::MAX))?.face as usize];
            let (x, y) = (cores[i][g as usize], cores[j][h as usize]);
            Some(
                (0..3)
                    .map(|k| f64::from((x[k] - y[k]).abs()))
                    .fold(0.0, f64::max),
            )
        };
        let mut l: Vec<f64> = de_a.par_iter().enumerate().filter_map(longe).collect();
        l.sort_by(f64::total_cmp);
        Ok((achou, l.get(l.len() / 2).copied().unwrap_or(0.0)))
    }

    /// A área de uma regra. `None`: a condição não pega parte nenhuma, e não há o que pedir.
    fn zona(&self, l: &Lugar) -> Result<Option<Zona>, String> {
        match (&l.area, &l.onde) {
            (Area::Zona(z), None) => Ok(Some(z.clone())),
            (_, Some(c)) => match escolher(l, c, self.o.posta, self.o.guia, self.o.nomes) {
                Ok(e) => Ok(Some(e.zona)),
                Err(r) if r.motivo.starts_with("nenhuma") => Ok(None),
                Err(r) => Err(r.motivo),
            },
            _ => Err("aqui a área vai em palavras, ou `em partes onde ...`".into()),
        }
    }
}

/// Quanto falta para `a` chegar no que se pede.
fn quanto(a: f64, b: f64) -> f64 {
    (a - b).abs().max(1e-6)
}

/// Se passa, com a sobra do arredondamento: ninguém mede 180.0000001.
fn passa(sinal: Sinal, a: f64, b: f64, unidade: &str) -> bool {
    /// Em mm. Contagem é exata.
    const SOBRA: f64 = 0.01;
    let s = if unidade.is_empty() { 0.0 } else { SOBRA };
    match sinal {
        Sinal::MaiorIgual => a >= b - s,
        Sinal::MenorIgual => a <= b + s,
        Sinal::Igual => (a - b).abs() <= s * 5.0,
        x => x.vale(a, b),
    }
}

/// A linha que leva a área por este caminho. `None`: ele não anda nada.
fn mover(area: &str, v: DVec3) -> Option<String> {
    let l = ["x", "y", "z"].into_iter().zip(v.to_array());
    let l = l
        .filter(|x| x.1.abs() >= 0.005)
        .map(|x| format!(" {}={}", x.0, curto(x.1)));
    let l: String = l.collect();
    (!l.is_empty()).then(|| format!("em {area}: mover{l}"))
}

/// As linhas que levam a medida até `n`.
fn consertos(campo: &Campo, z: &Zona, n: f64, a: &Achou) -> (Vec<String>, String) {
    /// Quantos pedaços finos se engrossam um a um, quando a área inteira não passa.
    const PEDACOS: usize = 8;
    /// Em volta de cada um, em mm.
    const VOLTA: f64 = 2.0;
    let em = area_escrita(z);
    let tudo = *z == Zona::Tudo;
    let n = curto(n);
    match campo.nome {
        "parede" | "menor_parede" => {
            let mut l = vec![format!("em {em}: engrossar ate={n}")];
            // Onde não dá na área toda, vai em cada pedaço, sozinho.
            l.extend(a.manchas.iter().take(PEDACOS).map(|m| {
                let r = m.tamanho.iter().fold(0.0, |a: f64, b| a.max(*b)) / 2.0 + VOLTA;
                let c = m.centro.map(curto).join(",");
                format!("em bola {c} raio {}: engrossar ate={n}", curto(r))
            }));
            (l, String::new())
        }
        "furos" => (vec![format!("em {em}: reparar_furos")], String::new()),
        "altura" if tudo => (vec![format!("preparar altura={n}")], String::new()),
        "altura" | "largura" | "fundo" => {
            let eixo = match campo.nome {
                "largura" => "x",
                "fundo" => "y",
                _ => "z",
            };
            let fator = json!({"medida_mm": n.parse::<f64>().unwrap_or(0.0), "eixo": eixo});
            (
                vec![format!("em {em}: escalar fator={fator}")],
                String::new(),
            )
        }
        "x" | "y" | "z" if !tudo => {
            let anda = curto(n.parse::<f64>().unwrap_or(0.0) - a.valor);
            (
                vec![format!("em {em}: mover {}={anda}", campo.nome)],
                String::new(),
            )
        }
        c => (
            vec![],
            format!("o motor não sabe mudar {c} sozinho: escreva a ação depois de `:` na regra"),
        ),
    }
}

/// O que se escreve no lugar das linhas do motor, quando a regra diz a ação.
fn da_regra(r: &Regra, onde: &str, item: &mut Item) {
    if let Some(a) = &r.faz {
        // A ação que já diz a área fica como está.
        let tem = a.starts_with("em ") || onde.is_empty();
        item.linhas = vec![if tem {
            a.clone()
        } else {
            format!("em {onde}: {a}")
        }];
        item.como.clear();
    }
}

fn numero_de(e: &Exige, o: &Olhar) -> Result<f64, String> {
    let mut l: Vec<De> = Vec::new();
    e.valor.medidas(&mut l);
    let (nomes, _) = com_medidas(o.nomes, &l, o.posta, o.guia)?;
    e.valor.valor(&|n| nomes.valor(n))
}

fn com_forca(t: String, f: Forca) -> String {
    match f {
        Forca::Obrigatoria => t,
        Forca::Desejavel => format!("{t} (desejável)"),
    }
}

/// As linhas que levam a medida até um valor e, sem nenhuma, o que fazer.
type Consertos<'a> = &'a dyn Fn(f64, &Achou) -> (Vec<String>, String);

/// Cada valor de uma regra de medida, do mesmo jeito para a parede, o tamanho e a folga.
fn de_valores(
    r: &Regra,
    m: &Medidor,
    (campo, exige): (&Campo, &[Exige]),
    onde: &str,
    achar: &dyn Fn(&Exige, f64) -> Result<Achou, String>,
    linhas: Consertos,
) -> Result<Vec<Item>, String> {
    let u = if campo.unidade.is_empty() {
        String::new()
    } else {
        format!(" {}", campo.unidade)
    };
    let mut l = Vec::new();
    for e in exige {
        let n = numero_de(e, m.o)?;
        let a = achar(e, n)?;
        let passa = passa(e.sinal, a.valor, n, campo.unidade);
        let em = if onde.is_empty() {
            String::new()
        } else {
            format!(" em {onde}")
        };
        let conta = match &e.valor {
            Conta::Numero(_) => String::new(),
            c => format!(" ({c})"),
        };
        let pede = format!(
            "{} {} {}{u}{conta}{em}",
            campo.nome,
            e.sinal.escrito(),
            curto(n)
        );
        let tem = if a.valor.is_finite() {
            format!("tem {}{u}", curto(a.valor))
        } else {
            "nada abaixo disso".into()
        };
        let (linhas, como) = if passa {
            (vec![], String::new())
        } else {
            linhas(n, &a)
        };
        let mut i = Item {
            regra: r.pede.escrever(),
            pede: com_forca(pede, e.forca),
            obrigatoria: e.forca == Forca::Obrigatoria,
            passa,
            tem,
            falta: if passa {
                0.0
            } else {
                // Vários pedaços finos valem mais do que um: cada um que some já é um avanço.
                a.manchas
                    .iter()
                    .map(|m| n - m.menor)
                    .sum::<f64>()
                    .max(quanto(a.valor, n))
            },
            onde: a.onde.map(|p| p.to_array()),
            linhas,
            como,
            de: r.de.clone(),
        };
        if !passa {
            da_regra(r, onde, &mut i);
        }
        l.push(i);
    }
    Ok(l)
}

/// Uma regra que só passa ou não passa.
struct SimOuNao {
    pede: String,
    forca: Forca,
    passa: bool,
    tem: String,
    falta: f64,
    onde: Option<DVec3>,
    linha: String,
}

fn de_uma(r: &Regra, x: SimOuNao, area: &str) -> Item {
    let mut i = Item {
        regra: r.pede.escrever(),
        pede: com_forca(x.pede, x.forca),
        obrigatoria: x.forca == Forca::Obrigatoria,
        passa: x.passa,
        tem: x.tem,
        falta: if x.passa { 0.0 } else { x.falta.max(1e-6) },
        onde: x.onde.map(|p| p.to_array()),
        linhas: if x.passa || x.linha.is_empty() {
            vec![]
        } else {
            vec![x.linha]
        },
        como: String::new(),
        de: r.de.clone(),
    };
    if !x.passa {
        da_regra(r, area, &mut i);
    }
    i
}

fn da(r: &Regra, m: &Medidor) -> Result<Vec<Item>, String> {
    let t = |a: &String| json!(a).to_string();
    match &r.pede {
        Pede::Medida {
            campo,
            lugar,
            exige,
        } => {
            let Some(z) = m.zona(lugar)? else {
                return Ok(vec![Item {
                    regra: r.pede.escrever(),
                    pede: r.pede.escrever(),
                    obrigatoria: true,
                    passa: true,
                    tem: "nenhuma parte assim".into(),
                    de: r.de.clone(),
                    ..Item::default()
                }]);
            };
            let faces = m.faces(&z)?;
            let onde = area_escrita(&z);
            let minimo = |e: &Exige| matches!(e.sinal, Sinal::Maior | Sinal::MaiorIgual);
            let achar = |e: &Exige, n: f64| match campo.nome {
                "parede" if minimo(e) => m.parede(&faces, n),
                _ => m.numero(&faces, campo),
            };
            de_valores(r, m, (campo, exige), &onde, &achar, &|n, a| {
                consertos(campo, &z, n, a)
            })
        }
        Pede::Folga { entre, exige } => {
            let campo = Campo {
                nome: "folga",
                unidade: "mm",
                texto: false,
                para: "",
            };
            let [a, b] = entre;
            let l = de_valores(
                r,
                m,
                (&campo, exige),
                "",
                &|_, _| m.folga(entre),
                &|n, x| {
                    // Abrir o vão muda menos do que empurrar a área inteira.
                    let vai = x.ate.normalize_or_zero() * (x.valor - n);
                    let n = curto(n);
                    let abre = format!("em {}: fresta acao=abrir max_mm={n} alvo_mm={n}", t(a));
                    (
                        vec![Some(abre), mover(&t(a), vai)]
                            .into_iter()
                            .flatten()
                            .collect(),
                        String::new(),
                    )
                },
            )?;
            let nomeia = |mut i: Item| {
                i.pede = i
                    .pede
                    .replacen("folga", &format!("folga entre {} e {}", t(a), t(b)), 1);
                i
            };
            Ok(l.into_iter().map(nomeia).collect())
        }
        Pede::Encosta { areas, forca } => {
            let x = m.folga(areas)?;
            let [a, b] = areas;
            let passa = x.valor <= ENCOSTA;
            Ok(vec![de_uma(
                r,
                SimOuNao {
                    pede: format!("{} encosta em {}", t(a), t(b)),
                    forca: *forca,
                    passa,
                    tem: if passa {
                        "encosta".into()
                    } else {
                        format!("a {} mm", curto(x.valor))
                    },
                    falta: x.valor,
                    onde: x.onde,
                    linha: mover(&t(a), x.ate).unwrap_or_default(),
                },
                &t(a),
            )])
        }
        Pede::Igual { areas, cor, forca } => {
            let (x, muda) = m.iguais(areas, *cor)?;
            let [a, b] = areas;
            let (forma, tinta) = (x.valor <= IGUAIS, muda <= MESMA_COR);
            let com = if *cor { " com cor" } else { "" };
            let tem = match (forma, tinta) {
                (true, true) => "iguais".into(),
                (true, false) => "a cor é outra".into(),
                _ => format!(
                    "metade dos pontos a mais de {} mm do reflexo",
                    curto(x.valor)
                ),
            };
            Ok(vec![de_uma(
                r,
                SimOuNao {
                    pede: format!("{} igual a {}{com}", t(a), t(b)),
                    forca: *forca,
                    passa: forma && tinta,
                    tem,
                    falta: x.valor + muda,
                    onde: x.onde,
                    linha: format!("em {}: igual a {}{com}", t(a), t(b)),
                },
                &t(a),
            )])
        }
        Pede::Alinhado { areas, eixo, forca } => {
            let l: Vec<f64> = (areas.iter())
                .map(|a| {
                    let c = CAMPOS
                        .iter()
                        .find(|c| c.nome == eixo.to_string())
                        .ok_or("eixo")?;
                    Ok(m.numero(&m.em_palavras(a)?, c)?.valor)
                })
                .collect::<Result<_, String>>()?;
            let falta = l[1] - l[0];
            let [a, b] = areas;
            Ok(vec![de_uma(
                r,
                SimOuNao {
                    pede: format!("{} alinhado com {} em {eixo}", t(a), t(b)),
                    forca: *forca,
                    passa: falta.abs() <= ALINHADOS,
                    tem: format!("{} mm fora", curto(falta.abs())),
                    falta: falta.abs(),
                    onde: None,
                    linha: format!("em {}: mover {eixo}={}", t(a), curto(falta)),
                },
                &t(a),
            )])
        }
        Pede::NaoMexer(a) => {
            m.em_palavras(a)?;
            Ok(vec![Item {
                regra: r.pede.escrever(),
                pede: r.pede.escrever(),
                obrigatoria: true,
                passa: true,
                tem: "vale em tudo o que o motor fizer".into(),
                de: r.de.clone(),
                ..Item::default()
            }])
        }
    }
}

/// Cada regra, medida nesta figura. O que não dá para medir vira um item que não passa.
pub fn comparar(f: &Figura, o: &Olhar) -> Vec<Item> {
    let paredes = f.regras.iter().filter_map(|r| match &r.pede {
        Pede::Medida { campo, exige, .. } if campo.nome == "parede" => Some(exige),
        _ => None,
    });
    let paredes = paredes.flatten().filter_map(|e| numero_de(e, o).ok());
    let m = Medidor {
        o,
        t: Terreno::novo(o.posta),
        parede_ate: paredes.fold(0.0, f64::max),
        finas: RefCell::default(),
    };
    let uma = |r: &Regra| {
        da(r, &m).unwrap_or_else(|e| {
            vec![Item {
                regra: r.pede.escrever(),
                pede: r.pede.escrever(),
                obrigatoria: true,
                tem: format!("não deu para medir: {e}"),
                falta: f64::from(f32::MAX),
                como: "confira a área e a regra".into(),
                de: r.de.clone(),
                ..Item::default()
            }]
        })
    };
    let l = f.regras.iter().flat_map(uma);
    l.chain(f.entrega.pecas.map(|n| das_pecas(n, o.posta)))
        .collect()
}

/// Quantas peças saem. Onde cortar é escolha de quem fez a figura, então aqui só se diz.
fn das_pecas(n: usize, posta: &Cena) -> Item {
    let tem = posta.objetos.iter().filter(|o| !o.e_real()).count();
    let pede = format!("peças {n}");
    Item {
        regra: pede.clone(),
        pede,
        obrigatoria: true,
        passa: tem == n,
        tem: format!("tem {tem}"),
        falta: tem.abs_diff(n) as f64,
        como: if tem < n {
            "separe uma parte: `em \"ÁREA\": separar`".into()
        } else {
            "junte peças ou tire a que sobra: `unir`, `apagar_peca`".into()
        },
        ..Item::default()
    }
}
