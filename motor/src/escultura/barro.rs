//! O barro: uma peça aberta para esculpir. Fica na memória e recebe um traço atrás do outro,
//! e cada um só custa o pedaço que tocou.
//!
//! A posição que vale é sempre a de `f32`, como no arquivo. Por isso dois traços seguidos dão o
//! mesmo que gravar e abrir no meio, e desfazer devolve os mesmos bits.

use super::{
    blocos::Blocos,
    borda::Borda,
    lascas::Lasca,
    pincel::{Carimbo, Jeito, TETO_MM},
    tracar::lugar,
};
use crate::{Cena, Perto, obra::em_f32};
use glam::{DAffine3, DVec3};
use rayon::prelude::*;
use std::collections::BTreeMap;

/// Quanto a lista de desfazer pode ocupar, em bytes.
const LEMBRA: usize = 256 << 20;
/// Bytes que cada ponto ocupa nela.
const POR_PONTO: usize = 28;
/// Quem olha quase de lado entra aos poucos, para a borda não sair serrilhada.
const DE_LADO: f64 = 0.2;
/// Se mais do que uma parte destas dos pontos precisa recuar, o traço não cabe no lugar.
const RECUAM: usize = 20;
/// Para a soma das batidas que dá 10,000000000000002 no lugar de 10, em mm.
const FOLGA_DA_SOMA: f64 = 1e-9;
/// Quantas voltas as faces viradas têm para se consertar.
const VOLTAS: usize = 40;
/// Quantas vezes, em cada volta, se passa por todas elas.
const PASSADAS: usize = 8;
/// Quem andou menos do que esta parte do pedido recuou.
const RECUOU: f64 = 0.9;
/// A folga do conserto sobre o que o pedido inclina: quem conserta a face desloca o caminho até
/// meia aresta para o lado.
const FOLGA: f64 = 1.5;
/// Quanto o caminho de dois vizinhos pode diferir por causa do conserto, em mm por mm de aresta.
/// É a folga sobre o que a queda suave inclina com 0,5 mm e raio 2, `1,5 · mm / raio`: a
/// superfície vira ali uns 30 graus, e daí em diante parece furo ou risco.
const LADEIRA: f64 = FOLGA * (1.5 * 0.5 / 2.0);
/// Aresta menor do que isto, em mm, conta como isto: o degrau que cabe nela, de 0,03 mm, some
/// dentro de uma camada de impressão.
const CURTISSIMA: f64 = 0.05;
/// Onde as batidas olham para lados opostos, como dos dois lados de uma aba fina, os sentidos se
/// anulam, e o que sobra muda de lado de um ponto para o vizinho. Se a soma não chega a esta parte
/// dos pesos, o ponto anda menos, até zero. Metade é o que dão duas batidas a 120 graus.
const DE_ACORDO: f64 = 0.5;

pub struct Barro {
    peca: usize,
    /// No lugar da peça, como no arquivo.
    f: Vec<[f32; 3]>,
    /// Anti-horário visto de fora na cena, mesmo com a peça espelhada.
    t: Vec<[u32; 3]>,
    /// Da peça para a cena, e de volta. `None` quando já é o mesmo lugar.
    lugar: Option<(DAffine3, DAffine3)>,
    /// As faces do vértice `v` são `faces[inicio[v]..inicio[v + 1]]`.
    inicio: Vec<u32>,
    faces: Vec<u32>,
    blocos: Blocos,
    /// Quanto cada ponto pode andar, de 0 a 1. Vazio: todos, por inteiro.
    livre: Vec<f32>,
    /// As áreas travadas perto do traço.
    borda: Borda,
    /// Quem cada uma segurou no último traço.
    presos: Vec<Vec<u32>>,
    marcas: Vec<Marcas>,
    /// O lugar de cada vértice na lista dos tocados.
    vaga: Vec<u32>,
    feitos: Vec<Feito>,
    /// Quantos valem; os outros foram desfeitos.
    valem: usize,
}

/// Um traço que ficou: quem andou, de onde e para onde.
struct Feito {
    quem: Vec<u32>,
    antes: Vec<[f32; 3]>,
    depois: Vec<[f32; 3]>,
}

/// Quem já foi visto, sem precisar apagar a lista a cada carimbo.
#[derive(Default)]
struct Marcas {
    vez: u32,
    de: Vec<u32>,
    fila: Vec<u32>,
}

