//! A conferência que roda depois de cada operação. Compara o antes com o depois
//! e diz se a mudança pode ficar. Na dúvida, não pode.

use crate::{
    Arvore, Cena, Malha, Vizinhanca,
    analise::lugar,
    contrato::Dado,
    defeitos::{AREA_NULA, Cascas, Defeitos, Papel},
    impressao::Espessura,
    regiao::Regiao,
    textura::{Retoque, em_srgb},
    zona::Alcance,
};
use glam::DVec3;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};

/// Andou menos do que isto, em mm: é conta arredondada, não mudança.
pub const PARADO: f64 = 1e-3;
/// Só conta como parede afinada o que perdeu mais do que isto, em mm.
const AFINOU: f64 = 0.05;
/// Área de parede afinada, ou de face esmagada, que já recusa, em mm².
const AREA_RUIM: f64 = 1.0;

/// O que a mudança precisa respeitar.
pub struct Regras<'a> {
    pub zona: &'a Alcance,
    pub travas: &'a BTreeMap<String, Trava>,
    pub altera: &'a [Dado],
    pub mudanca_max_mm: f64,
    /// `None` quando a parede fina já foi aceita por escrito.
    pub parede_min_mm: Option<f64>,
}

/// Área que não muda sem ordem: foi aprovada ou editada à mão.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trava {
    #[serde(flatten)]
    pub area: Regiao,
    pub por: Origem,
    pub motivo: String,
    /// Versão em que a área foi travada.
    pub versao: String,
    pub em: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origem {
    Aprovada,
    Mao,
}

/// O que mudou, em números.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Mudanca {
    /// Peças que mudaram de forma, de cor, que surgiram ou que sumiram.
    pub pecas: Vec<String>,
    /// Vértices que andaram ou que são novos.
    pub vertices: usize,
    pub maior_mm: f64,
    /// Onde andou mais, e em palavras.
    pub onde: [f64; 3],
    pub lugar: String,
    pub faces_com_outra_cor: usize,
    /// Da figura inteira, antes e depois.
    pub triangulos: [usize; 2],
    pub tamanho_mm: [[f64; 3]; 2],
    pub volume_mm3: [f64; 2],
}

impl Mudanca {
    pub fn nenhuma(&self) -> bool {
        self.pecas.is_empty()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Conferencia {
    pub mudanca: Mudanca,
    /// Por que não pode ficar. Vazio quando passou.
    pub motivos: Vec<String>,
    pub avisos: Vec<String>,
}

impl Conferencia {
    pub fn passou(&self) -> bool {
        self.motivos.is_empty()
    }
}

/// O que mudou numa peça.
struct Diferenca {
    /// Pontos da superfície que saíram do lugar, no antes e no depois.
    pontos: Vec<DVec3>,
    /// Vértices do depois que andaram ou que são novos.
    vertices: Vec<u32>,
    maior: f64,
    onde: DVec3,
    /// Os triângulos ligam os mesmos vértices.
    mesma_ligacao: bool,
    /// Face do antes igual a cada face do depois, para comparar a cor.
    iguais: Vec<Option<u32>>,
}

fn ponto(m: &Malha, v: u32) -> DVec3 {
    DVec3::from(m.posicoes[v as usize].map(f64::from))
}

fn meio(m: &Malha, f: u32) -> DVec3 {
    m.cantos(f as usize).map(DVec3::from).iter().sum::<DVec3>() / 3.0
}

/// Número de cada face pelos cantos, sem depender de qual vem primeiro.
fn digitais(m: &Malha) -> Vec<(u64, u32)> {
    let mut l: Vec<(u64, u32)> = (0..m.triangulos.len() as u32)
        .into_par_iter()
        .map(|f| {
            let c = m.triangulos[f as usize].map(|v| m.posicoes[v as usize].map(f32::to_bits));
            let k = (0..3).min_by_key(|&k| c[k]).unwrap_or(0);
            let bits = (0..3).flat_map(|i| c[(k + i) % 3]);
            let h = bits.fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
                let h = (h ^ u64::from(b)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
                h ^ h >> 32
            });
            (h, f)
        })
        .collect();
    l.par_sort_unstable();
    l
}

impl Diferenca {
    fn nova(a: &Malha, b: &Malha) -> Self {
        if a.posicoes.len() == b.posicoes.len() && a.triangulos == b.triangulos {
            Self::por_vertice(a, b)
        } else {
            Self::por_superficie(a, b)
        }
    }

