//! A conferência que roda depois de cada operação. Compara o antes com o depois
//! e diz se a mudança pode ficar. Na dúvida, não pode.

use super::diferenca::{Diferenca, longe, meio, ponto, sobra};
use crate::{
    Arvore, Cena, Malha, Objeto, Vizinhanca,
    analise::lugar,
    contrato::Dado,
    defeitos::{AREA_NULA, Cascas, Defeitos, Grupos, Papel},
    formas,
    formula::mista::espalhar,
    impressao::Espessura,
    regiao::Regiao,
    textura::{Retoque, em_srgb},
    travadas::Travada,
    zona::Alcance,
};
use glam::{DAffine3, DVec3};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet, btree_map::Entry},
};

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

/// Para ver se uma face veio inteira de outro lugar, o lado maior dela se divide em tantas
/// partes, nenhuma menor do que `PASSO` mm.
const PARTES: f64 = 24.0;
const PASSO: f64 = 0.05;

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

impl Trava {
    /// Quem travou e por quê.
    pub fn por_que(&self) -> String {
        let por = match self.por {
            Origem::Aprovada => "aprovada",
            Origem::Mao => "editada à mão",
        };
        format!("{por}: {}", self.motivo)
    }
}

/// As travas que se acham em `cena`, para a operação que para na borda delas. A que não se acha
/// fica de fora daqui: quem a recusa é a conferência.
pub fn travadas(cena: &Cena, travas: &BTreeMap<String, Trava>) -> Vec<Travada> {
    let l = achar_travas(cena, travas).into_iter();
    l.filter_map(|(nome, t, area)| {
        Some(Travada {
            nome: nome.into(),
            por: t.por_que(),
            area: area.ok()?,
        })
    })
    .collect()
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

/// As malhas das peças com os nomes dados, numa só.
fn juntas(cena: &Cena, nomes: &BTreeSet<String>) -> Malha {
    let l = cena.objetos.iter().filter(|o| nomes.contains(&o.nome));
    formas::juntar(&l.map(|o| o.malha.clone()).collect::<Vec<_>>())
}

/// As malhas numa só, com a pintura de cada face: é por ela que duas faces no mesmo lugar se
/// distinguem. Quem não tem pintura fica com a mesma que a operação de juntar peças lhe dá.
fn juntas_pintadas(l: &[&Malha]) -> Malha {
    let mut junta = formas::juntar(&l.iter().map(|m| (*m).clone()).collect::<Vec<_>>());
    if l.iter().any(|m| !m.uv.is_empty()) {
        for m in l {
            let falta = m.triangulos.len() - m.uv.len();
            junta.uv.extend(&m.uv);
            junta.uv.extend(vec![[[0.0; 2]; 3]; falta]);
        }
    }
    if l.iter().any(|m| !m.material.is_empty()) {
        for m in l {
            let falta = m.triangulos.len() - m.material.len();
            junta.material.extend(&m.material);
            junta.material.extend(vec![0; falta]);
        }
    }
    junta
}

/// Se cortar `a` em `resto` e `nova` mexe fora da zona, pela mesma conta que julga o corte
/// depois de feito.
pub(super) fn corta_fora(
    peca: &str,
    a: &Malha,
    (resto, nova): (&Malha, Malha),
    zona: &Alcance,
) -> bool {
    let regras = Regras {
        zona,
        travas: &BTreeMap::new(),
        altera: &[],
        mudanca_max_mm: 0.0,
        parede_min_mm: None,
    };
    let levado = Levado { novas: nova };
    let mut motivos = Vec::new();
    julgar_lugar(
        peca,
        (a, &Diferenca::nova(a, resto)),
        &regras,
        (&Travadas::new(), Some(&levado)),
        &mut motivos,
    );
    !motivos.is_empty()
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

/// Como se mede a parede de uma peça por fórmula que mudou.
#[derive(Clone, Debug, Default)]
pub struct Lisa {
    /// As malhas de antes e de depois com a rosca lisa. `None` é a malha de verdade.
    pub malhas: [Option<Malha>; 2],
    /// A peça é toda por fórmula: a beira de um furo também conta, e o veredito é o mesmo num
    /// pedido só e em passos separados. Na figura, só conta o que saiu da superfície dela.
    pub inteira: bool,
    /// As partes que a mudança só levou de um lugar para outro.
    pub levadas: Vec<Levada>,
}

/// Uma parte igual à que já havia, em outro lugar.
#[derive(Clone, Debug)]
pub struct Levada {
    /// A superfície dela onde está agora.
    pub forma: Malha,
    /// Do lugar de agora para o de antes.
    pub volta: DAffine3,
}

/// O que se sabe de uma peça ao julgar a forma dela.
#[derive(Clone, Copy)]
struct Dela<'a> {
    peca: &'a str,
    copias: &'a [DAffine3],
    inteira: bool,
    levadas: &'a [Levada],
}

/// Pelo nome da peça. A peça nova que está aqui também tem a parede medida.
pub type Lisas = BTreeMap<String, Lisa>;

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
    conferir_com(antes, depois, regras, (copias, &Lisas::new()))
}