impl Marcas {
    fn comecar(&mut self, vertices: usize) {
        self.de.resize(vertices, 0);
        self.vez = self.vez.wrapping_add(1);
        if self.vez == 0 {
            self.de.fill(0);
            self.vez = 1;
        }
        self.fila.clear();
    }

    /// Se é a primeira vez que `v` aparece.
    fn nova(&mut self, v: u32) -> bool {
        std::mem::replace(&mut self.de[v as usize], self.vez) != self.vez
    }
}

/// O que um traço deu.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Contas {
    pub carimbos: usize,
    /// Quantos vértices andaram.
    pub pontos: usize,
    /// Vértices olhados, contando cada carimbo: é o tamanho do trabalho.
    pub visitas: usize,
    pub maior_mm: f64,
    /// Estavam no traço, mas a zona ou uma trava segurou, de todo ou em parte.
    pub seguros: usize,
    /// Andaram menos do que o pedido, para nenhuma face virar do avesso.
    pub recuaram: usize,
    /// Traços antigos que já não dá para desfazer, por falta de memória.
    pub esquecidos: usize,
}

/// Um vértice tocado, enquanto se junta o peso dele.
#[derive(Clone, Copy, Default)]
struct Tocado {
    normal: DVec3,
    /// Está em aresta aberta ou com três faces.
    preso: bool,
    peso: f64,
    /// A soma das normais dos carimbos que o pegaram, cada uma com o peso dela. Vizinhos
    /// andam quase para o mesmo lado, e o relevo não embola onde a superfície é áspera.
    sentido: DVec3,
    /// A soma dos pesos que entraram em `sentido`.
    soma: f64,
    passo: u32,
    no_passo: f64,
}

impl Barro {
    /// `livre` diz quanto cada vértice pode andar, de 0 a 1; vazio, todos por inteiro.
    pub fn abrir(cena: &Cena, peca: usize, livre: Vec<f32>) -> Result<Self, String> {
        let o = &cena.objetos[peca];
        let (nv, nt) = (o.malha.posicoes.len(), o.malha.triangulos.len());
        if nt == 0 {
            return Err(format!("{} não tem triângulos para esculpir", o.nome));
        }
        if !livre.is_empty() && livre.len() != nv {
            return Err(format!(
                "a proteção tem {} pontos, e a peça {nv}",
                livre.len()
            ));
        }
        let m = cena.matriz(peca);
        let mut t = o.malha.triangulos.clone();
        if m.matrix3.determinant() < 0.0 {
            t.iter_mut().for_each(|t| t.swap(1, 2));
        }
        let inteira = |[a, b, c]: &[u32; 3]| a != b && b != c && c != a;
        let mut inicio = vec![0_u32; nv + 1];
        for &v in t.iter().filter(|t| inteira(t)).flatten() {
            inicio[v as usize + 1] += 1;
        }
        for i in 1..inicio.len() {
            inicio[i] += inicio[i - 1];
        }
        let mut proximo = inicio.clone();
        let mut faces = vec![0; inicio[nv] as usize];
        for (t, f) in t.iter().zip(0..).filter(|x| inteira(x.0)) {
            for &v in t {
                let k = &mut proximo[v as usize];
                faces[*k as usize] = f;
                *k += 1;
            }
        }
        let lugar = (m != DAffine3::IDENTITY).then(|| (m, m.inverse()));
        let f = o.malha.posicoes.clone();
        let blocos = Blocos::novo(nt, |k| cantos(&f, lugar.as_ref(), t[k as usize]));
        Ok(Self {
            peca,
            f,
            t,
            lugar,
            inicio,
            faces,
            blocos,
            livre,
            borda: Borda::default(),
            presos: vec![],
            marcas: vec![],
            vaga: vec![0; nv],
            feitos: vec![],
            valem: 0,
        })
    }

    /// Para na borda das travas: ponto nenhum delas anda, e os outros chegam lá aos poucos.
    pub fn proteger(&mut self, borda: Borda) {
        self.borda = borda;
    }

    pub fn borda(&self) -> &Borda {
        &self.borda
    }

    /// Os pontos que cada trava segurou no último traço: iriam a outro lugar sem ela. Na ordem
    /// de [`Borda::travas`].
    pub fn presos(&self) -> &[Vec<u32>] {
        &self.presos
    }

