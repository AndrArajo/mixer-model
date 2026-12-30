//! A figura com cada parte de uma cor e com etiqueta, e o caminho de volta: o
//! clique, a caixa ou o traço na imagem vira o mesmo pedido que se escreveria.

use crate::{
    Camera, Cena, Corte, Malha,
    area::{
        amostras::Rotulos,
        busca::Busca,
        frase::{Opcao, Parada, Pergunta},
        mapa::{Mapa, NOVA},
    },
    desenho::{Desenhista, Pedido, Pintura},
    raster::{MIOLO, NADA, Quadro, inicios, rasterizar},
    tela::{Cor, Tela},
};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet, VecDeque},
};

const PAPEL: Cor = [246, 247, 249];
const TINTA: Cor = [30, 33, 42];
/// Altura de uma etiqueta e distância entre duas, em pontos.
const LINHA: i64 = 26;

/// Cores que não se confundem com as vizinhas: cada número anda um pedaço igual da
/// roda, e o claro e o escuro se revezam.
fn cor_da_etiqueta(n: u32) -> Cor {
    let giro = f64::from(n) * 0.618_033_988_749_895 % 1.0 * 6.0;
    let claro = [0.95, 0.72, 0.86][n as usize % 3];
    let forte = [0.55, 0.62, 0.38][n as usize / 3 % 3];
    let x = 1.0 - (giro % 2.0 - 1.0).abs();
    let [r, g, b] = match giro as u32 {
        0 => [1.0, x, 0.0],
        1 => [x, 1.0, 0.0],
        2 => [0.0, 1.0, x],
        3 => [0.0, x, 1.0],
        4 => [x, 0.0, 1.0],
        _ => [1.0, 0.0, x],
    };
    [r, g, b].map(|c| (claro * (1.0 - forte * (1.0 - c)) * 255.0) as u8)
}

/// O dono de cada ponto da imagem, ou `None` no fundo e no miolo do corte.
fn donos(cena: &Cena, q: &Quadro, rotulos: &Rotulos) -> Vec<Option<u32>> {
    let inicio = inicios(cena);
    let dono = |&f: &u32| {
        if f == NADA || f == MIOLO {
            return None;
        }
        let o = inicio.partition_point(|&i| i <= f) - 1;
        Some(rotulos[o][(f - inicio[o]) as usize])
    };
    q.face.iter().map(dono).collect()
}

/// O ponto mais longe da borda de cada dono, e a que distância ele está dela.
fn meios(donos: &[Option<u32>], largura: usize) -> BTreeMap<u32, (usize, u32)> {
    let mut longe = vec![u32::MAX; donos.len()];
    let mut fila = VecDeque::new();
    let vizinhos = |i: usize| {
        let x = i % largura;
        let l = [
            (x > 0).then(|| i - 1),
            (x + 1 < largura).then_some(i + 1),
            i.checked_sub(largura),
            (i + largura < donos.len()).then_some(i + largura),
        ];
        l.into_iter()
    };
    for i in 0..donos.len() {
        if vizinhos(i).any(|v| v.is_none_or(|v| donos[v] != donos[i])) {
            longe[i] = 0;
            fila.push_back(i);
        }
    }
    let mut melhor: BTreeMap<u32, (usize, u32)> = BTreeMap::new();
    while let Some(i) = fila.pop_front() {
        if let Some(d) = donos[i] {
            let m = melhor.entry(d).or_insert((i, longe[i]));
            if longe[i] > m.1 {
                *m = (i, longe[i]);
            }
        }
        for v in vizinhos(i).flatten() {
            if longe[v] == u32::MAX {
                longe[v] = longe[i] + 1;
                fila.push_back(v);
            }
        }
    }
    melhor
}

fn linha(t: &mut Tela, [x0, y0]: [i64; 2], [x1, y1]: [i64; 2]) {
    let n = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
    for k in 0..=n {
        let (x, y) = (x0 + (x1 - x0) * k / n, y0 + (y1 - y0) * k / n);
        t.por(x, y, TINTA);
        t.por(x, y + 1, TINTA);
    }
}

