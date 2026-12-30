//! O contorno deitado na pele curva da figura: sulco, relevo ou só pintura. A linha acompanha
//! a superfície, e o fundo fica à mesma distância dela em toda a volta. Nada aqui é conta de
//! sólido: a faixa é recortada na própria pele e levada para dentro ou para fora.

use super::{
    Faz, Forma, Passo,
    contorno::{Trecho, dentro},
    formas::Jeito,
    mista::em_texto,
};
use crate::{
    Arvore, Cena, Material,
    obra::{Obra, par},
    recorte::{na_caixa, so_estas},
};
use glam::{DAffine3, DVec2, DVec3};
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

/// Mais do que isto, em graus, entre a pele e a frente do contorno, ela dobra demais.
const DOBRA: f64 = 70.0;
/// Quanto o fundo pode sair da profundidade pedida, em mm.
const FUNDO: f64 = 0.02;
/// Vértice mais perto da beira do que isto, em mm, passa a ser a beira.
const BEIRA: f64 = 0.01;
/// Ponto da linha mais longe da faixa do que isto, em mm, ficou sem marca.
const SOLTA: f64 = 0.05;
/// Quantas vezes a direção do fundo é alisada onde uma face viraria do avesso.
const VOLTAS: usize = 60;

/// Um contorno pronto para marcar: a linha em pontos planos e o quadro em que ela se deita.
#[derive(Clone, Debug)]
pub(crate) struct Marca {
    onde: String,
    /// Meio, para a direita, para cima e para fora.
    meio: DVec3,
    eixos: [DVec3; 3],
    linha: Vec<DVec2>,
    fechada: bool,
    largura: f64,
    /// Para fora, positivo. Zero na pintura.
    fundo: f64,
    cor: Option<[f32; 4]>,
    /// O contorno da área em que a marca tem de caber.
    cabe: Vec<DVec2>,
}

/// O quadro de uma área: para a direita de quem olha de frente, para cima e para fora.
pub(crate) fn quadro(normal: DVec3) -> Result<[DVec3; 3], String> {
    let n = normal
        .try_normalize()
        .ok_or("a normal não pode ser 0,0,0")?;
    let cima = if n.z.abs() > 0.999 {
        DVec3::Y
    } else {
        DVec3::Z
    };
    let cima = (cima - n * cima.dot(n)).normalize();
    Ok([cima.cross(n), cima, n])
}

/// O polígono que envolve os pontos, anti-horário.
pub(crate) fn envolver(l: &[DVec2]) -> Vec<DVec2> {
    let mut p = l.to_vec();
    p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    p.dedup();
    if p.len() < 3 {
        return p;
    }
    let meia = |l: &mut dyn Iterator<Item = DVec2>| {
        let mut m: Vec<DVec2> = Vec::new();
        for q in l {
            while m.len() > 1
                && (m[m.len() - 1] - m[m.len() - 2]).perp_dot(q - m[m.len() - 2]) <= 1e-12
            {
                m.pop();
            }
            m.push(q);
        }
        m.pop();
        m
    };
    let mut h = meia(&mut p.iter().copied());
    h.extend(meia(&mut p.iter().rev().copied()));
    h
}

fn perto_da_reta(p: DVec3, a: DVec3, b: DVec3) -> f64 {
    let u = b - a;
    let t = (p - a).dot(u) / u.length_squared().max(1e-30);
    p.distance(a + u * t.clamp(0.0, 1.0))
}

