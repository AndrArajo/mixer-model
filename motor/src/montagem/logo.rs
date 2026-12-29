//! Logo a partir de uma imagem: acha o eixo do traço e refaz tudo com a largura que o bico
//! consegue, o que salva imagem pequena. Vira um sólido para gravar no fundo da peça.

use crate::{Malha, obra::Obra, perfil::Perfil, poligono};
use glam::DVec3;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

/// O desenho em pontos, com Y crescendo para cima.
#[derive(Clone, Debug, PartialEq)]
pub struct Tinta {
    pub largura: usize,
    pub altura: usize,
    pub cheio: Vec<bool>,
    /// Lado de cada ponto, em mm.
    pub lado_mm: f64,
}

/// O que se pede do logo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Medidas {
    pub largura_mm: f64,
    pub traco_mm: f64,
    pub vao_mm: f64,
    /// O desenho está em claro sobre fundo escuro.
    pub inverter: bool,
}

impl Medidas {
    /// Traço e vão no limite do bico deste perfil.
    pub fn do_perfil(p: &Perfil, largura_mm: f64, inverter: bool) -> Self {
        Self {
            largura_mm,
            traco_mm: p.logo.traco_linhas * p.linha_mm,
            vao_mm: p.logo.vao_linhas * p.linha_mm,
            inverter,
        }
    }
}

/// O logo refeito e o que se confere nele.
#[derive(Clone, Debug, PartialEq)]
pub struct Logo {
    pub tinta: Tinta,
    /// Contornos fechados em mm, com o meio em zero: anti-horário por fora, horário no furo.
    pub contornos: Vec<Vec<[f64; 2]>>,
    /// Pedaços separados na imagem e no logo refeito.
    pub pedacos: [usize; 2],
    /// Quanto do contorno tem do outro lado um vão menor do que o mínimo, em %.
    pub vao_ruim_pct: f64,
    /// Vãos do desenho que sumiram ou foram fechados no meio, como o olho de um "e".
    pub vaos_fechados: usize,
    pub traco_mm: f64,
}

/// Distância de cada ponto até o mais perto em que `alvo` vale, em pontos.
fn distancia(alvo: &[bool], largura: usize) -> Vec<f64> {
    let altura = alvo.len() / largura.max(1);
    crate::primeira::distancias(alvo, largura, altura)
}

