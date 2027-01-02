//! As partes que uma troca de medida só levou de um lugar para outro: a mesma forma, sem mudar
//! nada nela. É o que deixa a conferência ver que a parede fina de agora é a que já existia.

use super::{
    Forma, Formula, Passo, Valores,
    gerar::{forma_de, lugares},
};
use crate::{Malha, conferencia::Levada};
use glam::DAffine3;

/// Se a forma tem um sólido dela que se possa comparar. Marca na pele depende da casca.
fn tem_solido(p: &Passo) -> bool {
    !matches!(p.forma, Forma::NaPele { .. })
}

/// As partes que mudaram de lugar entre as duas fórmulas, uma por cópia. `posta` leva a malha
/// das medidas da peça para a cena, e `mundo` é o mesmo movimento. Parte que mudou de tamanho,
/// de nome, de ordem ou de quantidade fica de fora: a parede dela se mede como nova.
pub(super) fn levadas(
    [f, g]: [(&Formula, &Valores); 2],
    mundo: &DAffine3,
    posta: &dyn Fn(Malha) -> Malha,
) -> Result<Vec<Levada>, String> {
    let mut l = Vec::new();
    if f.0.passos.len() != g.0.passos.len() || f.0.erro_mm != g.0.erro_mm {
        return Ok(l);
    }
    let (ja, jb) = (f.0.jeito(f.1)?, g.0.jeito(g.1)?);
    let (ma, mb) = (*mundo * f.0.matriz(), *mundo * g.0.matriz());
    for (p, q) in f.0.passos.iter().zip(&g.0.passos) {
        if (&p.nome, p.faz) != (&q.nome, q.faz) || !tem_solido(p) || !tem_solido(q) {
            continue;
        }
        let (de, para) = (lugares(p, &ja)?, lugares(q, &jb)?);
        let mudou = |(a, b): &(&DAffine3, &DAffine3)| !(ma * **a).abs_diff_eq(mb * **b, 1e-9);
        if de.len() != para.len() || !de.iter().zip(&para).any(|x| mudou(&x)) {
            continue;
        }
        let forma = forma_de(q, &jb)?;
        if forma_de(p, &ja)? != forma {
            continue;
        }
        for (a, b) in de.iter().zip(&para).filter(mudou) {
            let mut m = forma.clone();
            let para = g.0.matriz() * *b;
            for p in &mut m.posicoes {
                let q = para.transform_point3(p.map(f64::from).into());
                *p = crate::obra::em_f32(q);
            }
            l.push(Levada {
                forma: posta(m),
                volta: ma * *a * (mb * *b).inverse(),
            });
        }
    }
    Ok(l)
}