    fn por_vertice(a: &Malha, b: &Malha) -> Self {
        let andou: Vec<f64> = (0..a.posicoes.len() as u32)
            .into_par_iter()
            .map(|v| ponto(a, v).distance(ponto(b, v)))
            .collect();
        let vertices: Vec<u32> = (0..andou.len() as u32)
            .filter(|&v| andou[v as usize] > PARADO)
            .collect();
        // O meio da face conta: uma face grande muda longe dos vértices dela.
        let faces = (0..b.triangulos.len() as u32).filter(|&f| {
            b.triangulos[f as usize]
                .iter()
                .any(|&v| andou[v as usize] > PARADO)
        });
        let mut pontos: Vec<DVec3> = faces
            .map(|f| [meio(a, f), meio(b, f)])
            .filter(|[p, q]| p.distance(*q) > PARADO)
            .flatten()
            .collect();
        pontos.extend(vertices.iter().flat_map(|&v| [ponto(a, v), ponto(b, v)]));
        let mais = vertices.iter().copied().max_by(|&x, &y| {
            andou[x as usize]
                .total_cmp(&andou[y as usize])
                .then(y.cmp(&x))
        });
        Self {
            pontos,
            maior: mais.map_or(0.0, |v| andou[v as usize]),
            onde: mais.map_or(DVec3::ZERO, |v| ponto(b, v)),
            vertices,
            mesma_ligacao: true,
            iguais: (0..b.triangulos.len() as u32).map(Some).collect(),
        }
    }