/// Lê a imagem e separa o traço do fundo, já no tamanho pedido e com pontos finos.
fn ler(arquivo: &Path, m: &Medidas) -> Result<Tinta, String> {
    let i = image::open(arquivo).map_err(|e| format!("{}: {e}", arquivo.display()))?;
    let i = i.to_rgba8();
    let (w, h) = (i.width() as usize, i.height() as usize);
    // Transparente conta como fundo; o resto, pela claridade.
    let fundo = if m.inverter { 0.0 } else { 255.0 };
    let tom: Vec<f64> = i
        .pixels()
        .map(|p| {
            let [r, g, b, a] = p.0.map(f64::from);
            let luz = 0.299 * r + 0.587 * g + 0.114 * b;
            fundo + (luz - fundo) * a / 255.0
        })
        .collect();
    let corte = metade(&tom).ok_or("a imagem é de uma cor só: não há logo nela")?;
    let e_tinta = |t: f64| (t < corte) != m.inverter;
    // Só a parte desenhada conta para a largura.
    let (mut x0, mut x1, mut y0, mut y1) = (w, 0, h, 0);
    for (k, &t) in tom.iter().enumerate() {
        if e_tinta(t) {
            let (x, y) = (k % w, k / w);
            (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
        }
    }
    let ponto = m.largura_mm / (x1 - x0 + 1) as f64;
    let lado = (m.traco_mm / 12.0).max(m.largura_mm / 1600.0);
    let borda = ((m.traco_mm + m.vao_mm) / lado).ceil() as usize;
    let largura = (m.largura_mm / lado).ceil() as usize + 2 * borda;
    let altura = ((y1 - y0 + 1) as f64 * ponto / lado).ceil() as usize + 2 * borda;
    if largura * altura > 16_000_000 {
        return Err("o logo é comprido demais para esta largura".into());
    }
    let em = |x: f64, y: f64| {
        let (x, y) = (x - 0.5, y - 0.5);
        let (a, b) = (x.floor(), y.floor());
        let ler = |x: f64, y: f64| {
            let dentro = x >= 0.0 && y >= 0.0 && x < w as f64 && y < h as f64;
            if dentro {
                tom[y as usize * w + x as usize]
            } else {
                fundo
            }
        };
        let (fx, fy) = (x - a, y - b);
        (ler(a, b) * (1.0 - fx) + ler(a + 1.0, b) * fx) * (1.0 - fy)
            + (ler(a, b + 1.0) * (1.0 - fx) + ler(a + 1.0, b + 1.0) * fx) * fy
    };
    let cheio = (0..largura * altura).map(|k| {
        let mm = |c: usize| (c as f64 + 0.5 - borda as f64) * lado / ponto;
        // A imagem conta Y de cima para baixo.
        let y = mm(altura - 1 - k / largura);
        e_tinta(em(x0 as f64 + mm(k % largura), y0 as f64 + y))
    });
    Ok(Tinta {
        largura,
        altura,
        cheio: cheio.collect(),
        lado_mm: lado,
    })
}

/// O tom que melhor separa os claros dos escuros.
fn metade(tom: &[f64]) -> Option<f64> {
    let mut conta = [0.0_f64; 256];
    tom.iter()
        .for_each(|t| conta[t.clamp(0.0, 255.0) as usize] += 1.0);
    let total = tom.len() as f64;
    let soma: f64 = (0..256).map(|i| i as f64 * conta[i]).sum();
    let (mut n, mut s) = (0.0, 0.0);
    let mut melhor: Option<(f64, usize, usize)> = None;
    for (i, c) in conta.iter().enumerate() {
        n += c;
        s += i as f64 * c;
        if n == 0.0 || n == total {
            continue;
        }
        let entre = (soma * n / total - s).powi(2) / (n * (total - n));
        // Vários tons empatam entre dois picos: vale o do meio deles.
        match &mut melhor {
            Some((v, _, b)) if (entre - *v).abs() <= *v * 1e-9 => *b = i,
            Some((v, ..)) if entre < *v => {}
            _ => melhor = Some((entre, i, i)),
        }
    }
    melhor.map(|(_, a, b)| (a + b) as f64 / 2.0 + 1.0)
}

const VOLTA: [(isize, isize); 8] = [
    (0, -1),
    (1, -1),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
];

fn em_volta(l: &[bool], largura: usize, i: usize) -> [bool; 8] {
    let (x, y) = ((i % largura) as isize, (i / largura) as isize);
    let altura = (l.len() / largura) as isize;
    VOLTA.map(|(dx, dy)| {
        let (x, y) = (x + dx, y + dy);
        x >= 0
            && y >= 0
            && x < largura as isize
            && y < altura
            && l[y as usize * largura + x as usize]
    })
}

/// Afina o traço até sobrar só o eixo dele, com um ponto de largura e a mesma ligação.
fn eixo(t: &Tinta) -> Vec<bool> {
    let mut l = t.cheio.clone();
    let mut vivos: Vec<usize> = (0..l.len()).filter(|&i| l[i]).collect();
    loop {
        let antes = vivos.len();
        for vez in 0..2 {
            let sai = |i: usize| {
                let v = em_volta(&l, t.largura, i);
                let n = v.iter().filter(|x| **x).count();
                let trocas = (0..8).filter(|&k| !v[k] && v[(k + 1) % 8]).count();
                let [a, b] = if vez == 0 {
                    [v[0] && v[2] && v[4], v[2] && v[4] && v[6]]
                } else {
                    [v[0] && v[2] && v[6], v[0] && v[4] && v[6]]
                };
                (2..=6).contains(&n) && trocas == 1 && !a && !b
            };
            let saem: Vec<usize> = vivos.iter().copied().filter(|&i| sai(i)).collect();
            saem.iter().for_each(|&i| l[i] = false);
            vivos.retain(|&i| l[i]);
        }
        if vivos.len() == antes {
            return l;
        }
    }
}

/// Um pingo redondo encolhe por igual, e o afinar come até o último ponto dele: sobra o meio,
/// o ponto mais longe da borda.
fn com_pingos(linha: &mut [bool], cheio: &[bool], largura: usize, meia: &[f64]) {
    let (de, tamanho) = pedacos(cheio, largura);
    let mut tem = vec![false; tamanho.len()];
    let mut meio: Vec<Option<usize>> = vec![None; tamanho.len()];
    for (i, d) in de.iter().enumerate().filter(|x| *x.1 != u32::MAX) {
        let d = *d as usize;
        tem[d] |= linha[i];
        if meio[d].is_none_or(|m| meia[i] > meia[m]) {
            meio[d] = Some(i);
        }
    }
    for (m, tem) in meio.into_iter().zip(tem) {
        if let Some(m) = m.filter(|_| !tem) {
            linha[m] = true;
        }
    }
}

/// Tira do eixo os galhos curtos, que nascem de uma irregularidade na borda do traço.
fn podar(l: &mut [bool], largura: usize, meia: &[f64]) {
    let vizinhos = |l: &[bool], i: usize| -> Vec<usize> {
        let v = em_volta(l, largura, i);
        (0..8)
            .filter(|&k| v[k])
            .map(|k| (i as isize + VOLTA[k].0 + VOLTA[k].1 * largura as isize) as usize)
            .collect()
    };
    let pontas: Vec<usize> = (0..l.len())
        .filter(|&i| l[i] && vizinhos(l, i).len() == 1)
        .collect();
    for ponta in pontas {
        let mut galho = vec![ponta];
        let mut em = ponta;
        let no = loop {
            let frente: Vec<usize> = vizinhos(l, em)
                .into_iter()
                .filter(|v| !galho.contains(v))
                .collect();
            match frente[..] {
                [so] if galho.len() < 400 => {
                    galho.push(so);
                    em = so;
                }
                // Um traço sozinho termina sem encontrar outro: é ele inteiro, e fica.
                [] => break None,
                _ => break Some(em),
            }
        };
        if let Some(no) = no
            && (galho.len() as f64) < meia[no] * 1.3
        {
            galho.pop();
            galho.iter().for_each(|&i| l[i] = false);
        }
    }
}

/// O número do pedaço de cada ponto, ou `u32::MAX`, e quantos pontos cada um tem.
fn pedacos(l: &[bool], largura: usize) -> (Vec<u32>, Vec<usize>) {
    ligados(l, largura, 1)
}

/// `passo` 1 liga também pelas quinas; 2, só pelos lados: é assim que se separam os vazios,
/// que senão vazariam por entre dois pontos de traço em diagonal.
fn ligados(l: &[bool], largura: usize, passo: usize) -> (Vec<u32>, Vec<usize>) {
    let mut de = vec![u32::MAX; l.len()];
    let mut tamanho = Vec::new();
    for i in 0..l.len() {
        if !l[i] || de[i] != u32::MAX {
            continue;
        }
        let n = tamanho.len() as u32;
        let (mut fila, mut soma) = (vec![i], 0);
        de[i] = n;
        while let Some(j) = fila.pop() {
            soma += 1;
            let v = em_volta(l, largura, j);
            for k in (0..8).step_by(passo).filter(|&k| v[k]) {
                let q = (j as isize + VOLTA[k].0 + VOLTA[k].1 * largura as isize) as usize;
                if de[q] == u32::MAX {
                    de[q] = n;
                    fila.push(q);
                }
            }
        }
        tamanho.push(soma);
    }
    (de, tamanho)
}

/// Quantos vazios de `era` sumiram ou ficaram em mais de um pedaço em `novo`. Os de menos de
/// `menor` pontos são sujeira da imagem.
fn vaos_fechados(era: &[bool], novo: &[bool], w: usize, menor: f64) -> usize {
    let vazio = |l: &[bool]| -> Vec<bool> { l.iter().map(|c| !c).collect() };
    let (de, antes) = ligados(&vazio(era), w, 2);
    let (para, depois) = ligados(&vazio(novo), w, 2);
    let conta = |tamanho: &[usize], i: u32| i != u32::MAX && tamanho[i as usize] as f64 >= menor;
    let mut casa: Vec<BTreeSet<u32>> = vec![BTreeSet::new(); antes.len()];
    for (a, b) in de.iter().zip(&para) {
        if conta(&antes, *a) && conta(&depois, *b) {
            casa[*a as usize].insert(*b);
        }
    }
    let grandes = casa.iter().zip(&antes).filter(|x| *x.1 as f64 >= menor);
    grandes.map(|(l, _)| l.len().abs_diff(1)).sum()
}

/// Refaz o logo com o traço de largura única. Área cheia bem mais larga que o traço não é
/// traço: ela continua como é.
pub fn refazer(arquivo: &Path, m: &Medidas) -> Result<Logo, String> {
    let t = ler(arquivo, m)?;
    let w = t.largura;
    let mut cheio = t.cheio.clone();
    // Sujeira de um ou dois pontos da imagem não é pingo.
    let (de, tamanho) = pedacos(&cheio, w);
    let sujeira = (m.traco_mm / 6.0 / t.lado_mm).powi(2);
    for (c, d) in cheio.iter_mut().zip(&de) {
        *c = *c && tamanho[*d as usize] as f64 >= sujeira;
    }
    let t = Tinta { cheio, ..t };
    let vazio: Vec<bool> = t.cheio.iter().map(|c| !c).collect();
    let meia = distancia(&vazio, w);
    let mut linha = eixo(&t);
    com_pingos(&mut linha, &t.cheio, w, &meia);
    podar(&mut linha, w, &meia);
    let raio = m.traco_mm / 2.0 / t.lado_mm;
    // O miolo do que é largo demais para ser traço, e o que cabe em volta dele.
    let largo = raio * 1.8;
    let miolo: Vec<bool> = meia.iter().map(|d| *d > largo).collect();
    let mut campo: Vec<f64> = distancia(&linha, w).into_iter().map(|d| raio - d).collect();
    if miolo.contains(&true) {
        let perto = distancia(&miolo, w);
        for ((c, d), m) in campo.iter_mut().zip(&perto).zip(&meia) {
            let dentro = (largo - d).min(if *m > 0.0 { *m } else { -1.0 });
            *c = c.max(dentro);
        }
    }
    // O eixo anda em degraus de um ponto: a média em volta tira a serra da borda.
    let campo = amaciar(&amaciar(&campo, w), w);
    let novo: Vec<bool> = campo.iter().map(|c| *c > 0.0).collect();
    let (era, _) = pedacos(&t.cheio, w);
    let (agora, quantos) = pedacos(&novo, w);
    let mut casa: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    for (a, b) in era.iter().zip(&agora).filter(|x| *x.0 != u32::MAX) {
        let l = casa.entry(*a).or_default();
        if *b != u32::MAX {
            l.insert(*b);
        }
    }
    let sumiram = casa.values().filter(|l| l.is_empty()).count();
    if sumiram > 0 {
        return Err(format!(
            "{sumiram} pedaço(s) do logo sumiram ao refazer o traço"
        ));
    }
    let contornos = contornar(&campo, &t);
    let vao_ruim_pct = vaos_ruins(&novo, w, m.vao_mm / t.lado_mm);
    let menor = (m.traco_mm / 3.0 / t.lado_mm).powi(2);
    let vaos_fechados = vaos_fechados(&t.cheio, &novo, w, menor);
    Ok(Logo {
        pedacos: [casa.len(), quantos.len()],
        contornos,
        vao_ruim_pct,
        vaos_fechados,
        traco_mm: m.traco_mm,
        tinta: Tinta { cheio: novo, ..t },
    })
}

fn amaciar(l: &[f64], w: usize) -> Vec<f64> {
    let h = l.len() / w;
    let mut s = l.to_vec();
    for y in 1..h.saturating_sub(1) {
        for x in 1..w - 1 {
            let em = |dx: usize, dy: usize| l[(y + dy - 1) * w + x + dx - 1];
            let cruz = em(1, 0) + em(0, 1) + em(2, 1) + em(1, 2);
            let quinas = em(0, 0) + em(2, 0) + em(0, 2) + em(2, 2);
            s[y * w + x] = (4.0 * em(1, 1) + 2.0 * cruz + quinas) / 16.0;
        }
    }
    s
}

/// Quanto da beira do traço dá para um vão em que não cabe uma bola de `vao` pontos.
fn vaos_ruins(cheio: &[bool], w: usize, vao: f64) -> f64 {
    let livre = distancia(cheio, w);
    let cabe: Vec<bool> = livre.iter().map(|d| *d >= vao / 2.0).collect();
    let ate = distancia(&cabe, w);
    let beira = |i: usize| !cheio[i] && livre[i] <= 1.0;
    let (mut n, mut ruins) = (0_usize, 0_usize);
    for i in (0..cheio.len()).filter(|&i| beira(i)) {
        n += 1;
        // Dois pontos de sobra: a grade arredonda.
        ruins += usize::from(ate[i] > vao / 2.0 + 2.0);
    }
    100.0 * ruins as f64 / n.max(1) as f64
}

/// Os contornos onde o campo passa por zero, em mm, com o meio do desenho em zero.
fn contornar(campo: &[f64], t: &Tinta) -> Vec<Vec<[f64; 2]>> {
    let w = t.largura;
    // Cada ponto do contorno fica num lado da grade: o ponto de onde sai e a direção.
    type Lado = (usize, u8);
    let v = |i: usize| if campo[i] == 0.0 { -1e-9 } else { campo[i] };
    let mut segue: BTreeMap<Lado, Lado> = BTreeMap::new();
    for y in 0..t.altura - 1 {
        for x in 0..w - 1 {
            let i = y * w + x;
            let c = [i, i + 1, i + w + 1, i + w];
            let lados: [Lado; 4] = [(i, 0), (i + 1, 1), (i + w, 0), (i, 1)];
            let cheio = c.map(|i| v(i) > 0.0);
            // Entra onde o canto seguinte é cheio e sai onde ele acaba: o cheio à esquerda.
            let entra: Vec<usize> = (0..4)
                .filter(|&k| cheio[k] && !cheio[(k + 1) % 4])
                .collect();
            let sai: Vec<usize> = (0..4)
                .filter(|&k| !cheio[k] && cheio[(k + 1) % 4])
                .collect();
            match (&entra[..], &sai[..]) {
                (&[a], &[b]) => drop(segue.insert(lados[a], lados[b])),
                (&[a, b], &[..]) => {
                    // Dois cantos cheios de frente: ficam separados se o meio é vazio.
                    let junto = c.iter().map(|&i| v(i)).sum::<f64>() > 0.0;
                    for k in [a, b] {
                        let para = if junto { (k + 1) % 4 } else { (k + 3) % 4 };
                        segue.insert(lados[k], lados[para]);
                    }
                }
                _ => {}
            }
        }
    }
    let ponto = |(i, d): Lado| {
        let j = if d == 0 { i + 1 } else { i + w };
        let f = v(i) / (v(i) - v(j));
        let (x, y) = ((i % w) as f64, (i / w) as f64);
        let (x, y) = if d == 0 { (x + f, y) } else { (x, y + f) };
        let mm = |c: f64, n: usize| (c + 0.5 - n as f64 / 2.0) * t.lado_mm;
        [mm(x, w), mm(y, t.altura)]
    };
    let mut l = Vec::new();
    while let Some((&inicio, _)) = segue.iter().next() {
        let (mut volta, mut em) = (vec![], inicio);
        while let Some(prox) = segue.remove(&em) {
            volta.push(ponto(em));
            em = prox;
        }
        let volta = simples(&volta, t.lado_mm * 0.15);
        if volta.len() > 2 {
            l.push(volta);
        }
    }
    l
}

/// Tira os pontos que quase não mudam o contorno, até `tol` mm.
fn simples(l: &[[f64; 2]], tol: f64) -> Vec<[f64; 2]> {
    let n = l.len();
    if n < 8 {
        return l.to_vec();
    }
    let longe = |a: usize| {
        let d = |i: usize| (l[i][0] - l[a][0]).hypot(l[i][1] - l[a][1]);
        (0..n).max_by(|&i, &j| d(i).total_cmp(&d(j))).unwrap_or(0)
    };
    let outro = longe(0);
    let mut fica = vec![false; n];
    (fica[0], fica[outro]) = (true, true);
    let mut fila = vec![(0, outro), (outro, n)];
    while let Some((a, b)) = fila.pop() {
        let (p, q) = (l[a], l[b % n]);
        let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
        let mm = dx.hypot(dy).max(1e-12);
        let fora = |i: usize| ((l[i][0] - p[0]) * dy - (l[i][1] - p[1]) * dx).abs() / mm;
        if let Some(i) = (a + 1..b).max_by(|&i, &j| fora(i).total_cmp(&fora(j)))
            && fora(i) > tol
        {
            fica[i] = true;
            fila.extend([(a, i), (i, b)]);
        }
    }
    (0..n).filter(|&i| fica[i]).map(|i| l[i]).collect()
}

fn area(l: &[[f64; 2]]) -> f64 {
    let c = l.iter().zip(l.iter().cycle().skip(1));
    c.map(|(a, b)| a[0] * b[1] - a[1] * b[0]).sum::<f64>() / 2.0
}

fn dentro(p: [f64; 2], l: &[[f64; 2]]) -> bool {
    let c = l.iter().zip(l.iter().cycle().skip(1));
    let cruza = c.filter(|(a, b)| {
        (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < a[0] + (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1])
    });
    cruza.count() % 2 == 1
}

impl Logo {
    /// O logo como sólido, de Z = `de` até `ate`, para quem o olha de cima.
    pub fn solido(&self, de: f64, ate: f64) -> Result<Malha, String> {
        let l = self.contornos.iter().cloned();
        let (fora, furos): (Vec<_>, Vec<_>) = l.partition(|c| area(c) > 0.0);
        let mut o = Obra::default();
        for (k, f) in fora.iter().enumerate() {
            // O furo é do menor contorno que o contém.
            let dono = |h: &&Vec<[f64; 2]>| {
                let l = (0..fora.len()).filter(|&i| dentro(h[0], &fora[i]));
                l.min_by(|&a, &b| area(&fora[a]).total_cmp(&area(&fora[b]))) == Some(k)
            };
            let meus: Vec<&Vec<[f64; 2]>> = furos.iter().filter(dono).collect();
            let em = |l: &[[f64; 2]], z: f64| -> Vec<DVec3> {
                l.iter().map(|p| DVec3::new(p[0], p[1], z)).collect()
            };
            let cima: Vec<Vec<DVec3>> = meus.iter().map(|h| em(h, ate)).collect();
            let t = poligono::triangular(&em(f, ate), &cima, DVec3::Z)
                .ok_or("um contorno do logo se cruza: use uma imagem maior")?;
            let base = o.p.len() as u32;
            let n = (f.len() + meus.iter().map(|h| h.len()).sum::<usize>()) as u32;
            for z in [de, ate] {
                for l in std::iter::once(&f).chain(&meus) {
                    for p in em(l, z) {
                        o.novo(p, &[]);
                    }
                }
            }
            for t in t {
                let [a, b, c] = t.map(|i| base + i as u32);
                o.por([a, c, b], None);
                o.por([a + n, b + n, c + n], None);
            }
            let mut inicio = base;
            for l in std::iter::once(&f).chain(&meus) {
                let m = l.len() as u32;
                for i in 0..m {
                    let (a, b) = (inicio + i, inicio + (i + 1) % m);
                    o.por([a, b, b + n], None);
                    o.por([a, b + n, a + n], None);
                }
                inicio += m;
            }
        }
        if o.t.is_empty() {
            return Err("o logo ficou vazio".into());
        }
        Ok(o.malha())
    }

    /// Por que o logo não sairia da impressora. Vazio: sai.
    pub fn problemas(&self, m: &Medidas) -> Vec<String> {
        /// Um ou outro canto apertado não estraga o logo.
        const PODE: f64 = 3.0;
        let mut l = Vec::new();
        if self.vao_ruim_pct > PODE {
            l.push(format!(
                "{:.0}% dos vãos ficam menores que {:.2} mm: aumente a largura do logo",
                self.vao_ruim_pct, m.vao_mm
            ));
        }
        if self.vaos_fechados > 0 {
            l.push(format!(
                "{} vão(s) do desenho fecharam, como o olho de uma letra: aumente a largura do logo",
                self.vaos_fechados
            ));
        }
        if self.pedacos[1] < self.pedacos[0] {
            l.push(format!(
                "de {} pedaços sobraram {}: um pingo ou uma letra grudou no vizinho",
                self.pedacos[0], self.pedacos[1]
            ));
        }
        l
    }
}

/// A menor largura, de 5 em 5 mm, em que o logo sai inteiro.
pub fn largura_que_serve(arquivo: &Path, m: &Medidas, ate_mm: f64) -> Option<f64> {
    let mut w = (m.largura_mm / 5.0).floor() * 5.0 + 5.0;
    while w <= ate_mm {
        let novo = Medidas {
            largura_mm: w,
            ..*m
        };
        if refazer(arquivo, &novo).is_ok_and(|l| l.problemas(&novo).is_empty()) {
            return Some(w);
        }
        w += 5.0;
    }
    None
}
