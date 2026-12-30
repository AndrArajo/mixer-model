//! O que se mede de um pedaço da figura, seja uma parte, uma peça ou uma área: é o que as
//! condições, as perguntas e as contas de uma linha usam.

use crate::{
    Cena,
    amostras::Achadas,
    guia::Guia,
    lado::Lado,
    linha::{Campo, De, Medida, Nomes, Qual},
    mapa::{Mapa, NOVA},
    superficie::percentil,
    terreno::{Area, Terreno},
    zona::Zona,
};
use glam::{DMat3, DVec3};
use std::{cell::RefCell, collections::BTreeMap};

/// As faces, por peça.
pub(super) type PorPeca = BTreeMap<usize, Vec<u32>>;
/// As áreas já procuradas, pelo nome.
pub(super) type Areas = BTreeMap<String, Area>;

/// Uma parte da figura e o pedaço dela que está na área pedida.
pub(super) struct Uma<'a, 'c> {
    pub t: &'a Terreno<'c>,
    pub guia: &'a Guia,
    pub nome: String,
    /// O número no mapa, quando é uma parte dele.
    pub codigo: Option<u32>,
    pub faces: PorPeca,
    /// As áreas que a condição já procurou.
    pub areas: &'a RefCell<Areas>,
    /// O que já se mediu: a mesma coluna aparece na condição, na resposta e na ordem.
    pub medidas: RefCell<BTreeMap<&'static str, f64>>,
}

/// A caixa e o centro de um pedaço.
pub(super) struct Caixa {
    pub min: DVec3,
    pub max: DVec3,
    pub centro: DVec3,
}

impl Uma<'_, '_> {
    fn area(&self) -> Area {
        let mut a = self.t.nada();
        for (&i, l) in &self.faces {
            l.iter().for_each(|&f| a[i][f as usize] = true);
        }
        a
    }

