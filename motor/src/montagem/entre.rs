//! A folga entre duas peças: a menor e a típica, por lado, onde elas se encostam, o vão no
//! contato, o volume que dividem e o que ficou solto no meio.

use super::{Amostra, amostras, fatia};
use crate::{
    Arvore, Cena, Malha,
    defeitos::Cascas,
    encaixe::{Conferir, Encaixes, Mede, Proprio, Rigor},
    imprimir::Achado,
    perfil::Perfil,
    regra::Forca,
    regras::{com_casas, fora_do_limite},
};
use glam::DVec3;
use rayon::prelude::*;
use serde::Serialize;

/// Que encaixe se espera entre as duas.
#[derive(Clone, Debug, PartialEq)]
pub struct Espera {
    /// Um dos tipos de `encaixes.json`.
    pub tipo: String,
    /// Por onde uma entra na outra. `None`, ninguém disse: vale Z, e o tipo que mede todas as
    /// faces não deixa nenhuma de fora.
    pub eixo: Option<DVec3>,
}

/// O que há entre duas peças, em mm. Folga é sempre por lado.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Entre {
    pub pecas: [String; 2],
    pub tipo: String,
    pub aceita_mm: [f64; 2],
    /// Nas paredes ao longo do encaixe. `None` se não há parede assim.
    pub folga_menor_mm: Option<f64>,
    pub folga_tipica_mm: Option<f64>,
    /// Quanto dessas paredes está uma de frente para a outra.
    pub parede_mm2: f64,
    /// Faces de topo que se tocam.
    pub contato_mm2: f64,
    /// Vão típico entre as faces de topo que não se tocam.
    pub vao_mm: Option<f64>,
    pub vao_mm2: f64,
    pub cruza_mm3: f64,
    /// Cascas soltas entre as duas.
    pub cascas: usize,
    /// Onde a folga é a menor.
    pub onde: Option<[f64; 3]>,
    /// Só da rosca com passo dito: quanto a segunda andou no eixo até caber, o tamanho da
    /// faixa em que cabe, quantas posições do passo servem e quanto dela engata.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub passo_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fase_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fase_livre_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fases_livres: Option<[usize; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engajamento_mm: Option<f64>,
    /// Quantas voltas da rosca engatam.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fios: Option<f64>,
    /// Por que o encaixe é recusado. Vazio: serve.
    pub motivos: Vec<String>,
    /// O que não é bom e não recusa.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub avisos: Vec<String>,
    /// Os motivos e os avisos com código, valor, limite e lugar: para programa ler.
    pub problemas: Vec<Achado>,
}

/// Os códigos de [`Entre::problemas`]. Não mudam: há programa que decide por eles.
pub mod codigo {
    pub const APERTADO: &str = "apertado";
    pub const FROUXO: &str = "frouxo";
    /// Nenhuma face de uma chega perto da outra.
    pub const SEM_CONTATO: &str = "sem_contato";
    /// Estão perto, e não se encostam.
    pub const SO_PERTO: &str = "so_perto";
    /// Não há duas peças para conferir.
    pub const SEM_PAR: &str = "sem_par";
    pub const PECA_ABERTA: &str = "peca_aberta";
    pub const INTERFERENCIA: &str = "interferencia";
    pub const CASCA_SOLTA: &str = "casca_solta";
    /// Em nenhum lugar do passo a rosca entra.
    pub const SEM_FASE: &str = "sem_fase";
    pub const POUCOS_FIOS: &str = "poucos_fios";
    pub const PASSO_FINO: &str = "passo_fino";
    pub const INVADE_ZONA: &str = "invade_zona";
    /// Parada ela cabe, e não há como chegar lá.
    pub const NAO_MONTA: &str = "nao_monta";
    pub const MONTAGEM_SEM_CONFERIR: &str = "montagem_sem_conferir";
}

