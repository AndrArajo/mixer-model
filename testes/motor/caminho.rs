//! Etapa 7.6: a montagem em movimento. O que entra em linha reta passa, e o que está preso
//! é recusado, com o lugar em que bate.

use crate::{
    comum::recusou,
    entre::{cilindro, em, encaixe, sem},
};
use glam::DVec3;
use motor::{
    Cena, Objeto,
    caminho::{desmontar, montar, sair},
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
