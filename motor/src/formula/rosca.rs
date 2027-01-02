//! A rosca: uma barra com o perfil básico de 60 graus. Tirada de uma peça, com a folga para
//! fora, faz a rosca de dentro.

use super::{
    Forma, Mao, Num,
    formas::{Jeito, Solido, angulo, camadas, fechado},
};
use crate::camadas::parecido;
use glam::{DVec2, DVec3};
use manifold3d::Manifold;
use serde::Deserialize;
use std::{collections::BTreeMap, f64::consts::TAU, sync::OnceLock};

/// Altura do filete em passos: cinco oitavos do triângulo de 60 graus.
pub const FILETE: f64 = 0.541_265_877_365_274;

/// Uma rosca da tabela. Os valores estão em `motor/padroes/roscas.json`, cada um com a norma
/// de onde veio.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Norma {
    pub diametro: f64,
    pub passo: f64,
    pub norma: String,
}

/// As roscas comuns, pelo nome de sempre.
pub fn tabela() -> &'static BTreeMap<String, Norma> {
    static T: OnceLock<BTreeMap<String, Norma>> = OnceLock::new();
    T.get_or_init(|| {
        // Este arquivo vai dentro do programa, e um teste o abre.
        serde_json::from_str(include_str!("../../padroes/roscas.json")).unwrap_or_default()
    })
}

/// `m10X1` e `M10 x 1` são `M10x1`; `M10x1.5` é a M10 comum.
pub fn achar(nome: &str) -> Result<(&'static str, &'static Norma), String> {
    let chave = |t: &str| -> String {
        let t = t.to_lowercase().replace([' ', '×'], "").replace(',', ".");
        t.replace("unc", "").replace("uns", "")
    };
    let t = tabela();
    let quer = chave(nome);
    let igual = |(n, r): &(&String, &Norma)| {
        chave(n) == quer || chave(&format!("M{}x{}", r.diametro, r.passo)) == quer
    };
    let a = t.iter().find(igual);
    a.map(|(n, r)| (n.as_str(), r)).ok_or_else(|| {
        format!(
            "não conheço a rosca {nome}. {}. Fora da tabela, diga diametro e passo",
            parecido(nome, t.keys().map(String::as_str))
        )
    })
}

/// O corpo de uma barra roscada mais comprida do que precisa: quem chama corta as pontas.
/// `maior` e `menor` são os raios da crista e do fundo.
fn barra([maior, menor]: [f64; 2], passo: f64, comprimento: f64, n: u32) -> Solido {
    // Um passo do perfil: começo e fim do filete, na crista e no fundo.
    let perfil = [
        (0.125, menor),
        (0.4375, maior),
        (0.5625, maior),
        (0.875, menor),
    ];
    const ANTES: i64 = 3;
    let voltas = ANTES + (comprimento / passo).ceil() as i64 + 3;
    let m = voltas as u32 * n;
    let mut p = Vec::new();
    // Coluna a coluna; o começo do filete segue mais uma volta, porque ele fecha o de baixo.
    for c in 0..=m + n {
        let (s, co) = angulo(c % n, n);
        let z = f64::from(c) / f64::from(n) - ANTES as f64;
        let quantos = if c <= m { 4 } else { 1 };
        for (u, r) in &perfil[..quantos] {
            p.push(DVec3::new(r * co, r * s, passo * (z + u)));
        }
    }
    let v = |c: u32, k: u32| -> u32 {
        let (c, k) = if k == 4 { (c + n, 0) } else { (c, k) };
        if c <= m {
            c * 4 + k
        } else {
            (m + 1) * 4 + (c - m - 1)
        }
    };
    let mut t = Vec::new();
    for c in 0..m {
        for k in 0..4 {
            let (a, b, d, e) = (v(c, k), v(c + 1, k), v(c + 1, k + 1), v(c, k + 1));
            t.push([a, b, d]);
            t.push([a, d, e]);
        }
    }
    let meio = [p.len() as u32, p.len() as u32 + 1];
    p.push(DVec3::Z * -passo * ANTES as f64);
    p.push(DVec3::Z * passo * (voltas - ANTES + 2) as f64);
    for c in 0..n {
        t.push([v(c + 1, 0), v(c, 0), meio[0]]);
        t.push([v(m + c, 0), v(m + c + 1, 0), meio[1]]);
    }
    for k in 0..4 {
        t.push([v(0, k), v(0, k + 1), meio[0]]);
        t.push([v(m, k + 1), v(m, k), meio[1]]);
    }
    Solido { p, t }
}