impl Entre {
    /// O par que não foi medido, e por quê.
    pub fn sem_medida(pecas: [String; 2], tipo: &str, aceita_mm: [f64; 2], motivo: &str) -> Self {
        let mut e = Self {
            pecas,
            tipo: tipo.into(),
            aceita_mm,
            folga_menor_mm: None,
            folga_tipica_mm: None,
            parede_mm2: 0.0,
            contato_mm2: 0.0,
            vao_mm: None,
            vao_mm2: 0.0,
            cruza_mm3: 0.0,
            cascas: 0,
            onde: None,
            passo_mm: None,
            fase_mm: None,
            fase_livre_mm: None,
            fases_livres: None,
            engajamento_mm: None,
            fios: None,
            motivos: vec![],
            avisos: vec![],
            problemas: vec![],
        };
        if !motivo.is_empty() {
            e.dizer(Forca::Impede, codigo::SEM_PAR, motivo.into(), None);
        }
        e
    }

    /// Anota um problema: o texto para quem lê e o código para programa. `medida` é o valor, o
    /// limite e a unidade.
    pub fn dizer(
        &mut self,
        forca: Forca,
        codigo: &str,
        texto: String,
        medida: Option<(f64, f64, &str)>,
    ) {
        let impede = forca == Forca::Impede;
        let l = if impede {
            &mut self.motivos
        } else {
            &mut self.avisos
        };
        l.push(texto.clone());
        self.problemas.push(Achado {
            peca: self.pecas[0].clone(),
            com: Some(self.pecas[1].clone()),
            regra: codigo.into(),
            problema: texto,
            valor: medida.map(|m| m.0),
            limite: medida.map(|m| m.1),
            unidade: medida.map_or(String::new(), |m| m.2.into()),
            centro: self.onde,
            impede,
            ..Achado::default()
        });
    }

    /// As duas não têm face nenhuma uma de frente para a outra.
    pub fn longe(&self) -> bool {
        self.onde.is_none()
    }

    /// Estão perto, mas não há encaixe: nem parede de frente, nem contato, só um vão maior do
    /// que a folga aceita.
    pub fn so_perto(&self) -> bool {
        let vao = self.vao_mm.is_some_and(|v| v > self.aceita_mm[1]);
        self.folga_tipica_mm.is_none() && self.contato_mm2 <= 0.0 && vao
    }

    /// Uma linha para quem lê.
    pub fn em_texto(&self) -> String {
        let mut l = vec![];
        if let (Some(a), Some(b)) = (self.folga_menor_mm, self.folga_tipica_mm) {
            let [min, max] = self.aceita_mm;
            let (a, b) = (com_casas(a, min), com_casas(b, max));
            l.push(format!("folga menor {a}, típica {b} mm"));
        }
        l.push(format!("contato {:.0} mm²", self.contato_mm2));
        if let Some(v) = self.vao_mm {
            l.push(format!("vão {v:.2} mm em {:.0} mm²", self.vao_mm2));
        }
        l.push(format!("cruza {:.2} mm³", self.cruza_mm3));
        if let (Some(f), Some(n)) = (self.fase_mm, self.fios) {
            l.push(format!("fase {f:.3} mm, {n:.1} fio(s)"));
        }
        let [a, b] = &self.pecas;
        let fim = if self.motivos.is_empty() && self.avisos.is_empty() {
            format!("serve ({})", self.tipo)
        } else if self.motivos.is_empty() {
            format!("serve ({}); aviso: {}", self.tipo, self.avisos.join("; "))
        } else {
            format!("RECUSADO: {}", self.motivos.join("; "))
        };
        format!("{a} × {b}: {} — {fim}", l.join(" · "))
    }
}

/// A distância de um ponto até a outra peça: negativa quando ele está dentro dela.
struct Medida {
    d: f64,
    /// Se a face é parede do encaixe, e não topo.
    parede: bool,
    /// Se está de frente para uma parede. De frente para um topo, a distância é a da ponta.
    de_parede: bool,
    area: f64,
    p: DVec3,
}

