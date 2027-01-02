//! Da fórmula aos triângulos: cada passo vai para o lugar dele e entra na conta, em `f64`. Só
//! no fim os pontos viram `f32`.

use super::{
    Faz, Forma, Formula, Passo, Valores,
    formas::{Jeito, fazer},
    na_pele::Marca,
};
use crate::{Malha, lascas, obra::Obra};
use glam::{DAffine3, DMat3, DVec3};
use manifold3d::Manifold;

/// Triângulo mais fino do que isto, em mm, é sobra da conta.
const LASCA: f64 = 5e-4;
/// Mais cópias do que isto num passo só é engano.
const COPIAS: f64 = 500.0;

/// O que a fórmula deu.
#[derive(Clone, Debug)]
pub struct Gerada {
    pub malha: Malha,
    /// Quantos pedaços que não se encostam.
    pub partes: usize,
    /// Quanto valeu cada medida.
    pub valores: Valores,
}

/// Um pedaço da conta por cima da casca.
pub(crate) enum Bloco {
    Solido(Faz, Manifold),
    Pele(Marca),
}

/// Seno e cosseno em graus, exatos nos quartos de volta.
fn seno(graus: f64) -> (f64, f64) {
    let q = graus / 90.0;
    if q == q.round() {
        return [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)][q.rem_euclid(4.0) as usize % 4];
    }
    graus.to_radians().sin_cos()
}

fn giro([x, y, z]: [f64; 3]) -> DMat3 {
    let ((a, b), (c, d), (e, f)) = (seno(x), seno(y), seno(z));
    let em_x = DMat3::from_cols(DVec3::X, DVec3::new(0.0, b, a), DVec3::new(0.0, -a, b));
    let em_y = DMat3::from_cols(DVec3::new(d, 0.0, -c), DVec3::Y, DVec3::new(c, 0.0, d));
    let em_z = DMat3::from_cols(DVec3::new(f, e, 0.0), DVec3::new(-e, f, 0.0), DVec3::Z);
    em_z * em_y * em_x
}

/// Leva o sólido para o lugar. Os pontos vão para uma grade de 1e-9 mm: 0.1 + 0.2 e 0.3 são o
/// mesmo plano.
fn levar(m: &Manifold, a: &DAffine3) -> Manifold {
    m.warp_batch(|l| {
        for p in l {
            let q = a.transform_point3(DVec3::from_array(*p));
            *p = q.to_array().map(|c| (c * 1e9).round() / 1e9);
        }
    })
}

/// Onde vai cada cópia do passo.
pub(super) fn lugares(p: &Passo, j: &Jeito) -> Result<Vec<DAffine3>, String> {
    let campo = |c: &str| format!("{}, {c}", j.onde);
    let g = j.v.tres(&campo("giro"), &p.giro)?;
    let em = j.v.tres(&campo("posicao"), &p.posicao)?;
    let um = DAffine3::from_mat3_translation(giro(g.to_array()), em);
    let Some(r) = &p.repetir else {
        return Ok(vec![um]);
    };
    let n = j.v.de(&campo("vezes"), &r.vezes)?;
    if n != n.round() || !(1.0..=COPIAS).contains(&n) {
        return Err(format!(
            "{} = {n}: precisa ser um número inteiro de 1 a {COPIAS}",
            campo("vezes")
        ));
    }
    let anda = j.v.tres(&campo("anda"), &r.anda)?;
    let gira = r.gira.as_ref();
    let gira = gira.map_or(Ok(0.0), |g| j.v.de(&campo("gira"), g))?;
    if n > 1.0 && anda == DVec3::ZERO && gira == 0.0 {
        return Err(format!("{}: diga anda ou gira", campo("repetir")));
    }
    let l = (0..n as u32).map(|k| {
        let k = f64::from(k);
        let volta = DAffine3::from_mat3(giro([0.0, 0.0, gira * k]));
        DAffine3::from_translation(anda * k) * volta * um
    });
    Ok(l.collect())
}

