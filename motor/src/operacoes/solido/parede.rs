//! A espessura da peça: engrossar só onde ela é fina e deixar oco com parede certa.

use crate::operacoes::{Parte, registro::operacao};
use crate::{
    Arvore, Cena,
    alisamento::{crescer, passadas, vizinhos},
    campo::{BLOCOS_MAX, Campo, Faixa},
    conferencia::AREA_RUIM,
    contrato::{Dado, Exigencia, Operacao},
    cruzar::{acompanhar, como_os_vizinhos, recuar},
    defeitos::Cascas,
    impressao::Espessura,
    obra::Obra,
    onde::Onde,
    pintura::repintar,
    zona::Zona,
};
use glam::DVec3;
use rayon::prelude::*;
use schemars::JsonSchema;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Engrossar {
    /// A parede que tem de haver em toda a área.
    #[schemars(range(min = 0.1, max = 20.0))]
    pub minimo_mm: f64,
    /// Quantas vezes mede e empurra. Cada volta corrige o que a anterior deixou.
    #[serde(default = "quatro")]
    #[schemars(range(min = 1, max = 20))]
    pub iteracoes: u32,
    /// Quanto cada lado passa do mínimo, para a conta arredondada não faltar.
    #[serde(default = "vigesimo")]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub margem_mm: f64,
    /// Passadas de alisamento no que engrossou.
    #[serde(default = "dois")]
    #[schemars(range(min = 0, max = 50))]
    pub suavizar_final: u32,
    /// Só esta parte, com queda suave. Sem ela, a área do pedido ou a peça inteira.
    pub regiao: Option<Parte>,
}

fn quatro() -> u32 {
    4
}

fn dois() -> u32 {
    2
}

fn vigesimo() -> f64 {
    0.05
}

/// Falta menor do que isto não vale outra volta.
const TOLERA: f64 = 0.02;
/// A conferência recusa quem afinou mais de 0,05 mm: aqui se para um pouco antes.
const AFINOU: f64 = 0.04;
/// Parede acima disto não é fina em perfil nenhum.
const GROSSA: f64 = 1.25;
/// Quantos mm a subida perde a cada mm para longe de onde faltava parede.
const RAMPA: f64 = 0.4;

