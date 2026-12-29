//! A conferência que roda depois de cada operação. Compara o antes com o depois
//! e diz se a mudança pode ficar. Na dúvida, não pode.

use crate::{
    Arvore, Cena, Malha, Objeto, Vizinhanca,
    analise::lugar,
    contrato::Dado,
    defeitos::{AREA_NULA, Cascas, Defeitos, Grupos, Papel},
    formas,
    impressao::Espessura,
    regiao::Regiao,
    textura::{Retoque, em_srgb},
    zona::Alcance,
};
use glam::{DAffine3, DVec3};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};

/// Andou menos do que isto, em mm: é conta arredondada, não mudança.
pub const PARADO: f64 = 1e-3;
/// Só conta como parede afinada o que perdeu mais do que isto, em mm.
const AFINOU: f64 = 0.05;
/// Cosseno do ângulo, 45 graus, a partir do qual a beira de um corte não conta como parede fina.
const CUNHA: f64 = std::f64::consts::FRAC_1_SQRT_2;
/// Parte da área do corte que pode virar lasca sem recusar: num corte de figura com dobras,
/// sempre sobra uma pontinha.
const LASCA: f64 = 0.1;
/// Área de parede afinada, ou de face esmagada, que já recusa, em mm².
pub(crate) const AREA_RUIM: f64 = 1.0;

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
    /// Pontos da superfície que saíram do lugar, no antes e no depois. Com a mesma
    /// ligação, o de cada posição é o mesmo ponto nos dois.
    antes: Vec<DVec3>,
    depois: Vec<DVec3>,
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

/// Se `b` é `a` vista num espelho: a peça andou, todas as faces trocaram de lado juntas e
/// cada canto levou a pintura dele.
fn espelhada(a: &Malha, b: &Malha) -> bool {
    let igual = |x: &[u32; 3], y: &[u32; 3]| *x == [y[0], y[2], y[1]];
    a.posicoes != b.posicoes
        && (a.triangulos.len(), a.uv.len()) == (b.triangulos.len(), b.uv.len())
        && (&a.material, &a.cor) == (&b.material, &b.cor)
        && (a.triangulos.par_iter().zip(&b.triangulos)).all(|(x, y)| igual(x, y))
        && (a.uv.par_iter().zip(&b.uv)).all(|(x, y)| *x == [y[0], y[2], y[1]])
}

impl Diferenca {
    fn andou(&self) -> bool {
        !self.antes.is_empty() || !self.depois.is_empty()
    }

