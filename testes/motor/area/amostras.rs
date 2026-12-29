//! Passo 4.11: a área continua no lugar quando a malha é trocada, e o que mudou de
//! lugar é marcado.

use crate::comum::blocos;
use motor::{
    Cena, Malha,
    amostras::{Amostras, Rotulos},
    formas,
    pele::Pele,
};

fn peles(c: &Cena) -> Vec<Pele<'_>> {
    c.malhas().map(Pele::nova).collect()
}

/// 2 na metade da direita da figura, 5 na outra.
fn metades(c: &Cena) -> Rotulos {
    let l = c.malhas().map(|m| {
        let x = |f: usize| m.cantos(f).iter().map(|p| p[0]).sum::<f64>();
        let qual = |f| if x(f) < 0.0 { 2 } else { 5 };
        (0..m.triangulos.len()).map(qual).collect()
    });
    l.collect()
}

/// Quanto das faces ficou com o dono certo.
fn certas(a: &Rotulos, b: &Rotulos) -> f64 {
    let l = || a.iter().flatten().zip(b.iter().flatten());
    l().filter(|(a, b)| a == b).count() as f64 / l().count() as f64
}

fn bola(divisoes: u32) -> Cena {
    Cena::de("Figura", formas::esfera([0.0, 0.0, 10.0], 10.0, divisoes))
}

#[test]
fn na_mesma_malha_volta_igual() {
    let c = bola(4);
    let (p, r) = (peles(&c), metades(&c));
    let a = Amostras::tirar(&c, &p, &r);
    assert!(a.quantas() > 100);
    let achou = a.achar(&c, &p);
    assert_eq!(achou.rotulos, r);
    assert!(!achou.saiu.iter().flatten().any(|s| *s));
    assert_eq!(achou.escala, None);
}

#[test]
fn sobrevive_a_troca_de_malha() {
    let c = bola(4);
    let a = Amostras::tirar(&c, &peles(&c), &metades(&c));
    for outra in [bola(5), Cena::de("Figura", formas::malha_irregular())] {
        let achou = a.achar(&outra, &peles(&outra));
        let pct = certas(&achou.rotulos, &metades(&outra));
        assert!(pct > 0.97, "{pct}");
        let saiu = achou.saiu.iter().flatten().filter(|s| **s).count();
        assert!(saiu * 20 < outra.triangulos(), "{saiu} faces fora do lugar");
    }
}

#[test]
fn face_grande_vale_na_malha_fina() {
    // Um cubo de 12 triângulos trocado por outro de cubinhos de 1 mm.
    let grosso = Cena::de("Figura", formas::cubo(20.0));
    let fino = Cena::de("Figura", blocos([-10, -10, 0], [10, 10, 20], &|_| true));
    let topo = |c: &Cena| -> Rotulos {
        let p = Pele::nova(&c.objetos[0].malha);
        vec![
            (0..p.faces() as u32)
                .map(|f| u32::from(p.centro(f).z > 19.9))
                .collect(),
        ]
    };
    let a = Amostras::tirar(&grosso, &peles(&grosso), &topo(&grosso));
    let achou = a.achar(&fino, &peles(&fino));
    assert_eq!(achou.rotulos, topo(&fino));
    assert!(!achou.saiu.iter().flatten().any(|s| *s));
}

#[test]
fn a_figura_inteira_maior_leva_a_area_junto() {
    let c = bola(4);
    let a = Amostras::tirar(&c, &peles(&c), &metades(&c));
    let mut maior = c.clone();
    for p in &mut maior.objetos[0].malha.posicoes {
        *p = [p[0] * 1.5, p[1] * 1.5, p[2] * 1.5];
    }
    let achou = a.achar(&maior, &peles(&maior));
    assert_eq!(achou.rotulos, metades(&maior));
    assert!(achou.escala.is_some_and(|e| (e[0] - 1.5).abs() < 1e-3));
    assert!(!achou.saiu.iter().flatten().any(|s| *s));
}

#[test]
fn o_que_saiu_do_lugar_e_marcado() {
    let c = Cena::de("Figura", blocos([0, 0, 0], [20, 10, 10], &|_| true));
    let a = Amostras::tirar(&c, &peles(&c), &metades(&c));
    let mut outra = c.clone();
    // Só o topo, longe das beiradas, sobe 1 mm.
    for p in &mut outra.objetos[0].malha.posicoes {
        if p[2] == 10.0 && (3.0..=17.0).contains(&p[0]) && (3.0..=7.0).contains(&p[1]) {
            p[2] = 11.0;
        }
    }
    let p = peles(&outra);
    let achou = a.achar(&outra, &p);
    for f in 0..p[0].faces() as u32 {
        let c = p[0].centro(f);
        assert_eq!(achou.saiu[0][f as usize], c.z > 10.4, "{c}");
    }
}

#[test]
fn trocar_so_mexe_em_quem_mudou() {
    let c = bola(3);
    let (p, mut r) = (peles(&c), metades(&c));
    let mut a = Amostras::tirar(&c, &p, &r);
    for (f, dono) in r[0].iter_mut().enumerate() {
        if *dono == 5 && c.objetos[0].malha.cantos(f)[0][2] > 10.0 {
            *dono = 7;
        }
    }
    a.trocar(&c, &p, &r, &|n| n == 5 || n == 7);
    assert_eq!(a.achar(&c, &p).rotulos, r);
    // Peça que não havia: cada face dela vai para a amostra mais perto.
    let mut duas = c.clone();
    let nova = formas::esfera([0.0, 0.0, 30.0], 2.0, 1);
    duas.objetos
        .push(motor::Objeto::novo("Figura.chapeu", nova));
    let achou = a.achar(&duas, &peles(&duas));
    assert_eq!(achou.rotulos.len(), 2);
    assert!(achou.saiu[1].iter().all(|s| *s), "ela não estava lá");
}

#[test]
fn vai_para_o_arquivo_e_volta() {
    let c = bola(3);
    let (p, r) = (peles(&c), metades(&c));
    let a = Amostras::tirar(&c, &p, &r);
    let t = serde_json::to_string(&a).unwrap();
    let volta: Amostras = serde_json::from_str(&t).unwrap();
    assert_eq!(volta, a, "gravar não pode mudar nada");
    assert_eq!(volta.achar(&c, &p).rotulos, r);
    let mut v: serde_json::Value = serde_json::from_str(&t).unwrap();
    for ruim in ["%%%", "AAAA"] {
        v["lista"] = ruim.into();
        assert!(serde_json::from_value::<Amostras>(v.clone()).is_err());
    }
}

#[test]
fn sem_amostra_ninguem_e_dono() {
    let vazia = Cena::de("Figura", Malha::default());
    let a = Amostras::tirar(&vazia, &peles(&vazia), &vec![vec![]]);
    let c = bola(1);
    let achou = a.achar(&c, &peles(&c));
    assert!(achou.rotulos[0].iter().all(|r| *r == u32::MAX));
    assert!(achou.saiu[0].iter().all(|s| *s));
}