operacao! {
    Engrossar: "engrossar",
    "deixa a parede com a espessura mínima, mexendo só onde ela é mais fina do que isso",
    ["engrossar", "parede fina", "espessura", "mais grosso", "quebra fácil", "reforçar"],
    altera [Dado::Forma], exige [], ate 20.0;

    fn zona(&self) -> Option<Zona> {
        self.regiao.as_ref().and_then(Parte::zona)
    }

    fn folga(&self) -> f64 {
        self.minimo_mm / 2.0 + self.margem_mm
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let quem = Parte::quem(self.regiao.as_ref(), cena, alvo, onde)?;
        let (mut finos, mut sobrou, mut menor) = (0, 0, f64::MAX);
        for (k, &i) in alvo.iter().enumerate() {
            let mut o = Obra::abrir(cena, i);
            let peso: Vec<f64> = (0..o.p.len()).map(|v| quem.de(k, v, o.p[v])).collect();
            let viz = o.vizinhanca();
            let todos: Vec<u32> = (0..o.p.len() as u32).filter(|&v| peso[v as usize] > 0.0).collect();
            if todos.is_empty() {
                continue;
            }
            let volta = vizinhos(&o, &viz, &todos);
            let mut mexidos: BTreeMap<u32, f64> = BTreeMap::new();
            let inteira = o.p.clone();
            let era = o.malha();
            let era = Arvore::nova(&era);
            let cascas = Cascas::nova(&era);
            let era = Espessura::nova(&era, &cascas);
            // Quanto falta em cada vértice, em quantos falta e o pior deles.
            let ainda = |v: &f64| *v > TOLERA;
            let faltando = |o: &Obra, medir: fn(&Obra, &[u32]) -> Vec<f64>| {
                let parede = medir(o, &todos);
                let falta: Vec<f64> = parede.iter().map(|t| (self.minimo_mm - t).max(0.0)).collect();
                let n = (falta.iter().zip(&todos)).filter(|x| ainda(x.0) && peso[*x.1 as usize] > 0.5);
                let n = n.count();
                let maior = falta.iter().copied().fold(0.0, f64::max);
                (falta, n, maior)
            };
            // Quando nenhum vértice é fino, a parede pode ser fina no meio das faces.
            let em_vertices = faltando(&o, espessuras).1 > 0;
            let medir = if em_vertices { espessuras } else { nas_faces };
            // A melhor volta: num vão apertado, insistir estraga o que já estava bom.
            let mut melhor = (usize::MAX, 0, inteira.clone(), BTreeMap::new());
            for vez in 0..=self.iteracoes {
                let (falta, n, maior) = faltando(&o, medir);
                if vez == 0 {
                    finos += n;
                }
                if n < melhor.0 {
                    melhor = (n, vez, o.p.clone(), mexidos.clone());
                }
                if maior <= TOLERA || vez == self.iteracoes || vez > melhor.1 + 1 {
                    break;
                }
                // Cada lado anda metade do que falta. Em volta, a subida desce em rampa: sem
                // ela, o que engrossou viraria uma aba.
                let mut d = vec![0.0; o.p.len()];
                for (&v, f) in todos.iter().zip(&falta) {
                    d[v as usize] = if ainda(f) { f / 2.0 + self.margem_mm } else { 0.0 };
                }
                em_rampa(&o, &todos, &volta, &mut d, 1.0, RAMPA);
                let normais = para_fora(&o);
                let livre = livres(&o, &todos, &normais, &d);
                for (&v, livre) in todos.iter().zip(livre) {
                    let v = v as usize;
                    d[v] = (d[v] * peso[v]).min(livre * 0.45);
                }
                // E quem está preso num vão segura os vizinhos.
                em_rampa(&o, &todos, &volta, &mut d, -1.0, RAMPA);
                let antes = o.p.clone();
                for &v in &todos {
                    let u = v as usize;
                    if d[u] > 1e-6 {
                        o.p[u] += normais[u] * d[u];
                        mexidos.insert(v, peso[u] * 0.6);
                    }
                }
                acompanhar(&mut o, &antes, &viz);
            }
            (o.p, mexidos) = (melhor.2, melhor.3);
            let antes = o.p.clone();
            if em_vertices {
                // Em face grande o alisamento comeria os cantos da peça.
                passadas(&mut o, &viz, &mexidos, self.suavizar_final, 0.3, true);
            }
            acompanhar(&mut o, &antes, &viz);
            // Numa dobra apertada, um lado que anda pode deixar o outro mais fino do que era.
            // Ali ele anda como os vizinhos; se não basta, volta em rampa; e, no que ainda
            // sobrar, volta de todo, que sempre termina.
            for vez in 0..20 {
                let andou = |v: &u32| o.p[*v as usize] != inteira[*v as usize];
                let l = afinados(&o, &todos, &era, &inteira);
                let finos: BTreeSet<u32> = l.iter().map(|x| x.0).filter(andou).collect();
                // Um pontinho perdido a conferência deixa, e desfazer em volta sairia caro.
                let pesa = |t: &[u32; 3]| t.iter().filter(|v| finos.contains(v)).count() as f64;
                let area = |f: usize| pesa(&o.t[f]) * o.vetor(f as u32).length() / 6.0;
                let vivas = (0..o.t.len()).filter(|&f| !o.mortas[f]);
                let pouco = vivas.map(area).sum::<f64>() < AREA_RUIM / 2.0;
                // Pode ter sido o outro lado que veio.
                let l = l.into_iter().flat_map(|(v, f)| {
                    let outro = f.map_or([v; 3], |f| o.t[f as usize]);
                    outro.into_iter().chain([v])
                });
                let pior: BTreeSet<u32> = l.filter(andou).collect();
                if pouco {
                    // Mexer aqui pode ter dobrado a malha, e desdobrar pode afinar de novo.
                    let antes = o.p.clone();
                    if vez < 9 {
                        acompanhar(&mut o, &inteira, &viz);
                    } else {
                        recuar(&mut o, &inteira);
                    }
                    if o.p == antes {
                        break;
                    }
                } else if vez < 4 {
                    let l = crescer(&o, &viz, &pior, 1 + vez);
                    como_os_vizinhos(&mut o, &inteira, &viz, &l);
                } else if vez < 9 {
                    let l = crescer(&o, &viz, &pior, vez - 4);
                    voltar(&mut o, &inteira, &todos, &volta, &l);
                } else {
                    let l = crescer(&o, &viz, &pior, vez - 9);
                    l.iter().for_each(|&v| o.p[v as usize] = inteira[v as usize]);
                }
            }
            recuar(&mut o, &inteira);
            let (_, n, maior) = faltando(&o, medir);
            sobrou += n;
            menor = menor.min(self.minimo_mm - maior);
            o.fechar(cena, i);
        }
        if finos == 0 {
            return Err(format!("a área já tem {} mm de parede ou mais", self.minimo_mm));
        }
        // Quina e ponta continuam finas por natureza; o resto precisa ter engrossado.
        if sobrou * 2 > finos {
            return Err(format!(
                "{sobrou} de {finos} pontos continuam abaixo de {} mm (o pior com {:.2}): não há \
                 para onde crescer. Aumente iteracoes ou diminua o mínimo",
                self.minimo_mm, menor.max(0.0)
            ));
        }
        Ok(())
    }
}

