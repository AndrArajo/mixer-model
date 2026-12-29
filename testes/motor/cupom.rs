//! Etapa 7.7: o cupom sai com uma folga em cada furo e o número delas, pronto para imprimir.

use crate::{
    comum::{consta, recusou},
    entre::{cilindro, em, encaixe},
    oficina::{abertos, caixa, ruins},
};
use glam::DVec3;
use motor::{
    Arvore, Cena, Malha, Objeto,
    analise::analisar,
    contrato::Uso,
    cupom::{Cupom, De, em_pe, fatia, montar},
    formas,
};

fn uso() -> Uso {
    Uso::padrao().unwrap()
}

/// Fechado, inteiro, na mesa e sem nada que a revisão recuse.
fn imprime(c: &Cena) {
    for (i, o) in c.objetos.iter().enumerate() {
        assert_eq!((abertos(&o.malha), ruins(&o.malha)), (0, 0), "{}", o.nome);
        assert!(caixa(c, i)[0][2].abs() < 1e-4, "{} fora da mesa", o.nome);
    }
    let (r, _) = analisar(c, "fdm").unwrap();
    let finas = r.pecas.iter().map(|p| &p.parede.regioes_finas);
    assert_eq!(
        r.impede,
        Vec::<String>::new(),
        "{:?}",
        finas.collect::<Vec<_>>()
    );
}

/// O raio de cada furo, medido de lado a lado a 1 mm da boca.
fn raios(c: &Cupom, passo: f64, meio: f64) -> Vec<f64> {
    let a = Arvore::nova(&c.cena.objetos[0].malha);
    let topo = caixa(&c.cena, 0)[1][2];
    let alto = topo - uso().encaixes.cupom.relevo_mm - 1.0;
    (0..c.folgas.len())
        .map(|k| {
            let o = DVec3::new(meio + passo * k as f64, 0.001, alto);
            a.raio(o, DVec3::X, 50.0).unwrap().distancia
        })
        .collect()
}

#[test]
fn cupom_do_pino_tem_tres_folgas() {
    let c = montar(&De::Pino, None, &uso()).unwrap();
    assert_eq!(c.folgas, [0.2, 0.3, 0.4]);
    let nomes: Vec<&str> = c.cena.objetos.iter().map(|o| o.nome.as_str()).collect();
    assert_eq!(nomes, ["Cupom.furos", "Cupom.macho"]);
    // Do meio de um furo ao do outro: o pino de 5, a margem de 4 e a maior folga.
    let r = raios(&c, 5.0 + 4.0 + 0.4, 0.0);
    for (r, f) in r.iter().zip([0.2, 0.3, 0.4]) {
        assert!((r - 2.5 - f).abs() < 0.01, "{r} para {f}");
    }
    imprime(&c.cena);
    // Pequeno: imprime em minutos.
    let [a, b] = caixa(&c.cena, 0);
    assert!(b[0] - a[0] < 40.0 && b[1] - a[1] < 25.0 && b[2] < 8.0);
    // As duas peças ficam separadas na mesa.
    assert!(caixa(&c.cena, 1)[0][1] > b[1] + 1.0);
}

#[test]
fn folga_pedida_na_hora_e_na_configuracao() {
    let c = montar(&De::Pino, Some(&[0.1, 0.25]), &uso()).unwrap();
    let r = raios(&c, 5.0 + 4.0 + 0.25, 0.0);
    assert!((r[0] - 2.6).abs() < 0.01 && (r[1] - 2.75).abs() < 0.01);
    let mut u = uso();
    u.encaixes.cupom.folgas_mm = vec![0.5];
    u.encaixes.pino.diametro_mm = 7.0;
    let c = montar(&De::Pino, None, &u).unwrap();
    assert!((raios(&c, 0.0, 0.0)[0] - 4.0).abs() < 0.01);
    recusou(montar(&De::Pino, Some(&[]), &uso()), "de 1 a 9 folgas");
    recusou(montar(&De::Pino, Some(&[5.0]), &uso()), "de 0 a 2 mm");
}