impl Marca {
    /// Lê o passo. `m` leva da fórmula para a peça.
    pub fn nova(p: &Passo, j: &Jeito, m: &DAffine3) -> Result<Self, String> {
        let Forma::NaPele {
            curva,
            aberta,
            largura,
            profundidade,
            centro,
            normal,
            espelhada,
            cor,
            cabe,
            ..
        } = &p.forma
        else {
            return Err("não é um contorno na pele".into());
        };
        let campo = |c: &str| format!("{}, {c}", j.onde);
        let largura = j.v.positivo(&campo("largura"), largura)?;
        let fundo = match (profundidade, cor, p.faz) {
            (None, Some(_), _) => 0.0,
            (Some(_), Some(_), _) => {
                return Err(format!("{}: pintura não tem profundidade", j.onde));
            }
            (None, None, _) => return Err(format!("{}: diga a profundidade", j.onde)),
            (Some(d), None, Faz::Tirar) => -j.v.positivo(&campo("profundidade"), d)?,
            (Some(d), None, Faz::Unir) => j.v.positivo(&campo("profundidade"), d)?,
            (Some(_), None, Faz::Cruzar) => {
                return Err(format!(
                    "{}: use tirar para sulco e unir para relevo",
                    j.onde
                ));
            }
        };
        if p.repetir.is_some() {
            return Err(format!("{}: contorno na pele não se repete", j.onde));
        }
        let giro = j.v.tres(&campo("giro"), &p.giro)?;
        let anda = j.v.tres(&campo("posicao"), &p.posicao)?;
        if giro.x != 0.0 || giro.y != 0.0 || anda.z != 0.0 {
            return Err(format!(
                "{}: na pele, o giro é só em Z e a posição só em X e Y",
                j.onde
            ));
        }
        let trechos: Vec<Trecho> = curva.trechos(j.v, &j.onde, *aberta)?;
        let mut linha = Vec::new();
        // Um passo curto: a linha acompanha a pele entre um ponto e o outro.
        for t in &trechos {
            let n = (t.comprimento() / 0.2).ceil().max(1.0) as u32;
            t.andar(n, &mut linha);
        }
        if *aberta && let Some(t) = trechos.last() {
            linha.push(t.fim());
        }
        let lado = if *espelhada { -1.0 } else { 1.0 };
        let gira = DVec2::from_angle(giro.z.to_radians());
        for q in &mut linha {
            *q = gira.rotate(*q) + anda.truncate();
            q.x *= lado;
        }
        let eixos = quadro(DVec3::from(*normal))?;
        Ok(Self {
            onde: j.onde.clone(),
            meio: m.transform_point3(DVec3::from(*centro)),
            eixos: eixos.map(|e| m.transform_vector3(e).normalize_or(e)),
            linha,
            fechada: !*aberta,
            largura,
            fundo,
            cor: *cor,
            cabe: cabe.iter().map(|p| DVec2::from(*p)).collect(),
        })
    }

    /// A bola que contém tudo o que a marca muda.
    pub fn bola(&self) -> (DVec3, f64) {
        let r = self.linha.iter().map(|q| q.length()).fold(0.0, f64::max);
        (self.meio, r * 1.5 + self.largura + self.fundo.abs() + 1.0)
    }

    fn no_plano(&self, q: DVec2) -> DVec3 {
        self.meio + self.eixos[0] * q.x + self.eixos[1] * q.y
    }

    fn cabe(&self) -> Result<(), String> {
        let n = self.cabe.len();
        if n < 3 {
            return Ok(());
        }
        let r = self.largura / 2.0;
        for q in &self.linha {
            let beira = (0..n)
                .map(|i| {
                    let (a, b) = (self.cabe[i], self.cabe[(i + 1) % n]);
                    perto_da_reta(q.extend(0.0), a.extend(0.0), b.extend(0.0))
                })
                .fold(f64::INFINITY, f64::min);
            if !dentro(*q, &self.cabe) || beira < r - 1e-6 {
                return Err(format!(
                    "{}: o contorno não cabe na área: sai dela em {}",
                    self.onde,
                    em_texto(self.no_plano(*q))
                ));
            }
        }
        Ok(())
    }