    pub fn todas(&self) -> impl Iterator<Item = (usize, u32)> + '_ {
        self.faces
            .iter()
            .flat_map(|(&i, l)| l.iter().map(move |&f| (i, f)))
    }

    pub fn mm2(&self, vale: impl Fn(usize, u32) -> bool) -> f64 {
        self.todas()
            .filter(|&(i, f)| vale(i, f))
            .map(|(i, f)| self.t.peles[i].area(f))
            .sum()
    }

    pub fn caixa(&self) -> Caixa {
        let (mut min, mut max) = (DVec3::INFINITY, DVec3::NEG_INFINITY);
        let (mut soma, mut mm2) = (DVec3::ZERO, 0.0);
        for (i, f) in self.todas() {
            let p = &self.t.peles[i];
            for c in p.cantos(f) {
                (min, max) = (min.min(c), max.max(c));
            }
            soma += p.centro(f) * p.area(f);
            mm2 += p.area(f);
        }
        let centro = if mm2 > 0.0 {
            soma / mm2
        } else {
            (min + max) / 2.0
        };
        Caixa { min, max, centro }
    }

    /// A parede em até 2000 lugares por peça, medida como a da lista de partes.
    fn paredes(&self) -> Vec<f64> {
        const PROVAS: usize = 2000;
        const LONGE: f64 = 60.0;
        let mut mm = Vec::new();
        for (&i, l) in &self.faces {
            let (p, a) = (&self.t.peles[i], &self.t.arvores()[i]);
            let provas = l.iter().step_by(l.len().div_ceil(PROVAS).max(1));
            mm.extend(provas.filter_map(|&f| {
                let n = p.normal(f);
                Some(a.raio(p.centro(f) - n * 1e-3, -n, LONGE)?.distancia)
            }));
        }
        mm
    }

    /// Infinita onde não há outro lado.
    fn parede(&self, qual: Qual) -> f64 {
        let mut mm = self.paredes();
        let pct = match qual {
            Qual::Tipica => 50.0,
            Qual::Menor => 5.0,
            Qual::Maior => 95.0,
            Qual::Media if mm.is_empty() => return f64::INFINITY,
            Qual::Media => return mm.iter().sum::<f64>() / mm.len() as f64,
        };
        percentil(&mut mm, pct).unwrap_or(f64::INFINITY)
    }

    /// O diâmetro de um tubo, pino ou furo. NaN no que não é redondo.
    fn diametro(&self) -> f64 {
        /// Quanto a superfície pode fugir do círculo, em parte do raio.
        const REDONDO: f64 = 0.02;
        let mut m = DMat3::ZERO;
        for (i, f) in self.todas() {
            let p = &self.t.peles[i];
            let n = p.normal(f);
            m += DMat3::from_cols(n * n.x, n * n.y, n * n.z) * p.area(f);
        }
        // O eixo é a direção para onde a superfície menos olha.
        let total = m.x_axis.x + m.y_axis.y + m.z_axis.z;
        let b = DMat3::from_diagonal(DVec3::splat(total)) - m;
        let mut eixo = [DVec3::X, DVec3::Y, DVec3::Z]
            .into_iter()
            .max_by(|a, c| (b * *a).length().total_cmp(&(b * *c).length()))
            .unwrap_or(DVec3::Z);
        for _ in 0..500 {
            eixo = (b * eixo).normalize_or_zero();
        }
        if eixo == DVec3::ZERO {
            return f64::NAN;
        }
        let (u, v) = eixo.any_orthonormal_pair();
        let meio = self.caixa().centro;
        let mut pontos = Vec::new();
        for (i, f) in self.todas() {
            let p = &self.t.peles[i];
            // A tampa do tubo não diz o raio dele.
            if p.normal(f).dot(eixo).abs() < 0.5 {
                let no_plano = |c: DVec3| ((c - meio).dot(u), (c - meio).dot(v));
                pontos.extend(p.cantos(f).map(no_plano));
            }
        }
        // O círculo que mais se aproxima: x² + y² = 2ax + 2by + c.
        let (mut a, mut d) = (DMat3::ZERO, DVec3::ZERO);
        for &(x, y) in &pontos {
            let l = DVec3::new(x, y, 1.0);
            a += DMat3::from_cols(l * x, l * y, l);
            d += l * (x * x + y * y);
        }
        if a.determinant().abs() < 1e-9 {
            return f64::NAN;
        }
        let s = a.inverse() * d;
        let (cx, cy) = (s.x / 2.0, s.y / 2.0);
        let raio = (s.z + cx * cx + cy * cy).sqrt();
        let fora = |&(x, y): &(f64, f64)| ((x - cx).hypot(y - cy) - raio).powi(2);
        let erro = (pontos.iter().map(fora).sum::<f64>() / pontos.len() as f64).sqrt();
        if erro <= raio * REDONDO {
            2.0 * raio
        } else {
            f64::NAN
        }
    }

    fn medir(&self, c: &Campo) -> Result<f64, String> {
        let pedacos = |a: &Area| {
            let l = self.faces.keys();
            let l = l.map(|&i| self.t.peles[i].pedacos(&a[i]).1.len());
            l.sum::<usize>() as f64
        };
        let lado = |k: usize| {
            let c = self.caixa();
            (c.max - c.min)[k]
        };
        Ok(match c.nome {
            "parede" => self.parede(Qual::Tipica),
            "menor_parede" => self.parede(Qual::Menor),
            "area" => self.mm2(|_, _| true),
            "largura" => lado(0),
            "fundo" => lado(1),
            "altura" => lado(2),
            "x" => self.caixa().centro.x,
            "y" => self.caixa().centro.y,
            "z" => self.caixa().centro.z,
            "diametro" => self.diametro(),
            "parte" => self.codigo.map_or(f64::NAN, f64::from),
            "furos" => {
                let l = self.faces.iter();
                l.map(|(&i, l)| self.t.peles[i].contornos(l.iter().copied()))
                    .sum::<usize>() as f64
            }
            "pedacos" => pedacos(&self.area()),
            n => return Err(format!("{n} não é um número")),
        })
    }

    pub fn lado(&self) -> Lado {
        self.t.lado(&self.area())
    }

    /// A peça em que está quase toda.
    fn peca(&self) -> &str {
        let maior = self.faces.iter().max_by_key(|f| f.1.len());
        maior.map_or("", |f| &self.t.cena.objetos[*f.0].nome)
    }
}

impl Medida for Uma<'_, '_> {
    fn numero(&self, c: &Campo) -> Result<f64, String> {
        if let Some(n) = self.medidas.borrow().get(c.nome) {
            return Ok(*n);
        }
        let n = self.medir(c)?;
        self.medidas.borrow_mut().insert(c.nome, n);
        Ok(n)
    }