/// Para onde cada vértice anda, e quanto, para todas as faces em volta dele andarem 1 mm.
/// Sem isto a quina andaria menos que as faces, e a borda da chapa continuaria fina.
fn para_fora(o: &Obra) -> Vec<DVec3> {
    let n = o.normais(&|_| true);
    let vivas = || (0..o.t.len() as u32).filter(|&f| !o.mortas[f as usize]);
    // Uma lasca virada de lado não faz quina: só conta a face de bom tamanho.
    let mut grande = vec![0.0_f64; n.len()];
    for f in vivas() {
        let area = o.vetor(f).length();
        o.t[f as usize]
            .iter()
            .for_each(|&v| grande[v as usize] = grande[v as usize].max(area));
    }
    let mut menor = vec![1.0_f64; n.len()];
    for f in vivas() {
        let (da_face, area) = (o.normal(f), o.vetor(f).length());
        for v in o.t[f as usize].map(|v| v as usize) {
            if area > grande[v] * 0.1 {
                menor[v] = menor[v].min(da_face.dot(n[v]));
            }
        }
    }
    n.iter().zip(menor).map(|(n, m)| *n / m.max(0.5)).collect()
}

/// Traz os vértices dados para onde estavam, e quem está em volta em rampa.
fn voltar(o: &mut Obra, antes: &[DVec3], todos: &[u32], volta: &[Vec<u32>], quais: &BTreeSet<u32>) {
    let andou: Vec<f64> = o.p.iter().zip(antes).map(|(p, q)| p.distance(*q)).collect();
    let mut d = andou.clone();
    quais.iter().for_each(|&v| d[v as usize] = 0.0);
    em_rampa(o, todos, volta, &mut d, -1.0, RAMPA * 2.0);
    for &v in todos {
        let v = v as usize;
        if d[v] < andou[v] {
            o.p[v] = antes[v].lerp(o.p[v], d[v] / andou[v]);
        }
    }
}

/// Ninguém fica mais de `rampa` por mm abaixo do vizinho; com `sinal` negativo, acima.
fn em_rampa(o: &Obra, todos: &[u32], volta: &[Vec<u32>], d: &mut [f64], sinal: f64, rampa: f64) {
    for _ in 0..200 {
        let novo: Vec<f64> = (todos.par_iter().zip(volta))
            .map(|(&v, l)| {
                let p = o.p[v as usize];
                let l = l.iter().map(|&w| w as usize);
                let l = l.map(|w| d[w] * sinal - o.p[w].distance(p) * rampa);
                l.fold(d[v as usize] * sinal, f64::max) * sinal
            })
            .collect();
        let mut mudou = false;
        for (&v, x) in todos.iter().zip(novo) {
            mudou |= (x - d[v as usize]).abs() > 1e-6;
            d[v as usize] = x;
        }
        if !mudou {
            return;
        }
    }
}

/// Quanto há de vão livre na frente de cada vértice que vai andar, e também de través.
fn livres(o: &Obra, todos: &[u32], n: &[DVec3], d: &[f64]) -> Vec<f64> {
    let m = o.malha();
    let a = Arvore::nova(&m);
    let l = todos.par_iter().map(|&v| {
        let (p, n, d) = (o.p[v as usize], n[v as usize], d[v as usize]);
        if d <= 0.0 || n == DVec3::ZERO {
            return f64::MAX;
        }
        let quanto = n.length();
        let n = n / quanto;
        let (x, y) = n.any_orthonormal_pair();
        let de_traves = (0..8).map(|k| {
            let (s, c) = (f64::from(k) * std::f64::consts::FRAC_PI_4).sin_cos();
            (n + x * c + y * s).normalize()
        });
        let ate = |r: DVec3| {
            let b = a
                .raio(p + n * 1e-3, r, d * quanto * 3.0)
                .filter(|b| b.normal.dot(r) < 0.0);
            // Dentro de um canto, a parede do lado não é um vizinho em frente.
            b.filter(|b| b.normal.dot(n) < -0.3)
                .map_or(f64::MAX, |b| b.distancia)
        };
        de_traves.chain([n]).map(ate).fold(f64::MAX, f64::min) / quanto
    });
    l.collect()
}