/// Que faces são parede do encaixe.
#[derive(Clone, Copy)]
enum Paredes {
    Todas,
    /// As que correm ao longo do eixo.
    AoLongo(DVec3),
    /// Todas, fora as perpendiculares ao eixo: a ponta e o ombro de uma rosca não são a
    /// folga dela.
    MenosTopos(DVec3),
}

impl Paredes {
    fn tem(self, n: DVec3) -> bool {
        /// O cosseno de 5°: o flanco da rosca mais deitada ainda fica longe disto.
        const TOPO: f64 = 0.996;
        match self {
            Self::Todas => true,
            Self::AoLongo(e) => n.dot(e).abs() < 0.5,
            Self::MenosTopos(e) => n.dot(e).abs() <= TOPO,
        }
    }
}

/// Mede as faces de uma peça que têm uma da outra pela frente, a menos de `alcance`.
fn medir(
    de: &[Amostra],
    outra: &Arvore,
    paredes: Paredes,
    alcance: f64,
    c: &Conferir,
) -> Vec<Medida> {
    let uma = |a: &Amostra| {
        let q = outra.mais_perto(a.p, alcance)?;
        let n = outra.normal(q.face);
        // De frente uma para a outra. De costas, é a parede do outro lado do material.
        if a.n.dot(n) > -0.5 {
            return None;
        }
        let fora = (a.p - q.ponto).dot(n);
        // Vista pelo canto, a distância não é a folga: a face está ao lado, e não na frente.
        if q.distancia > c.encosta_mm && fora.abs() < q.distancia * 0.7 {
            return None;
        }
        // Junto de uma quina, a normal de uma face só não diz se o ponto está dentro.
        if fora < 0.0 && q.distancia > c.encosta_mm && !outra.dentro(a.p) {
            return None;
        }
        Some(Medida {
            d: q.distancia * if fora < 0.0 { -1.0 } else { 1.0 },
            parede: paredes.tem(a.n),
            de_parede: !matches!(paredes, Paredes::MenosTopos(_)) || paredes.tem(n),
            area: a.area,
            p: a.p,
        })
    };
    de.par_iter().filter_map(uma).collect()
}

fn caixa(m: &Malha, folga: f64) -> [DVec3; 2] {
    let m = m.medir();
    [
        DVec3::from(m.minimo) - DVec3::splat(folga),
        DVec3::from(m.maximo) + DVec3::splat(folga),
    ]
}

/// Se as caixas das duas peças ficam a menos de `folga` mm uma da outra.
pub fn vizinhas(a: &Malha, b: &Malha, folga: f64) -> bool {
    let ([a0, a1], [b0, b1]) = (caixa(a, folga), caixa(b, 0.0));
    a0.cmple(b1).all() && b0.cmple(a1).all()
}

/// Onde duas peças se encostam.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Contato {
    pub pecas: [String; 2],
    pub area_mm2: f64,
    pub centro_mm: [f64; 3],
    /// Da primeira para a segunda, na média do contato.
    pub direcao: [f64; 3],
}

/// O contato entre as peças `i` e `j`, se há algum: faces de frente uma para a outra a menos
/// de `encosta_mm`.
pub fn contato(cena: &Cena, pecas: [usize; 2], c: &Conferir) -> Option<Contato> {
    let l = toques(cena, pecas, c);
    let area: f64 = l.iter().map(|a| a.area).sum();
    let centro: DVec3 = l.iter().map(|a| a.p * a.area).sum();
    let direcao: DVec3 = l.iter().map(|a| a.n * a.area).sum();
    (area > 0.0).then(|| Contato {
        pecas: pecas.map(|i| cena.objetos[i].nome.clone()),
        area_mm2: area,
        centro_mm: (centro / area).to_array(),
        direcao: direcao.normalize_or_zero().to_array(),
    })
}