/// Como [`conferir_copias`], sabendo com que malha se mede a parede das peças por fórmula.
pub fn conferir_com(
    antes: &Cena,
    depois: &Cena,
    regras: &Regras,
    (copias, lisas): (&Copias, &Lisas),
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
    let corta = mexe_nas_pecas && regras.altera.contains(&Dado::Corte);
    let levado = corta.then(|| Levado {
        novas: juntas(depois, &(&nb - &na)),
    });
    let mut retoques = Retoques::default();
    for peca in &na | &nb {
        let acha = |cena: &Cena| cena.objetos.iter().position(|o| o.nome == peca);
        let (ia, ib) = (acha(antes), acha(depois));
        let dos_dois = [
            ia.map(|i| &antes.objetos[i]),
            ib.map(|i| &depois.objetos[i]),
        ];
        // O objeto real não se imprime: nele só se diz se mudou.
        if dos_dois.iter().flatten().any(|o| o.e_real()) {
            if let [Some(a), Some(b)] = dos_dois {
                if a.malha == b.malha {
                    continue;
                }
                c.mudanca.pecas.push(peca);
            }
            c.mudanca.vertices += dos_dois[1].map_or(0, |o| o.malha.posicoes.len());
            continue;
        }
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
            if let (Some(l), None, Some(o)) = (lisas.get(&peca), ia, dos_dois.1) {
                let b = l.malhas[1].as_ref().unwrap_or(&o.malha);
                let dela = Dela {
                    peca: &peca,
                    copias: &[],
                    inteira: l.inteira,
                    levadas: &[],
                };
                julgar_lisa(dela, (&vazia, b), regras, &mut c);
            }
            continue;
        }
        let a = ia.map_or(&vazia, |i| &antes.objetos[i].malha);
        let b = ib.map_or(&vazia, |i| &depois.objetos[i].malha);
        // Quem sumiu pode ter entrado nesta peça: aí ele também é o antes dela.
        let com_as_outras;
        let a = if mexe_nas_pecas && !sumiram.is_empty() && a.triangulos != b.triangulos {
            let l = antes.objetos.iter().filter(|o| sumiram.contains(&o.nome));
            let l: Vec<&Malha> = std::iter::once(a).chain(l.map(|o| &o.malha)).collect();
            com_as_outras = juntas_pintadas(&l);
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
                let faces = b.triangulos.len() as u32;
                // Só a face que já era desta peça tem uma cor de antes para comparar.
                let iguais: Option<Vec<Option<u32>>> = match &d {
                    Some(d) => Some(d.iguais.iter().map(|f| f.filter(|f| *f < n)).collect()),
                    None if faces > n => Some((0..faces).map(|f| (f < n).then_some(f)).collect()),
                    None => None,
                };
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
            julgar_lugar(
                &peca,
                (a, &d),
                regras,
                (&travas, levado.as_ref()),
                &mut c.motivos,
            );
            let copias = copias.get(&peca).map_or(&[][..], Vec::as_slice);
            let lisa = lisas.get(&peca);
            let dela = Dela {
                peca: &peca,
                copias,
                inteira: lisa.is_some_and(|l| l.inteira),
                levadas: lisa.map_or(&[], |l| &l.levadas),
            };
            match lisa.map(|l| &l.malhas) {
                Some([x, y]) if x.is_some() || y.is_some() => {
                    let sem_parede = Regras {
                        parede_min_mm: None,
                        ..*regras
                    };
                    julgar_forma(dela, (a, b), &d, &sem_parede, &mut c);
                    let par = (x.as_ref().unwrap_or(a), y.as_ref().unwrap_or(b));
                    julgar_lisa(dela, par, regras, &mut c);
                }
                _ => julgar_forma(dela, (a, b), &d, regras, &mut c),
            }
        }
        if !cor.is_empty() {
            c.mudanca.faces_com_outra_cor += cor.len();
            if !regras.altera.contains(&Dado::Cor) {
                c.motivos
                    .push(format!("{peca}: a cor mudou, sem isso estar declarado"));
            }
            // A face que cruza a borda da zona vale pelo canto que está dentro.
            let cantos = |f: u32| b.cantos(f as usize).map(DVec3::from);
            let fora: Vec<DVec3> = if regras.zona.e_tudo() {
                vec![]
            } else {
                // Todos de uma vez: procurar a área é caro.
                let todos: Vec<DVec3> = cor.iter().flat_map(|&f| cantos(f)).collect();
                let dentro = regras.zona.dentro(&peca, &todos);
                let l = cor.iter().zip(dentro.chunks(3));
                l.filter(|x| !x.1.contains(&true))
                    .map(|x| meio(b, *x.0))
                    .collect()
            };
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
            // Quem mexe na forma leva a fórmula junto; quem só declara outra coisa, não.
            formula: if altera.contains(&Dado::Arranjo) {
                o.formula.clone()
            } else {
                None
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
    let l = cena.objetos.iter().filter(|o| !o.e_real());
    let l = l.map(|o| o.malha.medir());
    let vazia = (DVec3::INFINITY, DVec3::NEG_INFINITY, 0.0);
    let l = l.fold(vazia, |s, m| {
        (
            s.0.min(m.minimo.into()),
            s.1.max(m.maximo.into()),
            s.2 + m.volume,
        )
    });
    // Sem nenhuma peça, o tamanho é zero, e não infinito.
    if l.0.x > l.1.x {
        (DVec3::ZERO, DVec3::ZERO, 0.0)
    } else {
        l
    }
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
                format!("mudou a {que} da área travada {nome} ({})", t.por_que())
            }
            Err(e) => format!("não sei mais onde fica a área travada {nome}: {e}"),
        };
        let motivo = format!("{motivo}. Para liberar: aceitar-zona");
        if !motivos.contains(&motivo) {
            motivos.push(motivo);
        }
    }
}

