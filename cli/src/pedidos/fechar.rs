//! Comando `fechar-local`: enche o vão ou o furo em volta de um ponto e grava a versão.

use crate::{
    opcoes::Opcoes,
    saida::Falha,
    trabalho::{abrir, executar, uso, veredito},
};
use glam::DVec3;
use motor::{Arvore, Cena, plano::Plano, sessao::Sessao};
use serde_json::json;

const USO: &str = "fechar-local NOME[/vNN] --centro X,Y,Z --raio MM [--g MM] [--peca NOME] [--tunel] [--rotulo R]\n     \
     fecha vão de até o dobro de --g; --tunel aceita tapar furo que atravessa a peça";

pub fn fechar_local(args: &[&str]) -> Result<String, Falha> {
    let o = Opcoes::ler(args, &["centro", "raio", "g", "peca", "rotulo"], &["tunel"])?;
    let (&[alvo], Some(centro), Some(raio)) =
        (&o.livres[..], o.numeros::<3>("centro")?, o.numero("raio")?)
    else {
        return uso(USO);
    };
    if !(0.1..=100.0).contains(&raio) {
        return Err(Falha::Erro(
            "--raio precisa ficar entre 0,1 e 100 mm".into(),
        ));
    }
    let s = Sessao::abrir(abrir(alvo)?)?;
    let peca = uma_peca(s.cena(), o.valor("peca"), centro.into(), raio)?;
    let Some(g) = o.numero::<f64>("g")? else {
        return Err(Falha::Erro(quanto(s.cena(), peca, centro.into(), raio)));
    };
    let plano = Plano::ler(&json!({"operacoes": [{
        "op": "fechar_sdf",
        "objeto": s.cena().objetos[peca].nome,
        "zonas": [{"centro": centro, "raio": raio}],
        "g_mm": g,
        "tunel": o.tem("tunel"),
    }]}))?;
    let (r, texto) = executar(s, &plano, o.valor("rotulo"))?;
    veredito(&r, texto)
}

/// A peça dita, ou a única que passa pela bola. Com duas, pergunta.
fn uma_peca(cena: &Cena, dita: Option<&str>, c: DVec3, raio: f64) -> Result<usize, String> {
    let nomes = |l: &[usize]| {
        let l: Vec<&str> = l.iter().map(|&i| cena.objetos[i].nome.as_str()).collect();
        l.join(", ")
    };
    let todas: Vec<usize> = (0..cena.objetos.len()).collect();
    if let Some(n) = dita {
        let achou = todas.iter().find(|&&i| cena.objetos[i].nome == n);
        return achou
            .copied()
            .ok_or_else(|| format!("não há a peça {n}. Existem: {}", nomes(&todas)));
    }
    let passa = |i: &usize| {
        let m = cena.malha_no_lugar(*i);
        cena.objetos[*i].visivel && Arvore::nova(&m).mais_perto(c, raio).is_some()
    };
    let l: Vec<usize> = todas.into_iter().filter(passa).collect();
    match l[..] {
        [] => Err("nenhuma peça passa por aí: confira --centro e --raio".into()),
        [i] => Ok(i),
        _ => Err(format!(
            "mais de uma peça passa por aí: diga --peca. São: {}",
            nomes(&l)
        )),
    }
}

/// Sem `--g` o motor mede e pergunta, em vez de escolher.
fn quanto(cena: &Cena, peca: usize, c: DVec3, raio: f64) -> String {
    let m = cena.malha_no_lugar(peca);
    let a = Arvore::nova(&m);
    // De cada canto de uma grade dentro da bola, vai à superfície e mede o que há em frente.
    let n = 12_u32;
    let grade =
        (0..n * n * n).map(|k| DVec3::new((k % n).into(), (k / n % n).into(), (k / n / n).into()));
    let l = grade.map(|p| c + (p / 5.5 - 1.0) * raio);
    let l = l.filter_map(|p| {
        let q = a
            .mais_perto(p, raio)
            .filter(|q| q.ponto.distance(c) <= raio)?;
        let n = a.normal(q.face);
        let b = a.raio(q.ponto + n * 1e-3, n, raio * 2.0)?;
        (b.normal.dot(n) < -0.3).then_some(b.distancia + 1e-3)
    });
    let (menor, maior) = l.fold((f64::MAX, 0.0), |s: (f64, f64), w| (s.0.min(w), s.1.max(w)));
    if maior == 0.0 {
        return "não vi vão aí: confira --centro e --raio, ou diga --g".into();
    }
    format!(
        "diga até quanto fechar: o vão aí vai de {menor:.2} a {maior:.2} mm. \
         Para fechar tudo, --g {:.2}",
        (maior / 2.0 * 1.1 + 0.005).max(0.02)
    )
}