/// Os pontos em que as duas se encostam, com a normal da primeira para a segunda. Cada lado
/// conta pela metade.
fn toques(cena: &Cena, [i, j]: [usize; 2], c: &Conferir) -> Vec<Amostra> {
    let malhas = [cena.malha_no_lugar(i), cena.malha_no_lugar(j)];
    if !vizinhas(&malhas[0], &malhas[1], c.encosta_mm) {
        return vec![];
    }
    let arvores = [Arvore::nova(&malhas[0]), Arvore::nova(&malhas[1])];
    let mut todos = Vec::new();
    for k in 0..2 {
        let [a, b] = caixa(&malhas[1 - k], c.encosta_mm);
        let l = no_meio(&arvores[k], a, b);
        let toca = |a: &&Amostra| {
            let q = arvores[1 - k].mais_perto(a.p, c.encosta_mm);
            q.is_some_and(|q| arvores[1 - k].normal(q.face).dot(a.n) < -0.5)
        };
        let sinal = if k == 0 { 1.0 } else { -1.0 };
        let l: Vec<&Amostra> = l.par_iter().filter(toca).collect();
        todos.extend(l.into_iter().map(|a| Amostra {
            p: a.p,
            n: a.n * sinal,
            area: a.area / 2.0,
        }));
    }
    todos
}

/// A face plana em que as duas se encostam, se há uma: os pontos dela, cada um com a área que
/// ele representa, e para onde ela olha, da primeira para a segunda.
pub fn face_plana(
    cena: &Cena,
    pecas: [usize; 2],
    c: &Conferir,
) -> Option<(Vec<(DVec3, f64)>, DVec3)> {
    /// Fora do plano mais do que isto, em mm, é outra face.
    const FORA: f64 = 0.05;
    let l = toques(cena, pecas, c);
    let n = l
        .iter()
        .map(|a| a.n * a.area)
        .sum::<DVec3>()
        .try_normalize()?;
    let mut alturas: Vec<(f64, f64)> = l.iter().map(|a| (a.p.dot(n), a.area)).collect();
    let total: f64 = alturas.iter().map(|a| a.1).sum();
    let meio = fatia(&mut alturas, 0.5);
    let l = l
        .iter()
        .filter(|a| a.n.dot(n) > 0.95 && (a.p.dot(n) - meio).abs() < FORA);
    let l: Vec<(DVec3, f64)> = l.map(|a| (a.p, a.area)).collect();
    // Se quase nada está no plano do meio, o contato é curvo ou são vários.
    (l.iter().map(|a| a.1).sum::<f64>() > total * 0.7).then_some((l, n))
}

/// Distância entre os pontos medidos, em mm.
const PASSO: f64 = 0.25;

/// Os pontos das faces que passam pela caixa.
fn no_meio(arvore: &Arvore, a: DVec3, b: DVec3) -> Vec<Amostra> {
    amostras(arvore, PASSO, |f| {
        let t = arvore.cantos(f);
        let (min, max) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
        min.cmple(b).all() && max.cmpge(a).all()
    })
}

/// Uma peça pronta para medir: a busca nela se monta uma vez e serve para todos os pares.
pub struct Pronta<'a> {
    pub nome: &'a str,
    pub arvore: Arvore<'a>,
}

impl<'a> Pronta<'a> {
    /// `malha` já no lugar.
    pub fn nova(nome: &'a str, malha: &'a Malha) -> Self {
        Self {
            nome,
            arvore: Arvore::nova(malha),
        }
    }

    pub fn malha(&self) -> &'a Malha {
        self.arvore.malha()
    }
}

/// Mede o encaixe entre as peças `i` e `j` e diz se ele serve.
pub fn conferir(
    cena: &Cena,
    [i, j]: [usize; 2],
    espera: &Espera,
    encaixes: &Encaixes,
    perfil: &Perfil,
) -> Result<Entre, String> {
    if i == j {
        return Err("são precisas duas peças diferentes".into());
    }
    let malhas = [cena.malha_no_lugar(i), cena.malha_no_lugar(j)];
    let a = Pronta::nova(&cena.objetos[i].nome, &malhas[0]);
    let b = Pronta::nova(&cena.objetos[j].nome, &malhas[1]);
    // Aqui, folga demais e falta de contato sempre recusam: quem afrouxa é o projeto.
    let rigor = Rigor {
        frouxo: Forca::Impede,
        sem_contato: Forca::Impede,
        ..encaixes.rigor(&espera.tipo, perfil, &Proprio::default())?
    };
    conferir_prontas([&a, &b], espera.eixo, &rigor, &encaixes.conferir)
}