    /// Com triângulos diferentes, mede a distância até a outra superfície.
    fn por_superficie(a: &Malha, b: &Malha) -> Self {
        let (da, db) = (digitais(a), digitais(b));
        let achar = |l: &[(u64, u32)], h: u64| {
            let i = l.partition_point(|x| x.0 < h);
            l.get(i).filter(|x| x.0 == h).map(|x| x.1)
        };
        let mut iguais = vec![None; b.triangulos.len()];
        for &(h, f) in &db {
            iguais[f as usize] = achar(&da, h);
        }
        let novas: Vec<u32> = (0..iguais.len() as u32)
            .filter(|&f| iguais[f as usize].is_none())
            .collect();
        let mut sumidas: Vec<u32> = da
            .iter()
            .filter(|x| achar(&db, x.0).is_none())
            .map(|x| x.1)
            .collect();
        sumidas.sort_unstable();
        // Vértices e meios das faces que só um lado tem, contra o outro lado.
        let longe = |m: &Malha, faces: &[u32], outra: &Malha| -> Vec<(f64, DVec3, Option<u32>)> {
            let mut v: Vec<u32> = faces
                .iter()
                .flat_map(|&f| m.triangulos[f as usize])
                .collect();
            v.sort_unstable();
            v.dedup();
            let arvore = Arvore::nova(outra);
            let vertices = v.par_iter().map(|&v| (ponto(m, v), Some(v)));
            let meios = faces.par_iter().map(|&f| (meio(m, f), None));
            vertices
                .chain(meios)
                .map(|(p, v)| {
                    let perto = arvore.mais_perto(p, f64::from(f32::MAX));
                    (perto.map_or(f64::MAX, |q| q.distancia), p, v)
                })
                .filter(|x| x.0 > PARADO)
                .collect()
        };
        let (novos, tirados) = (longe(b, &novas, a), longe(a, &sumidas, b));
        let todos = || novos.iter().chain(&tirados);
        let mais = todos().rev().max_by(|x, y| x.0.total_cmp(&y.0));
        Self {
            pontos: todos().map(|x| x.1).collect(),
            vertices: novos.iter().filter_map(|x| x.2).collect(),
            maior: mais.map_or(0.0, |x| x.0),
            onde: mais.map_or(DVec3::ZERO, |x| x.1),
            mesma_ligacao: false,
            iguais,
        }
    }
}

/// `antes` e `depois` vêm de [`Cena::toda_no_lugar`].
pub fn conferir(antes: &Cena, depois: &Cena, regras: &Regras) -> Conferencia {
    let mut c = Conferencia::default();
    if let Err(e) = depois.verificar() {
        c.motivos.push(format!("quebrou a malha: {e}"));
        return c;
    }
    let nome =
        |cena: &Cena| -> BTreeSet<String> { cena.objetos.iter().map(|o| o.nome.clone()).collect() };
    let (na, nb) = (nome(antes), nome(depois));
    for (diz, l) in [("sumiu", &na - &nb), ("surgiu", &nb - &na)] {
        for p in l {
            if !regras.altera.contains(&Dado::Pecas) {
                c.motivos
                    .push(format!("{diz} a peça {p}, sem isso estar declarado"));
            }
            c.mudanca.pecas.push(p);
        }
    }
    let travas = achar_travas(antes, regras.travas);
    let vazia = Malha::default();
    let mut retoques = Retoques::default();
    for peca in &na | &nb {
        let acha = |cena: &Cena| cena.objetos.iter().position(|o| o.nome == peca);
        let (ia, ib) = (acha(antes), acha(depois));
        let a = ia.map_or(&vazia, |i| &antes.objetos[i].malha);
        let b = ib.map_or(&vazia, |i| &depois.objetos[i].malha);
        let d = if a.posicoes == b.posicoes && a.triangulos == b.triangulos {
            None
        } else {
            Some(Diferenca::nova(a, b))
        };
        let cor = match (ia, ib) {
            (Some(i), Some(j)) => {
                let iguais = d.as_ref().map(|d| &d.iguais[..]);
                match retoques.faces(antes, i, depois, j, iguais) {
                    Ok(l) => l,
                    Err(e) => {
                        c.motivos.push(format!("{peca}: {e}"));
                        continue;
                    }
                }
            }
            _ => vec![],
        };
        let mudou_forma = d
            .as_ref()
            .is_some_and(|d| !d.pontos.is_empty() || !d.mesma_ligacao);
        if !mudou_forma && cor.is_empty() {
            continue;
        }
        if !c.mudanca.pecas.contains(&peca) {
            c.mudanca.pecas.push(peca.clone());
        }
        if ia.is_some_and(|i| antes.objetos[i].travado) {
            c.motivos.push(format!("a peça {peca} está travada"));
        }
        if let Some(d) = d.filter(|_| mudou_forma) {
            c.mudanca.vertices += d.vertices.len();
            if d.maior > c.mudanca.maior_mm {
                c.mudanca.maior_mm = d.maior;
                c.mudanca.onde = d.onde.to_array();
            }
            julgar_lugar(&peca, &d.pontos, "forma", regras, &travas, &mut c.motivos);
            julgar_forma(&peca, a, b, &d, regras, &mut c);
        }
        if !cor.is_empty() {
            c.mudanca.faces_com_outra_cor += cor.len();
            if !regras.altera.contains(&Dado::Cor) {
                c.motivos
                    .push(format!("{peca}: a cor mudou, sem isso estar declarado"));
            }
            // A face que cruza a borda da zona vale pelo canto que está dentro.
            let cantos = |f: u32| b.cantos(f as usize).map(DVec3::from);
            let dentro = |p: &[DVec3]| regras.zona.dentro(&peca, p).contains(&true);
            let fora: Vec<DVec3> = cor
                .iter()
                .filter(|&&f| !regras.zona.e_tudo() && !dentro(&cantos(f)))
                .map(|&f| meio(b, f))
                .collect();
            if let Some(p) = fora.first() {
                c.motivos.push(format!(
                    "{peca}: a cor mudou fora da zona em {} faces, como em {}",
                    fora.len(),
                    xyz(*p)
                ));
            }
            let pontos: Vec<DVec3> = cor
                .iter()
                .flat_map(|&f| {
                    let [x, y, z] = cantos(f);
                    [x, y, z, meio(b, f)]
                })
                .collect();
            julgar_travas(&peca, &pontos, "cor", &travas, &mut c.motivos);
        }
    }
    let (ma, mb) = (medir(antes), medir(depois));
    c.mudanca.triangulos = [antes.triangulos(), depois.triangulos()];
    c.mudanca.tamanho_mm = [(ma.1 - ma.0).to_array(), (mb.1 - mb.0).to_array()];
    c.mudanca.volume_mm3 = [ma.2, mb.2];
    c.mudanca.lugar = lugar(c.mudanca.onde, mb.0.to_array(), mb.1.to_array());
    if ma.0.z.abs() <= 0.01 && mb.0.z.abs() > 0.01 && !c.mudanca.nenhuma() {
        let z = mb.0.z;
        c.avisos.push(format!(
            "a figura saiu do chão: o ponto mais baixo ficou em Z = {z:.2} mm"
        ));
    }
    c
}

fn xyz(p: DVec3) -> String {
    format!("{:.1},{:.1},{:.1}", p.x, p.y, p.z)
}

fn medir(cena: &Cena) -> (DVec3, DVec3, f64) {
    let l = cena.objetos.iter().map(|o| o.malha.medir());
    let vazia = (DVec3::INFINITY, DVec3::NEG_INFINITY, 0.0);
    l.fold(vazia, |s, m| {
        (
            s.0.min(m.minimo.into()),
            s.1.max(m.maximo.into()),
            s.2 + m.volume,
        )
    })
}

type Travadas<'a> = Vec<(&'a str, &'a Trava, Result<Alcance, String>)>;

fn achar_travas<'a>(antes: &Cena, travas: &'a BTreeMap<String, Trava>) -> Travadas<'a> {
    let achar =
        |(n, t): (&'a String, &'a Trava)| (n.as_str(), t, Alcance::novo(&t.area, antes, 0.0));
    travas.iter().map(achar).collect()
}