    /// Se algum traço ficou.
    pub fn mudou(&self) -> bool {
        self.valem > 0
    }

    /// Passa o que foi esculpido para a cena.
    pub fn fechar(&self, cena: &mut Cena) {
        cena.objetos[self.peca].malha.posicoes.clone_from(&self.f);
    }

    /// O vértice, no lugar dele na cena.
    pub fn ponto(&self, v: u32) -> DVec3 {
        ponto(self.lugar.as_ref(), self.f[v as usize])
    }

    pub fn cantos(&self, f: u32) -> [DVec3; 3] {
        cantos(&self.f, self.lugar.as_ref(), self.t[f as usize])
    }

    /// Para onde a face olha, com o dobro da área dela.
    pub fn vetor(&self, f: u32) -> DVec3 {
        let [a, b, c] = self.cantos(f);
        (b - a).cross(c - a)
    }

    pub fn mais_perto(&self, p: DVec3, alcance: f64) -> Option<Perto> {
        self.blocos.mais_perto(p, alcance, |f| self.cantos(f))
    }

    /// Para onde a superfície olha na face, contando as que encostam nela.
    pub(super) fn lado(&self, f: u32) -> DVec3 {
        let em_volta = self.t[f as usize].into_iter().flat_map(|v| self.roda(v));
        em_volta
            .map(|&f| self.vetor(f))
            .sum::<DVec3>()
            .normalize_or_zero()
    }

    /// As faces em volta de um vértice.
    fn roda(&self, v: u32) -> &[u32] {
        let v = v as usize;
        &self.faces[self.inicio[v] as usize..self.inicio[v + 1] as usize]
    }

    /// Para onde o vértice olha, e se ele está em aresta aberta ou com três faces.
    fn olhar(&self, v: u32) -> (DVec3, bool) {
        let p = self.ponto(v);
        let mut soma = DVec3::ZERO;
        let mut lados = [0_u32; 32];
        let roda = self.roda(v);
        let mut n = 0;
        for &f in roda {
            let [a, b, c] = self.t[f as usize];
            let (x, y) = if a == v {
                (b, c)
            } else if b == v {
                (c, a)
            } else {
                (a, b)
            };
            if n + 2 <= lados.len() {
                lados[n] = x;
                lados[n + 1] = y;
            }
            n += 2;
            let (x, y) = (self.ponto(x) - p, self.ponto(y) - p);
            let c = x.cross(y);
            let s = c.length();
            if s > 0.0 {
                soma += c * (s.atan2(x.dot(y)) / s);
            }
        }
        // Cada vizinho aparece duas vezes: uma em cada face da aresta que chega nele.
        let inteiro = |l: &mut [u32]| {
            l.sort_unstable();
            l.chunk_by(|a, b| a == b).all(|g| g.len() == 2)
        };
        let certo = if n <= lados.len() {
            inteiro(&mut lados[..n])
        } else {
            let l = roda.iter().flat_map(|&f| self.t[f as usize]);
            inteiro(&mut l.filter(|&w| w != v).collect::<Vec<_>>())
        };
        (soma.normalize_or_zero(), !certo)
    }

    /// Os vértices do carimbo, com o peso da queda.
    fn pegar(&self, c: &Carimbo, j: &Jeito, m: &mut Marcas, sai: &mut Vec<(u32, f64)>) {
        m.comecar(self.f.len());
        let mut provar = |v: u32, m: &mut Marcas| {
            if m.nova(v) {
                let d = j.queda.dentro(self.ponto(v) - c.centro, c.raio, c.olho);
                if d > 0.0 {
                    m.fila.push(v);
                    sai.push((v, j.queda.em(d) * c.forca));
                }
            }
        };
        if j.so_ligado {
            for v in self.t[c.face as usize] {
                provar(v, m);
            }
            while let Some(v) = m.fila.pop() {
                for &f in self.roda(v) {
                    for w in self.t[f as usize] {
                        provar(w, m);
                    }
                }
            }
        } else {
            for f in self.blocos.perto(c.centro, j.queda.alcance(c.raio)) {
                for v in self.t[f as usize] {
                    provar(v, m);
                }
            }
            m.fila.clear();
        }
    }