    /// Deita a linha na pele, andando a partir do meio para não pular para outra parte.
    fn deitar(&self, a: &Arvore) -> Result<(Vec<DVec3>, Vec<u32>), String> {
        let n = self.eixos[2];
        let (_, alcance) = self.bola();
        let mut altura = 0.0;
        let mut achar = |q: DVec2, livre: f64| -> Result<(DVec3, u32), String> {
            let p = self.no_plano(q) + n * (altura + 0.02);
            let l = [-n, n].into_iter().filter_map(|d| {
                let b = a.raio(p, d, alcance)?;
                Some((b.distancia, b.face, p + d * b.distancia))
            });
            let l = l.filter(|x| a.normal(x.1).dot(n) > 0.0);
            let b = l.min_by(|x, y| x.0.total_cmp(&y.0));
            let b = b.filter(|b| b.0 <= livre).ok_or_else(|| {
                format!(
                    "{}: a pele dobra demais ou acaba perto de {}",
                    self.onde,
                    em_texto(p)
                )
            })?;
            altura = (b.2 - self.meio).dot(n);
            Ok((b.2, b.1))
        };
        achar(DVec2::ZERO, alcance)?;
        let primeiro = *self.linha.first().ok_or("o contorno está vazio")?;
        let passos = (primeiro.length() / 0.2).ceil().max(1.0) as u32;
        // Em 0,2 mm de caminho, a pele a 70 graus sobe 0,55.
        const SOBE: f64 = 0.8;
        for k in 1..=passos {
            achar(primeiro * f64::from(k) / f64::from(passos), SOBE)?;
        }
        let mut l = (Vec::new(), Vec::new());
        for q in &self.linha {
            let (p, f) = achar(*q, SOBE)?;
            l.0.push(p);
            l.1.push(f);
        }
        if self.fechada {
            l.0.push(l.0[0]);
        }
        Ok(l)
    }

    /// Marca a pele. Devolve a cor que as faces ganharam, se for pintura.
    pub fn marcar(&self, o: &mut Obra, material: Option<u16>) -> Result<(), String> {
        self.cabe()?;
        let (meio, r) = self.bola();
        let caixa = (meio - DVec3::splat(r), meio + DVec3::splat(r));
        let faces = na_caixa(o, caixa);
        if faces.is_empty() {
            return Err(format!("{}: não há pele em {}", self.onde, em_texto(meio)));
        }
        let (pele, _) = so_estas(o, &faces);
        let arvore = Arvore::nova(&pele);
        let (linha, _) = self.deitar(&arvore)?;
        let ate_a_linha = |p: DVec3| {
            let l = linha.windows(2).map(|w| perto_da_reta(p, w[0], w[1]));
            l.fold(f64::INFINITY, f64::min)
        };
        let meia = self.largura / 2.0;
        let mut perto = vec![false; o.t.len()];
        faces.iter().for_each(|&f| perto[f as usize] = true);
        self.refinar(o, &mut perto, &ate_a_linha);
        self.recortar(o, &mut perto, &|p| ate_a_linha(p) - meia);
        // A faixa é só o pedaço ligado à linha: o outro lado de uma parte fina fica de fora.
        let nas_faces: Vec<u32> = (0..o.t.len() as u32)
            .filter(|&f| perto[f as usize] && !o.mortas[f as usize])
            .collect();
        let na_faixa: Vec<u32> = (nas_faces.par_iter())
            .filter(|&&f| {
                let c = o.cantos(f);
                let meio = (c[0] + c[1] + c[2]) / 3.0;
                ate_a_linha(meio) < meia && c.iter().all(|p| ate_a_linha(*p) < meia + BEIRA * 1.5)
            })
            .copied()
            .collect();
        let mut faixa = self.ligada(o, &na_faixa, &linha)?;
        sem_pontas(o, &nas_faces, &mut faixa);
        if let Some(p) = self.dobra(o, &faixa, &linha) {
            return Err(format!(
                "{}: a pele dobra demais em {}",
                self.onde,
                em_texto(p)
            ));
        }
        if let Some(m) = material {
            if o.material.is_empty() {
                o.material = vec![0; o.t.len()];
            }
            faixa.iter().for_each(|&f| o.material[f as usize] = m);
            return Ok(());
        }
        self.levar(o, &arvore, &faixa)
    }

