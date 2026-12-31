//! A fase da rosca: em que ponto do passo as duas peças cabem uma na outra. O modelo raramente
//! nasce com os filetes alinhados; na mão, quem rosqueia acha o lugar sozinho.

use super::caminho::{Como, Mao, Saida, soltar};
use super::entre::{Colunas, Entre, Pronta, codigo, conferir_e_engatar};
use crate::{
    camada::levar,
    encaixe::{Conferir, Mede, Rigor},
    perfil::Rosca,
    regra::Forca,
    regras::fora_do_limite,
};
use glam::{DAffine3, DVec3};
use serde::Serialize;

/// Onde a segunda peça cabe, andando ao longo do eixo.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Fase {
    /// Quanto ela anda, até uns meio passo para cada lado. É o meio da faixa livre.
    pub mm: f64,
    /// Tamanho da faixa livre: a folga que sobra entre os flancos.
    pub livre_mm: f64,
    /// Quantas das posições provadas servem, e quantas foram.
    pub livres: [usize; 2],
}

/// O que se achou em um passo inteiro.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Busca {
    Cabe(Fase),
    /// Em lugar nenhum. Junto, a posição em que as duas menos se cruzam e quanto.
    NaoCabe {
        mm: f64,
        cruza_mm3: f64,
    },
}

/// Posições provadas em um passo, e quantas vezes se corta ao meio cada borda da faixa livre.
const POSICOES: usize = 16;
const METADES: usize = 5;

/// Anda a segunda peça por um passo e devolve o meio da maior faixa em que as duas dividem até
/// `cruza_max` mm³. Andar no eixo equivale a girar no miolo da rosca, e não depende da mão dela.
pub fn achar(par: [&Pronta; 2], eixo: DVec3, passo: f64, cruza_max: f64) -> Result<Busca, String> {
    let eixo = eixo.try_normalize().ok_or("o eixo da rosca é nulo")?;
    if !(0.05..=20.0).contains(&passo) {
        return Err(format!(
            "o passo da rosca vai de 0,05 a 20 mm, e veio {passo}"
        ));
    }
    let colunas = Colunas::novas(par.map(|p| &p.arvore), eixo);
    let volume = |mm: f64| colunas.volume(mm);
    let cada = passo / POSICOES as f64;
    let l: Vec<(f64, f64)> = (0..POSICOES)
        .map(|k| k as f64 * cada - passo / 2.0)
        .map(|mm| (mm, volume(mm)))
        .collect();
    let livre = |v: f64| v <= cruza_max;
    let livres = l.iter().filter(|x| livre(x.1)).count();
    if livres == POSICOES {
        return Ok(Busca::Cabe(Fase {
            mm: 0.0,
            livre_mm: passo,
            livres: [livres, POSICOES],
        }));
    }
    let achado = if livres > 0 {
        // Meio passo a mais de cada lado: a faixa pode estar na emenda de um passo com o outro.
        // As posições são medidas, e não copiadas: um ombro no caminho faz a volta não fechar.
        let n = POSICOES as i32;
        let l: Vec<(f64, f64)> = (-n..=n)
            .map(|k| f64::from(k) * cada)
            .map(|mm| (mm, volume(mm)))
            .collect();
        maior_faixa(&l, &livre, passo / 2.0).map(|f| (f, cada, livres))
    } else {
        // Uma faixa mais estreita do que o salto entre as posições: olha em volta da melhor.
        let melhor = menor(&l).0;
        let fino = cada / 8.0;
        let l: Vec<(f64, f64)> = (-8..=8)
            .map(|k| melhor + f64::from(k) * fino)
            .map(|mm| (mm, volume(mm)))
            .collect();
        let Some(f) = maior_faixa(&l, &livre, passo) else {
            let (mm, cruza_mm3) = menor(&l);
            return Ok(Busca::NaoCabe { mm, cruza_mm3 });
        };
        Some((f, fino, 0))
    };
    let Some(([a, b], salto, livres)) = achado else {
        return Err("não consegui medir a fase da rosca".into());
    };
    let borda = |mut dentro: f64, mut fora: f64| {
        for _ in 0..METADES {
            let meio = f64::midpoint(dentro, fora);
            if livre(volume(meio)) {
                dentro = meio;
            } else {
                fora = meio;
            }
        }
        dentro
    };
    let (a, b) = (borda(a, a - salto), borda(b, b + salto));
    let meio = f64::midpoint(a, b);
    Ok(Busca::Cabe(Fase {
        mm: meio,
        livre_mm: b - a,
        livres: [livres, POSICOES],
    }))
}

fn menor(l: &[(f64, f64)]) -> (f64, f64) {
    let m = l.iter().copied().min_by(|a, b| a.1.total_cmp(&b.1));
    m.unwrap_or_default()
}