    /// Bate os carimbos, todos lendo a malha de antes do primeiro. Se não couber, a malha fica
    /// como estava.
    pub fn carimbar(&mut self, l: &[Carimbo], j: &Jeito) -> Result<Contas, String> {
        let raio = l.iter().map(|c| c.raio).fold(0.0, f64::max);
        self.bater(l, j, raio)
    }

    /// O mesmo, com o raio em que o traço some até a borda de uma trava: o do pincel, sem a
    /// pressão, para não depender do caminho.
    pub(super) fn bater(&mut self, l: &[Carimbo], j: &Jeito, raio: f64) -> Result<Contas, String> {
        self.presos.clear();
        // Uma marca por pedaço de trabalho: os carimbos não dependem um do outro, então o
        // número de pedaços não muda a resposta.
        let pedacos = rayon::current_num_threads().max(1);
        let cada = l.len().div_ceil(pedacos).max(1);
        let mut marcas = std::mem::take(&mut self.marcas);
        marcas.resize_with(pedacos, Marcas::default);
        let pegos: Vec<Vec<Vec<(u32, f64)>>> = (l.par_chunks(cada).zip(&mut marcas))
            .map(|(l, m)| {
                let um = |c| {
                    let mut sai = Vec::new();
                    self.pegar(c, j, m, &mut sai);
                    sai
                };
                l.iter().map(um).collect()
            })
            .collect();
        let mut pegos: Vec<Vec<(u32, f64)>> = pegos.into_iter().flatten().collect();
        let mut contas = Contas {
            carimbos: l.len(),
            visitas: pegos.iter().map(Vec::len).sum(),
            ..Contas::default()
        };
        // Cada vértice tocado ganha um lugar numa lista só, na ordem em que aparece.
        let mut quem = Vec::new();
        let m = &mut marcas[0];
        m.comecar(self.f.len());
        for x in pegos.iter_mut().flatten() {
            if m.nova(x.0) {
                self.vaga[x.0 as usize] = quem.len() as u32;
                quem.push(x.0);
            }
            x.0 = self.vaga[x.0 as usize];
        }
        self.marcas = marcas;
        if quem.is_empty() {
            return Err("o traço não pega nenhum ponto da malha. Aumente o raio".into());
        }
        let mut tocados: Vec<Tocado> = quem
            .par_iter()
            .map(|&v| {
                let (normal, preso) = self.olhar(v);
                Tocado {
                    normal,
                    preso,
                    passo: u32::MAX,
                    ..Tocado::default()
                }
            })
            .collect();
        let normais = orientar(l, &mut pegos, &tocados, j);
        for ((c, l), n) in l.iter().zip(&pegos).zip(normais) {
            for &(k, w) in l {
                let t = &mut tocados[k as usize];
                t.sentido += n * w;
                t.soma += w;
                if !j.acumular {
                    t.peso = t.peso.max(w);
                } else if t.passo == c.passo {
                    // Na mesma passada, com as cópias da simetria, vale a batida mais forte: ela
                    // não passa do pedido, por mais batidas que a dobra amontoe no ponto.
                    t.peso += (w - t.no_passo).max(0.0);
                    t.no_passo = t.no_passo.max(w);
                } else {
                    (t.passo, t.no_passo) = (c.passo, w);
                    t.peso += w;
                }
            }
        }
        for t in &mut tocados {
            t.peso *= (t.sentido.length() / (DE_ACORDO * t.soma)).min(1.0);
        }
        self.andar(quem, &tocados, (j, raio), &mut contas)?;
        Ok(contas)
    }