    /// O primeiro ponto da linha em que a pele, na largura da faixa, se vira demais. Ruga mais
    /// fina do que a linha não conta: quem cuida dela é a conferência do fundo.
    fn dobra(&self, o: &Obra, faixa: &[u32], linha: &[DVec3]) -> Option<DVec3> {
        let minimo = DOBRA.to_radians().cos();
        let l: Vec<(DVec3, DVec3)> = (faixa.iter())
            .map(|&f| (o.cantos(f).iter().sum::<DVec3>() / 3.0, o.vetor(f)))
            .collect();
        let raio = self.largura / 2.0;
        let virada = |p: &&DVec3| {
            let perto = l.iter().filter(|x| x.0.distance(**p) < raio);
            let soma: DVec3 = perto.map(|x| x.1).sum();
            soma.normalize_or(self.eixos[2]).dot(self.eixos[2]) < minimo
        };
        linha.par_iter().find_first(virada).copied()
    }

    /// Corta em pedaços menores as faces por onde a faixa passa.
    fn refinar(&self, o: &mut Obra, perto: &mut Vec<bool>, linha: &(dyn Fn(DVec3) -> f64 + Sync)) {
        let lado = (self.largura / 4.0).clamp(0.05, 0.25);
        for _ in 0..16 {
            let vivas: Vec<u32> = (0..o.t.len() as u32)
                .filter(|&f| perto[f as usize] && !o.mortas[f as usize])
                .collect();
            let grandes: BTreeSet<[u32; 2]> = (vivas.par_iter())
                .flat_map_iter(|&f| {
                    let (t, c) = (o.t[f as usize], o.cantos(f));
                    let l = [0, 1, 2].map(|k| c[k].distance(c[(k + 1) % 3]));
                    let maior = l[0].max(l[1]).max(l[2]);
                    let meio = (c[0] + c[1] + c[2]) / 3.0;
                    let serve = maior > lado && linha(meio) < maior + self.largura / 2.0 + lado;
                    (0..3)
                        .filter(move |&k| serve && l[k] > lado)
                        .map(move |k| par(t[k], t[(k + 1) % 3]))
                })
                .collect();
            if grandes.is_empty() {
                break;
            }
            let novos: BTreeMap<[u32; 2], u32> = (grandes.into_iter())
                .map(|[a, b]| ([a, b], o.entre(a, b, 0.5)))
                .collect();
            partir(o, perto, &novos);
        }
    }

    /// Corta as faces bem na beira da faixa. `f` é negativa dentro dela.
    fn recortar(&self, o: &mut Obra, perto: &mut Vec<bool>, f: &(dyn Fn(DVec3) -> f64 + Sync)) {
        let vivas: Vec<u32> = (0..o.t.len() as u32)
            .filter(|&f| perto[f as usize] && !o.mortas[f as usize])
            .collect();
        let vertices: BTreeSet<u32> = vivas.iter().flat_map(|&f| o.t[f as usize]).collect();
        let vertices: Vec<u32> = vertices.into_iter().collect();
        let valor: Vec<f64> = (vertices.par_iter()).map(|&v| f(o.p[v as usize])).collect();
        let mut valor: BTreeMap<u32, f64> = vertices.into_iter().zip(valor).collect();
        let arestas: BTreeSet<[u32; 2]> = (vivas.iter())
            .flat_map(|&f| {
                let t = o.t[f as usize];
                [0, 1, 2].map(|k| par(t[k], t[(k + 1) % 3]))
            })
            .collect();
        let mut cortes = Vec::new();
        for [a, b] in arestas {
            let (fa, fb) = (valor[&a], valor[&b]);
            if fa * fb >= 0.0 {
                continue;
            }
            let (pa, pb) = (o.p[a as usize], o.p[b as usize]);
            let (mut x, mut y) = (0.0, 1.0);
            for _ in 0..30 {
                let m = (x + y) / 2.0;
                if f(pa.lerp(pb, m)) * fa > 0.0 {
                    x = m
                } else {
                    y = m
                }
            }
            let (t, l) = ((x + y) / 2.0, pa.distance(pb));
            if t * l < BEIRA {
                valor.insert(a, 0.0);
            } else if (1.0 - t) * l < BEIRA {
                valor.insert(b, 0.0);
            } else {
                cortes.push(([a, b], t));
            }
        }
        // Quem passou a ser a beira não precisa mais do corte ao lado.
        cortes.retain(|([a, b], _)| valor[a] * valor[b] < 0.0);
        let novos: BTreeMap<[u32; 2], u32> = (cortes.into_iter())
            .map(|([a, b], t)| ([a, b], o.entre(a, b, t)))
            .collect();
        partir(o, perto, &novos);
    }

