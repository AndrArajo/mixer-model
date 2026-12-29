//! Etapa 7.2: os cortadores saem da área de cada peça e `separar_pecas` os aceita.

use crate::{
    comum::{Pasta, blocos, recusou},
    oficina::{abertos, caixa, fazer, ruins},
};
use glam::DVec3;
use motor::{
    Cena,
    cortador::{cortadores, solido},
};
use serde_json::json;

#[test]
fn a_bola_vira_solido_fechado() {
    let bola = |p: DVec3| 5.0 - p.length();
    let caixa = [DVec3::splat(-8.0), DVec3::splat(8.0)];
    let m = solido(&bola, caixa, 0.5).unwrap();
    assert_eq!((abertos(&m), ruins(&m)), (0, 0));
    let v = m.medir().volume;
    assert!((v - 523.6).abs() < 6.0, "{v}");
    // Quando a forma passa da caixa, a caixa fecha.
    let m = solido(&|p| 5.0 - p.x.abs(), caixa, 0.5).unwrap();
    assert_eq!(abertos(&m), 0);
    let v = m.medir().volume;
    assert!((v - 2560.0).abs() < 40.0, "{v}");
    recusou(solido(&|_| -1.0, caixa, 0.5), "não tem espaço nenhum");
    recusou(solido(&bola, caixa, 0.01), "use um passo maior");
}

#[test]
fn cortadores_separam_a_base_com_a_folga_pedida() {
    let p = Pasta::nova("cortador");
    let m = blocos([-10, -10, 0], [10, 10, 24], &|[x, y, z]| {
        z < 8 || (x.abs() < 6 && y.abs() < 6)
    });
    let meio = |f: usize| m.cantos(f).iter().map(|c| c[2]).sum::<f64>() / 3.0;
    let n = m.triangulos.len();
    let base: Vec<bool> = (0..n).map(|f| meio(f) <= 8.0).collect();
    let alto: Vec<bool> = (0..n).map(|f| meio(f) > 16.0).collect();
    let c = cortadores(&m, Some(&base), Some(&alto), 0.4, 1.0).unwrap();
    let nomes: Vec<&str> = c.sem.iter().map(|x| x.0).collect();
    assert_eq!(nomes, ["A_base", "A_resto", "P"]);
    assert!(c.sem.iter().all(|(_, m)| abertos(m) == 0));
    let arq = p.0.join("cortes.npz");
    c.gravar(&arq).unwrap();
    let cena = Cena::de("Figura", m.clone());
    let q = json!({"cortadores_npz": arq, "folga_mm": 0.4});
    let d = fazer(&cena, "separar_pecas", &q).unwrap();
    assert_eq!(d.objetos.len(), 3);
    let total: f64 = (0..3).map(|i| d.malha_no_lugar(i).medir().volume).sum();
    let era = m.medir().volume;
    assert!(total < era && total > era - 100.0, "{total} de {era}");
    assert!(caixa(&d, 1)[1][2] < 8.5);
    recusou(cortadores(&m, None, None, 0.0, 1.0), "diga a área da base");
    let tudo = vec![true; n];
    recusou(
        cortadores(&m, Some(&tudo), None, 0.0, 1.0),
        "uma das áreas está vazia",
    );
}