/// Uma vista por câmera, com as partes coloridas. Parte com nome leva o nome; as
/// outras levam o número. `arquivo` vai na imagem, para o clique saber de quem é.
pub fn etiquetar(
    cena: &Cena,
    mapa: &Mapa,
    rotulos: &Rotulos,
    cameras: &[Camera],
    arquivo: &str,
) -> Result<Vec<Tela>, String> {
    // As partes do mesmo nome são uma coisa só na imagem.
    let grupo: BTreeMap<u32, u32> = mapa
        .partes
        .keys()
        .map(|&c| {
            let do_nome = mapa.nome_de(c).and_then(|n| mapa.nomes[n].partes.first());
            (c, do_nome.copied().unwrap_or(c))
        })
        .collect();
    let juntos: Rotulos = rotulos
        .iter()
        .map(|r| {
            r.iter()
                .map(|c| grupo.get(c).copied().unwrap_or(*c))
                .collect()
        })
        .collect();
    let cores = juntos
        .iter()
        .map(|r| r.iter().map(|&c| cor_da_etiqueta(c)).collect());
    let pedido = Pedido {
        pintura: Pintura::Faces(cores.collect()),
        grade: false,
        ..Pedido::default()
    };
    let d = Desenhista::novo(cena, &pedido)?;
    let uma = |c: &Camera| {
        let vista = d.desenhar(c, &pedido, arquivo)?;
        let q = rasterizar(cena, c, None);
        let meios = meios(&donos(cena, &q, &juntos), q.largura);
        Ok(com_etiquetas(&vista, mapa, &meios, c.titulo()))
    };
    cameras.iter().map(uma).collect()
}

fn com_etiquetas(
    vista: &Tela,
    mapa: &Mapa,
    meios: &BTreeMap<u32, (usize, u32)>,
    titulo: &str,
) -> Tela {
    /// Parte que quase não aparece na vista fica sem etiqueta.
    const APARECE: u32 = 2;
    let nome = |c: u32| {
        let n = mapa.nome_de(c).map(|n| n.rsplit(" > ").next().unwrap_or(n));
        n.map_or_else(|| c.to_string(), str::to_owned)
    };
    let mut l: Vec<(u32, i64, i64, u32, String)> = meios
        .iter()
        .filter(|m| m.1.1 >= APARECE)
        .map(|(&c, &(i, r))| {
            let (x, y) = ((i % vista.largura) as i64, (i / vista.largura) as i64);
            (c, x, y, r, nome(c))
        })
        .collect();
    let escrita = |t: &str| Tela::largura_do_texto(t, 2) + 10;
    let margem = l.iter().map(|e| escrita(&e.4)).max().unwrap_or(0) + 24;
    // Cabem tantas de cada lado; das outras ficam as maiores.
    let cabem = 2 * ((vista.altura as i64 - LINHA) / LINHA).max(1) as usize;
    l.sort_by_key(|e| std::cmp::Reverse((mapa.nome_de(e.0).is_some(), e.3)));
    l.truncate(cabem);
    let (mw, topo) = (margem as usize, LINHA);
    let mut t = Tela::nova(vista.largura + 2 * mw, vista.altura + topo as usize, PAPEL);
    t.colar(vista, mw, topo as usize);
    t.texto(8, 6, 2, titulo, TINTA);
    // Cada uma sai para o lado mais perto, até ele encher.
    l.sort_by_key(|e| (e.1, e.2));
    let meio = l.partition_point(|e| e.1 < vista.largura as i64 / 2);
    let meio = meio.clamp(l.len().saturating_sub(cabem / 2), cabem / 2);
    let direita = l.split_off(meio.min(l.len()));
    for (lado, mut l) in [(false, l), (true, direita)] {
        l.sort_by_key(|e| (e.2, e.1));
        let n = l.len() as i64;
        let mut livre = topo;
        for (k, (c, x, y, _, texto)) in l.into_iter().enumerate() {
            // Desce até a altura da parte, deixando lugar para as que faltam.
            let ultimo = t.altura as i64 - (n - k as i64) * LINHA;
            let py = (y + topo - LINHA / 2).clamp(livre, ultimo.max(livre));
            livre = py + LINHA;
            let w = escrita(&texto);
            let px = if lado {
                t.largura as i64 - margem + 14
            } else {
                margem - w - 14
            };
            let (ax, ay) = (x + margem, y + topo);
            let sai = if lado { px } else { px + w };
            linha(&mut t, [sai, py + 10], [ax, ay]);
            t.retangulo(ax - 2, ay - 2, 6, 6, TINTA);
            t.retangulo(px - 2, py - 2, w + 4, 24, TINTA);
            t.retangulo(px, py, w, 20, cor_da_etiqueta(c));
            t.texto(px + 5, py + 2, 2, &texto, TINTA);
        }
    }
    t
}