/// O mesmo para duas peças já prontas, com o rigor resolvido.
pub fn conferir_prontas(
    par: [&Pronta; 2],
    eixo: Option<DVec3>,
    rigor: &Rigor,
    c: &Conferir,
) -> Result<Entre, String> {
    Ok(conferir_e_engatar(par, eixo, rigor, c)?.0)
}

/// O mesmo, com o comprimento ao longo do eixo em que as paredes da segunda têm as da primeira
/// pela frente.
pub(super) fn conferir_e_engatar(
    par: [&Pronta; 2],
    eixo: Option<DVec3>,
    rigor: &Rigor,
    c: &Conferir,
) -> Result<(Entre, f64), String> {
    let dito = eixo;
    let eixo = eixo
        .unwrap_or(DVec3::Z)
        .try_normalize()
        .ok_or("o eixo do encaixe é nulo")?;
    let alcance = rigor.alcance_mm;
    let quais = match (rigor.mede, dito) {
        (Mede::Faces, None) => Paredes::Todas,
        (Mede::Faces, Some(_)) => Paredes::MenosTopos(eixo),
        _ => Paredes::AoLongo(eixo),
    };
    let arvores = par.map(|p| &p.arvore);
    let malhas = par.map(Pronta::malha);
    let perto = |k: usize| {
        let [a, b] = caixa(malhas[1 - k], alcance);
        no_meio(arvores[k], a, b)
    };
    let mut l = medir(&perto(0), arvores[1], quais, alcance, c);
    let da_segunda = medir(&perto(1), arvores[0], quais, alcance, c);
    let paredes = da_segunda.iter().filter(|m| m.parede);
    let alturas = paredes.map(|m| m.p.dot(eixo));
    let nada = (f64::INFINITY, f64::NEG_INFINITY);
    let (de, ate) = alturas.fold(nada, |s, h| (s.0.min(h), s.1.max(h)));
    let engata = (ate - de).max(0.0);
    l.extend(da_segunda);
    for m in &mut l {
        // Cada par de faces foi medido dos dois lados.
        m.area /= 2.0;
    }
    let soma = |f: &dyn Fn(&Medida) -> bool| l.iter().filter(|m| f(m)).fold(0.0, |s, m| s + m.area);
    let folgas = |vale: &dyn Fn(&&Medida) -> bool| -> Vec<(f64, f64)> {
        let l = l.iter().filter(|m| m.parede).filter(vale);
        l.map(|m| (m.d, m.area)).collect()
    };
    let mut paredes = folgas(&|_| true);
    let mut de_frente = folgas(&|m| m.de_parede);
    let mut vaos: Vec<(f64, f64)> = (l.iter())
        .filter(|m| !m.parede && m.d > c.encosta_mm)
        .map(|m| (m.d, m.area))
        .collect();
    let parede_mm2 = soma(&|m| m.parede);
    let ha_parede = parede_mm2 >= 1.0;
    let menor = ha_parede.then(|| fatia(&mut paredes, 0.01));
    let tipica = (ha_parede && !de_frente.is_empty()).then(|| fatia(&mut de_frente, 0.5));
    let vao = (!vaos.is_empty()).then(|| fatia(&mut vaos, 0.5));
    let onde = l.iter().filter(|m| m.parede == ha_parede);
    let onde = onde
        .min_by(|a, b| a.d.total_cmp(&b.d))
        .map(|m| m.p.to_array());
    let (cruza_mm3, cegas) = cruza(arvores);
    let mut r = Entre {
        folga_menor_mm: menor,
        folga_tipica_mm: tipica,
        parede_mm2,
        contato_mm2: soma(&|m| !m.parede && m.d.abs() <= c.encosta_mm),
        vao_mm: vao,
        vao_mm2: soma(&|m| !m.parede && m.d > c.encosta_mm),
        cruza_mm3,
        cascas: entre_as_duas(arvores, c.em_volta()),
        onde,
        ..Entre::sem_medida(
            par.map(|p| p.nome.to_owned()),
            &rigor.tipo,
            rigor.aceita_mm,
            "",
        )
    };
    r.julgar(rigor, c, cegas, l.is_empty());
    Ok((r, engata))
}