fn julgar_travas(
    peca: &str,
    pontos: &[DVec3],
    que: &str,
    travas: &Travadas,
    motivos: &mut Vec<String>,
) {
    for (nome, t, area) in travas {
        let motivo = match area {
            Ok(a) => {
                let n = a.dentro(peca, pontos).iter().filter(|d| **d).count();
                if n == 0 {
                    continue;
                }
                let por = match t.por {
                    Origem::Aprovada => "aprovada",
                    Origem::Mao => "editada à mão",
                };
                format!("mudou a {que} da área travada {nome} ({por}: {})", t.motivo)
            }
            Err(e) => format!("não sei mais onde fica a área travada {nome}: {e}"),
        };
        let motivo = format!("{motivo}. Para liberar: aceitar-zona");
        if !motivos.contains(&motivo) {
            motivos.push(motivo);
        }
    }
}

fn julgar_lugar(
    peca: &str,
    pontos: &[DVec3],
    que: &str,
    regras: &Regras,
    travas: &Travadas,
    motivos: &mut Vec<String>,
) {
    if !regras.zona.e_tudo() {
        let dentro = regras.zona.dentro(peca, pontos);
        let fora: Vec<DVec3> = (0..pontos.len())
            .filter(|&i| !dentro[i])
            .map(|i| pontos[i])
            .collect();
        if let Some(p) = fora.first() {
            let n = fora.len();
            motivos.push(format!(
                "{peca}: mudou fora da zona em {n} pontos, como em {}",
                xyz(*p)
            ));
        }
    }
    julgar_travas(peca, pontos, que, travas, motivos);
}