/// Quem ficou com a parede mais fina do que era, medida como a conferência mede, e a face que
/// está lá do outro lado.
fn afinados(o: &Obra, quais: &[u32], era: &Espessura, antes: &[DVec3]) -> Vec<(u32, Option<u32>)> {
    let m = o.malha();
    let a = Arvore::nova(&m);
    let cascas = Cascas::nova(&a);
    let e = Espessura::nova(&a, &cascas);
    let l = quais.par_iter().filter_map(|&v| {
        let agora = e.no_vertice(v).filter(|t| *t < GROSSA)?;
        let n = e.normal(v)?;
        let mais_fina = |t: Option<f64>| t.is_none_or(|t| agora < t - AFINOU);
        // Numa quina a medida vai de través e pula: vale também a de antes na direção de agora.
        if !mais_fina(era.no_vertice(v)) || !mais_fina(era.em(antes[v as usize], n, era.casca(v))) {
            return None;
        }
        let outro = a.mais_perto(o.p[v as usize] - n * agora, 0.01);
        Some((v, outro.map(|q| q.face)))
    });
    l.collect()
}

/// A parede em cada vértice dado. Onde ela é grossa demais para medir, infinita. Quina não
/// é parede: ali o outro lado fica de través, e não em frente.
pub(in crate::operacoes) fn espessuras(o: &Obra, quais: &[u32]) -> Vec<f64> {
    let m = o.malha();
    let a = Arvore::nova(&m);
    let cascas = Cascas::nova(&a);
    let e = Espessura::nova(&a, &cascas);
    let n = m.normais_dos_vertices();
    let l = quais.par_iter().map(|&v| {
        let em_frente = |t: &f64| {
            let n = DVec3::from(n[v as usize].map(f64::from));
            let fim = a.mais_perto(o.p[v as usize] - n * *t, 0.01);
            fim.is_none_or(|q| a.normal(q.face).dot(n) < -0.5)
        };
        e.no_vertice(v).filter(em_frente).unwrap_or(f64::INFINITY)
    });
    l.collect()
}

/// A parede dentro das faces grandes, para os vértices delas: numa chapa de poucos triângulos
/// todo vértice está numa quina, e nenhum vê que ela é fina.
fn nas_faces(o: &Obra, quais: &[u32]) -> Vec<f64> {
    let m = o.malha();
    let a = Arvore::nova(&m);
    let cascas = Cascas::nova(&a);
    let l = Espessura::nova(&a, &cascas).das_faces_grandes();
    quais.iter().map(|&v| l[v as usize]).collect()
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Casca {
    /// A espessura da parede, igual em toda a peça.
    #[schemars(range(min = 0.4, max = 50.0))]
    pub parede_mm: f64,
    /// Lado do quadradinho da conta. Sem dizer, um quarto da parede, até 0,5 mm.
    #[schemars(range(min = 0.05, max = 5.0))]
    pub voxel_mm: Option<f64>,
}

operacao! {
    Casca: "casca",
    "deixa a peça oca, com a parede da mesma espessura em toda parte. Por fora nada muda. Para \
     escoar resina, fure depois com remover_forma",
    ["oca", "ocar", "vazia por dentro", "casca", "economizar material", "resina"],
    altera [Dado::Forma, Dado::Triangulos], exige [Exigencia::MalhaFechada], ate 100.0;

    const JA_DIZ_ONDE: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let passo = self.voxel_mm.unwrap_or((self.parede_mm / 4.0).min(0.5));
        if passo > self.parede_mm / 2.0 {
            return Err(format!(
                "voxel de {passo} mm é grosso demais para uma parede de {} mm", self.parede_mm
            ));
        }
        for &i in alvo {
            let mut o = Obra::abrir(cena, i);
            let nome = &cena.objetos[i].nome;
            let m = o.malha();
            let a = Arvore::nova(&m);
            let faixa = |alcance: f64| Faixa { passo, alcance, caixa: None, blocos: BLOCOS_MAX };
            // Primeiro a superfície de fora: a parede de uma casca por dentro de outra não conta.
            let fora = Campo::novo(&a, faixa(passo * 2.0))?.superficie(0.0);
            if fora.triangulos.is_empty() {
                return Err(format!("{nome}: a peça é fina demais para ficar oca"));
            }
            let b = Arvore::nova(&fora);
            let vao = Campo::novo(&b, faixa(self.parede_mm + passo * 2.0))?.superficie(-self.parede_mm);
            if vao.triangulos.is_empty() {
                return Err(format!(
                    "{nome}: com {} mm de parede não sobra vazio por dentro", self.parede_mm
                ));
            }
            let mut vao = Obra::de(&vao);
            vao.avesso();
            vao.mexida();
            let antes = o.clone();
            let (v, f) = (o.p.len() as u32, o.t.len() as u32);
            o.juntar(&vao);
            let (v, f): (Vec<_>, Vec<_>) = ((v..o.p.len() as u32).collect(), (f..o.t.len() as u32).collect());
            repintar(&mut o, &antes, &v, &f);
            o.fechar(cena, i);
        }
        Ok(())
    }
}