impl Entre {
    /// Compara o que se mediu com o rigor e anota cada problema.
    fn julgar(&mut self, rigor: &Rigor, c: &Conferir, cegas: [f64; 2], longe: bool) {
        let so_volume = rigor.mede == Mede::Volume;
        let [a, b] = rigor.aceita_mm;
        let impede = Forca::Impede;
        if longe && !so_volume {
            let t = format!(
                "as duas não têm faces a menos de {:.2} mm",
                rigor.alcance_mm
            );
            self.dizer(rigor.sem_contato, codigo::SEM_CONTATO, t, None);
        }
        let em = self.onde.map_or(String::new(), |[x, y, z]| {
            format!(", em {x:.1},{y:.1},{z:.1}")
        });
        let menor = self.folga_menor_mm;
        if let Some(m) = menor.filter(|m| *m < a && !so_volume) {
            let t = fora_do_limite(m, a, "mm", "mínimo");
            let t = format!("apertado: folga menor {t}{em}");
            self.dizer(impede, codigo::APERTADO, t, Some((m, a, "mm")));
        }
        if let Some(m) = self.folga_tipica_mm.filter(|m| *m > b && !so_volume) {
            let t = fora_do_limite(m, b, "mm", "máximo");
            let t = format!("frouxo: folga típica {t}");
            self.dizer(rigor.frouxo, codigo::FROUXO, t, Some((m, b, "mm")));
        }
        if let Some(v) = self.vao_mm.filter(|_| self.so_perto() && !so_volume) {
            let t = com_casas(v, b);
            let t = format!("não se encostam: vão de {t} mm, e a folga vai até {b}");
            self.dizer(rigor.sem_contato, codigo::SO_PERTO, t, Some((v, b, "mm")));
        }
        for (k, cega) in cegas.into_iter().enumerate() {
            if cega > CEGAS_MAX {
                let t = format!(
                    "{} está aberta ou do avesso: não dá para medir o volume que as duas dividem",
                    self.pecas[k]
                );
                self.dizer(impede, codigo::PECA_ABERTA, t, None);
            }
        }
        // O encaixe que aceita aperto divide volume mesmo: o do aperto maior em toda a parede.
        // Mais do que isso é outra coisa, como o pino que passa do fundo do furo.
        let no_aperto = a < 0.0 && !so_volume && menor.is_some_and(|m| m >= a);
        let do_aperto = if no_aperto { -a * self.parede_mm2 } else { 0.0 };
        let maximo = c.cruza_max_mm3 + do_aperto;
        if self.cruza_mm3 > maximo {
            let v = self.cruza_mm3;
            let t = fora_do_limite(v, (maximo * 100.0).round() / 100.0, "mm³", "máximo");
            let t = format!("as peças dividem {t}");
            self.dizer(impede, codigo::INTERFERENCIA, t, Some((v, maximo, "mm³")));
        }
        if self.cascas > 0 && !so_volume {
            let n = self.cascas;
            let t = format!("{n} casca(s) solta(s) entre as peças");
            self.dizer(impede, codigo::CASCA_SOLTA, t, Some((n as f64, 0.0, "")));
        }
    }
}

/// Um furinho que a coluna atravessa não estraga a conta; uma peça sem tampa, sim.
pub(super) const CEGAS_MAX: f64 = 0.01;

/// A coluna mais fina, e quantas no máximo.
const LADO: f64 = 0.05;
const COLUNAS: f64 = 5e5;