/// Um tronco de cone que passa por (`raio`, `z`) e abre 45 graus para `lado`.
fn cone(raio: f64, z: f64, sobe: f64, altura: f64, n: u32) -> Result<Solido, String> {
    let laco = |r: f64| -> Vec<DVec2> {
        let l = (0..n).map(|k| {
            let (s, c) = angulo(k, n);
            DVec2::new(c, s) * r.max(0.0)
        });
        l.collect()
    };
    let (a, b) = (raio, raio + sobe * altura);
    camadas(&[(vec![laco(a)], z), (vec![laco(b)], z + altura)])
}

pub(crate) fn fazer(f: &Forma, j: &Jeito) -> Result<Manifold, String> {
    let Forma::Rosca {
        norma,
        diametro,
        passo,
        comprimento,
        mao,
        folga,
        entrada_topo,
        entrada_base,
    } = f
    else {
        return Err("não é uma rosca".into());
    };
    let medida = |c: &str, n: &Num| j.v.positivo(&format!("{}, {c}", j.onde), n);
    let (d, p) = match (norma, diametro, passo) {
        (Some(n), None, None) => {
            let (_, r) = achar(n).map_err(|e| format!("{}: {e}", j.onde))?;
            (r.diametro, r.passo)
        }
        (None, Some(d), Some(p)) => (medida("diametro", d)?, medida("passo", p)?),
        _ => {
            return Err(format!(
                "{}: diga a norma da rosca, como M10x1, ou diametro e passo",
                j.onde
            ));
        }
    };
    let l = medida("comprimento", comprimento)?;
    let folga = j.talvez("folga", folga.as_ref())?;
    let maior = d / 2.0 + if j.cheio { -folga } else { folga };
    let menor = maior - FILETE * p;
    if menor <= 0.0 {
        return Err(format!(
            "medida impossível: {}: o passo de {p} mm é grande demais para {d} mm",
            j.onde
        ));
    }
    let n = super::contorno::lados(maior, TAU, !j.cheio, j.erro);
    let k = if j.cheio {
        1.0
    } else {
        1.0 / (TAU / f64::from(n) / 2.0).cos()
    };
    let mut s = if j.v.sem_fio {
        // O que sobra de parede: do fundo do fio no furo, e no núcleo da barra.
        let r = if j.cheio { menor } else { maior };
        let laco = (0..n).map(|k| angulo(k, n));
        let laco: Vec<DVec2> = laco.map(|(s, c)| DVec2::new(c, s) * r * k).collect();
        camadas(&[(vec![laco.clone()], -1.0), (vec![laco], l + 1.0)])?
    } else {
        barra([maior * k, menor * k], p, l, n)
    };
    if *mao == Mao::Esquerda {
        s.p.iter_mut().for_each(|p| p.y = -p.y);
        s.t.iter_mut().for_each(|t| t.swap(1, 2));
    }
    let m = fechado(&s, &j.onde)?;
    let mut m = m.trim_by_plane([0.0, 0.0, 1.0], 0.0);
    m = m.trim_by_plane([0.0, 0.0, -1.0], -l);
    let pontas = [
        ("entrada_base", entrada_base, 0.0, -1.0),
        ("entrada_topo", entrada_topo, l, 1.0),
    ];
    for (nome, c, z, lado) in pontas {
        let c = j.talvez(nome, c.as_ref())?;
        if c == 0.0 {
            continue;
        }
        if c >= menor || c > l {
            return Err(format!("{}: {nome} de {c} mm não cabe na rosca", j.onde));
        }
        // Na barra, a crista afina até a ponta. No furo, a boca abre.
        let (raio, sobe) = if j.cheio {
            (maior - c, -lado)
        } else {
            (menor + c, lado)
        };
        let raio = raio * k;
        m = if j.cheio {
            // O que sobra fora do cone da ponta sai.
            let comprido = l + 2.0;
            let (de, r) = if lado > 0.0 {
                (z - comprido, raio + comprido)
            } else {
                (z, raio)
            };
            let c = cone(r, de, sobe, comprido, n)?;
            m.intersection(&fechado(&c, &j.onde)?)
        } else {
            let (de, r) = if lado > 0.0 {
                (z - c, raio - c)
            } else {
                (z, raio)
            };
            m.union(&fechado(&cone(r, de, sobe, c, n)?, &j.onde)?)
        };
    }
    Ok(m)
}