/// O começo e o fim da maior sequência livre com o meio até `ate` mm do lugar de agora. No
/// empate, a primeira.
fn maior_faixa(l: &[(f64, f64)], livre: &dyn Fn(f64) -> bool, ate: f64) -> Option<[f64; 2]> {
    let mut melhor: Option<(usize, [f64; 2])> = None;
    for grupo in l.chunk_by(|a, b| livre(a.1) && livre(b.1)) {
        let (Some(a), Some(b)) = (grupo.first(), grupo.last()) else {
            continue;
        };
        let perto = f64::midpoint(a.0, b.0).abs() <= ate + 1e-9;
        if livre(a.1) && perto && melhor.is_none_or(|m| grupo.len() > m.0) {
            melhor = Some((grupo.len(), [a.0, b.0]));
        }
    }
    melhor.map(|m| m.1)
}

/// Leva a segunda peça à fase certa e a tira girando: tantas voltas quantos fios engajam, mais
/// uma, e depois reto. `None` quando ninguém disse o centro e nenhuma das duas é redonda.
pub fn desrosquear(
    par: [&Pronta; 2],
    f: Filete,
    centro: Option<DVec3>,
    mao: Option<Mao>,
    c: &Conferir,
) -> Result<Option<Saida>, String> {
    // Só para medir quanto engata: a parede de um filete está a menos de um passo da outra.
    let solto = Rigor {
        tipo: "rosca".into(),
        aceita_mm: [0.0, f.passo_mm],
        alcance_mm: f.passo_mm,
        mede: Mede::Faces,
        frouxo: Forca::Avisa,
        sem_contato: Forca::Avisa,
        gira: None,
    };
    let (e, malha) = conferir_rosca(par, f, &solto, c, None)?;
    if e.fase_livre_mm.is_none() {
        return Err(e.motivos.join("; "));
    }
    let como = Como::Rosca {
        passo_mm: f.passo_mm,
        voltas: e.fios.unwrap_or_default() + 1.0,
    };
    let nomes = par.map(|p| p.nome);
    soltar(
        nomes,
        [par[0].malha(), &malha],
        f.eixo,
        centro,
        (como, mao),
        c,
    )
}

/// Uma rosca, como o projeto a descreve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filete {
    pub eixo: DVec3,
    pub passo_mm: f64,
}

/// Leva a segunda peça até a fase certa e confere o encaixe nela. Devolve também a malha dela
/// no lugar novo. Sem os `limites` do perfil, os fios só são informados.
pub fn conferir_rosca(
    par: [&Pronta; 2],
    f: Filete,
    rigor: &Rigor,
    c: &Conferir,
    limites: Option<&Rosca>,
) -> Result<(Entre, crate::Malha), String> {
    let busca = achar(par, f.eixo, f.passo_mm, c.cruza_max_mm3)?;
    let mm = match busca {
        Busca::Cabe(x) => x.mm,
        Busca::NaoCabe { mm, .. } => mm,
    };
    let anda = DAffine3::from_translation(f.eixo.normalize_or_zero() * mm);
    let malha = levar(par[1].malha(), &anda);
    let mut e = {
        let outra = Pronta::nova(par[1].nome, &malha);
        let (mut e, engata) = conferir_e_engatar([par[0], &outra], Some(f.eixo), rigor, c)?;
        e.passo_mm = Some(f.passo_mm);
        e.fase_mm = Some(mm);
        e.engajamento_mm = Some(engata);
        e.fios = Some(engata / f.passo_mm);
        e
    };
    match busca {
        Busca::Cabe(x) => {
            e.fase_livre_mm = Some(x.livre_mm);
            e.fases_livres = Some(x.livres);
        }
        Busca::NaoCabe { cruza_mm3, .. } => {
            let t = fora_do_limite(cruza_mm3, c.cruza_max_mm3, "mm³", "máximo");
            let t =
                format!("a rosca não entra em posição nenhuma do passo: na melhor, dividem {t}");
            let medida = (cruza_mm3, c.cruza_max_mm3, "mm³");
            e.dizer(Forca::Impede, codigo::SEM_FASE, t, Some(medida));
        }
    }
    let Some(r) = limites else {
        return Ok((e, malha));
    };
    let fios = e.fios.unwrap_or_default();
    let poucos = [
        (r.fios_min, Forca::Impede, "mínimo"),
        (r.fios_recomendado, Forca::Avisa, "recomendado"),
    ];
    let falta = poucos.iter().find(|x| x.0.is_some_and(|n| fios < n));
    if let Some((Some(n), forca, sentido)) = falta {
        let t = fora_do_limite(fios, *n, "fios", sentido);
        let t = format!("poucos fios engajados: {t}");
        e.dizer(*forca, codigo::POUCOS_FIOS, t, Some((fios, *n, "fios")));
    }
    if let Some(n) = r.passo_min_mm.filter(|n| f.passo_mm < *n) {
        let t = fora_do_limite(f.passo_mm, n, "mm", "mínimo");
        let t = format!(
            "passo fino para imprimir: {t}. Use a camada de rosca, {} mm",
            r.camada_mm
        );
        e.dizer(
            Forca::Avisa,
            codigo::PASSO_FINO,
            t,
            Some((f.passo_mm, n, "mm")),
        );
    }
    Ok((e, malha))
}