    /// Das faces da faixa, as que se ligam ao primeiro ponto da linha. A faixa tem de ser uma
    /// só, e fechada na pele.
    fn ligada(&self, o: &Obra, l: &[u32], linha: &[DVec3]) -> Result<Vec<u32>, String> {
        let perto = |f: &&u32| {
            let c = o.cantos(**f);
            crate::ponto_no_triangulo(linha[0], c).distance(linha[0])
        };
        let comeco = l.iter().min_by(|a, b| perto(a).total_cmp(&perto(b)));
        let comeco = *comeco.ok_or_else(|| format!("{}: a faixa ficou vazia", self.onde))?;
        let mut lados: BTreeMap<[u32; 2], Vec<u32>> = BTreeMap::new();
        for &f in l {
            let t = o.t[f as usize];
            for k in 0..3 {
                lados.entry(par(t[k], t[(k + 1) % 3])).or_default().push(f);
            }
        }
        let (mut fila, mut tem) = (vec![comeco], BTreeSet::from([comeco]));
        while let Some(f) = fila.pop() {
            let t = o.t[f as usize];
            for k in 0..3 {
                for &g in &lados[&par(t[k], t[(k + 1) % 3])] {
                    if tem.insert(g) {
                        fila.push(g);
                    }
                }
            }
        }
        let tem: Vec<u32> = tem.into_iter().collect();
        // Uma volta que passa por cima de outra camada da pele ficaria pela metade.
        let (feita, _) = so_estas(o, &tem);
        let feita = Arvore::nova(&feita);
        let falta = linha
            .iter()
            .find(|p| feita.mais_perto(**p, SOLTA).is_none());
        match falta {
            Some(p) => Err(format!(
                "{}: a pele não é uma só na volta toda: em {} há um degrau ou outra parte por \
                 cima. Mude o tamanho ou o lugar",
                self.onde,
                em_texto(*p)
            )),
            None => Ok(tem),
        }
    }

