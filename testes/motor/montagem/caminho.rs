//! Etapa 7.6: a montagem em movimento. O que entra em linha reta passa, e o que está preso
//! é recusado, com o lugar em que bate.

use crate::{
    comum::recusou,
    entre::{cilindro, com, em, encaixe, sem},
};
use glam::DVec3;
use motor::{
    Cena, Objeto,
    caminho::{Como, Eixo, Giro, centro_de, desmontar, montar, sair, sair_girando, soltar},
    contrato::Uso,
    encaixe::Conferir,
    formas,
};

fn rigor() -> Conferir {
    Uso::padrao().unwrap().encaixes.conferir
}

#[test]
fn pino_sai_do_furo_por_cima() {
    let s = sair(&encaixe(0.3), 1, &[0, 1], DVec3::Z, None, &rigor()).unwrap();
    assert!(s.sai && s.batidas.is_empty(), "{s:?}");
    assert!(s.caminho[0][2] > 14.0 && s.caminho[0][0] == 0.0);
    assert!(s.em_texto().contains("pino entra e sai por"));
    // Sem folga nenhuma ele ainda sai: encostar não é bater.
    let s = sair(&encaixe(0.0), 1, &[0], DVec3::Z, None, &rigor()).unwrap();
    assert!(s.sai, "{s:?}");
    // De lado, não.
    let lado = [DVec3::X * 40.0];
    let s = sair(&encaixe(0.3), 1, &[0], DVec3::Z, Some(&lado), &rigor()).unwrap();
    assert!(!s.sai);
    let b = &s.batidas[0];
    assert!((b.andou_mm - 0.3).abs() < 0.05, "{b:?}");
    assert!((b.ponto[0] - 3.3).abs() < 0.05 && b.area_mm2 > 10.0);
}

/// Uma bola dentro de uma caixa com uma janela menor do que ela.
fn presa() -> Cena {
    let oca = sem(
        &formas::cubo(20.0),
        &em(formas::cubo(16.0), [0.0, 0.0, 2.0]),
    );
    let oca = sem(&oca, &cilindro(4.0, 15.0, 25.0));
    let mut c = Cena::de("caixa", oca);
    let bola = formas::esfera([0.0, 0.0, 10.0], 6.0, 3);
    c.objetos.push(Objeto::novo("bola", bola));
    c
}

#[test]
fn peca_presa_nao_da_para_instalar() {
    let s = sair(&presa(), 1, &[0], DVec3::Z, None, &rigor()).unwrap();
    assert!(!s.sai && s.caminho.is_empty());
    let t = s.em_texto();
    assert!(t.contains("bola NÃO dá para instalar em linha reta"), "{t}");
    assert!(t.contains("batendo em caixa"), "{t}");
    // E a caixa também não sai em volta da bola.
    assert!(
        !sair(&presa(), 0, &[1], DVec3::Z, None, &rigor())
            .unwrap()
            .sai
    );
}

/// Um bloco com um L por dentro: o cubo entra de lado e depois desce.
#[test]
fn caminho_com_curva_vale_quando_dizem_qual() {
    let l = em(formas::caixa(6.0, 6.0, 12.0), [0.0, 0.0, 4.0]);
    let saida = em(formas::caixa(20.0, 6.0, 6.0), [10.0, 0.0, 10.0]);
    let bloco = sem(&sem(&formas::caixa(20.0, 20.0, 20.0), &l), &saida);
    let mut c = Cena::de("bloco", bloco);
    let cubo = em(formas::cubo(5.0), [0.0, 0.0, 4.5]);
    c.objetos.push(Objeto::novo("cubo", cubo));
    assert!(!sair(&c, 1, &[0], DVec3::Z, None, &rigor()).unwrap().sai);
    let l = [DVec3::Z * 6.0, DVec3::X * 40.0];
    let s = sair(&c, 1, &[0], DVec3::Z, Some(&l), &rigor()).unwrap();
    assert!(s.sai && s.caminho.len() == 2, "{s:?}");
    assert!(s.em_texto().contains(" e "));
    // Subindo pouco, bate no segundo trecho, e a conta soma os dois.
    let l = [DVec3::Z * 2.0, DVec3::X * 40.0];
    let s = sair(&c, 1, &[0], DVec3::Z, Some(&l), &rigor()).unwrap();
    assert!((s.batidas[0].andou_mm - 2.5).abs() < 0.05, "{s:?}");
}

#[test]
fn a_ordem_da_montagem_importa() {
    let mut c = encaixe(0.3);
    let tampa = em(formas::caixa(20.0, 20.0, 5.0), [0.0, 0.0, 18.2]);
    c.objetos.push(Objeto::novo("tampa", tampa));
    let certo = montar(&c, &[0, 1, 2], DVec3::Z, &rigor()).unwrap();
    assert!(certo.len() == 2 && certo.iter().all(|s| s.sai));
    // Com a tampa posta antes, o pino não entra mais.
    let errado = montar(&c, &[0, 2, 1], DVec3::Z, &rigor()).unwrap();
    assert!(errado[0].sai && !errado[1].sai);
}

#[test]
fn pedido_sem_sentido_e_recusado() {
    let c = encaixe(0.3);
    recusou(
        sair(&c, 1, &[0], DVec3::ZERO, None, &rigor()),
        "eixo da montagem é nulo",
    );
    recusou(
        sair(&c, 1, &[0], DVec3::Z, Some(&[]), &rigor()),
        "trechos com algum tamanho",
    );
    // Sozinha, não há em que bater.
    assert!(sair(&c, 1, &[1], DVec3::Z, None, &rigor()).unwrap().sai);
}