/// O que o corte levou para as peças novas. A emenda serrilhada nunca passa bem no plano: uma
/// faixa ao lado da área vai junto com ela, e isso não é mexer fora.
struct Levado {
    novas: Malha,
}

impl Levado {
    /// Da superfície da peça nova, no máximo esta parte pode não ser da área.
    const JUNTO: f64 = 0.15;
    /// Folga entre as duas peças em que o corte ainda conta como o mesmo lugar.
    const NO_CORTE: f64 = 0.6;

    /// Tira de `fora` o que foi para a peça nova. O que passa do limite continua fora.
    fn tirar(&self, a: &Malha, peca: &str, zona: &Alcance, fora: Vec<DVec3>) -> Vec<DVec3> {
        let arvore = Arvore::nova(&self.novas);
        let nela = |p: &DVec3| arvore.mais_perto(*p, Self::NO_CORTE).is_some();
        let ficam: Vec<DVec3> = fora.par_iter().copied().filter(|p| !nela(p)).collect();
        if !ficam.is_empty() {
            return ficam;
        }
        let velhas: BTreeSet<[u32; 3]> = a.posicoes.iter().map(|p| p.map(f32::to_bits)).collect();
        let era = |t: &&[u32; 3]| {
            let mut l = t
                .iter()
                .map(|&v| self.novas.posicoes[v as usize].map(f32::to_bits));
            l.all(|p| velhas.contains(&p))
        };
        let faces: Vec<[DVec3; 3]> = (self.novas.triangulos.iter().filter(era))
            .map(|t| t.map(|v| ponto(&self.novas, v)))
            .collect();
        let meios: Vec<DVec3> = faces.iter().map(|[p, q, r]| (*p + *q + *r) / 3.0).collect();
        let mm2 = |[p, q, r]: &[DVec3; 3]| (*q - *p).cross(*r - *p).length() / 2.0;
        let (mut toda, mut de_outro) = (0.0, 0.0);
        for (f, da_area) in faces.iter().zip(zona.dentro(peca, &meios)) {
            toda += mm2(f);
            de_outro += if da_area { 0.0 } else { mm2(f) };
        }
        if de_outro <= toda * Self::JUNTO {
            vec![]
        } else {
            fora
        }
    }
}

