//! Cada forma da fórmula vira um sólido fechado de triângulos, com conta em `f64`. O que se
//! põe nunca passa da medida, e o que se tira nunca fica menor do que ela.

use super::{
    Contorno, Curva, Forma, Num, Valores,
    contas::MAIOR,
    contorno::{Laco, conferir, dobro_da_area, lados, recuar},
    letras::{self, Tamanho},
    modelo, rosca,
};
use crate::prontas;
use glam::{DVec2, DVec3};
use manifold3d::{Manifold, MeshGL64, triangulate_polygons};
use std::{
    collections::HashMap,
    f64::consts::{FRAC_PI_2, TAU},
};

/// Até onde vai, para cada lado da posição, o furo sem altura. Em mm: mais do que cabe entre a
/// posição mais longe e a outra ponta da maior peça.
const ALEM: f64 = 4.0 * MAIOR;

/// Pontos e triângulos de um sólido, ainda sem conta com os outros.
#[derive(Clone, Debug, Default)]
pub(crate) struct Solido {
    pub p: Vec<DVec3>,
    pub t: Vec<[u32; 3]>,
}

/// O que vale para uma forma: as medidas, o erro e se ela põe ou tira material.
pub(crate) struct Jeito<'a> {
    pub v: &'a Valores,
    pub erro: f64,
    pub cheio: bool,
    /// O nome da parte, para o erro.
    pub onde: String,
    pub letras:
        &'a std::collections::BTreeMap<String, std::collections::BTreeMap<char, super::Letra>>,
}

impl Jeito<'_> {
    fn campo(&self, c: &str) -> String {
        format!("{}, {c}", self.onde)
    }

    fn positivo(&self, c: &str, n: &Num) -> Result<f64, String> {
        self.v.positivo(&self.campo(c), n)
    }

    pub fn talvez(&self, c: &str, n: Option<&Num>) -> Result<f64, String> {
        self.v.talvez(&self.campo(c), n)
    }

    /// O raio, dito por ele ou pelo diâmetro.
    fn raio(&self, d: Option<&Num>, r: Option<&Num>, fim: &str) -> Result<f64, String> {
        match (d, r) {
            (Some(d), None) => Ok(self.positivo(&format!("diametro{fim}"), d)? / 2.0),
            (None, Some(r)) => self.positivo(&format!("raio{fim}"), r),
            _ => Err(format!(
                "{}: diga diametro{fim} ou raio{fim}, um dos dois",
                self.onde
            )),
        }
    }
}

/// Junta os pontos que são o mesmo e tira os triângulos que sumiram com isso.
fn soldado(p: Vec<DVec3>, t: Vec<[u32; 3]>) -> Solido {
    let mut ja: HashMap<[i64; 3], u32> = HashMap::new();
    let mut fim = Solido::default();
    let novo: Vec<u32> = p
        .iter()
        .map(|p| {
            let chave = p.to_array().map(|c| (c * 1e8).round() as i64);
            *ja.entry(chave).or_insert_with(|| {
                fim.p.push(*p);
                fim.p.len() as u32 - 1
            })
        })
        .collect();
    let t = t.into_iter().map(|t| t.map(|v| novo[v as usize]));
    fim.t = t
        .filter(|t| t[0] != t[1] && t[1] != t[2] && t[2] != t[0])
        .collect();
    fim
}

/// Tampa plana dos laços, em `z`, olhando para cima.
fn tampa(l: &[(Laco, Vec<u32>)]) -> Result<Vec<[u32; 3]>, String> {
    // Ponto repetido por um canto que fechou não entra na conta.
    let mut pontos = Vec::new();
    let mut numero = Vec::new();
    for (l, n) in l {
        let mut q: Vec<([f64; 2], u32)> = Vec::new();
        for (p, n) in l.iter().zip(n) {
            if q.last()
                .is_none_or(|u| DVec2::from(u.0).distance(*p) > 1e-8)
            {
                q.push((p.to_array(), *n));
            }
        }
        while q.len() > 1 && DVec2::from(q[0].0).distance(q[q.len() - 1].0.into()) <= 1e-8 {
            q.pop();
        }
        let so: Vec<DVec2> = q.iter().map(|x| x.0.into()).collect();
        if q.len() > 2 && dobro_da_area(&so).abs() > 1e-9 {
            pontos.push(q.iter().map(|x| x.0).collect::<Vec<_>>());
            numero.extend(q.iter().map(|x| x.1));
        }
    }
    if pontos.is_empty() {
        return Ok(vec![]);
    }
    let t = triangulate_polygons(&pontos, 1e-9).ok_or("não consegui fechar o contorno")?;
    Ok(t.into_iter()
        .map(|t| t.map(|v| numero[v as usize]))
        .collect())
}