/// A saliência de verdade da peça, com a forma dela, vira o macho e os furos.
#[test]
fn cupom_da_fatia_da_figura() {
    let mut c = encaixe(0.3);
    c.objetos[1].malha = em(formas::caixa(6.0, 4.0, 8.0), [0.0, 0.0, 4.5]);
    // Uma lasca por perto, que não encosta no contato, fica de fora.
    let lasca = em(formas::cubo(1.0), [5.0, 5.0, 5.0]);
    c.objetos[1].malha = formas::juntar(&[c.objetos[1].malha.clone(), lasca]);
    let de = |eixo: DVec3, lado_mm: f64| De::Peca {
        cena: &c,
        peca: 1,
        // A peça entra de cima para baixo: o contato é em cima, a 10 mm.
        centro: DVec3::Z * 10.0,
        eixo,
        lado_mm,
    };
    let r = montar(&de(DVec3::NEG_Z, 14.0), None, &uso()).unwrap();
    imprime(&r.cena);
    let furos = Arvore::nova(&r.cena.objetos[0].malha);
    // O macho tem 6 × 4 × 5,5: cada furo é isso mais a folga por lado.
    let [a, b] = caixa(&r.cena, 1);
    assert!((b[2] - 7.5).abs() < 0.01, "2 de base e 5,5 de macho: {b:?}");
    assert!(b[0] - a[0] > 12.0);
    let topo = caixa(&r.cena, 0)[1][2] - 0.6 - 1.0;
    let passo = |lado: f64| lado + 4.0 + 0.4;
    let mede = |k: usize, d: DVec3, lado: f64| {
        let o = DVec3::new(passo(lado) * k as f64, 0.0, topo);
        furos.raio(o, d, 40.0).map(|b| b.distancia)
    };
    // Qual dos dois lados ficou em X depende do eixo: vale o que a malha tem.
    let lado = if mede(0, DVec3::X, 6.0).unwrap() > 2.9 {
        6.0
    } else {
        4.0
    };
    for (k, f) in [0.2, 0.3, 0.4].into_iter().enumerate() {
        let x = mede(k, DVec3::X, lado).unwrap();
        assert!((x - lado / 2.0 - f).abs() < 0.03, "{x} para {f}");
    }
    recusou(
        montar(&de(DVec3::ZERO, 14.0), None, &uso()),
        "eixo do encaixe é nulo",
    );
    let fora = De::Peca {
        cena: &c,
        peca: 1,
        centro: DVec3::Z * 40.0,
        eixo: DVec3::Z,
        lado_mm: 5.0,
    };
    recusou(
        montar(&fora, None, &uso()),
        "não há nada da peça desse lado",
    );
}

#[test]
fn cupom_dos_pinos_em_pe() {
    let c = em_pe(&uso()).unwrap();
    assert_eq!(c.folgas, [5.0, 6.0, 8.0, 10.0]);
    let m = &c.cena.objetos[0].malha;
    assert_eq!((abertos(m), ruins(m)), (0, 0));
    let a = Arvore::nova(m);
    for (k, d) in c.folgas.iter().enumerate() {
        let o = DVec3::new(14.0 * k as f64, 0.0, 4.0);
        let r = a.raio(o, DVec3::X, 50.0).unwrap().distancia;
        assert!((r - d / 2.0).abs() < 0.01);
    }
    // Eles são finos de propósito, e a análise avisa.
    let (r, _) = analisar(&c.cena, "fdm").unwrap();
    consta(&r.avisos, "pino");
    let mut u = uso();
    u.encaixes.cupom.em_pe_mm = vec![];
    recusou(em_pe(&u), "em_pe_mm leva de 1 a 9");
}

#[test]
fn fatia_corta_as_pecas_e_fecha() {
    let mut c = encaixe(0.3);
    let longe: Malha = em(cilindro(1.0, 0.0, 3.0), [50.0, 0.0, 0.0]);
    c.objetos.push(Objeto::novo("longe", longe));
    let f = fatia(&c, DVec3::new(-6.0, -6.0, 3.0), DVec3::new(6.0, 6.0, 9.0)).unwrap();
    assert_eq!(f.objetos.len(), 2, "a de longe não vem");
    for (i, o) in f.objetos.iter().enumerate() {
        assert_eq!(abertos(&o.malha), 0);
        let [a, b] = caixa(&f, i);
        assert!(a[2] > 2.999 && b[2] < 9.001 && b[0] < 6.001);
    }
    recusou(
        fatia(&c, DVec3::splat(90.0), DVec3::splat(95.0)),
        "não há nada nessa caixa",
    );
}