    /// Leva cada vértice tocado para o lugar novo, e recua onde uma face viraria.
    fn andar(
        &mut self,
        mut quem: Vec<u32>,
        tocados: &[Tocado],
        (j, raio): (&Jeito, f64),
        contas: &mut Contas,
    ) -> Result<(), String> {
        let zona = |v: u32| {
            let l = self.livre.get(v as usize);
            l.map_or(1.0, |&l| f64::from(l))
        };
        // Vale a menor das duas proteções.
        let soltos: Vec<f64> = (quem.par_iter())
            .map(|&v| zona(v).min(self.borda.livre(v, raio)))
            .collect();
        contas.seguros = soltos.iter().filter(|l| **l < 1.0).count();
        let anda = |t: &Tocado, livre: f64| {
            if t.preso {
                return DVec3::ZERO;
            }
            j.efeito.andar(t.sentido.normalize_or_zero()) * t.peso * livre
        };
        let passo: Vec<DVec3> = (tocados.par_iter().zip(&soltos))
            .map(|(t, &livre)| anda(t, livre))
            .collect();
        let altura = j.efeito.altura();
        let mm = |(((&v, t), d), livre): (((&u32, &Tocado), &DVec3), &f64)| {
            let anda = if *d == DVec3::ZERO {
                0.0
            } else {
                t.peso * altura * livre
            };
            (anda, v)
        };
        let mais = quem.iter().zip(tocados).zip(&passo).zip(&soltos).map(mm);
        let (mais, onde) = mais.fold((0.0, 0), |m, x| if x.0 > m.0 { x } else { m });
        if mais > TETO_MM + FOLGA_DA_SOMA {
            return Err(format!(
                "as batidas somam {mais:.2} mm em {}, e um traço leva um ponto até {TETO_MM} mm. \
                 Use menos batidas, menos pressão ou menos altura, ou divida em mais traços",
                lugar(self.ponto(onde))
            ));
        }
        let antes: Vec<[f32; 3]> = quem.iter().map(|&v| self.f[v as usize]).collect();
        let gravar = |p: DVec3| match &self.lugar {
            None => em_f32(p),
            Some((_, volta)) => em_f32(volta.transform_point3(p)),
        };
        let na_cena = |p: [f32; 3]| ponto(self.lugar.as_ref(), p);
        let levar = |v: u32, d: DVec3| gravar(self.borda.segurar(v, self.ponto(v) + d, na_cena));
        let novos: Vec<[f32; 3]> = (quem.par_iter().zip(&passo).zip(&antes))
            .map(|((&v, d), a)| if *d == DVec3::ZERO { *a } else { levar(v, *d) })
            .collect();
        if let Some(k) = novos.iter().position(|p| p.iter().any(|c| !c.is_finite())) {
            return Err(format!("o ponto {} iria para um lugar inválido", quem[k]));
        }
        // Preso é quem, sem a trava, iria a outro lugar.
        let mut presos = vec![Vec::new(); self.borda.travas().len()];
        let l = quem.iter().zip(tocados).zip(novos.iter().zip(&antes));
        for ((&v, t), (novo, antes)) in l.filter(|x| self.borda.alcanca(*x.0.0)) {
            let d = anda(t, zona(v));
            let iria = self.ponto(v) + d;
            let sem = if d == DVec3::ZERO {
                *antes
            } else {
                gravar(iria)
            };
            if sem != *novo {
                let donas = self.borda.donas(v, (raio, zona(v)), iria, na_cena);
                donas.into_iter().for_each(|k| presos[k].push(v));
            }
        }
        self.presos = presos;
        let mut tocadas = self.em_volta(&quem);
        let era: Vec<DVec3> = tocadas.par_iter().map(|&f| self.vetor(f)).collect();
        for (&v, p) in quem.iter().zip(&novos) {
            self.f[v as usize] = *p;
        }
        let (mexidos, virada) = self.desvirar((&quem, &soltos), &antes, &novos, &tocadas, &era);
        let recuou = |&&v: &&u32| {
            let k = self.vaga[v as usize] as usize;
            let a = ponto(self.lugar.as_ref(), antes[k]);
            let ia = ponto(self.lugar.as_ref(), novos[k]).distance(a);
            self.ponto(v).distance(a) < RECUOU * ia
        };
        contas.recuaram = mexidos.iter().filter(recuou).count();
        let depois: Vec<[f32; 3]> = quem.iter().map(|&v| self.f[v as usize]).collect();
        if contas.recuaram * RECUAM > quem.len() {
            self.por(&quem, &antes);
            return Err(format!(
                "o traço é mais forte do que cabe neste lugar: {} de {} pontos virariam a \
                 superfície do avesso. Diminua a altura ou aumente o raio",
                contas.recuaram,
                quem.len()
            ));
        }
        if let Some(f) = virada {
            self.por(&quem, &antes);
            let [a, b, c] = self.cantos(f);
            return Err(format!(
                "o traço viraria a superfície do avesso em {}. Diminua a altura, aumente o raio \
                 ou desvie desse lugar",
                lugar((a + b + c) / 3.0)
            ));
        }
        if let Some((mm, aresta, onde)) = self.marca(&mexidos, &quem, &antes, &novos) {
            self.por(&quem, &antes);
            return Err(format!(
                "o traço deixaria uma marca em {}: para nenhuma face virar do avesso, dois \
                 pontos a {aresta:.2} mm um do outro andariam {mm:.2} mm de diferença. Diminua a \
                 altura, aumente o raio ou desvie desse lugar",
                lugar(onde)
            ));
        }
        // Só fica guardado quem andou de verdade.
        let mudou: Vec<bool> = antes.iter().zip(&depois).map(|(a, b)| a != b).collect();
        let so = |l: Vec<[f32; 3]>| -> Vec<[f32; 3]> {
            let l = l.into_iter().zip(&mudou);
            l.filter(|x| *x.1).map(|x| x.0).collect()
        };
        let (antes, depois) = (so(antes), so(depois));
        let mut fica = mudou.iter();
        quem.retain(|_| fica.next() == Some(&true));
        contas.pontos = quem.len();
        let (lugar, l) = (self.lugar.as_ref(), antes.iter().zip(&depois));
        contas.maior_mm = l
            .map(|(a, b)| ponto(lugar, *a).distance(ponto(lugar, *b)))
            .fold(0.0, f64::max);
        if quem.is_empty() {
            return Ok(());
        }
        if !mudou.iter().all(|m| *m) {
            tocadas = self.em_volta(&quem);
        }
        self.caixas_de(&tocadas);
        self.lembrar(
            Feito {
                quem,
                antes,
                depois,
            },
            contas,
        );
        Ok(())
    }