/// O sólido entre camadas: cada uma tem os mesmos laços, com os mesmos pontos, em outra altura.
pub(crate) fn camadas(l: &[(Vec<Laco>, f64)]) -> Result<Solido, String> {
    let (mut p, mut t) = (Vec::new(), Vec::new());
    let mut numeros: Vec<Vec<Vec<u32>>> = Vec::new();
    for (lacos, z) in l {
        let mut destes = Vec::new();
        for l in lacos {
            let de = p.len() as u32;
            p.extend(l.iter().map(|q| q.extend(*z)));
            destes.push((de..p.len() as u32).collect());
        }
        numeros.push(destes);
    }
    for (a, b) in numeros.iter().zip(&numeros[1..]) {
        for (a, b) in a.iter().zip(b) {
            for i in 0..a.len() {
                let k = (i + 1) % a.len();
                t.push([a[i], a[k], b[k]]);
                t.push([a[i], b[k], b[i]]);
            }
        }
    }
    let com = |k: usize| -> Vec<(Laco, Vec<u32>)> {
        l[k].0.iter().cloned().zip(numeros[k].clone()).collect()
    };
    t.extend(tampa(&com(0))?.into_iter().map(|[a, b, c]| [a, c, b]));
    t.extend(tampa(&com(l.len() - 1))?);
    Ok(soldado(p, t))
}

/// Canto ou chanfro numa das pontas: a lista de quanto recua e a que distância da ponta, da
/// ponta para o meio. `abre` é o furo, em que a boca cresce.
fn ponta(
    j: &Jeito,
    (canto, chanfro): (Option<&Num>, Option<&Num>),
    fim: &str,
    abre: bool,
) -> Result<Vec<(f64, f64)>, String> {
    let r = j.talvez(&format!("canto_{fim}"), canto)?;
    let c = j.talvez(&format!("chanfro_{fim}"), chanfro)?;
    if r > 0.0 && c > 0.0 {
        return Err(format!(
            "{}: diga canto_{fim} ou chanfro_{fim}, um dos dois",
            j.onde
        ));
    }
    if c > 0.0 {
        return Ok(vec![(c, 0.0), (0.0, c)]);
    }
    if r == 0.0 {
        return Ok(vec![(0.0, 0.0)]);
    }
    // Um quarto de volta. O redondo de fora fica por dentro do arco; o da boca de um furo, que
    // o material rodeia, também: nos dois o material não passa da fórmula.
    let tangente = j.cheio == abre;
    let n = lados(r, FRAC_PI_2, tangente, j.erro);
    let passo = FRAC_PI_2 / f64::from(n);
    let em = |a: f64, r2: f64| (r - r2 * a.sin(), r - r2 * a.cos());
    let mut l = vec![];
    if tangente {
        let fora = r / (passo / 2.0).cos();
        l.push(em(0.0, r));
        l.extend((0..n).map(|k| em((f64::from(k) + 0.5) * passo, fora)));
        l.push(em(FRAC_PI_2, r));
    } else {
        l.extend((0..=n).map(|k| em(f64::from(k) * passo, r)));
    }
    // Na forma cheia o arco tem o centro para dentro; na boca do furo, para fora.
    Ok(l.into_iter()
        .map(|(x, z)| (x.clamp(0.0, r), z.clamp(0.0, r)))
        .collect())
}