fn julgar_forma(
    peca: &str,
    a: &Malha,
    b: &Malha,
    d: &Diferenca,
    regras: &Regras,
    c: &mut Conferencia,
) {
    let mut recusa = |t: String| c.motivos.push(format!("{peca}: {t}"));
    if !d.pontos.is_empty() && !regras.altera.contains(&Dado::Forma) {
        recusa("a forma mudou, sem isso estar declarado".into());
    }
    if !d.mesma_ligacao && !regras.altera.contains(&Dado::Triangulos) {
        recusa("os triângulos mudaram, sem isso estar declarado".into());
    }
    if d.maior > regras.mudanca_max_mm {
        let max = regras.mudanca_max_mm;
        recusa(format!("andou {:.2} mm e o limite é {max} mm", d.maior));
    }
    if d.mesma_ligacao {
        // Os mesmos triângulos não abrem furo, mas podem ser esmagados.
        let area = |m: &Malha, f: u32| {
            let [p, q, r] = m.cantos(f as usize).map(DVec3::from);
            (q - p).cross(r - p).length() / 2.0
        };
        let perdida: Vec<f64> = (0..b.triangulos.len() as u32)
            .into_par_iter()
            .map(|f| (area(a, f), area(b, f)))
            .filter(|(x, y)| *x >= AREA_NULA && *y < AREA_NULA && y / x < 1e-4)
            .map(|x| x.0)
            .collect();
        if perdida.iter().sum::<f64>() > AREA_RUIM {
            recusa(format!(
                "quebrou a malha: {} faces ficaram sem área",
                perdida.len()
            ));
        }
    } else {
        let (x, y) = (
            Defeitos::achar(a, &Vizinhanca::nova(a)),
            Defeitos::achar(b, &Vizinhanca::nova(b)),
        );
        for (nome, x, y) in [
            ("arestas de borda", x.arestas_de_borda, y.arestas_de_borda),
            (
                "arestas com 3 ou mais faces",
                x.arestas_ramificadas,
                y.arestas_ramificadas,
            ),
            (
                "arestas viradas ao contrário",
                x.arestas_viradas,
                y.arestas_viradas,
            ),
        ] {
            if y > x {
                recusa(format!("quebrou a malha: de {x} para {y} {nome}"));
            }
        }
    }
    if b.triangulos.is_empty() {
        return;
    }
    let arvore = Arvore::nova(b);
    let cascas = Cascas::nova(&arvore);
    let avessas = |c: &Cascas| c.lista.iter().filter(|c| c.papel == Papel::Avesso).count();
    let mut antes = None;
    if avessas(&cascas) > 0 {
        let t = Arvore::nova(a);
        let k = Cascas::nova(&t);
        if avessas(&cascas) > avessas(&k) {
            recusa("quebrou a malha: uma casca ficou virada do avesso".into());
        }
        antes = Some((t, k));
    }
    let Some(minimo) = regras.parede_min_mm else {
        return;
    };
    let depois = Espessura::nova(&arvore, &cascas);
    let finos: Vec<(u32, f64)> = d
        .vertices
        .par_iter()
        .filter_map(|&v| Some((v, depois.no_vertice(v).filter(|t| *t < minimo)?)))
        .collect();
    if finos.is_empty() {
        return;
    }
    // Só pesa o que ficou mais fino do que era: figura de IA já vem com parede ruim.
    let (t, k) = antes.unwrap_or_else(|| {
        let t = Arvore::nova(a);
        let k = Cascas::nova(&t);
        (t, k)
    });
    let era = Espessura::nova(&t, &k);
    let afinou: BTreeMap<u32, f64> = finos
        .into_par_iter()
        .filter(|&(v, agora)| {
            let antes = if d.mesma_ligacao {
                era.no_vertice(v)
            } else {
                let p = t.mais_perto(ponto(b, v), f64::from(f32::MAX));
                p.and_then(|p| era.em(p.ponto, t.normal(p.face), k.da_face[p.face as usize]))
            };
            antes.is_none_or(|antes| agora < antes - AFINOU)
        })
        .collect::<Vec<_>>()
        .into_iter()
        .collect();
    let area: f64 = (0..b.triangulos.len() as u32)
        .map(|f| {
            let n = b.triangulos[f as usize]
                .iter()
                .filter(|v| afinou.contains_key(v))
                .count();
            let [p, q, r] = b.cantos(f as usize).map(DVec3::from);
            (q - p).cross(r - p).length() / 6.0 * n as f64
        })
        .sum();
    let pior = afinou.iter().min_by(|x, y| x.1.total_cmp(y.1));
    if let Some((&v, mm)) = pior.filter(|_| area > AREA_RUIM) {
        recusa(format!(
            "afinou a parede: {area:.1} mm² abaixo de {minimo} mm, até {mm:.2} mm em {}",
            xyz(ponto(b, v))
        ));
    }
}