    /// As faces que usam algum dos vértices, sem repetir.
    fn em_volta(&mut self, quem: &[u32]) -> Vec<u32> {
        // Cada face é contada pelo primeiro dos cantos dela que está na lista.
        let mut m = self.marcas.pop().unwrap_or_default();
        m.comecar(self.f.len());
        for &v in quem {
            m.nova(v);
        }
        let (b, marcas) = (&*self, &m);
        let l: Vec<u32> = quem
            .par_iter()
            .flat_map_iter(|&v| {
                b.roda(v).iter().copied().filter(move |&f| {
                    let t = b.t[f as usize];
                    let na_lista = |w: &u32| marcas.de[*w as usize] == marcas.vez;
                    t.into_iter().find(na_lista) == Some(v)
                })
            })
            .collect();
        self.marcas.push(m);
        l
    }

    /// Conserta as faces que viraram do avesso. Quase sempre são lascas miúdas: a cada volta os
    /// cantos delas andam só o que falta, e o resto da superfície vai como foi pedido. Diz quem
    /// saiu do caminho, em ordem, e a face que sobrou virada.
    fn desvirar(
        &mut self,
        (quem, soltos): (&[u32], &[f64]),
        antes: &[[f32; 3]],
        pedido: &[[f32; 3]],
        faces: &[u32],
        era: &[DVec3],
    ) -> (Vec<u32>, Option<u32>) {
        let onde = |p: [f32; 3]| ponto(self.lugar.as_ref(), p);
        let caminho = |(a, p): (&[f32; 3], &[f32; 3])| onde(*a).distance(onde(*p));
        let teto = antes.par_iter().zip(pedido).map(caminho);
        let teto = teto.reduce(|| 0.0, f64::max);
        let mut lascas: BTreeMap<u32, Lasca> = BTreeMap::new();
        let mut vao: BTreeMap<u32, DVec3> = BTreeMap::new();
        let mut m = self.marcas.pop().unwrap_or_default();
        let mut sobrou = None;
        for vez in 0..=VOLTAS {
            // Da segunda volta em diante, só pode ter mudado quem está ao lado de quem se mexeu.
            let olha = |f: &u32| {
                let mexeu = |&v: &u32| m.de[v as usize] == m.vez;
                vez == 0 || self.t[*f as usize].iter().any(mexeu) || lascas.contains_key(f)
            };
            let viradas: Vec<(u32, DVec3)> = (faces.par_iter().zip(era))
                .filter(|(f, n)| olha(f) && self.vetor(**f).dot(**n) < 0.0)
                .map(|(f, n)| (*f, *n))
                .collect();
            sobrou = viradas.first().map(|x| x.0);
            if viradas.is_empty() || vez == VOLTAS {
                break;
            }
            // `vaga` ainda diz o lugar de cada um na lista dos tocados.
            let vaga = |v: u32| {
                let k = self.vaga[v as usize] as usize;
                (quem.get(k) == Some(&v)).then_some(k)
            };
            let saiu = |v: u32| vaga(v).map_or(self.ponto(v), |k| onde(antes[k]));
            for (f, n) in viradas {
                let t = self.t[f as usize];
                (lascas.entry(f).and_modify(Lasca::reforcar))
                    .or_insert_with(|| Lasca::nova(t, t.map(saiu), n));
            }
            // Uma face de cada vez, na ordem do número: a resposta não depende dos núcleos.
            for _ in 0..PASSADAS {
                let mut mexeu = false;
                for l in lascas.values() {
                    let p =
                        l.v.map(|v| vao.get(&v).map_or_else(|| self.ponto(v), |p| *p));
                    // Quem não ia andar fica.
                    let anda = l.v.map(|v| vaga(v).filter(|&k| pedido[k] != antes[k]));
                    let Some(d) = l.empurrar(p, anda.map(|k| k.is_some())) else {
                        continue;
                    };
                    mexeu = true;
                    for i in 0..3 {
                        let (v, Some(k)) = (l.v[i], anda[i]) else {
                            continue;
                        };
                        // Ninguém passa do pedido, nem quem a proteção segura passa do que ia.
                        let a = onde(antes[k]);
                        let ate = if soltos[k] < 1.0 {
                            a.distance(onde(pedido[k]))
                        } else {
                            teto
                        };
                        let p = a + (p[i] + d[i] - a).clamp_length_max(ate);
                        vao.insert(v, self.borda.segurar(v, p, onde));
                    }
                }
                if !mexeu {
                    break;
                }
            }
            m.comecar(self.f.len());
            for (&v, p) in &vao {
                m.nova(v);
                self.f[v as usize] = match &self.lugar {
                    None => em_f32(*p),
                    Some((_, volta)) => em_f32(volta.transform_point3(*p)),
                };
            }
        }
        self.marcas.push(m);
        (vao.into_keys().collect(), sobrou)
    }