/// Uma face atravessada pela coluna: a altura, de qual das duas peças ela é, e se entra ou sai.
type Passagem = (f64, usize, i32);

/// O comprimento da coluna que está dentro das duas peças. Marca em `cega` a que não deixa
/// saber onde é dentro.
fn juntos(l: &mut [Passagem], cega: &mut [bool; 2]) -> f64 {
    l.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    let (mut voltas, mut antes, mut soma) = ([0_i32; 2], 0.0, 0.0);
    for &(d, k, lado) in l.iter() {
        // Sair antes de entrar é estar do avesso. Faces no mesmo lugar não contam.
        if d - antes > 1e-4 {
            (0..2).for_each(|k| cega[k] |= voltas[k] < 0);
        }
        if voltas[0] > 0 && voltas[1] > 0 {
            soma += d - antes;
        }
        voltas[k] += lado;
        antes = d;
    }
    soma
}

/// As colunas de duas peças ao longo de um eixo, lançadas uma vez: quando a segunda anda nesse
/// eixo, as passagens dela só mudam de altura, e o volume de cada posição sai sem novo raio.
pub(super) struct Colunas {
    /// Só as que passam pelas duas.
    colunas: Vec<Vec<Passagem>>,
    base_mm2: f64,
}

impl Colunas {
    pub fn novas(arvores: [&Arvore; 2], eixo: DVec3) -> Self {
        let (u, v) = eixo.any_orthonormal_pair();
        // A sombra de cada peça no plano do eixo, e a altura em que ela começa.
        let sombra = |a: &Arvore| {
            let nada = (DVec3::INFINITY, DVec3::NEG_INFINITY);
            a.malha().posicoes.iter().fold(nada, |s, p| {
                let p = DVec3::from(p.map(f64::from));
                let p = DVec3::new(p.dot(u), p.dot(v), p.dot(eixo));
                (s.0.min(p), s.1.max(p))
            })
        };
        let [a, b] = arvores.map(sombra);
        let (min, max) = (a.0.max(b.0), a.1.min(b.1));
        let t = max - min;
        if t.x.min(t.y).is_nan() || t.x.min(t.y) <= 0.0 {
            return Self {
                colunas: vec![],
                base_mm2: 0.0,
            };
        }
        let lado = LADO.max((t.x * t.y / COLUNAS).sqrt());
        let n = [t.x, t.y].map(|c| (c / lado).ceil().max(1.0));
        let (dx, dy) = (t.x / n[0], t.y / n[1]);
        let baixo = a.0.z.min(b.0.z) - 1.0;
        let uma = |i: u32| {
            // Fora do meio exato, para não passar bem em cima de uma aresta.
            let (x, y) = (f64::from(i % n[0] as u32), f64::from(i / n[0] as u32));
            let (x, y) = (min.x + (x + 0.5071) * dx, min.y + (y + 0.4937) * dy);
            let p = u * x + v * y + eixo * baixo;
            let mut l: Vec<Passagem> = Vec::new();
            for (k, a) in arvores.iter().enumerate() {
                let de = l.len();
                l.extend(a.cruzadas(p, eixo).map(|c| (c.1, k, -c.2)));
                let voltas: i32 = l[de..].iter().map(|c| c.2).sum();
                if l.len() == de || voltas != 0 {
                    return None;
                }
            }
            Some(l)
        };
        Self {
            colunas: (0..(n[0] * n[1]) as u32)
                .into_par_iter()
                .filter_map(uma)
                .collect(),
            base_mm2: dx * dy,
        }
    }

    /// O volume que as duas dividem com a segunda `mm` à frente no eixo.
    pub fn volume(&self, mm: f64) -> f64 {
        let uma = |l: &Vec<Passagem>| {
            let anda = |c: &Passagem| (c.0 + mm * c.1 as f64, c.1, c.2);
            let mut l: Vec<Passagem> = l.iter().map(anda).collect();
            let mut cega = [false; 2];
            let soma = juntos(&mut l, &mut cega);
            if cega == [false; 2] { soma } else { 0.0 }
        };
        // Somado na ordem, para dar o mesmo com qualquer número de núcleos.
        let l: Vec<f64> = self.colunas.par_iter().map(uma).collect();
        l.iter().sum::<f64>() * self.base_mm2
    }
}