fn julgar_lugar(
    peca: &str,
    (a, d): (&Malha, &Diferenca),
    regras: &Regras,
    (travas, levado): (&Travadas, Option<&Levado>),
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
        let mut fora: Vec<DVec3> = l.filter(|x| !x.1).map(|x| *x.0).collect();
        if let Some(l) = levado.filter(|_| !fora.is_empty()) {
            fora = l.tirar(a, peca, regras.zona, fora);
        }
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
    dela: Dela,
    (a, b): (&Malha, &Malha),
    d: &Diferenca,
    regras: &Regras,
    c: &mut Conferencia,
) {
    let Dela { peca, inteira, .. } = dela;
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
    if let Some(minimo) = regras.parede_min_mm {
        let depois = Espessura::nova(&arvore, &cascas);
        let vertices = quais_medir(d, b, inteira);
        julgar_parede(
            dela,
            (a, b),
            (d, &vertices, &depois),
            antes,
            (regras, minimo),
            c,
        );
    }
}

/// Os vértices de `b` em que se mede a parede.
fn quais_medir<'a>(d: &'a Diferenca, b: &Malha, inteira: bool) -> Cow<'a, [u32]> {
    if inteira {
        Cow::Owned(d.com_a_beira(b))
    } else {
        Cow::Borrowed(&d.vertices)
    }
}

/// A parede de `b`, quando ela não é a malha que se imprime.
fn julgar_lisa(dela: Dela, (a, b): (&Malha, &Malha), regras: &Regras, c: &mut Conferencia) {
    let Some(minimo) = regras.parede_min_mm.filter(|_| a != b) else {
        return;
    };
    let (d, arvore) = (Diferenca::nova(a, b), Arvore::nova(b));
    let cascas = Cascas::nova(&arvore);
    let depois = Espessura::nova(&arvore, &cascas);
    julgar_parede(
        dela,
        (a, b),
        (&d, &quais_medir(&d, b, dela.inteira), &depois),
        None,
        (regras, minimo),
        c,
    );
}

/// O que ficou mais fino do que `minimo` e não era.
fn julgar_parede<'a>(
    dela: Dela,
    (a, b): (&'a Malha, &'a Malha),
    (d, vertices, depois): (&Diferenca, &[u32], &Espessura),
    mut antes: Option<(Arvore<'a>, Cascas)>,
    (regras, minimo): (&Regras, f64),
    c: &mut Conferencia,
) {
    let peca = dela.peca;
    let separa = !d.mesma_ligacao && regras.altera.contains(&Dado::Corte);
    if separa {
        let (t, k) = antes.get_or_insert_with(|| {
            let t = Arvore::nova(a);
            let k = Cascas::nova(&t);
            (t, k)
        });
        let (lasca, beira) = rente_ao_corte((t, k), b, d, depois, minimo);
        let l = lasca.into_iter();
        c.motivos.extend(l.map(|t| format!("{peca}: {t}")));
        c.avisos.extend(beira.map(|t| format!("{peca}: {t}")));
    }
    let mut recusa = |t: String| c.motivos.push(format!("{peca}: {t}"));
    let finos: Vec<(u32, f64)> = vertices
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
    let voltas: Vec<DAffine3> = dela.copias.iter().map(DAffine3::inverse).collect();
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
    let ja_era = so_andou(dela.levadas, b, &afinou, depois, (&t, &k, &era));
    let conta = |f: usize, v: u32| !ja_era.contains(&(f, v));
    if let Some(t) = quanto_afinou_onde(b, &afinou, minimo, &conta) {
        recusa(format!("afinou a parede: {t}"));
    }
}