    /// O pior degrau que o conserto criou em volta de `l`: um ponto que ficou para trás enquanto
    /// o vizinho andou. O degrau que o pedido já tinha ali, como na borda de uma queda aguda ou ao
    /// lado de um ponto protegido, não conta, nem quando o conserto o leva para a aresta do lado.
    /// Diz a diferença, a aresta e o lugar.
    fn marca(
        &self,
        l: &[u32],
        quem: &[u32],
        antes: &[[f32; 3]],
        pedido: &[[f32; 3]],
    ) -> Option<(f64, f64, DVec3)> {
        let lugar = self.lugar.as_ref();
        // De onde saiu, o caminho pedido e o feito.
        let foi = |v: u32| {
            let (k, p) = (self.vaga[v as usize] as usize, self.ponto(v));
            if quem.get(k) != Some(&v) {
                return (p, DVec3::ZERO, DVec3::ZERO);
            }
            let a = ponto(lugar, antes[k]);
            (a, ponto(lugar, pedido[k]) - a, p - a)
        };
        let anel = |v: u32| self.roda(v).iter().flat_map(|&f| self.t[f as usize]);
        // O que o pedido mais inclina, em mm por mm, até dois vizinhos de `v`: ao consertar uma
        // face, o degrau que passava por um canto vai para a aresta seguinte.
        let pedia = |v: u32| {
            let degraus = anel(v).flat_map(|w| {
                let (a, seu, _) = foi(w);
                anel(w).filter(move |&x| x != w).map(move |x| {
                    let (b, p, _) = foi(x);
                    seu.distance(p) / a.distance(b).max(CURTISSIMA)
                })
            });
            degraus.fold(0.0, f64::max)
        };
        let um = |&v: &u32| {
            let (a, _, fez) = foi(v);
            let degraus = anel(v).filter(|&w| w != v).filter_map(|w| {
                let (b, _, d) = foi(w);
                let (mm, aresta) = (fez.distance(d), a.distance(b));
                let sobe = mm / aresta.max(CURTISSIMA);
                (sobe > LADEIRA && sobe > FOLGA * pedia(v)).then_some((mm, aresta, a))
            });
            degraus.reduce(pior)
        };
        // Junta na ordem de `l`: empate fica com o primeiro.
        let todos: Vec<_> = l.par_iter().map(um).collect();
        todos.into_iter().flatten().reduce(pior)
    }

