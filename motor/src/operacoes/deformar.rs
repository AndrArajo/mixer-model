//! Os modificadores de forma: espelho, repetição, subdivisão lisa, imagem em relevo,
//! projeção, gaiola, dobrar, torcer, afunilar e seguir curva.

use super::{
    Direcao, Eixo, Orientacao, Parte, Plano, Ponto, Quem, corte::espelhar_e_colar, mover,
    registro::operacao,
};
use crate::{
    Arvore, Cena,
    contrato::{Dado, Operacao},
    obra::{Obra, par},
    onde::Onde,
    zona::Zona,
};
use glam::{DAffine3, DMat3, DQuat, DVec3};
use schemars::JsonSchema;
use serde::Deserialize;
use std::{collections::BTreeMap, path::Path};

const CABEM: usize = 8_000_000;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Espelho {
    /// O espelho é o plano X = tantos mm.
    #[schemars(range(min = -1000.0, max = 1000.0))]
    pub plano_x: Option<f64>,
    /// Um espelho em qualquer direção: `ponto` e `normal`.
    pub plano: Option<Plano>,
    /// Vértice a até tantos mm do seu reflexo vira um só com ele.
    #[serde(default = "milesimo")]
    #[schemars(range(min = 0.0, max = 5.0))]
    pub unir_mm: f64,
}

fn milesimo() -> f64 {
    0.001
}