/// Sem dizer a ordem, ele a acha: a tampa se põe por último.
#[test]
fn a_ordem_de_montar_se_acha_sozinha() {
    let mut c = encaixe(0.3);
    let tampa = em(formas::caixa(20.0, 20.0, 5.0), [0.0, 0.0, 18.2]);
    c.objetos.insert(1, Objeto::novo("tampa", tampa));
    let (ordem, presas) = desmontar(&c, &[0, 1, 2], DVec3::Z, &rigor()).unwrap();
    let nomes: Vec<&str> = ordem.iter().map(|s| s.peca.as_str()).collect();
    assert!(presas.is_empty() && nomes.len() == 2);
    assert_eq!(nomes[1], "tampa");
    // A bola nunca sai da caixa: as duas ficam presas uma na outra.
    let (ordem, presas) = desmontar(&presa(), &[0, 1], DVec3::Z, &rigor()).unwrap();
    assert!(ordem.is_empty() && presas.len() == 2);
}

/// Item 8.50: um tubo com três dentes para dentro, e um miolo com três abas para fora. De cima
/// as abas passam entre os dentes; giradas, ficam presas embaixo deles.
fn baioneta(grossura: f64) -> [motor::Malha; 2] {
    let setor = |r: [f64; 2], z: [f64; 2], em: f64, abre: f64| {
        let n = 12;
        let mut m = motor::Malha::default();
        for k in 0..=n {
            let a = (em + abre * (f64::from(k) / f64::from(n) - 0.5)).to_radians();
            for (r, z) in [(r[0], z[0]), (r[1], z[0]), (r[1], z[1]), (r[0], z[1])] {
                m.posicoes
                    .push([r * a.cos(), r * a.sin(), z].map(|c| c as f32));
            }
        }
        for k in 0..n as u32 {
            for i in 0..4 {
                let (a, b) = (4 * k + i, 4 * k + (i + 1) % 4);
                m.triangulos.extend([[a, b + 4, b], [a, a + 4, b + 4]]);
            }
        }
        let f = 4 * n as u32;
        m.triangulos
            .extend([[0, 1, 2], [0, 2, 3], [f, f + 2, f + 1], [f, f + 3, f + 2]]);
        m
    };
    let mut casa = sem(&cilindro(14.0, 0.0, 10.0), &cilindro(12.0, -1.0, 11.0));
    let mut miolo = cilindro(9.0, 0.0, 14.0);
    for k in 0..3 {
        let volta = 120.0 * f64::from(k);
        casa = com(&casa, &setor([10.0, 12.5], [7.0, 9.0], volta, 55.0));
        miolo = com(
            &miolo,
            &setor([8.5, 11.5], [6.8 - grossura, 6.8], volta, 50.0),
        );
    }
    [casa, miolo]
}

#[test]
fn baioneta_sai_girando_o_bastante() {
    let [casa, miolo] = baioneta(2.0);
    let prova = |graus: f64| {
        let como = Como::Baioneta { graus };
        let nomes = ["casa", "miolo"];
        let l = [&casa, &miolo];
        soltar(nomes, l, DVec3::Z, None, (como, None), &rigor())
            .unwrap()
            .unwrap()
    };
    let s = prova(60.0);
    assert!(s.sai && s.giro_graus.unwrap().abs() == 60.0, "{s:?}");
    assert!(
        s.em_texto().contains("girando") && s.mao.is_none(),
        "{}",
        s.em_texto()
    );
    // Para cima os dentes seguram. Para baixo a casa é aberta, mas a peça precisa de uma saída só.
    let cima = Giro {
        eixo: Eixo {
            ponto: DVec3::ZERO,
            direcao: DVec3::Z,
        },
        como: Como::Baioneta { graus: 30.0 },
        mao: None,
    };
    let mut c = Cena::de(
        "casa",
        com(
            &casa,
            &sem(&cilindro(14.0, -2.0, 1.0), &cilindro(12.0, -0.5, 2.0)),
        ),
    );
    c.objetos.push(Objeto::novo("miolo", miolo.clone()));
    let s = sair_girando(&c, 1, &[0], &cima, &rigor()).unwrap();
    assert!(!s.sai, "{s:?}");
    let t = s.em_texto();
    assert!(
        t.contains("NÃO dá para instalar girando") && t.contains("30° de giro"),
        "{t}"
    );
    let como = Como::Baioneta { graus: 60.0 };
    assert!(
        sair_girando(&c, 1, &[0], &Giro { como, ..cima }, &rigor())
            .unwrap()
            .sai
    );
    let como = Como::Baioneta { graus: 0.0 };
    recusou(
        sair_girando(&c, 1, &[0], &Giro { como, ..cima }, &rigor()),
        "algum tamanho",
    );
}

#[test]
fn centro_so_de_peca_redonda() {
    let c = centro_de(&em(cilindro(5.0, 0.0, 3.0), [7.0, -2.0, 1.0]), DVec3::Z).unwrap();
    assert!((c - DVec3::new(7.0, -2.0, 0.0)).length() < 0.05, "{c}");
    let quadrado = formas::caixa(10.0, 10.0, 3.0);
    assert!(centro_de(&quadrado, DVec3::Z).is_none());
    let como = (Como::Baioneta { graus: 60.0 }, None);
    let l = [&quadrado, &quadrado];
    assert!(
        soltar(["a", "b"], l, DVec3::Z, None, como, &rigor())
            .unwrap()
            .is_none()
    );
}