    fn por(&mut self, quem: &[u32], onde: &[[f32; 3]]) {
        for (&v, p) in quem.iter().zip(onde) {
            self.f[v as usize] = *p;
        }
    }

    fn caixas_de(&mut self, faces: &[u32]) {
        let (f, t, lugar) = (&self.f, &self.t, self.lugar.as_ref());
        self.blocos
            .refazer(faces.iter().copied(), |k| cantos(f, lugar, t[k as usize]));
    }

    fn lembrar(&mut self, f: Feito, contas: &mut Contas) {
        self.feitos.truncate(self.valem);
        self.feitos.push(f);
        let mut bytes: usize = self.feitos.iter().map(|f| f.quem.len() * POR_PONTO).sum();
        let mut saem = 0;
        while bytes > LEMBRA && saem + 1 < self.feitos.len() {
            bytes -= self.feitos[saem].quem.len() * POR_PONTO;
            saem += 1;
        }
        self.feitos.drain(..saem);
        contas.esquecidos = saem;
        self.valem = self.feitos.len();
    }

    /// Volta o último traço, com os mesmos bits. `false` se não há o que voltar.
    pub fn desfazer(&mut self) -> bool {
        if self.valem == 0 {
            return false;
        }
        self.valem -= 1;
        self.trocar(self.valem, |f| &f.antes);
        true
    }

    /// Volta o último traço e o esquece.
    pub(super) fn largar(&mut self) {
        if self.desfazer() {
            self.feitos.truncate(self.valem);
        }
    }

    /// Põe de novo o último traço desfeito.
    pub fn refazer(&mut self) -> bool {
        if self.valem == self.feitos.len() {
            return false;
        }
        self.valem += 1;
        self.trocar(self.valem - 1, |f| &f.depois);
        true
    }

    fn trocar(&mut self, qual: usize, para: fn(&Feito) -> &Vec<[f32; 3]>) {
        let feitos = std::mem::take(&mut self.feitos);
        let f = &feitos[qual];
        self.por(&f.quem, para(f));
        let faces = self.em_volta(&f.quem);
        self.caixas_de(&faces);
        self.feitos = feitos;
    }
}

/// Para onde olha cada carimbo: a média dos pontos dele, sem contar o lado de trás de uma aba
/// fina. Com `so_frente`, tira também o peso de quem está de costas.
fn orientar(
    carimbos: &[Carimbo],
    pegos: &mut [Vec<(u32, f64)>],
    tocados: &[Tocado],
    j: &Jeito,
) -> Vec<DVec3> {
    let um = |(c, l): (&Carimbo, &mut Vec<(u32, f64)>)| {
        let normal = |k: u32| tocados[k as usize].normal;
        let meio = l.iter().fold(
            (0.0, DVec3::ZERO),
            |m, &(k, w)| {
                if w > m.0 { (w, normal(k)) } else { m }
            },
        );
        let frente = c.olho.unwrap_or(meio.1);
        let da_frente = l.iter().filter(|x| normal(x.0).dot(frente) > 0.0);
        let soma: DVec3 = da_frente.map(|&(k, w)| normal(k) * w).sum();
        let media = soma.normalize_or_zero();
        if j.so_frente {
            let olho = c.olho.unwrap_or(media);
            for (k, w) in l {
                *w *= (normal(*k).dot(olho) / DE_LADO).clamp(0.0, 1.0);
            }
        }
        media
    };
    carimbos.par_iter().zip(pegos).map(um).collect()
}

/// O maior dos dois degraus, e no empate o primeiro.
fn pior(a: (f64, f64, DVec3), b: (f64, f64, DVec3)) -> (f64, f64, DVec3) {
    if b.0 > a.0 { b } else { a }
}

fn em_f64(p: [f32; 3]) -> DVec3 {
    DVec3::from(p.map(f64::from))
}

fn ponto(lugar: Option<&(DAffine3, DAffine3)>, p: [f32; 3]) -> DVec3 {
    let p = em_f64(p);
    lugar.map_or(p, |(ida, _)| ida.transform_point3(p))
}

fn cantos(f: &[[f32; 3]], lugar: Option<&(DAffine3, DAffine3)>, t: [u32; 3]) -> [DVec3; 3] {
    t.map(|v| ponto(lugar, f[v as usize]))
}