/// A área marcada na figura cinza.
pub fn destacar(
    cena: &Cena,
    area: &[Vec<bool>],
    cameras: &[Camera],
    arquivo: &str,
) -> Result<Vec<Tela>, String> {
    let cor = |a: &bool| if *a { [232, 98, 52] } else { [204, 207, 212] };
    let pedido = Pedido {
        pintura: Pintura::Faces(area.iter().map(|a| a.iter().map(cor).collect()).collect()),
        grade: false,
        ..Pedido::default()
    };
    let d = Desenhista::novo(cena, &pedido)?;
    let uma = |c: &Camera| {
        let mut t = d.desenhar(c, &pedido, arquivo)?;
        t.texto(8, 6, 2, c.titulo(), TINTA);
        Ok(t)
    };
    cameras.iter().map(uma).collect()
}

/// O que se fez na imagem, em pontos da câmera.
#[derive(Clone, Debug, PartialEq)]
pub enum Gesto {
    Clique([f64; 2]),
    /// Dois cantos, em qualquer ordem.
    Caixa([[f64; 2]; 2]),
    Traco(Vec<[f64; 2]>),
}

/// Por onde a imagem foi feita.
pub struct Olho<'a> {
    pub camera: &'a Camera,
    pub corte: Option<&'a Corte>,
    /// Peças desenhadas. Vazio: todas.
    pub pecas: &'a [String],
}

impl Gesto {
    /// Os pontos da imagem que o gesto pega.
    fn pontos(&self, largura: usize, altura: usize) -> BTreeSet<usize> {
        /// Um traço de dedo não é uma linha fina.
        const GROSSO: i64 = 2;
        let mut l = BTreeSet::new();
        let mut por = |x: i64, y: i64| {
            if (0..largura as i64).contains(&x) && (0..altura as i64).contains(&y) {
                l.insert(y as usize * largura + x as usize);
            }
        };
        match self {
            Self::Clique([x, y]) => por(x.floor() as i64, y.floor() as i64),
            Self::Caixa([[x0, y0], [x1, y1]]) => {
                // Só dentro da imagem: uma caixa enorme não pode custar mais.
                let lado = |a: f64, b: f64, n: usize| {
                    let (a, b) = (a.min(b).max(0.0), a.max(b).min(n as f64 - 1.0));
                    a as i64..=b as i64
                };
                for y in lado(*y0, *y1, altura) {
                    lado(*x0, *x1, largura).for_each(|x| por(x, y));
                }
            }
            Self::Traco(p) => {
                for par in p.windows(2) {
                    let [a, b] = [par[0], par[1]];
                    let n = (a[0] - b[0]).hypot(a[1] - b[1]).ceil().clamp(1.0, 20_000.0);
                    for k in 0..=n as i64 {
                        let t = k as f64 / n;
                        let [x, y] = [0, 1].map(|i| (a[i] + (b[i] - a[i]) * t).floor() as i64);
                        for dx in -GROSSO..=GROSSO {
                            (-GROSSO..=GROSSO).for_each(|dy| por(x + dx, y + dy));
                        }
                    }
                }
            }
        }
        l
    }