    fn texto(&self, c: &Campo) -> String {
        match c.nome {
            "nome" => self.nome.clone(),
            "peca" => self.peca().into(),
            _ => {
                let l = self.lado().nome();
                let l = l.trim_start_matches("no ").split(' ').next();
                l.unwrap_or_default().into()
            }
        }
    }

    fn em(&self, area: &str) -> Result<bool, String> {
        let mut guardadas = self.areas.borrow_mut();
        if !guardadas.contains_key(area) {
            let a = self.guia.faces(&Zona::Area(area.into()), self.t.cena)?;
            guardadas.insert(area.into(), a);
        }
        let a = &guardadas[area];
        Ok(self.mm2(|i, f| a[i][f as usize]) > self.mm2(|_, _| true) / 2.0)
    }
}

/// As faces de cada parte que estão em `dentro`, e se a parte está inteira ali.
pub(super) fn separar(a: &Achadas, dentro: &Area) -> BTreeMap<u32, (PorPeca, bool)> {
    let mut l: BTreeMap<u32, (PorPeca, bool)> = BTreeMap::new();
    for (i, (r, d)) in a.rotulos.iter().zip(dentro).enumerate() {
        for (f, (&c, &d)) in r.iter().zip(d).enumerate().filter(|x| *x.1.0 != NOVA) {
            let p = l.entry(c).or_insert_with(|| (PorPeca::new(), true));
            if d {
                p.0.entry(i).or_default().push(f as u32);
            } else {
                p.1 = false;
            }
        }
    }
    l.retain(|_, p| !p.0.is_empty());
    l
}

/// O mapa das partes, de que `onde` e `partes` precisam.
pub(super) fn mapa(guia: &Guia) -> Result<&Mapa, String> {
    let m = guia.mapa.as_ref();
    m.ok_or_else(|| "falta o mapa das partes: rode `partes`".into())
}

/// As faces de uma área, por peça.
pub(super) fn da_area(a: &Area) -> PorPeca {
    let mut l = PorPeca::new();
    for (i, a) in a.iter().enumerate() {
        let faces: Vec<u32> = (0..a.len() as u32).filter(|&f| a[f as usize]).collect();
        if !faces.is_empty() {
            l.insert(i, faces);
        }
    }
    l
}

/// O valor de uma medida nesta área.
pub(super) fn medida(d: &De, zona: &Zona, t: &Terreno, guia: &Guia) -> Result<f64, String> {
    let u = Uma {
        t,
        guia,
        nome: String::new(),
        codigo: None,
        faces: da_area(&guia.faces(zona, t.cena)?),
        areas: &RefCell::default(),
        medidas: RefCell::default(),
    };
    if u.faces.is_empty() {
        return Err(format!("{d}: a área está vazia"));
    }
    let n = match d.qual {
        Some(q) if d.campo.nome == "parede" => u.parede(q),
        _ => u.numero(d.campo)?,
    };
    if n.is_finite() {
        // Centésimo de milímetro: é o que se imprime, e o que fica escrito no plano.
        return Ok((n * 100.0).round() / 100.0);
    }
    Err(match d.campo.nome {
        "diametro" => format!("{d}: a área não é um tubo, pino ou furo redondo"),
        n => format!("{d}: não há {n} para medir ali"),
    })
}

/// Lê na figura as medidas de outras áreas e as põe entre os nomes. Diz o que leu.
pub(super) fn com_medidas(
    nomes: &Nomes,
    l: &[De],
    posta: &Cena,
    guia: &Guia,
) -> Result<(Nomes, Vec<String>), String> {
    let (mut nomes, mut notas) = (nomes.clone(), Vec::new());
    if l.is_empty() {
        return Ok((nomes, notas));
    }
    let t = Terreno::novo(posta);
    for (i, d) in l.iter().enumerate() {
        if l[..i].contains(d) {
            continue;
        }
        let n = medida(d, &Zona::Area(d.area.clone()), &t, guia)?;
        nomes.por(&d.to_string(), n);
        let tipica = if d.campo.nome == "parede" && d.qual.is_none() {
            " (a típica: para outra, menor, maior ou média)"
        } else {
            ""
        };
        notas.push(format!("{d}: {n} {}{tipica}", d.campo.unidade));
    }
    Ok((nomes, notas))
}