/// Estica os laços até `altura`, com a parede inclinada e as duas pontas feitas.
fn esticar(
    j: &Jeito,
    lacos: &[Laco],
    altura: f64,
    inclina: f64,
    [topo, base]: [Vec<(f64, f64)>; 2],
    abre: bool,
) -> Result<Solido, String> {
    let ultima = |l: &[(f64, f64)]| l[l.len() - 1].1;
    if ultima(&topo) + ultima(&base) > altura + 1e-9 {
        return Err(format!(
            "{}: os cantos e chanfros somam mais do que a altura de {altura} mm",
            j.onde
        ));
    }
    let mut l: Vec<(f64, f64)> = base.iter().map(|(r, z)| (*r, *z)).collect();
    l.extend(topo.iter().rev().map(|(r, z)| (*r, altura - z)));
    l.dedup_by(|a, b| (a.1 - b.1).abs() < 1e-9 && (a.0 - b.0).abs() < 1e-9);
    let sinal = if abre { -1.0 } else { 1.0 };
    let l = l.into_iter().map(|(r, z)| -> Result<_, String> {
        let d = r * sinal + z * inclina;
        let l = lacos.iter().map(|l| match d {
            0.0 => Ok(l.clone()),
            _ => recuar(l, d, &j.onde),
        });
        let l: Vec<Laco> = l.collect::<Result<_, _>>()?;
        // Recuado demais, um furo encosta no outro.
        if d != 0.0 && l.len() > 1 {
            conferir(&l, &j.onde)?;
        }
        Ok((l, z))
    });
    camadas(&l.collect::<Result<Vec<_>, _>>()?)
}

/// Gira um laço em volta de Z. O X do laço é a distância do eixo, e o Y, a altura.
fn girar(j: &Jeito, lacos: &[Laco]) -> Result<Solido, String> {
    let (mut p, mut t) = (Vec::new(), Vec::new());
    let todos = lacos.iter().flatten();
    let maior = todos.clone().map(|q| q.x).fold(0.0, f64::max);
    if todos.map(|q| q.x).fold(0.0, f64::min) < -1e-9 {
        return Err(format!(
            "{}: o contorno que gira passa do eixo: o x dele não pode ser negativo",
            j.onde
        ));
    }
    let n = lados(maior, TAU, true, j.erro);
    let fora = 1.0 / (TAU / f64::from(n) / 2.0).cos();
    for l in lacos {
        let de = p.len() as u32;
        let m = l.len();
        for i in 0..m {
            // Para onde olham os dois lados que chegam neste ponto.
            let olha = |a: DVec2, b: DVec2| b.y - a.y;
            let lados = [olha(l[(i + m - 1) % m], l[i]), olha(l[i], l[(i + 1) % m])];
            // Parede de fora do que se põe fica por dentro do círculo; a de um furo, por fora.
            let quer = if j.cheio { -1.0 } else { 1.0 };
            let alarga =
                lados.iter().any(|d| d * quer > 1e-12) && !lados.iter().any(|d| d * quer < -1e-12);
            let r = l[i].x.max(0.0) * if alarga { fora } else { 1.0 };
            for k in 0..n {
                let (s, c) = angulo(k, n);
                p.push(DVec3::new(r * c, r * s, l[i].y));
            }
        }
        let v = |i: usize, k: u32| de + (i % m) as u32 * n + k % n;
        for i in 0..m {
            for k in 0..n {
                t.push([v(i, k), v(i, k + 1), v(i + 1, k + 1)]);
                t.push([v(i, k), v(i + 1, k + 1), v(i + 1, k)]);
            }
        }
    }
    Ok(soldado(p, t))
}

/// Seno e cosseno de uma parte da volta, exatos nos quatro quartos.
pub(crate) fn angulo(k: u32, n: u32) -> (f64, f64) {
    if (k * 4).is_multiple_of(n) {
        return [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)][(k * 4 / n % 4) as usize];
    }
    (TAU * f64::from(k) / f64::from(n)).sin_cos()
}