/// Os cantos finos, por face e vértice, que são a parede de antes levada para outro lugar. O
/// vértice tem de estar numa parte que só andou e já ser fino no lugar de onde veio; e a face
/// inteira tem de vir da superfície de antes, pelo mesmo movimento: o que cresceu ou apareceu
/// não vem.
fn so_andou(
    levadas: &[Levada],
    b: &Malha,
    afinou: &BTreeMap<u32, f64>,
    depois: &Espessura,
    (t, k, era): (&Arvore, &Cascas, &Espessura),
) -> BTreeSet<(usize, u32)> {
    let mut l = BTreeSet::new();
    if levadas.is_empty() || afinou.is_empty() {
        return l;
    }
    let faces: Vec<(usize, u32)> = (b.triangulos.iter().enumerate())
        .flat_map(|(f, x)| x.map(|v| (f, v)))
        .filter(|x| afinou.contains_key(&x.1))
        .collect();
    for parte in levadas {
        let forma = Arvore::nova(&parte.forma);
        let volta = |p: DVec3| parte.volta.transform_point3(p);
        let ja_fino = |v: u32, mm: f64| {
            let p = ponto(b, v);
            forma.mais_perto(p, PARADO)?;
            let q = t.mais_perto(volta(p), PARADO)?;
            let n = parte.volta.transform_vector3(depois.normal(v)?).normalize();
            let antes = era.em(q.ponto, n, k.da_face[q.face as usize])?;
            Some(mm >= antes - AFINOU)
        };
        let vieram: BTreeSet<u32> = (afinou.par_iter())
            .filter(|(v, mm)| ja_fino(**v, **mm).unwrap_or(false))
            .map(|x| *x.0)
            .collect();
        let veio_inteira = |f: usize| {
            let c = b.cantos(f).map(DVec3::from);
            let [p, q, r] = c;
            let maior = p.distance(q).max(q.distance(r)).max(r.distance(p));
            espalhar(c, (maior / PARTES).max(PASSO))
                .all(|p| t.mais_perto(volta(p), PARADO).is_some())
        };
        l.par_extend(
            (faces.par_iter().copied()).filter(|x| vieram.contains(&x.1) && veio_inteira(x.0)),
        );
    }
    l
}

/// `ficou fino demais para imprimir: 12.0 mm² abaixo de 1.2 mm, até 0.40 mm em x,y,z`,
/// quando a área já pesa.
fn quanto_afinou(b: &Malha, afinou: &BTreeMap<u32, f64>, minimo: f64) -> Option<String> {
    quanto_afinou_onde(b, afinou, minimo, &|_, _| true)
}

/// Só com os cantos, por face e vértice, em que `conta`.
fn quanto_afinou_onde(
    b: &Malha,
    afinou: &BTreeMap<u32, f64>,
    minimo: f64,
    conta: &dyn Fn(usize, u32) -> bool,
) -> Option<String> {
    let mut contam = BTreeSet::new();
    let mut area = 0.0;
    for (f, t) in b.triangulos.iter().enumerate() {
        let l = t.iter().filter(|v| afinou.contains_key(v) && conta(f, **v));
        let n = l.map(|v| contam.insert(*v)).count();
        area += tamanho(b, f) / 3.0 * n as f64;
    }
    let l = afinou.iter().filter(|x| contam.contains(x.0));
    let (&v, mm) = l.min_by(|x, y| x.1.total_cmp(y.1))?;
    (area > AREA_RUIM).then(|| {
        let onde = xyz(ponto(b, v));
        format!(
            "ficou fino demais para imprimir: {area:.1} mm² abaixo de {minimo} mm, até {mm:.2} mm \
             em {onde}"
        )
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
        so(false).map(|t| format!("na beira do corte, {t}")),
    )
}

/// O meio de cada face que ficou com outra cor, nas peças com os mesmos triângulos.
pub fn onde_mudou_a_cor(antes: &Cena, depois: &Cena) -> Result<Vec<DVec3>, String> {
    let mut retoques = Retoques::default();
    let mut l = Vec::new();
    for (ib, o) in depois.objetos.iter().enumerate() {
        let mesma = |x: &Objeto| x.nome == o.nome && x.malha.triangulos == o.malha.triangulos;
        if let Some(ia) = antes.objetos.iter().position(mesma) {
            let faces = retoques.faces(antes, ia, depois, ib, None)?;
            l.extend(faces.into_iter().map(|f| meio(&o.malha, f)));
        }
    }
    Ok(l)
}

/// Até onde o lugar na imagem ainda é o mesmo: a conta de sólidos refaz a face e arredonda. É
/// um centésimo de ponto numa imagem de 8192.
const MESMO_UV: f32 = 1e-6;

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
                        let longe = |x: [f32; 2], y: [f32; 2]| {
                            (0..2).any(|e| (x[e] - y[e]).abs() > MESMO_UV)
                        };
                        let outro_uv = (0..3).any(|n| longe(a.uv[i][k(n)], b.uv[j][n]));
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