    /// Leva a faixa para dentro ou para fora e fecha a parede em volta.
    fn levar(&self, o: &mut Obra, pele: &Arvore, faixa: &[u32]) -> Result<(), String> {
        let mut e_da_faixa = vec![false; o.t.len()];
        faixa.iter().for_each(|&f| e_da_faixa[f as usize] = true);
        let mut normais = self.lisas(o, faixa);
        let fundo = self.fundo.abs();
        let sinal = self.fundo.signum();
        let vertices: BTreeSet<u32> = faixa.iter().flat_map(|&f| o.t[f as usize]).collect();
        let vertices: Vec<u32> = vertices.into_iter().collect();
        let descer = |normais: &BTreeMap<u32, DVec3>| -> Vec<DVec3> {
            let desce = |&v: &u32| {
                let (p, n) = (o.p[v as usize], normais[&v] * sinal);
                let mut t = fundo;
                for _ in 0..12 {
                    let d =
                        (pele.mais_perto(p + n * t, fundo * 3.0)).map_or(fundo, |x| x.distancia);
                    if (d - fundo).abs() < 1e-5 {
                        break;
                    }
                    t = (t + fundo - d).clamp(fundo * 0.5, fundo * 1.5);
                }
                p + n * t
            };
            vertices.par_iter().map(desce).collect()
        };
        let mut para = descer(&normais);
        // Pele áspera tem lascas mais finas do que o tremido da normal, e elas viram do avesso:
        // ali, e só ali, a direção é alisada até o fundo ficar inteiro.
        for _ in 0..VOLTAS {
            let onde = |v: u32| para[vertices.binary_search(&v).unwrap_or(0)];
            let viradas: Vec<u32> = (faixa.iter().copied())
                .filter(|&f| {
                    let c = o.t[f as usize].map(onde);
                    (c[1] - c[0]).cross(c[2] - c[0]).dot(o.vetor(f)) < 0.0
                })
                .collect();
            if viradas.is_empty() {
                break;
            }
            alisar_em_volta(o, faixa, &viradas, &mut normais);
            para = descer(&normais);
        }
        // Onde a pele tem um vinco mais fechado do que a profundidade, não há fundo certo.
        let pior = (para.par_iter())
            .map(|p| {
                let d = (pele.mais_perto(*p, fundo * 3.0)).map_or(fundo, |x| x.distancia);
                ((d - fundo).abs(), *p)
            })
            .max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((e, p)) = pior.filter(|x| x.0 > FUNDO) {
            return Err(format!(
                "{}: a pele tem um vinco em {}, e o fundo sairia {e:.2} mm da profundidade. \
                 Alise ali antes, ou diminua a profundidade",
                self.onde,
                em_texto(p)
            ));
        }
        let mut da_beira = Vec::new();
        let mut lados: BTreeSet<(u32, u32)> = BTreeSet::new();
        for &f in faixa {
            let t = o.t[f as usize];
            lados.extend((0..3).map(|k| (t[k], t[(k + 1) % 3])));
        }
        for &f in faixa {
            let t = o.t[f as usize];
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                if !lados.contains(&(b, a)) {
                    da_beira.push((a, b, f));
                }
            }
        }
        let beira: BTreeSet<u32> = da_beira.iter().flat_map(|x| [x.0, x.1]).collect();
        let antes: Vec<DVec3> = faixa.iter().map(|&f| o.normal(f)).collect();
        let mut novo: BTreeMap<u32, u32> = BTreeMap::new();
        for (v, p) in vertices.into_iter().zip(para) {
            if beira.contains(&v) {
                let w = o.copia(v);
                o.p[w as usize] = p;
                novo.insert(v, w);
            } else {
                o.p[v as usize] = p;
            }
        }
        for &f in faixa {
            let t = o.t[f as usize];
            o.t[f as usize] = t.map(|v| *novo.get(&v).unwrap_or(&v));
        }
        for (a, b, f) in da_beira {
            let (c, d) = (novo[&a], novo[&b]);
            o.por([a, b, d], Some(f));
            o.por([a, d, c], Some(f));
        }
        for (&f, n) in faixa.iter().zip(antes) {
            if o.normal(f).dot(n) < 0.0 {
                return Err(format!(
                    "{}: o fundo dobra por cima dele mesmo em {}. Alise ali antes, ou diminua a \
                     profundidade",
                    self.onde,
                    em_texto(o.cantos(f)[0])
                ));
            }
        }
        Ok(())
    }

    /// Para onde cada vértice da faixa anda: a normal da pele, sem o tremido de face a face.
    fn lisas(&self, o: &Obra, faixa: &[u32]) -> BTreeMap<u32, DVec3> {
        let mut n: BTreeMap<u32, DVec3> = BTreeMap::new();
        for &f in faixa {
            let v = o.vetor(f);
            for k in o.t[f as usize] {
                *n.entry(k).or_default() += v;
            }
        }
        n.values_mut()
            .for_each(|v| *v = v.normalize_or(self.eixos[2]));
        for _ in 0..4 {
            let mut soma = n.clone();
            for &f in faixa {
                let t = o.t[f as usize];
                for k in 0..3 {
                    if let Some(s) = soma.get_mut(&t[k]) {
                        *s += n[&t[(k + 1) % 3]] + n[&t[(k + 2) % 3]];
                    }
                }
            }
            soma.values_mut()
                .for_each(|v| *v = v.normalize_or(self.eixos[2]));
            n = soma;
        }
        n
    }

    /// A cor da faixa, no material dela. Se ainda não há, entra na lista.
    pub fn material(&self, l: &mut Vec<Material>) -> Result<Option<u16>, String> {
        let Some(cor) = self.cor else {
            return Ok(None);
        };
        if l.is_empty() {
            l.push(Material::novo("neutro"));
        }
        let quer = Material {
            cor,
            ..Material::novo(format!("contorno {}", hexa(cor)))
        };
        let i = l.iter().position(|m| *m == quer).unwrap_or_else(|| {
            l.push(quer);
            l.len() - 1
        });
        u16::try_from(i)
            .map(Some)
            .map_err(|_| "a cena tem materiais demais".into())
    }
}