operacao! {
    Espelho: "espelho",
    "junta à peça a cópia espelhada dela, costurando no meio",
    ["espelho", "completar metade", "copiar outro lado", "simetria"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 1000.0;

    fn copias(&self) -> Vec<DAffine3> {
        let p = Plano::um_so(self.plano_x, self.plano.as_ref());
        p.map(Plano::espelho).into_iter().collect()
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let (c, n) = Plano::um_so(self.plano_x, self.plano.as_ref())?;
        inteiras(cena, alvo, onde)?;
        for &i in alvo {
            let mut o = Obra::abrir(cena, i);
            let d: Vec<f64> = o
                .p
                .iter()
                .map(|p| (*p - c).dot(n))
                .map(|d| if d.abs() * 2.0 <= self.unir_mm { 0.0 } else { d })
                .collect();
            espelhar_e_colar(&mut o, (c, n), &d);
            o.fechar(cena, i);
        }
        Ok(())
    }
}

/// Estas operações agem na peça inteira: área é erro.
fn inteiras(cena: &Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
    if onde.dita()
        || onde
            .pedacos(cena, alvo)?
            .iter()
            .any(|x| x.1.faces.contains(&false))
    {
        return Err("isto vale para a peça inteira: separe a área antes, com separar".into());
    }
    Ok(())
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Repetir {
    /// Quantas ao todo, contando a original.
    #[schemars(range(min = 2, max = 1000))]
    pub vezes: u32,
    /// Quantos mm cada uma fica da anterior.
    #[serde(default)]
    #[schemars(inner(range(min = -1000.0, max = 1000.0)))]
    pub passo: [f64; 3],
    /// Quantos graus cada uma gira a mais que a anterior.
    #[serde(default)]
    #[schemars(range(min = -360.0, max = 360.0))]
    pub graus: f64,
    /// Em volta de que eixo elas giram.
    #[serde(default = "em_z")]
    pub eixo: Eixo,
    /// Por onde passa o eixo do giro.
    #[serde(default)]
    pub centro: [f64; 3],
}

fn em_z() -> Eixo {
    Eixo::Z
}

operacao! {
    Repetir: "repetir",
    "repete a peça em fila ou em roda, tudo numa peça só",
    ["repetir", "fila", "em volta", "roda", "várias iguais", "matriz"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 1000.0;

    fn copias(&self) -> Vec<DAffine3> {
        (1..self.vezes).map(|n| self.copia(n)).collect()
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        if self.passo == [0.0; 3] && self.graus == 0.0 {
            return Err("diga passo ou graus: as cópias ficariam no mesmo lugar".into());
        }
        inteiras(cena, alvo, onde)?;
        for &i in alvo {
            let uma = Obra::abrir(cena, i);
            cabe(uma.t.len().saturating_mul(self.vezes as usize))?;
            let mut o = uma.clone();
            for n in 1..self.vezes {
                let copia = self.copia(n);
                let mut outra = uma.clone();
                outra.p.iter_mut().for_each(|p| *p = copia.transform_point3(*p));
                outra.mexida();
                o.juntar(&outra);
            }
            o.fechar(cena, i);
        }
        Ok(())
    }
}

impl Repetir {
    /// O lugar da cópia `n`: gira em volta do centro e anda.
    fn copia(&self, n: u32) -> DAffine3 {
        let c = DVec3::from(self.centro);
        let graus = self.graus * f64::from(n);
        let giro = DQuat::from_axis_angle(self.eixo.vetor(), graus.to_radians());
        let passo = DVec3::from(self.passo) * f64::from(n);
        DAffine3::from_rotation_translation(giro, c - giro * c + passo)
    }
}

fn cabe(seriam: usize) -> Result<(), String> {
    if seriam > CABEM {
        return Err(format!("daria {seriam} triângulos; o limite é {CABEM}"));
    }
    Ok(())
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SubdividirLiso {
    /// Cada nível multiplica os triângulos: o primeiro por 6, os outros por 4.
    #[serde(default = "um")]
    #[schemars(range(min = 1, max = 5))]
    pub niveis: u32,
}

fn um() -> u32 {
    1
}

/// Uma face de quantos lados for, com o UV de cada canto e o triângulo de onde saiu.
type Face = (Vec<u32>, Vec<[f32; 2]>, u32);

operacao! {
    SubdividirLiso: "subdividir_liso",
    "corta a malha em pedaços menores e arredonda a forma",
    ["subdivisão", "arredondar", "liso", "mais detalhe", "superfície lisa"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 100.0;

    fn folga(&self) -> f64 {
        5.0
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        inteiras(cena, alvo, onde)?;
        for &i in alvo {
            let mut o = Obra::abrir(cena, i);
            cabe(o.t.len().saturating_mul(6 * 4_usize.pow(self.niveis - 1)))?;
            let velhas = o.t.len() as u32;
            let uv = |f: u32| o.uv.get(f as usize).map_or(vec![], |u| u.to_vec());
            let mut faces: Vec<Face> =
                (0..velhas).map(|f| (o.t[f as usize].to_vec(), uv(f), f)).collect();
            for _ in 0..self.niveis {
                faces = catmull(&mut o, &faces);
            }
            for (v, uv, f) in faces {
                for t in [[0, 1, 2], [0, 2, 3]] {
                    let n = o.por(t.map(|k| v[k]), Some(f)) as usize;
                    if let Some(alvo) = o.uv.get_mut(n) {
                        *alvo = t.map(|k| uv[k]);
                    }
                }
            }
            (0..velhas).for_each(|f| o.matar(f));
            o.fechar(cena, i);
        }
        Ok(())
    }
}

/// Um nível da subdivisão de Catmull e Clark: cada face vira um quadro por canto.
fn catmull(o: &mut Obra, faces: &[Face]) -> Vec<Face> {
    let nv = o.p.len();
    let mut meios: BTreeMap<[u32; 2], (Vec<u32>, u32)> = BTreeMap::new();
    let mut centros = Vec::new();
    for (l, ..) in faces {
        let n = l.len() as f64;
        let peso: Vec<(u32, f64)> = l.iter().map(|&v| (v, 1.0 / n)).collect();
        let p = l.iter().map(|&v| o.p[v as usize]).sum::<DVec3>() / n;
        let c = o.novo(p, &peso);
        centros.push(c);
        for k in 0..l.len() {
            meios
                .entry(par(l[k], l[(k + 1) % l.len()]))
                .or_default()
                .0
                .push(c);
        }
    }
    // Cada vértice guarda as somas dos meios das faces e das arestas em volta.
    let mut de_face = vec![(DVec3::ZERO, 0.0); nv];
    let mut de_aresta = vec![(DVec3::ZERO, 0.0); nv];
    let mut de_borda = vec![(DVec3::ZERO, 0.0); nv];
    for ((l, ..), &c) in faces.iter().zip(&centros) {
        for &v in l {
            let s = &mut de_face[v as usize];
            *s = (s.0 + o.p[c as usize], s.1 + 1.0);
        }
    }
    for (&[a, b], m) in &mut meios {
        let meio = o.p[a as usize].midpoint(o.p[b as usize]);
        for v in [a, b] {
            let onde = if m.0.len() == 2 {
                &mut de_aresta
            } else {
                &mut de_borda
            };
            let s = &mut onde[v as usize];
            *s = (s.0 + meio, s.1 + 1.0);
        }
        m.1 = o.entre(a, b, 0.5);
        if let [f, g] = m.0[..] {
            let soma = o.p[f as usize].midpoint(o.p[g as usize]);
            o.p[m.1 as usize] = meio.midpoint(soma);
        }
    }
    for v in 0..nv {
        let p = o.p[v];
        let ((f, n), (r, _), (b, m)) = (de_face[v], de_aresta[v], de_borda[v]);
        if m == 2.0 {
            o.p[v] = (b / 2.0).midpoint(p);
        } else if m == 0.0 && n > 0.0 {
            o.p[v] = (f / n + r / n * 2.0 + p * (n - 3.0)) / n;
        }
    }
    let mut novas = Vec::new();
    for ((l, uv, f), &c) in faces.iter().zip(&centros) {
        let n = l.len();
        let meio = |a: [f32; 2], b: [f32; 2]| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        let soma = uv.iter().fold([0.0; 2], |s, u| [s[0] + u[0], s[1] + u[1]]);
        let centro = soma.map(|c| c / n as f32);
        for k in 0..n {
            let (antes, depois) = ((k + n - 1) % n, (k + 1) % n);
            let quadro = vec![
                l[k],
                meios[&par(l[k], l[depois])].1,
                c,
                meios[&par(l[k], l[antes])].1,
            ];
            let uv = match uv.is_empty() {
                true => vec![],
                false => vec![
                    uv[k],
                    meio(uv[k], uv[depois]),
                    centro,
                    meio(uv[k], uv[antes]),
                ],
            };
            novas.push((quadro, uv, *f));
        }
    }
    novas
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeslocarPorImagem {
    /// Nome de uma imagem do modelo, ou o caminho de um arquivo PNG ou JPEG.
    pub imagem: String,
    /// Quantos mm o branco sobe a mais que o preto.
    #[schemars(range(min = -50.0, max = 50.0))]
    pub mm: f64,
    /// O tom que não sai do lugar: 0 é o preto, 1 é o branco.
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub tom_parado: f64,
    /// Como a imagem cai na peça: pelo `uv` ou reta, olhando por um eixo.
    #[serde(default)]
    pub por: PorOnde,
    /// Só esta parte, com queda suave. Sem ela, a área do pedido ou a peça inteira.
    pub regiao: Option<Parte>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PorOnde {
    #[default]
    Uv,
    X,
    Y,
    Z,
}

/// Os tons de uma imagem, de 0 a 1.
struct Tons {
    l: Vec<f64>,
    largura: usize,
    altura: usize,
}

impl Tons {
    fn abrir(cena: &Cena, nome: &str) -> Result<Self, String> {
        let dados = match cena.imagens.iter().find(|i| i.nome == nome) {
            Some(i) => i.dados.clone(),
            None => std::fs::read(Path::new(nome)).map_err(|e| {
                let l: Vec<&str> = cena.imagens.iter().map(|i| i.nome.as_str()).collect();
                format!("{nome}: {e}. Imagens do modelo: {}", l.join(", "))
            })?,
        };
        let i = image::load_from_memory(&dados)
            .map_err(|e| format!("{nome}: {e}"))?
            .to_rgb8();
        let tom = |p: &image::Rgb<u8>| p.0.iter().map(|&c| f64::from(c)).sum::<f64>() / 765.0;
        Ok(Self {
            l: i.pixels().map(tom).collect(),
            largura: i.width() as usize,
            altura: i.height() as usize,
        })
    }

    /// O tom em (u, v), misturando os quatro pixels em volta. A imagem se repete.
    fn em(&self, [u, v]: [f64; 2]) -> f64 {
        let (x, y) = (
            u * self.largura as f64 - 0.5,
            (1.0 - v) * self.altura as f64 - 0.5,
        );
        let volta = |i: f64, n: usize| i.rem_euclid(n as f64) as usize % n;
        let tom = |dx: f64, dy: f64| {
            let (i, j) = (
                volta(x.floor() + dx, self.largura),
                volta(y.floor() + dy, self.altura),
            );
            self.l[j * self.largura + i]
        };
        let (tx, ty) = (x - x.floor(), y - y.floor());
        let linha = |dy: f64| tom(0.0, dy) * (1.0 - tx) + tom(1.0, dy) * tx;
        linha(0.0) * (1.0 - ty) + linha(1.0) * ty
    }
}

operacao! {
    DeslocarPorImagem: "deslocar_por_imagem",
    "faz relevo a partir de uma imagem: o claro sobe, o escuro fica",
    ["relevo", "imagem", "textura em relevo", "estampa", "gravar desenho"],
    altera [Dado::Forma], exige [], ate 50.0;

    fn zona(&self) -> Option<Zona> {
        self.regiao.as_ref().and_then(Parte::zona)
    }

    fn folga(&self) -> f64 {
        self.mm.abs() + 0.01
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let tons = Tons::abrir(cena, &self.imagem)?;
        let quem = Parte::quem(self.regiao.as_ref(), cena, alvo, onde)?;
        let (a, b) = quem.caixa(cena, alvo);
        for (k, &i) in alvo.iter().enumerate() {
            let mut o = Obra::abrir(cena, i);
            let n = o.normais(&|_| true);
            // Na costura do UV o vértice tem mais de um tom: vale o meio deles.
            let mut tom = vec![(0.0, 0.0); o.p.len()];
            if self.por == PorOnde::Uv {
                if o.uv.is_empty() {
                    return Err(format!(
                        "{} não tem UV: use por: x, y ou z",
                        cena.objetos[i].nome
                    ));
                }
                for (t, uv) in o.t.iter().zip(&o.uv) {
                    for (&v, uv) in t.iter().zip(uv) {
                        let s = &mut tom[v as usize];
                        *s = (s.0 + tons.em(uv.map(f64::from)), s.1 + 1.0);
                    }
                }
            } else {
                let (x, y) = match self.por {
                    PorOnde::X => (1, 2),
                    PorOnde::Y => (0, 2),
                    _ => (0, 1),
                };
                for (s, p) in tom.iter_mut().zip(&o.p) {
                    let na = |e: usize| (p[e] - a[e]) / (b[e] - a[e]).max(1e-9);
                    *s = (tons.em([na(x), na(y)]), 1.0);
                }
            }
            for (v, p) in o.p.iter_mut().enumerate() {
                if tom[v].1 > 0.0 {
                    let mm = (tom[v].0 / tom[v].1 - self.tom_parado) * self.mm;
                    *p += n[v] * mm * quem.de(k, v, *p);
                }
            }
            o.fechar(cena, i);
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Projetar {
    /// A peça em que esta vai encostar.
    pub em: String,
    /// Sem dizer, cada ponto vai ao lugar mais perto. Com ela, anda só nesta direção.
    pub direcao: Option<Direcao>,
    /// Quantos mm antes da superfície cada ponto para.
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 50.0))]
    pub folga_mm: f64,
    /// Ponto mais longe do que isto não se mexe.
    #[serde(default = "dez")]
    #[schemars(range(min = 0.001, max = 500.0))]
    pub max_mm: f64,
    /// Só esta parte, com queda suave. Sem ela, a área do pedido ou a peça inteira.
    pub regiao: Option<Parte>,
}

fn dez() -> f64 {
    10.0
}

operacao! {
    Projetar: "projetar",
    "encosta a peça na superfície de outra",
    ["projetar", "encostar", "colar na superfície", "vestir", "embrulhar"],
    altera [Dado::Forma], exige [], ate 500.0;

    fn zona(&self) -> Option<Zona> {
        self.regiao.as_ref().and_then(Parte::zona)
    }

    fn folga(&self) -> f64 {
        self.max_mm
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let em = cena.peca(&self.em)?;
        if alvo.contains(&em) {
            return Err("a peça não pode ser projetada nela mesma: diga em objeto qual encosta".into());
        }
        let quem = Parte::quem(self.regiao.as_ref(), cena, alvo, onde)?;
        let d = match &self.direcao {
            Some(d) => {
                let base = Orientacao::Global.base(&quem, cena, alvo)?;
                Some(d.achar(base, &quem, cena, alvo)?)
            }
            None => None,
        };
        let m = cena.malha_no_lugar(em);
        let a = Arvore::nova(&m);
        let batidas = std::sync::atomic::AtomicUsize::new(0);
        mover(cena, alvo, &quem, |p, peso| {
            let q = match d {
                Some(d) => a.raio(p, d, self.max_mm).map(|b| p + d * (b.distancia - self.folga_mm)),
                None => a.mais_perto(p, self.max_mm).map(|b| {
                    let volta = (p - b.ponto).try_normalize().unwrap_or(a.normal(b.face));
                    b.ponto + volta * self.folga_mm
                }),
            };
            let Some(q) = q else { return p };
            batidas.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            p.lerp(q, peso)
        });
        if batidas.into_inner() == 0 {
            return Err(format!("{} está a mais de {} mm em todos os pontos", self.em, self.max_mm));
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Gaiola {
    /// Quantos pontos a gaiola tem em X, Y e Z.
    #[serde(default = "dois")]
    #[schemars(inner(range(min = 2, max = 16)))]
    pub pontos: [u32; 3],
    /// Os pontos que saem do lugar.
    #[schemars(length(min = 1, max = 4096))]
    pub mover: Vec<PontoDaGaiola>,
    /// Só esta parte, com queda suave. Sem ela, a área do pedido ou a peça inteira.
    pub regiao: Option<Parte>,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PontoDaGaiola {
    /// Qual, contando de 0 em cada eixo.
    pub qual: [u32; 3],
    /// Quantos mm ele anda.
    #[schemars(inner(range(min = -500.0, max = 500.0)))]
    pub mm: [f64; 3],
}

fn dois() -> [u32; 3] {
    [2; 3]
}

operacao! {
    Gaiola: "gaiola",
    "deforma a peça puxando os pontos de uma caixa em volta dela",
    ["gaiola", "deformar", "entortar", "ajustar forma"],
    altera [Dado::Forma], exige [], ate 500.0;

    fn zona(&self) -> Option<Zona> {
        self.regiao.as_ref().and_then(Parte::zona)
    }

    fn folga(&self) -> f64 {
        500.0
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let quem = Parte::quem(self.regiao.as_ref(), cena, alvo, onde)?;
        let (a, b) = quem.caixa(cena, alvo);
        let n = self.pontos;
        let mut anda = BTreeMap::new();
        for m in &self.mover {
            if (0..3).any(|e| m.qual[e] >= n[e]) {
                return Err(format!(
                    "a gaiola tem {}×{}×{} pontos, e {:?} está fora dela",
                    n[0], n[1], n[2], m.qual
                ));
            }
            anda.insert(m.qual, DVec3::from(m.mm));
        }
        mover(cena, alvo, &quem, |p, peso| {
            // A casa da gaiola em que o ponto está e quanto ele andou dentro dela.
            let casa = [0, 1, 2].map(|e| {
                let t = (p[e] - a[e]) / (b[e] - a[e]).max(1e-12) * f64::from(n[e] - 1);
                let i = t.floor().clamp(0.0, f64::from(n[e] - 2));
                (i as u32, t - i)
            });
            let mut d = DVec3::ZERO;
            for c in 0..8_u32 {
                let lado = [c & 1, c >> 1 & 1, c >> 2];
                let qual = [0, 1, 2].map(|e| casa[e].0 + lado[e]);
                let w: f64 = (0..3)
                    .map(|e| if lado[e] == 1 { casa[e].1 } else { 1.0 - casa[e].1 })
                    .product();
                d += anda.get(&qual).copied().unwrap_or(DVec3::ZERO) * w;
            }
            p + d * peso
        });
        Ok(())
    }
}

/// O trecho da peça ao longo do eixo, para distribuir a deformação: onde começa, quanto
/// mede e por onde passa o meio.
fn trecho(
    quem: &Quem,
    centro: Option<&Ponto>,
    eixo: Eixo,
    cena: &Cena,
    alvo: &[usize],
) -> Result<(f64, f64, DVec3), String> {
    let (a, b) = quem.caixa(cena, alvo);
    let u = eixo.vetor();
    let (de, mede) = (a.dot(u), (b - a).dot(u));
    if mede <= 1e-6 {
        return Err("a peça não tem comprimento nesse eixo".into());
    }
    let c = match centro {
        Some(p) => p.achar(quem, cena, alvo)?,
        None => (a + b) / 2.0,
    };
    Ok((de, mede, c))
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Torcer {
    /// Quanto a ponta de cima gira em relação à de baixo.
    #[schemars(range(min = -3600.0, max = 3600.0))]
    pub graus: f64,
    /// O eixo que fica reto.
    #[serde(default = "em_z")]
    pub eixo: Eixo,
    /// Por onde passa o eixo. Sem dizer, o meio da peça.
    pub centro: Option<Ponto>,
    /// Só esta parte, com queda suave. Sem ela, a área do pedido ou a peça inteira.
    pub regiao: Option<Parte>,
}

operacao! {
    Torcer: "torcer",
    "torce a peça ao longo de um eixo",
    ["torcer", "torção", "espiral", "parafuso"],
    altera [Dado::Forma], exige [], ate 1000.0;

    fn zona(&self) -> Option<Zona> {
        self.regiao.as_ref().and_then(Parte::zona)
    }

    fn folga(&self) -> f64 {
        1000.0
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let quem = Parte::quem(self.regiao.as_ref(), cena, alvo, onde)?;
        let (de, mede, c) = trecho(&quem, self.centro.as_ref(), self.eixo, cena, alvo)?;
        let u = self.eixo.vetor();
        mover(cena, alvo, &quem, |p, peso| {
            let t = (p.dot(u) - de) / mede;
            c + DQuat::from_axis_angle(u, self.graus.to_radians() * t * peso) * (p - c)
        });
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Afunilar {
    /// Vezes o tamanho na ponta de cima. A de baixo não muda; 0,5 fecha até a metade.
    #[schemars(range(min = 0.01, max = 100.0))]
    pub fator: f64,
    /// O eixo que não muda de comprimento.
    #[serde(default = "em_z")]
    pub eixo: Eixo,
    /// Por onde passa o eixo. Sem dizer, o meio da peça.
    pub centro: Option<Ponto>,
    /// Só esta parte, com queda suave. Sem ela, a área do pedido ou a peça inteira.
    pub regiao: Option<Parte>,
}

operacao! {
    Afunilar: "afunilar",
    "afina ou alarga a peça aos poucos ao longo de um eixo",
    ["afunilar", "afinar ponta", "alargar", "cônico"],
    altera [Dado::Forma], exige [], ate 1000.0;

    fn zona(&self) -> Option<Zona> {
        self.regiao.as_ref().and_then(Parte::zona)
    }

    fn folga(&self) -> f64 {
        1000.0
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let quem = Parte::quem(self.regiao.as_ref(), cena, alvo, onde)?;
        let (de, mede, c) = trecho(&quem, self.centro.as_ref(), self.eixo, cena, alvo)?;
        let u = self.eixo.vetor();
        mover(cena, alvo, &quem, |p, peso| {
            let t = (p.dot(u) - de) / mede;
            p + (p - c).reject_from_normalized(u) * (self.fator - 1.0) * t * peso
        });
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Dobrar {
    /// Quanto a ponta de cima vira em relação à de baixo.
    #[schemars(range(min = -360.0, max = 360.0))]
    pub graus: f64,
    /// O eixo do comprimento, que vira arco.
    #[serde(default = "em_z")]
    pub eixo: Eixo,
    /// Para que lado a peça se curva.
    pub para: Direcao,
    /// Só esta parte, com queda suave. Sem ela, a área do pedido ou a peça inteira.
    pub regiao: Option<Parte>,
}

operacao! {
    Dobrar: "dobrar",
    "curva a peça num arco, com a base parada",
    ["dobrar", "curvar", "arquear", "envergar"],
    altera [Dado::Forma], exige [], ate 1000.0;

    fn zona(&self) -> Option<Zona> {
        self.regiao.as_ref().and_then(Parte::zona)
    }

    fn folga(&self) -> f64 {
        1000.0
    }

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        let quem = Parte::quem(self.regiao.as_ref(), cena, alvo, onde)?;
        let (de, mede, c) = trecho(&quem, None, self.eixo, cena, alvo)?;
        let u = self.eixo.vetor();
        let base = Orientacao::Global.base(&quem, cena, alvo)?;
        let lado = self.para.achar(base, &quem, cena, alvo)?;
        let lado = lado
            .reject_from_normalized(u)
            .try_normalize()
            .ok_or("para precisa ser de lado, e não ao longo do eixo")?;
        if self.graus == 0.0 {
            return Err("graus precisa ser diferente de zero".into());
        }
        let raio = mede / self.graus.to_radians();
        let (a, b) = quem.caixa(cena, alvo);
        let grossa = (0..8)
            .map(|k| DVec3::new([a.x, b.x][k & 1], [a.y, b.y][k >> 1 & 1], [a.z, b.z][k >> 2]))
            .map(|p| (p - c).dot(lado) * raio.signum())
            .fold(0.0, f64::max);
        if grossa >= raio.abs() {
            return Err(format!(
                "a peça é grossa demais para {} graus: o lado de dentro da curva se cruzaria",
                self.graus
            ));
        }
        mover(cena, alvo, &quem, |p, peso| {
            let (s, h) = (p.dot(u) - de, (p - c).dot(lado));
            let (sen, cos) = (s / raio).sin_cos();
            // O centro do arco fica a um raio do meio da peça, para o lado da curva.
            let q = p + lado * (raio - (raio - h) * cos - h) + u * ((raio - h) * sen - s);
            p.lerp(q, peso)
        });
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SeguirCurva {
    /// Os pontos da curva, na ordem.
    #[schemars(length(min = 2, max = 10000))]
    pub curva: Vec<[f64; 3]>,
    /// O eixo da peça que vai deitar na curva.
    #[serde(default = "em_z")]
    pub eixo: Eixo,
    /// Esticar a peça para ocupar a curva inteira.
    #[serde(default)]
    pub esticar: bool,
}

operacao! {
    SeguirCurva: "seguir_curva",
    "deita a peça ao longo de uma curva",
    ["seguir curva", "ao longo da linha", "corrente", "cabo", "rabo"],
    altera [Dado::Forma], exige [], ate 1000.0;

    fn aplicar_em(&self, cena: &mut Cena, alvo: &[usize], onde: &Onde) -> Result<(), String> {
        inteiras(cena, alvo, onde)?;
        let quem = Quem::todos();
        let (de, mede, c) = trecho(&quem, None, self.eixo, cena, alvo)?;
        let mut l: Vec<DVec3> = Vec::new();
        for p in self.curva.iter().copied().map(DVec3::from) {
            if l.last().is_none_or(|q| q.distance(p) > 1e-6) {
                l.push(p);
            }
        }
        if l.len() < 2 {
            return Err("a curva precisa de dois pontos diferentes".into());
        }
        let u = self.eixo.vetor();
        let trechos: Vec<(DVec3, f64)> = l
            .windows(2)
            .map(|w| ((w[1] - w[0]).normalize(), w[0].distance(w[1])))
            .collect();
        // Os eixos da peça acompanham a curva sem torcer.
        let mut bases = Vec::new();
        let mut inicio = vec![0.0];
        for (k, (d, mm)) in trechos.iter().enumerate() {
            let antes: DVec3 = if k == 0 { u } else { trechos[k - 1].0 };
            if antes.dot(*d) < -0.999 {
                return Err("a curva volta sobre si mesma".into());
            }
            let giro = DMat3::from_quat(DQuat::from_rotation_arc(antes, *d));
            bases.push(giro * bases.last().copied().unwrap_or(DMat3::IDENTITY));
            inicio.push(inicio[k] + mm);
        }
        let total = inicio[trechos.len()];
        let escala = if self.esticar { total / mede } else { 1.0 };
        if mede * escala > total + 1e-6 {
            return Err(format!(
                "a peça tem {mede:.2} mm e a curva {total:.2}: aumente a curva ou use esticar"
            ));
        }
        mover(cena, alvo, &quem, |p, _| {
            let s = (p.dot(u) - de) * escala;
            let k = inicio.partition_point(|&i| i <= s).clamp(1, trechos.len()) - 1;
            let lado = (p - c).reject_from_normalized(u);
            // Perto de uma quina, o corte gira aos poucos de um trecho para o outro.
            let (mm, d) = (trechos[k].1, s - inicio[k]);
            let t = d / mm;
            let vira = |a: usize, b: usize, t: f64| {
                let (x, y) = (DQuat::from_mat3(&bases[a]), DQuat::from_mat3(&bases[b]));
                x.slerp(y, t)
            };
            let giro = if t < 0.5 && k > 0 {
                vira(k - 1, k, 0.5 + t)
            } else if t > 0.5 && k + 1 < trechos.len() {
                vira(k, k + 1, t - 0.5)
            } else {
                DQuat::from_mat3(&bases[k])
            };
            l[k] + trechos[k].0 * d + giro * lado
        });
        Ok(())
    }
}