/// Diferenças de imagem já calculadas: várias peças usam a mesma textura.
#[derive(Default)]
struct Retoques(BTreeMap<(usize, usize), Option<Retoque>>);

impl Retoques {
    /// Faces de `depois` que ficaram com outra cor. `iguais` diz a face do antes de
    /// cada uma; sem ele, a ordem é a mesma. Face nova não conta: ela é forma.
    fn faces(
        &mut self,
        antes: &Cena,
        ia: usize,
        depois: &Cena,
        ib: usize,
        iguais: Option<&[Option<u32>]>,
    ) -> Result<Vec<u32>, String> {
        let (a, b) = (&antes.objetos[ia].malha, &depois.objetos[ib].malha);
        let mesma_tinta = antes.materiais == depois.materiais && antes.imagens == depois.imagens;
        if mesma_tinta
            && iguais.is_none()
            && a.uv == b.uv
            && a.cor == b.cor
            && a.material == b.material
        {
            return Ok(vec![]);
        }
        let tinta = |cena: &Cena, m: &Malha, f: usize| {
            let i = m.material.get(f).copied().unwrap_or(0);
            let t = cena.materiais.get(usize::from(i));
            (
                t.map(|t| t.cor),
                t.and_then(|t| t.imagem).filter(|_| !m.uv.is_empty()),
            )
        };
        let pares: Vec<(u32, u32)> = (0..b.triangulos.len() as u32)
            .filter_map(|f| Some((iguais.map_or(Some(f), |l| l[f as usize])?, f)))
            .collect();
        let mut imagens = BTreeSet::new();
        for &(x, y) in &pares {
            let (x, y) = (
                tinta(antes, a, x as usize).1,
                tinta(depois, b, y as usize).1,
            );
            if let (Some(x), Some(y)) = (x, y) {
                imagens.insert((x, y));
            }
        }
        for (x, y) in imagens {
            let (p, q) = (&antes.imagens[x].dados, &depois.imagens[y].dados);
            if let Entry::Vacant(e) = self.0.entry((x, y)) {
                let r = (p != q).then(|| Retoque::novo(p, q)).transpose()?;
                e.insert(r);
            }
        }
        // Sem imagem, vale a cor do vértice ou, na falta dela, a do material.
        let visivel = |m: &Malha, tinta: Option<[f32; 4]>, v: u32| {
            let do_vertice = m.cor.get(v as usize).filter(|_| m.uv.is_empty());
            let do_material = || {
                let cor = |t: [f32; 4]| [0, 1, 2].map(|i| (em_srgb(t[i]) * 255.0).round() as u8);
                tinta.map_or([204; 3], cor)
            };
            do_vertice.map_or_else(do_material, |c| [c[0], c[1], c[2]])
        };
        let canto_de = |m: &Malha, f: u32, x: DVec3| {
            let c = m.cantos(f as usize).map(DVec3::from);
            (0..3).find(|&k| c[k] == x).unwrap_or(0)
        };
        Ok(pares
            .into_par_iter()
            .filter(|&(x, y)| {
                let (i, j) = (x as usize, y as usize);
                let ((cx, ix), (cy, iy)) = (tinta(antes, a, i), tinta(depois, b, j));
                // A mesma face pode começar por outro canto.
                let giro = if iguais.is_none() || i == j {
                    0
                } else {
                    canto_de(a, x, DVec3::from(b.cantos(j)[0]))
                };
                let k = |n: usize| (n + giro) % 3;
                match (ix, iy) {
                    (Some(p), Some(q)) => {
                        let outro_uv = (0..3).any(|n| a.uv[i][k(n)] != b.uv[j][n]);
                        outro_uv || self.0[&(p, q)].as_ref().is_some_and(|r| r.toca(b.uv[j]))
                    }
                    (None, None) => (0..3).any(|n| {
                        visivel(a, cx, a.triangulos[i][k(n)]) != visivel(b, cy, b.triangulos[j][n])
                    }),
                    _ => true,
                }
            })
            .map(|p| p.1)
            .collect())
    }
}