fn hexa(c: [f32; 4]) -> String {
    let l = c.map(|c| format!("{:02x}", (c.clamp(0.0, 1.0) * 255.0).round() as u8));
    l[..3].concat()
}

/// Onde a faixa encosta nela mesma num vértice só, a parede em volta teria aresta com quatro
/// faces. O menor pedaço ali muda de lado: a lasca de dentro sai da faixa, ou a de fora entra.
fn sem_pontas(o: &Obra, perto: &[u32], faixa: &mut Vec<u32>) {
    let mut em: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for &f in perto {
        let t = o.t[f as usize];
        t.iter().for_each(|&v| em.entry(v).or_default().push(f));
    }
    let mut tem: BTreeSet<u32> = faixa.iter().copied().collect();
    let mut fila: BTreeSet<u32> = faixa.iter().flat_map(|&f| o.t[f as usize]).collect();
    // Cada face muda uma vez só, para a conta acabar.
    let mut mudou: BTreeSet<u32> = BTreeSet::new();
    while let Some(v) = fila.pop_first() {
        let (dentro, fora): (Vec<u32>, Vec<u32>) = em[&v].iter().partition(|&f| tem.contains(f));
        let (dentro, fora) = (leques(o, v, dentro), leques(o, v, fora));
        if dentro.len() < 2 || fora.len() < 2 {
            continue;
        }
        let area = |l: &Vec<u32>| l.iter().map(|&f| o.vetor(f).length()).sum::<f64>();
        let menor = (dentro.into_iter().chain(fora))
            .filter(|l| l.iter().all(|f| !mudou.contains(f)))
            .min_by(|a, b| area(a).total_cmp(&area(b)));
        for f in menor.unwrap_or_default() {
            if !tem.remove(&f) {
                tem.insert(f);
            }
            mudou.insert(f);
            fila.extend(o.t[f as usize]);
        }
    }
    *faixa = tem.into_iter().collect();
}

/// As faces em volta de um vértice, separadas nos grupos que se ligam por aresta.
fn leques(o: &Obra, v: u32, mut l: Vec<u32>) -> Vec<Vec<u32>> {
    let vizinhas = |a: u32, b: u32| {
        let (a, b) = (o.t[a as usize], o.t[b as usize]);
        a.iter().any(|x| *x != v && b.contains(x))
    };
    let mut grupos = Vec::new();
    while let Some(f) = l.pop() {
        let mut g = vec![f];
        let mut k = 0;
        while k < g.len() {
            let f = g[k];
            let (liga, resto) = l.into_iter().partition(|&x| vizinhas(f, x));
            l = resto;
            g.extend::<Vec<u32>>(liga);
            k += 1;
        }
        grupos.push(g);
    }
    grupos
}