/// O volume que as duas dividem: a soma de colunas finas em pé, cada uma com o trecho em que
/// está dentro das duas. Serve para malha de qualquer tamanho, e que se cruze consigo mesma.
/// Junto, em que parte das colunas não deu para saber onde é dentro de cada peça.
pub(super) fn cruza(arvores: [&Arvore; 2]) -> (f64, [f64; 2]) {
    let [[a0, a1], [b0, b1]] = [0, 1].map(|k| caixa(arvores[k].malha(), 0.0));
    let (min, max) = (a0.max(b0), a1.min(b1));
    let t = max - min;
    if t.min_element() <= 0.0 {
        return (0.0, [0.0; 2]);
    }
    let lado = LADO.max((t.x * t.y / COLUNAS).sqrt());
    let n = [t.x, t.y].map(|c| (c / lado).ceil().max(1.0));
    let (dx, dy) = (t.x / n[0], t.y / n[1]);
    let z = a0.z.min(b0.z) - 1.0;
    let coluna = |i: u32| {
        // Fora do meio exato: assim a coluna não passa bem em cima de uma aresta.
        let (x, y) = (f64::from(i % n[0] as u32), f64::from(i / n[0] as u32));
        let p = DVec3::new(min.x + (x + 0.5071) * dx, min.y + (y + 0.4937) * dy, z);
        let mut l: Vec<(f64, usize, i32)> = Vec::new();
        let (mut fora, mut cega) = (false, [false; 2]);
        for (k, a) in arvores.iter().enumerate() {
            let de = l.len();
            l.extend(a.cruzadas(p, DVec3::Z).map(|c| (c.1, k, -c.2)));
            fora |= l.len() == de;
            // Passou por um furo da malha: não dá para saber onde é dentro.
            cega[k] = l[de..].iter().map(|c| c.2).sum::<i32>() != 0;
        }
        let soma = juntos(&mut l, &mut cega);
        let serve = !fora && cega == [false; 2];
        (if serve { soma } else { 0.0 }, cega)
    };
    let l: Vec<(f64, [bool; 2])> = (0..(n[0] * n[1]) as u32)
        .into_par_iter()
        .map(coluna)
        .collect();
    let cegas = [0, 1].map(|k| l.iter().filter(|c| c.1[k]).count() as f64 / l.len() as f64);
    (l.iter().map(|c| c.0).sum::<f64>() * dx * dy, cegas)
}

/// Cascas soltas de uma peça, fora a maior, que ficam a menos de `alcance` da outra.
fn entre_as_duas(arvores: [&Arvore; 2], alcance: f64) -> usize {
    let malhas = arvores.map(Arvore::malha);
    (0..2)
        .map(|k| {
            let c = Cascas::nova(arvores[k]);
            let [a, b] = caixa(malhas[1 - k], alcance);
            let mut perto = vec![false; c.lista.len()];
            for (t, &de) in malhas[k].triangulos.iter().zip(&c.da_face) {
                let lista = &c.lista[de as usize];
                let toca = DVec3::from(lista.minimo).cmple(b).all()
                    && DVec3::from(lista.maximo).cmpge(a).all();
                if de == 0 || perto[de as usize] || !toca || lista.volume < 0.0 {
                    continue;
                }
                let p = DVec3::from(malhas[k].posicoes[t[0] as usize].map(f64::from));
                // Do tamanho de uma lasca, e não uma parte avulsa da figura.
                let lados = DVec3::from(lista.maximo) - DVec3::from(lista.minimo);
                perto[de as usize] = lados.max_element() < alcance * 2.0
                    && arvores[1 - k].mais_perto(p, alcance).is_some();
            }
            perto.into_iter().filter(|p| *p).count()
        })
        .sum()
}