    fn nova(a: &Malha, b: &Malha) -> Self {
        if a.posicoes.len() == b.posicoes.len() && (a.triangulos == b.triangulos || espelhada(a, b))
        {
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
        let (antes, depois) = faces
            .map(|f| (meio(a, f), meio(b, f)))
            .filter(|(p, q)| p.distance(*q) > PARADO)
            .chain(vertices.iter().map(|&v| (ponto(a, v), ponto(b, v))))
            .unzip();
        let mais = vertices.iter().copied().max_by(|&x, &y| {
            andou[x as usize]
                .total_cmp(&andou[y as usize])
                .then(y.cmp(&x))
        });
        Self {
            antes,
            depois,
            maior: mais.map_or(0.0, |v| andou[v as usize]),
            onde: mais.map_or(DVec3::ZERO, |v| ponto(b, v)),
            vertices,
            mesma_ligacao: true,
            // No espelho os cantos vêm em outra ordem, e a pintura já foi comparada.
            iguais: (0..b.triangulos.len() as u32)
                .map(|f| (a.triangulos[f as usize] == b.triangulos[f as usize]).then_some(f))
                .collect(),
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
        // Entre faces iguais no mesmo lugar, vale a de mesma pintura.
        let pintura = |m: &Malha, f: u32| {
            let f = f as usize;
            (m.uv.get(f).copied(), m.material.get(f).copied())
        };
        for &(h, f) in &db {
            let i = da.partition_point(|x| x.0 < h);
            let mut gemeas = da[i..].iter().take_while(|x| x.0 == h).map(|x| x.1);
            let primeira = gemeas.clone().next();
            iguais[f as usize] = gemeas
                .find(|&g| pintura(a, g) == pintura(b, f))
                .or(primeira);
        }
        if a.posicoes == b.posicoes && a.triangulos.len() == b.triangulos.len() {
            // Face virada no lugar não é a gêmea que já estava ali, olhando para o outro lado.
            for (i, (x, y)) in iguais
                .iter_mut()
                .zip(a.triangulos.iter().zip(&b.triangulos))
            {
                if x != y {
                    *i = None;
                }
            }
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
        let (novos, tirados) = (longe(b, &novas, a), longe(a, &sumidas, b));
        let mais = novos
            .iter()
            .chain(&tirados)
            .rev()
            .max_by(|x, y| x.0.total_cmp(&y.0));
        Self {
            antes: tirados.iter().map(|x| x.1).collect(),
            depois: novos.iter().map(|x| x.1).collect(),
            vertices: novos.iter().filter_map(|x| x.2).collect(),
            maior: mais.map_or(0.0, |x| x.0),
            onde: mais.map_or(DVec3::ZERO, |x| x.1),
            mesma_ligacao: false,
            iguais,
        }
    }
}

/// Vértices e meios das faces que só um lado tem, contra o outro lado, e quanto cada um
/// está longe dele.
fn longe(m: &Malha, faces: &[u32], outra: &Malha) -> Vec<(f64, DVec3, Option<u32>)> {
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
}

/// As faces de `m` que não existem em `outra`: nenhuma, se a peça só trocou de nome.
fn sobra(m: &Malha, outra: &Malha) -> Vec<u32> {
    let l = digitais(outra);
    let so_dela = |x: &(u64, u32)| {
        let i = l.partition_point(|y| y.0 < x.0);
        l.get(i).is_none_or(|y| y.0 != x.0)
    };
    let mut faces: Vec<u32> = digitais(m)
        .into_iter()
        .filter(so_dela)
        .map(|x| x.1)
        .collect();
    faces.sort_unstable();
    faces
}

/// As malhas das peças com os nomes dados, numa só.
fn juntas(cena: &Cena, nomes: &BTreeSet<String>) -> Malha {
    let l = cena.objetos.iter().filter(|o| nomes.contains(&o.nome));
    formas::juntar(&l.map(|o| o.malha.clone()).collect::<Vec<_>>())
}

/// Peça que surgiu ou sumiu numa operação que declara mexer nas peças: ela não andou, e
/// nem tem um antes com que se comparar. Ficam as travas e o aviso de malha ruim.
fn julgar_peca(
    peca: &str,
    (velha, nova): (Option<&Objeto>, Option<&Objeto>),
    resto: &Malha,
    (regras, travas): (&Regras, &Travadas),
    c: &mut Conferencia,
) {
    let Some(o) = velha.or(nova) else { return };
    let sobrou = sobra(&o.malha, resto);
    if sobrou.is_empty() {
        return;
    }
    if velha.is_some_and(|o| o.travado) {
        c.motivos.push(format!("a peça {peca} está travada"));
    }
    if !travas.is_empty() {
        let pontos: Vec<DVec3> = longe(&o.malha, &sobrou, resto)
            .iter()
            .map(|x| x.1)
            .collect();
        julgar_travas(peca, &pontos, "forma", travas, &mut c.motivos);
    }
    if nova.is_some() {
        let t = sobrou.iter().flat_map(|&f| o.malha.triangulos[f as usize]);
        c.mudanca.vertices += t.collect::<BTreeSet<_>>().len();
        let d = Defeitos::achar(&o.malha, &Vizinhanca::nova(&o.malha));
        let ruins = d.arestas_ramificadas + d.arestas_viradas;
        if d.arestas_de_borda + ruins > 0 {
            c.avisos.push(format!(
                "a peça nova {peca} não está fechada: {} arestas de borda e {ruins} ruins",
                d.arestas_de_borda
            ));
        }
        let corta = regras.altera.contains(&Dado::Corte);
        if let Some(minimo) = regras.parede_min_mm.filter(|_| corta) {
            let (t, arvore) = (Arvore::nova(resto), Arvore::nova(&o.malha));
            let (k, cascas) = (Cascas::nova(&t), Cascas::nova(&arvore));
            let d = Diferenca::nova(resto, &o.malha);
            let depois = Espessura::nova(&arvore, &cascas);
            let (lasca, beira) = rente_ao_corte((&t, &k), &o.malha, &d, &depois, minimo);
            c.motivos.extend(lasca.map(|t| format!("{peca}: {t}")));
            c.avisos.extend(beira.map(|t| format!("{peca}: {t}")));
        }
    }
}

/// Onde cada peça, pelo nome, ganhou cópias inteiras dela mesma.
pub type Copias = BTreeMap<String, Vec<DAffine3>>;

/// `antes` e `depois` vêm de [`Cena::toda_no_lugar`].
pub fn conferir(antes: &Cena, depois: &Cena, regras: &Regras) -> Conferencia {
    conferir_copias(antes, depois, regras, &Copias::new())
}

/// Como [`conferir`], sabendo que partes da superfície nova são cópias da que já havia.
pub fn conferir_copias(
    antes: &Cena,
    depois: &Cena,
    regras: &Regras,
    copias: &Copias,
) -> Conferencia {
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
    let mexe_nas_pecas = regras.altera.contains(&Dado::Pecas) && na != nb;
    let sumiram = &na - &nb;
    let mut retoques = Retoques::default();
    for peca in &na | &nb {
        let acha = |cena: &Cena| cena.objetos.iter().position(|o| o.nome == peca);
        let (ia, ib) = (acha(antes), acha(depois));
        if mexe_nas_pecas && (ia.is_none() || ib.is_none()) {
            let dos_dois = (
                ia.map(|i| &antes.objetos[i]),
                ib.map(|i| &depois.objetos[i]),
            );
            let resto = if ia.is_none() {
                juntas(antes, &na)
            } else {
                juntas(depois, &nb)
            };
            julgar_peca(&peca, dos_dois, &resto, (regras, &travas), &mut c);
            continue;
        }
        let a = ia.map_or(&vazia, |i| &antes.objetos[i].malha);
        let b = ib.map_or(&vazia, |i| &depois.objetos[i].malha);
        // Quem sumiu pode ter entrado nesta peça: aí ele também é o antes dela.
        let com_as_outras;
        let a = if mexe_nas_pecas && !sumiram.is_empty() && a.triangulos != b.triangulos {
            com_as_outras = formas::juntar(&[a.clone(), juntas(antes, &sumiram)]);
            &com_as_outras
        } else {
            a
        };
        let d = if a.posicoes == b.posicoes && a.triangulos == b.triangulos {
            None
        } else {
            Some(Diferenca::nova(a, b))
        };
        let cor = match (ia, ib) {
            (Some(i), Some(j)) => {
                let n = antes.objetos[i].malha.triangulos.len() as u32;
                let iguais: Option<Vec<Option<u32>>> =
                    (d.as_ref()).map(|d| d.iguais.iter().map(|f| f.filter(|f| *f < n)).collect());
                match retoques.faces(antes, i, depois, j, iguais.as_deref()) {
                    Ok(l) => l,
                    Err(e) => {
                        c.motivos.push(format!("{peca}: {e}"));
                        continue;
                    }
                }
            }
            _ => vec![],
        };
        // Os mesmos triângulos, vindos de outra peça, não são mudança.
        let d = d.filter(|d| {
            d.andou() || d.mesma_ligacao || d.iguais.contains(&None) || !mexe_nas_pecas
        });
        let mudou_forma = d.as_ref().is_some_and(|d| d.andou() || !d.mesma_ligacao);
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
            julgar_lugar(&peca, &d, regras, &travas, &mut c.motivos);
            let copias = copias.get(&peca).map_or(&[][..], Vec::as_slice);
            julgar_forma((&peca, copias), (a, b), &d, regras, &mut c);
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

/// O que muda na peça sem mudar a superfície dela: pai, grupo, origem, visível, travada,
/// sombreado e modificadores. Anota em `c` as peças mexidas. `antes` e `depois` são as
/// peças como estão guardadas, na ordem delas.
pub fn conferir_arranjo(antes: &[Objeto], depois: &[Objeto], altera: &[Dado], c: &mut Conferencia) {
    let pai = |l: &[Objeto], o: &Objeto| o.pai.and_then(|p| Some(l.get(p)?.nome.clone()));
    for o in depois {
        let Some(a) = antes.iter().find(|a| a.nome == o.nome) else {
            continue;
        };
        let solta = |o: &Objeto| Objeto {
            pai: None,
            arestas_vivas: if altera.contains(&Dado::Triangulos) {
                vec![]
            } else {
                o.arestas_vivas.clone()
            },
            ..o.sem_malha()
        };
        if solta(a) == solta(o) && pai(antes, a) == pai(depois, o) {
            continue;
        }
        if !altera.contains(&Dado::Arranjo) {
            c.motivos.push(format!(
                "{}: mudou o arranjo da peça, sem isso estar declarado",
                o.nome
            ));
        }
        if !c.mudanca.pecas.contains(&o.nome) {
            c.mudanca.pecas.push(o.nome.clone());
        }
    }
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
    d: &Diferenca,
    regras: &Regras,
    travas: &Travadas,
    motivos: &mut Vec<String>,
) {
    if !regras.zona.e_tudo() {
        let saiu = regras.zona.dentro(peca, &d.antes);
        let mut chegou = regras.zona.chegou(peca, &d.depois);
        if d.mesma_ligacao {
            // O ponto que já era da área continua dela no lugar novo, mesmo que encoste
            // na peça vizinha, até onde o pedido o leva.
            let l = d.antes.iter().zip(&d.depois).zip(&saiu);
            for (c, ((p, q), saiu)) in chegou.iter_mut().zip(l) {
                *c = *c || (*saiu && p.distance(*q) <= regras.zona.folga());
            }
        }
        let l = d.depois.iter().zip(chegou).chain(d.antes.iter().zip(saiu));
        let fora: Vec<DVec3> = l.filter(|x| !x.1).map(|x| *x.0).collect();
        if let Some(p) = fora.first() {
            let n = fora.len();
            motivos.push(format!(
                "{peca}: mudou fora da zona em {n} pontos, como em {}",
                xyz(*p)
            ));
        }
    }
    let pontos = [&d.antes[..], &d.depois].concat();
    julgar_travas(peca, &pontos, "forma", travas, motivos);
}

fn julgar_forma(
    (peca, copias): (&str, &[DAffine3]),
    (a, b): (&Malha, &Malha),
    d: &Diferenca,
    regras: &Regras,
    c: &mut Conferencia,
) {
    let mut abriu = None;
    let mut recusa = |t: String| c.motivos.push(format!("{peca}: {t}"));
    if d.andou() && !regras.altera.contains(&Dado::Forma) {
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
            if y > x && nome == "arestas de borda" && regras.altera.contains(&Dado::Abertura) {
                abriu = Some(format!(
                    "{peca}: a malha ficou aberta, de {x} para {y} {nome}"
                ));
            } else if y > x {
                recusa(format!("quebrou a malha: de {x} para {y} {nome}"));
            }
        }
    }
    c.avisos.extend(abriu);
    let mut recusa = |t: String| c.motivos.push(format!("{peca}: {t}"));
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
    let separa = !d.mesma_ligacao && regras.altera.contains(&Dado::Corte);
    if separa {
        let (t, k) = antes.get_or_insert_with(|| {
            let t = Arvore::nova(a);
            let k = Cascas::nova(&t);
            (t, k)
        });
        let (lasca, beira) = rente_ao_corte((t, k), b, d, &depois, minimo);
        lasca.into_iter().for_each(&mut recusa);
        c.avisos.extend(beira.map(|t| format!("{peca}: {t}")));
    }
    let mut recusa = |t: String| c.motivos.push(format!("{peca}: {t}"));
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
    let voltas: Vec<DAffine3> = copias.iter().map(DAffine3::inverse).collect();
    let afinou: BTreeMap<u32, f64> = finos
        .into_par_iter()
        .filter(|&(v, agora)| {
            // A cópia exata de uma superfície tem a parede dela: não afinou nada.
            let copia = |m: &DAffine3| {
                let q = m.transform_point3(ponto(b, v));
                t.mais_perto(q, PARADO).is_some()
            };
            if voltas.iter().any(copia) {
                return false;
            }
            // Ao separar em peças, a beira do corte é uma quina, e não uma parede: perto dela a
            // medida sai logo ali do lado. Só não vale quando o corte passa rente à superfície.
            let beira = || {
                let q = t.mais_perto(ponto(b, v), minimo)?;
                let n = depois.normal(v)?;
                let abre = n.dot(t.normal(q.face)) > -CUNHA;
                Some(q.distancia > PARADO && abre)
            };
            if separa && beira().unwrap_or(false) {
                return false;
            }
            let antes = if d.mesma_ligacao {
                // Numa quina a medida vai de través, e basta ela virar um pouco para o número
                // pular. O vértice só andou: vale também a de antes na direção de agora.
                let nesta = depois
                    .normal(v)
                    .and_then(|n| era.em(ponto(a, v), n, era.casca(v)));
                let l = [era.no_vertice(v), nesta].into_iter().flatten();
                l.min_by(f64::total_cmp)
            } else {
                let p = t.mais_perto(ponto(b, v), f64::from(f32::MAX));
                p.and_then(|p| {
                    // Em cima de um vértice, a medida é a do vértice: numa quina, a da face
                    // olha para outro lado.
                    let cantos = a.triangulos[p.face as usize];
                    let nele = cantos
                        .into_iter()
                        .find(|&u| ponto(a, u).distance(p.ponto) < PARADO);
                    match nele {
                        Some(u) => era.no_vertice(u),
                        None => era.em(p.ponto, t.normal(p.face), k.da_face[p.face as usize]),
                    }
                })
            };
            antes.is_none_or(|antes| agora < antes - AFINOU)
        })
        .collect::<Vec<_>>()
        .into_iter()
        .collect();
    if let Some(t) = quanto_afinou(b, &afinou, minimo) {
        recusa(format!("afinou a parede: {t}"));
    }
}

/// `12.0 mm² abaixo de 1.2 mm, até 0.40 mm em x,y,z`, quando a área já pesa.
fn quanto_afinou(b: &Malha, afinou: &BTreeMap<u32, f64>, minimo: f64) -> Option<String> {
    let area: f64 = (0..b.triangulos.len())
        .map(|f| {
            let n = b.triangulos[f].iter();
            tamanho(b, f) / 3.0 * n.filter(|v| afinou.contains_key(v)).count() as f64
        })
        .sum();
    let (&v, mm) = afinou.iter().min_by(|x, y| x.1.total_cmp(y.1))?;
    (area > AREA_RUIM).then(|| {
        let onde = xyz(ponto(b, v));
        format!("{area:.1} mm² abaixo de {minimo} mm, até {mm:.2} mm em {onde}")
    })
}

fn tamanho(m: &Malha, f: usize) -> f64 {
    let [p, q, r] = m.cantos(f).map(DVec3::from);
    (q - p).cross(r - p).length() / 2.0
}

/// A parede que ficou entre o corte e a superfície que já existia, medida por ela: a face reta
/// de um corte só tem vértice na beira, e sozinha não mostra a lasca que deixou.
///
/// Devolve o motivo da recusa e o aviso. É lasca o lugar em que mais da metade da face do corte
/// ficou fina, e ela recusa quando pesa no corte inteiro. O resto só avisa: a beira, que afina
/// até zero em todo corte que atravessa uma superfície inclinada, e a pontinha solta.
fn rente_ao_corte(
    (t, k): (&Arvore, &Cascas),
    b: &Malha,
    d: &Diferenca,
    depois: &Espessura,
    minimo: f64,
) -> (Option<String>, Option<String>) {
    let faces: Vec<usize> = (0..b.triangulos.len())
        .into_par_iter()
        .filter(|&f| d.iguais[f].is_none() && t.mais_perto(meio(b, f as u32), PARADO).is_none())
        .collect();
    if faces.is_empty() {
        return (None, None);
    }
    let corte = Malha {
        posicoes: b.posicoes.clone(),
        triangulos: faces.iter().map(|&f| b.triangulos[f]).collect(),
        ..Default::default()
    };
    // As faces do corte que se ligam são um lugar só.
    let mut grupos = Grupos::novo(corte.posicoes.len());
    for x in &corte.triangulos {
        grupos.unir(x[0], x[1]);
        grupos.unir(x[1], x[2]);
    }
    let partes: Vec<u32> = corte.triangulos.iter().map(|x| grupos.raiz(x[0])).collect();
    let era = Espessura::nova(t, k);
    let arvore = Arvore::nova(&corte);
    let novos: BTreeSet<u32> = d.vertices.iter().copied().collect();
    let fino = |v: u32| {
        let (p, n) = (ponto(b, v), depois.normal(v)?);
        let q = arvore.raio(p - n * PARADO, -n, minimo - PARADO)?;
        let mm = q.distancia + PARADO;
        // Na quina do corte as duas faces abrem; onde é fino, uma fica de costas para a outra.
        let deitado = n.dot(q.normal).abs();
        let antes = t.mais_perto(p, PARADO)?;
        let antes = era.em(
            antes.ponto,
            t.normal(antes.face),
            k.da_face[antes.face as usize],
        );
        let afinou = antes.is_none_or(|antes| mm < antes - AFINOU);
        (deitado >= CUNHA && afinou).then_some((v, (mm, deitado, partes[q.face as usize])))
    };
    let finos: BTreeMap<u32, (f64, f64, u32)> = (0..b.posicoes.len() as u32)
        .into_par_iter()
        .filter(|v| !novos.contains(v))
        .filter_map(fino)
        .collect::<Vec<_>>()
        .into_iter()
        .collect();
    // Quanto de cada lugar do corte tem parede fina na frente.
    let mut lugares: BTreeMap<u32, [f64; 2]> = BTreeMap::new();
    for (f, parte) in partes.iter().enumerate() {
        lugares.entry(*parte).or_default()[1] += tamanho(&corte, f);
    }
    for f in 0..b.triangulos.len() {
        for (_, deitado, parte) in b.triangulos[f].iter().filter_map(|v| finos.get(v)) {
            lugares.entry(*parte).or_default()[0] += tamanho(b, f) / 3.0 * deitado;
        }
    }
    let e_lasca = |parte: &u32| lugares[parte][0] > lugares[parte][1] / 2.0;
    let area = |l: &dyn Fn(&u32) -> bool| {
        let l = lugares.iter().filter(|x| l(x.0));
        l.map(|x| x.1[1]).sum::<f64>()
    };
    let pesa = area(&e_lasca) > area(&|_| true) * LASCA;
    let so = |recusa: bool| {
        let l = finos.iter().filter(|x| (pesa && e_lasca(&x.1.2)) == recusa);
        let l = l.map(|(v, x)| (*v, x.0)).collect();
        quanto_afinou(b, &l, minimo)
    };
    (
        so(true).map(|t| format!("afinou a parede: o corte deixou uma lasca, {t}")),
        so(false).map(|t| format!("na beira do corte sobrou parede fina: {t}")),
    )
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