impl Passo {
    /// Se o que ele tira não tem fim: um furo sem altura, sozinho ou num conjunto.
    pub(crate) fn sem_fim(&self) -> bool {
        match &self.forma {
            Forma::Furo { altura, .. } => altura.is_none(),
            Forma::Conjunto { passos } => passos.iter().any(|p| p.faz == Faz::Unir && p.sem_fim()),
            _ => false,
        }
    }
}

/// O sólido de um passo antes de ir para o lugar.
fn solta(p: &Passo, j: &Jeito) -> Result<Manifold, String> {
    match &p.forma {
        Forma::Conjunto { passos } => fila(passos.iter(), j),
        f => fazer(f, j),
    }
}

/// A superfície dela, para comparar uma forma com a outra.
pub(super) fn forma_de(p: &Passo, j: &Jeito) -> Result<Malha, String> {
    let deste = Jeito {
        cheio: p.faz != Faz::Tirar,
        onde: p.nome.clone(),
        ..*j
    };
    Ok(em_obra(&solta(p, &deste)?, 0.0)?.malha())
}

/// O sólido de um passo, já no lugar e com as cópias.
fn um_passo(p: &Passo, j: &Jeito) -> Result<Manifold, String> {
    // Dentro de um conjunto que se tira, unir também é tirar da peça.
    if matches!(p.forma, Forma::Furo { altura: None, .. }) && p.faz != Faz::Tirar && j.cheio {
        return Err(format!(
            "{}: furo sem altura não tem fim, e só serve para tirar. Diga a altura",
            j.onde
        ));
    }
    let m = solta(p, j)?;
    let l: Vec<Manifold> = lugares(p, j)?.iter().map(|a| levar(&m, a)).collect();
    match &l[..] {
        [so] => Ok(so.clone()),
        _ => Ok(Manifold::batch_union(&l)),
    }
}

/// O nome do passo, para o erro.
pub(crate) fn chamado(p: &Passo, i: usize) -> String {
    if p.nome.is_empty() {
        format!("passo {}", i + 1)
    } else {
        format!("passo {} ({})", i + 1, p.nome)
    }
}

/// Todos os passos, na ordem.
fn fila<'a>(passos: impl Iterator<Item = &'a Passo>, j: &Jeito) -> Result<Manifold, String> {
    let mut feito: Option<Manifold> = None;
    for (i, p) in passos.enumerate() {
        let nome = chamado(p, i);
        let onde = if j.onde.is_empty() {
            nome
        } else {
            format!("{}, {nome}", j.onde)
        };
        let deste = Jeito {
            onde: onde.clone(),
            cheio: j.cheio == (p.faz != Faz::Tirar),
            ..*j
        };
        let m = um_passo(p, &deste)?;
        let Some(antes) = feito else {
            if p.faz != Faz::Unir {
                return Err(format!("{onde}: o primeiro passo põe material: use unir"));
            }
            feito = Some(m);
            continue;
        };
        let novo = match p.faz {
            Faz::Unir => antes.union(&m),
            Faz::Tirar => antes.difference(&m),
            Faz::Cruzar => antes.intersection(&m),
        };
        novo.status()
            .map_err(|e| format!("{onde}: a conta falhou: {e}"))?;
        let (a, b) = (antes.volume(), novo.volume());
        if b < 1e-9 {
            return Err(format!("{onde}: não sobrou nada da peça"));
        }
        if p.faz == Faz::Tirar && a - b < 1e-9 {
            return Err(format!("{onde}: não tirou nada, porque não toca a peça"));
        }
        feito = Some(novo);
    }
    feito.ok_or_else(|| "a fórmula não tem nenhum passo".into())
}