    /// O pedido que dá na mesma área: "óculos", ou "parte 12 + parte 14".
    pub fn pedido(&self, b: &Busca, olho: &Olho) -> Result<String, Parada> {
        /// Do que está na caixa, só conta o que ela pega quase inteiro.
        const INTEIRO: f64 = 0.6;
        /// Parte do traço que uma área precisa ter para não ser esbarrão.
        const TRACO: f64 = 0.2;
        let (mapa, achadas) = b.com_mapa()?;
        let cena = so_estas(b.cena(), olho.pecas);
        let q = rasterizar(&cena, olho.camera, olho.corte);
        let donos = donos(&cena, &q, &achadas.rotulos);
        let pegos = self.pontos(q.largura, q.altura);
        let mut l: BTreeMap<String, [f64; 2]> = BTreeMap::new();
        for (i, d) in donos.iter().enumerate() {
            if let Some(c) = d {
                let n = l.entry(mapa.chamar(*c)).or_default();
                n[1] += 1.0;
                n[0] += f64::from(u8::from(pegos.contains(&i)));
            }
        }
        l.retain(|_, n| n[0] > 0.0);
        let total: f64 = l.values().map(|n| n[0]).sum();
        let mut l: Vec<(String, [f64; 2])> = l.into_iter().collect();
        l.sort_by(|a, b| b.1[0].total_cmp(&a.1[0]).then(a.0.cmp(&b.0)));
        let juntar = |l: Vec<&(String, [f64; 2])>| {
            let l: Vec<&str> = l.into_iter().map(|x| x.0.as_str()).collect();
            l.join(" + ")
        };
        // A superfície nova não tem nome que se possa pedir.
        let nova = mapa.chamar(NOVA);
        if l.first().is_some_and(|x| x.0 == nova) {
            mapa.existe(NOVA)?;
        }
        l.retain(|x| x.0 != nova);
        match (self, &l[..]) {
            (_, []) => Err("isso caiu no fundo da imagem, fora da figura".into()),
            (_, [so]) => Ok(so.0.clone()),
            (Self::Clique(_), [um, ..]) => Ok(um.0.clone()),
            (Self::Traco(_), _) => Ok(juntar(
                l.iter().filter(|x| x.1[0] >= total * TRACO).collect(),
            )),
            (Self::Caixa(_), [maior, ..]) => {
                let dentro =
                    |x: &&(String, [f64; 2])| x.1[0] >= x.1[1] * INTEIRO && x.1[0] >= total * 0.03;
                let inteiras: Vec<_> = l.iter().filter(dentro).collect();
                if !inteiras.is_empty() {
                    return Ok(juntar(inteiras));
                }
                if maior.1[0] >= total * 0.7 {
                    return Ok(maior.0.clone());
                }
                let opcoes = l.iter().filter(|x| x.1[0] >= total * 0.1).map(|x| Opcao {
                    pedido: x.0.clone(),
                    nota: format!("{:.0}% da caixa", 100.0 * x.1[0] / total),
                });
                Err(Parada::Pergunta(Pergunta {
                    texto: "a caixa pega um pedaço de cada uma destas, e nenhuma inteira:".into(),
                    opcoes: opcoes.collect(),
                }))
            }
        }
    }
}

/// A cena com as outras peças vazias, para a contagem de faces não mudar de peça.
fn so_estas<'a>(cena: &'a Cena, pecas: &[String]) -> Cow<'a, Cena> {
    if pecas.is_empty() {
        return Cow::Borrowed(cena);
    }
    let mut c = cena.clone();
    for o in c.objetos.iter_mut().filter(|o| !pecas.contains(&o.nome)) {
        o.malha = Malha::default();
    }
    Cow::Owned(c)
}