/// Alisa a direção dos vértices destas faces e dos vizinhos deles.
fn alisar_em_volta(o: &Obra, faixa: &[u32], l: &[u32], n: &mut BTreeMap<u32, DVec3>) {
    let nas_viradas: BTreeSet<u32> = l.iter().flat_map(|&f| o.t[f as usize]).collect();
    let perto: Vec<[u32; 3]> = (faixa.iter().map(|&f| o.t[f as usize]))
        .filter(|t| t.iter().any(|v| nas_viradas.contains(v)))
        .collect();
    let mut soma: BTreeMap<u32, DVec3> = BTreeMap::new();
    for t in &perto {
        let s = n[&t[0]] + n[&t[1]] + n[&t[2]];
        t.iter().for_each(|&v| *soma.entry(v).or_default() += s);
    }
    for (v, s) in soma {
        let era = n[&v];
        n.insert(v, s.normalize_or(era));
    }
}

/// Parte as arestas e diz quais faces novas saíram das de perto.
fn partir(o: &mut Obra, perto: &mut Vec<bool>, novos: &BTreeMap<[u32; 2], u32>) {
    let feitas = o.partir(novos);
    perto.resize(o.t.len(), false);
    for (nova, de) in feitas {
        perto[nova as usize] = perto[de as usize];
    }
}

/// Onde fica uma área: o meio na pele, para onde ela olha e o contorno dela visto de frente.
pub(crate) struct Assento {
    pub meio: DVec3,
    pub normal: DVec3,
    pub cabe: Vec<[f64; 2]>,
}

/// O assento das faces marcadas de uma peça já no lugar.
pub(crate) fn assentar(posta: &Cena, i: usize, faces: &[bool]) -> Result<Assento, String> {
    let m = &posta.objetos[i].malha;
    let o = Obra::de(m);
    let l: Vec<u32> = (0..faces.len() as u32)
        .filter(|&f| faces[f as usize])
        .collect();
    let (mut soma, mut toda, mut lugar) = (DVec3::ZERO, 0.0, DVec3::ZERO);
    for &f in &l {
        let v = o.vetor(f);
        let c = o.cantos(f);
        soma += v;
        toda += v.length();
        lugar += (c[0] + c[1] + c[2]) / 3.0 * v.length();
    }
    if toda == 0.0 {
        return Err("a área está vazia".into());
    }
    // Uma área que dá a volta na peça não tem frente.
    if soma.length() < toda * 0.5 {
        return Err("a área dobra demais: ela olha para vários lados. Escolha uma menor".into());
    }
    let n = soma.normalize();
    let [u, v, _] = quadro(n)?;
    let meio = lugar / toda;
    // O meio da área pode ficar fora da pele; vale o ponto dela em frente.
    let (so, _) = so_estas(&o, &l);
    let a = Arvore::nova(&so);
    let c = so.medir();
    let longe = DVec3::from(c.maximo).distance(c.minimo.into()) + 1.0;
    let bate = [n, -n].into_iter().filter_map(|d| {
        let b = a.raio(meio, d, longe)?;
        Some((b.distancia, meio + d * b.distancia))
    });
    let na_pele = bate.min_by(|x, y| x.0.total_cmp(&y.0)).map(|x| x.1);
    let na_pele = na_pele.or_else(|| a.mais_perto(meio, longe).map(|p| p.ponto));
    let meio = na_pele.ok_or("não achei o meio da área na pele")?;
    let plano = |p: DVec3| DVec2::new((p - meio).dot(u), (p - meio).dot(v));
    let pontos: Vec<DVec2> = l.iter().flat_map(|&f| o.cantos(f).map(plano)).collect();
    let arredonda = |c: f64| (c * 1e3).round() / 1e3;
    Ok(Assento {
        meio,
        normal: n,
        cabe: (envolver(&pontos).into_iter())
            .map(|q| q.to_array().map(arredonda))
            .collect(),
    })
}