/// Os pontos e triângulos de um sólido, sem as sobras finas da conta.
pub(crate) fn em_obra(m: &Manifold, lasca: f64) -> Result<Obra, String> {
    m.status().map_err(|e| format!("a conta falhou: {e}"))?;
    let g = m.to_meshgl64();
    let p: Vec<DVec3> = (g.vert_properties().chunks_exact(g.num_prop().max(3)))
        .map(|p| DVec3::new(p[0], p[1], p[2]))
        .collect();
    let mut mesmo: Vec<u32> = (0..p.len() as u32).collect();
    for (de, para) in g.merge_from_vert().into_iter().zip(g.merge_to_vert()) {
        mesmo[de as usize] = para as u32;
    }
    let t = g.tri_verts();
    let t = t.as_chunks::<3>().0.iter();
    let t: Vec<[u32; 3]> = t.map(|t| t.map(|v| mesmo[v as usize])).collect();
    let mut o = Obra::feita(p, t);
    let todas: Vec<u32> = (0..o.t.len() as u32).collect();
    lascas::tirar(&mut o, &todas, lasca, &|_| false);
    o.compactar();
    Ok(o)
}

impl Formula {
    pub(super) fn jeito<'a>(&'a self, v: &'a Valores) -> Result<Jeito<'a>, String> {
        if !(0.0005..=1.0).contains(&self.erro_mm) {
            return Err(format!(
                "erro_mm = {}: precisa ficar entre 0.0005 e 1",
                self.erro_mm
            ));
        }
        Ok(Jeito {
            v,
            erro: self.erro_mm,
            cheio: true,
            onde: String::new(),
            letras: &self.letras,
        })
    }

    /// Para onde a peça foi levada depois de pronta.
    pub(crate) fn matriz(&self) -> DAffine3 {
        self.lugar
            .map_or(DAffine3::IDENTITY, |l| DAffine3::from_cols_array(&l))
    }

    pub(crate) fn lasca(&self) -> f64 {
        LASCA.min(self.erro_mm / 4.0)
    }

    /// O sólido dos passos escolhidos, cada um com a conta dele, onde a peça está.
    pub(crate) fn solido(
        &self,
        v: &Valores,
        serve: &dyn Fn(&Passo) -> bool,
    ) -> Result<Manifold, String> {
        let j = self.jeito(v)?;
        let m = fila(self.passos.iter().filter(|p| serve(p)), &j)?;
        Ok(self.no_lugar(m))
    }

    fn no_lugar(&self, m: Manifold) -> Manifold {
        match self.lugar {
            None => m,
            Some(l) => m.transform(&l),
        }
    }

    /// Os passos exatos, em blocos seguidos da mesma conta, onde a peça está.
    pub(crate) fn blocos(&self, v: &Valores) -> Result<Vec<Bloco>, String> {
        let j = self.jeito(v)?;
        let mut l: Vec<Bloco> = Vec::new();
        for (i, p) in self.passos.iter().enumerate() {
            if !self.exatos.contains(&p.nome) {
                continue;
            }
            let deste = Jeito {
                onde: chamado(p, i),
                cheio: p.faz != Faz::Tirar,
                ..j
            };
            if matches!(p.forma, Forma::NaPele { .. }) {
                l.push(Bloco::Pele(Marca::nova(p, &deste, &self.matriz())?));
                continue;
            }
            let m = self.no_lugar(um_passo(p, &deste)?);
            match l.last_mut() {
                Some(Bloco::Solido(f, junto)) if *f == p.faz && p.faz != Faz::Cruzar => {
                    *junto = junto.union(&m);
                }
                _ => l.push(Bloco::Solido(p.faz, m)),
            }
        }
        Ok(l)
    }

    /// Faz a peça inteira por fórmula. A mesma fórmula dá sempre os mesmos triângulos.
    pub fn gerar(&self) -> Result<Gerada, String> {
        self.gerar_com(Valores::novos(self)?)
    }

    pub(super) fn gerar_com(&self, valores: Valores) -> Result<Gerada, String> {
        let m = self.solido(&valores, &|_| true)?;
        let malha = em_obra(&m, self.lasca())?.malha();
        // Um vão fechado também vem à parte, com volume negativo.
        let partes = m.decompose().iter().filter(|p| p.volume() > 0.0).count();
        Ok(Gerada {
            malha,
            partes,
            valores,
        })
    }
}