/// Um círculo já em lados, com o raio de quem põe ou de quem tira.
fn circulo(raio: f64, n: u32, cheio: bool) -> Laco {
    let r = if cheio {
        raio
    } else {
        raio / (TAU / f64::from(n) / 2.0).cos()
    };
    (0..n)
        .map(|k| {
            let (s, c) = angulo(k, n);
            DVec2::new(c, s) * r
        })
        .collect()
}

pub(crate) fn fechado(s: &Solido, onde: &str) -> Result<Manifold, String> {
    let p: Vec<f64> = s.p.iter().flat_map(|p| p.to_array()).collect();
    let t: Vec<u64> = s.t.iter().flat_map(|t| t.map(u64::from)).collect();
    let erro = |e: String| format!("{onde}: a forma não fecha ({e})");
    let m = MeshGL64::new(&p, 3, &t).map_err(|e| erro(e.to_string()))?;
    let m = Manifold::from_meshgl64(&m).map_err(|e| erro(e.to_string()))?;
    if m.volume() <= 0.0 {
        return Err(format!("{onde}: a forma não tem volume"));
    }
    Ok(m)
}

/// A forma em pé no lugar dela, sem giro nem posição.
pub(crate) fn fazer(f: &Forma, j: &Jeito) -> Result<Manifold, String> {
    let s = match f {
        Forma::Caixa {
            lados: [x, y, z],
            canto,
            canto_topo,
            canto_base,
            chanfro_topo,
            chanfro_base,
        } => {
            let (x, y) = (j.positivo("lado x", x)?, j.positivo("lado y", y)?);
            let c = Contorno::de(Curva {
                canto: canto.clone(),
                ..Curva::retangulo(x, y)
            });
            let l = c.lacos(j.v, &j.onde, j.cheio, j.erro)?;
            let topo = ponta(
                j,
                (canto_topo.as_ref(), chanfro_topo.as_ref()),
                "topo",
                false,
            )?;
            let base = ponta(
                j,
                (canto_base.as_ref(), chanfro_base.as_ref()),
                "base",
                false,
            )?;
            esticar(j, &l, j.positivo("lado z", z)?, 0.0, [topo, base], false)?
        }
        Forma::Cilindro {
            diametro,
            raio,
            altura,
            furo,
            canto_topo,
            canto_base,
            chanfro_topo,
            chanfro_base,
        } => {
            let r = j.raio(diametro.as_ref(), raio.as_ref(), "")?;
            let h = j.positivo("altura", altura)?;
            let topo = ponta(
                j,
                (canto_topo.as_ref(), chanfro_topo.as_ref()),
                "topo",
                false,
            )?;
            let base = ponta(
                j,
                (canto_base.as_ref(), chanfro_base.as_ref()),
                "base",
                false,
            )?;
            let fora = [circulo(r, lados(r, TAU, !j.cheio, j.erro), j.cheio)];
            let corpo = esticar(j, &fora, h, 0.0, [topo, base], false)?;
            let Some(furo) = furo else {
                return fechado(&corpo, &j.onde);
            };
            let f = j.positivo("furo", furo)? / 2.0;
            if f >= r {
                return Err(format!(
                    "medida impossível: {}: o furo de {} mm não cabe no cilindro de {} mm",
                    j.onde,
                    f * 2.0,
                    r * 2.0
                ));
            }
            // Os cantos são só os de fora: o furo sai reto, com a folga para o lado dele.
            let dentro = [circulo(f, lados(f, TAU, j.cheio, j.erro), !j.cheio)];
            let reto = || vec![(0.0, 0.0)];
            let dentro = esticar(j, &dentro, h, 0.0, [reto(), reto()], false)?;
            let corpo = fechado(&corpo, &j.onde)?;
            return Ok(corpo.difference(&fechado(&dentro, &j.onde)?));
        }
        Forma::Furo {
            diametro,
            raio,
            altura,
            canto_topo,
            canto_base,
            chanfro_topo,
            chanfro_base,
        } => {
            let r = j.raio(diametro.as_ref(), raio.as_ref(), "")?;
            let fora = [circulo(r, lados(r, TAU, !j.cheio, j.erro), j.cheio)];
            let Some(altura) = altura else {
                if [canto_topo, canto_base, chanfro_topo, chanfro_base]
                    .iter()
                    .any(|c| c.is_some())
                {
                    return Err(format!(
                        "{}: com canto ou chanfro, o furo precisa de altura: é ela que diz onde \
                         fica a boca",
                        j.onde
                    ));
                }
                let s = camadas(&[(fora.to_vec(), -ALEM), (fora.to_vec(), ALEM)])?;
                return fechado(&s, &j.onde);
            };
            let topo = ponta(
                j,
                (canto_topo.as_ref(), chanfro_topo.as_ref()),
                "topo",
                true,
            )?;
            let base = ponta(
                j,
                (canto_base.as_ref(), chanfro_base.as_ref()),
                "base",
                true,
            )?;
            esticar(
                j,
                &fora,
                j.positivo("altura", altura)?,
                0.0,
                [topo, base],
                true,
            )?
        }
        Forma::Cone {
            diametro,
            raio,
            diametro_topo,
            raio_topo,
            altura,
        } => {
            // Uma das pontas pode ser zero, e não as duas.
            let ponta = |d: &Option<Num>, r: &Option<Num>, fim: &str| match (d, r) {
                (Some(_), Some(_)) => j.raio(d.as_ref(), r.as_ref(), fim),
                (Some(d), None) => Ok(j.talvez(&format!("diametro{fim}"), Some(d))? / 2.0),
                (None, r) => j.talvez(&format!("raio{fim}"), r.as_ref()),
            };
            let a = ponta(diametro, raio, "")?;
            let b = ponta(diametro_topo, raio_topo, "_topo")?;
            if a.max(b) < 1e-6 {
                return Err(format!(
                    "{}: o cone precisa de raio embaixo ou em cima",
                    j.onde
                ));
            }
            let n = lados(a.max(b), TAU, !j.cheio, j.erro);
            let h = j.positivo("altura", altura)?;
            camadas(&[
                (vec![circulo(a, n, j.cheio)], 0.0),
                (vec![circulo(b, n, j.cheio)], h),
            ])?
        }
        Forma::Esfera { diametro, raio } => {
            let r = j.raio(diametro.as_ref(), raio.as_ref(), "")?;
            // Metade do erro na volta e metade no perfil: os dois se somam no equador.
            let meio = Jeito {
                erro: j.erro / 2.0,
                onde: j.onde.clone(),
                ..*j
            };
            let n = lados(r, TAU / 2.0, !j.cheio, meio.erro);
            let passo = TAU / 2.0 / f64::from(n);
            let fora = if j.cheio { r } else { r / (passo / 2.0).cos() };
            let l: Laco = (0..=n)
                .map(|k| {
                    let (s, c) = (f64::from(k) * passo).sin_cos();
                    DVec2::new(if k == 0 || k == n { 0.0 } else { fora * s }, r - fora * c)
                })
                .collect();
            girar(&meio, &[l])?
        }
        Forma::Anel { raio, tubo } => {
            let (r, t) = (j.positivo("raio", raio)?, j.positivo("tubo", tubo)?);
            if t >= r {
                return Err(format!(
                    "medida impossível: {}: o tubo de {t} mm não cabe num anel de raio {r}: ele \
                     se cruzaria no meio",
                    j.onde
                ));
            }
            let meio = Jeito {
                erro: j.erro / 2.0,
                onde: j.onde.clone(),
                ..*j
            };
            let n = lados(t, TAU, !j.cheio, meio.erro);
            let l = circulo(t, n, j.cheio).into_iter();
            girar(&meio, &[l.map(|q| q + DVec2::new(r, t)).collect()])?
        }
        Forma::Tubo {
            pontos,
            diametro,
            raio,
            volta,
        } => {
            let r = j.raio(diametro.as_ref(), raio.as_ref(), "")?;
            let l: Vec<DVec3> = (pontos.iter().enumerate())
                .map(|(i, p)| j.v.tres(&j.campo(&format!("ponto {}", i + 1)), p))
                .collect::<Result<_, _>>()?;
            let n = lados(r, TAU, !j.cheio, j.erro);
            let r = if j.cheio {
                r
            } else {
                r / (TAU / f64::from(n) / 2.0).cos()
            };
            let (p, t) =
                prontas::linha_em_tubo(&l, r, n, *volta).map_err(|e| format!("{}: {e}", j.onde))?;
            soldado(p, t)
        }
        Forma::Texto {
            texto,
            altura,
            altura_letra,
            espessura,
            fonte,
            preenche,
        } => {
            let tamanho = match (altura, altura_letra) {
                (Some(n), None) => Tamanho::Corpo(j.positivo("altura", n)?),
                (None, Some(n)) => Tamanho::Desenho(j.positivo("altura_letra", n)?),
                _ => return Err(format!("{}: {}", j.onde, letras::UM_DOS_DOIS)),
            };
            let cheio = if *preenche {
                modelo::preencher(texto, j.v).map_err(|e| format!("{}: {e}", j.onde))?
            } else {
                texto.clone()
            };
            let l = letras::lacos(
                &cheio,
                tamanho,
                fonte.as_deref().map(|f| (f, j.letras.get(f))),
                j.erro,
            )
            .map_err(|e| format!("{}: {e}", j.onde))?;
            let h = j.positivo("espessura", espessura)?;
            camadas(&[(l.clone(), 0.0), (l, h)])?
        }
        Forma::Esticar {
            contorno,
            altura,
            inclinacao,
            canto_topo,
            canto_base,
            chanfro_topo,
            chanfro_base,
        } => {
            let l = contorno.lacos(j.v, &j.onde, j.cheio, j.erro)?;
            let graus = inclinacao.as_ref();
            let graus = graus.map_or(Ok(0.0), |g| j.v.de(&j.campo("inclinacao"), g))?;
            if graus.abs() >= 80.0 {
                return Err(format!("{}: a inclinação vai até 80 graus", j.onde));
            }
            let topo = ponta(
                j,
                (canto_topo.as_ref(), chanfro_topo.as_ref()),
                "topo",
                false,
            )?;
            let base = ponta(
                j,
                (canto_base.as_ref(), chanfro_base.as_ref()),
                "base",
                false,
            )?;
            let h = j.positivo("altura", altura)?;
            esticar(j, &l, h, graus.to_radians().tan(), [topo, base], false)?
        }
        Forma::Girar { contorno, graus } => {
            let l = contorno.lacos(j.v, &j.onde, j.cheio, j.erro)?;
            let m = fechado(&girar(j, &l)?, &j.onde)?;
            let Some(g) = graus else { return Ok(m) };
            let g = j.positivo("graus", g)?;
            if g >= 360.0 {
                return Ok(m);
            }
            return Ok(fatia(&m, g));
        }
        Forma::Ligar { de, ate, altura } => {
            let h = j.positivo("altura", altura)?;
            let l = Contorno::par([de, ate], j.v, &j.onde, j.cheio, j.erro)?;
            let [a, b] = [0, 1].map(|k| l.iter().map(|p| p[k].clone()).collect::<Vec<_>>());
            camadas(&[(a, 0.0), (b, h)])?
        }
        Forma::Rosca { .. } => return rosca::fazer(f, j),
        Forma::NaPele { .. } => {
            return Err(format!(
                "{}: contorno na pele só entra numa peça que já existe: use juntar_formula",
                j.onde
            ));
        }
        Forma::Conjunto { .. } => return Err("o conjunto se faz passo a passo".into()),
    };
    fechado(&s, &j.onde)
}

/// Só o que está entre 0 e `graus` da volta.
fn fatia(m: &Manifold, graus: f64) -> Manifold {
    let (s, c) = graus.to_radians().sin_cos();
    // Dentro da fatia: à esquerda do começo e à direita do fim.
    let (a, b) = ([0.0, 1.0, 0.0], [s, -c, 0.0]);
    if graus <= 180.0 {
        return m.trim_by_plane(a, 0.0).trim_by_plane(b, 0.0);
    }
    let fora = m
        .trim_by_plane(a.map(|x| -x), 0.0)
        .trim_by_plane(b.map(|x| -x), 0.0);
    m.difference(&fora)
}
