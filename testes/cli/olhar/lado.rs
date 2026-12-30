//! Itens 8.63 e 8.64: a imagem de antes e depois, com o close, as peças afastadas e sem sombra.

use crate::{
    julgar::comparar,
    olhar::lado::{Jeito, antes_e_depois, lado_a_lado},
    pedir::pedir,
    problemas::consertar,
    testes::{agulha, bola, boneco, comum::Pasta, crescer, diz, mover},
    ver::render,
};
use motor::{Cena, Material, Objeto, formas, tela::Tela};
use std::path::Path;

fn abrir(a: &str) -> Tela {
    Tela::ler(Path::new(a)).unwrap()
}

/// As linhas da imagem, de três vistas cada, pela altura de uma imagem só de antes e depois.
fn desenhar(p: &Pasta, antes: &Cena, depois: &Cena) -> usize {
    let a = p.em("a.png");
    let r = antes_e_depois([antes.clone(), depois.clone()], Path::new(&a), false).unwrap();
    diz(&r, &["imagem ", "a.png"]);
    abrir(&a).altura
}

#[test]
fn cabe_a_maior_figura() {
    let p = Pasta::nova("lado-a-lado");
    let s = p.em("s.png");
    let l = vec![
        ("antes".into(), agulha(5.0)),
        ("depois".into(), agulha(10.0)),
    ];
    lado_a_lado(l, Path::new(&s), Jeito::default()).unwrap();
    let img = abrir(&s);
    assert!(
        img.janelas.is_empty(),
        "sem arquivo por trás, `ponto` não abre"
    );
    // A figura é cinza e o fundo, quase branco: nada escuro encosta na beirada de
    // baixo, que é da linha da figura maior.
    let ultima = &img.pontos[(img.altura - 2) * img.largura..];
    assert!(ultima.iter().all(|c| c[0] > 215), "a figura saiu cortada");
}

#[test]
fn mudanca_pequena_ganha_close_e_peca_nova_aparece_afastada() {
    let p = Pasta::nova("lado-ajuda");
    let cena = bola(10.0);
    let duas = desenhar(&p, &cena, &mover_tudo(&cena));
    // Um carocinho novo na mesma peça: mais duas linhas, de perto.
    let mut perto = cena.clone();
    let caroco = mover(formas::cubo(1.0), [0.0, -10.5, 10.0]);
    perto.objetos[0].malha = formas::juntar(&[perto.objetos[0].malha.clone(), caroco.clone()]);
    let quatro = desenhar(&p, &cena, &perto);
    assert!(quatro > duas + 900, "{quatro} e {duas}");
    // Numa peça só dela, mais uma linha com as duas afastadas.
    let mut pecas = cena.clone();
    pecas.objetos.push(Objeto::novo("caroço", caroco));
    let cinco = desenhar(&p, &cena, &pecas);
    assert!(cinco > quatro + 300, "{cinco} e {quatro}");
    // Sem nada mudado não há o que aproximar.
    assert_eq!(desenhar(&p, &cena, &cena), duas_iguais(&p, &cena));
}

#[test]
fn a_cor_que_muda_aparece_e_a_vista_olha_para_o_lado_dela() {
    let p = Pasta::nova("lado-cor");
    let cor = |cor| Material {
        nome: String::new(),
        cor,
        imagem: None,
    };
    let mut cena = bola(10.0);
    cena.materiais = vec![cor([0.5, 0.5, 0.5, 1.0]), cor([1.0, 0.0, 0.0, 1.0])];
    let m = &mut cena.objetos[0].malha;
    m.material = vec![0; m.triangulos.len()];
    let mut pintada = cena.clone();
    let m = &mut pintada.objetos[0].malha;
    // Um remendo à direita da figura: -X.
    for f in 0..m.triangulos.len() {
        let perto = |c: &[f64; 3]| c[0] < -9.0 && c[1].hypot(c[2] - 10.0) < 2.2;
        if m.cantos(f).iter().all(perto) {
            m.material[f] = 1;
        }
    }
    assert!(pintada.objetos[0].malha.material.contains(&1));
    let vermelhos = |t: &Tela, x: std::ops::Range<usize>| {
        let e = |c: &[u8; 3]| c[0] > 60 && u16::from(c[0]) > 2 * u16::from(c[1]);
        let l = t.pontos.chunks(t.largura);
        l.map(|l| l[x.clone()].iter().filter(|c| e(c)).count())
            .sum::<usize>()
    };
    let igual = desenhar(&p, &cena, &cena);
    let com = desenhar(&p, &cena, &pintada);
    assert!(
        com > igual + 900,
        "o remendo ganha um close: {com} e {igual}"
    );
    let t = abrir(&p.em("a.png"));
    // A vista do meio é a três quartos, do lado do remendo.
    assert!(vermelhos(&t, t.largura / 3..2 * t.largura / 3) > 500);
}

fn mover_tudo(c: &Cena) -> Cena {
    let mut c = c.clone();
    c.objetos[0].malha = mover(c.objetos[0].malha.clone(), [0.0, 0.0, 1.0]);
    c
}

fn duas_iguais(p: &Pasta, c: &Cena) -> usize {
    let a = p.em("b.png");
    let l = vec![("a".into(), c.clone()), ("b".into(), c.clone())];
    lado_a_lado(l, Path::new(&a), Jeito::default()).unwrap();
    abrir(&a).altura
}

#[test]
fn sem_sombra_deixa_claro_o_que_ficava_no_escuro() {
    let p = Pasta::nova("lado-sombra");
    // Uma aba larga em cima de um pescoço: de frente, ela faz sombra nele.
    let aba = mover(formas::caixa(30.0, 30.0, 2.0), [0.0, 0.0, 20.0]);
    let c = Cena::de("x", formas::juntar(&[formas::caixa(8.0, 8.0, 21.0), aba]));
    let f = crate::testes::gravar(&p, "x.mixer", &c);
    let claro = |t: &Tela| t.pontos.iter().map(|c| u64::from(c[0])).sum::<u64>();
    let (a, b) = (p.em("a.png"), p.em("b.png"));
    render(&[&f, &a, "--vistas=frente"]).unwrap();
    render(&[&f, &b, "--vistas=frente", "--sem-sombra"]).unwrap();
    assert!(claro(&abrir(&b)) > claro(&abrir(&a)) + 1000);
}

#[test]
fn o_pedido_e_o_comparar_desenham() {
    let p = Pasta::nova("lado-pedido");
    let t = boneco(&p);
    let (a, b) = (p.em("a.png"), p.em("b.png"));
    let r = pedir(&[&t, "mover", "tudo", "z=1", "--simular", "--imagem", &a]).unwrap();
    diz(&r, &["só simulei", "imagem "]);
    let r = pedir(&[&t, "mover", "tudo", "z=1", "--sem-sombra", "--imagem", &b]).unwrap();
    diz(&r, &["v00 → v01", "imagem "]);
    assert_eq!(abrir(&a).largura, abrir(&b).largura);
    // Recusado não deixa imagem de um depois que não existe.
    let c = p.em("c.png");
    assert!(pedir(&[&t, "mover", "tudo", "z=9999", "--imagem", &c]).is_err());
    assert!(!Path::new(&c).exists());
    crescer(&t, 1.2);
    let d = p.em("d.png");
    diz(
        &comparar(&[&t, "--imagem", &d, "--sem-sombra"]).unwrap(),
        &["imagem "],
    );
    // Sem conserto feito, também não.
    let _ = consertar(&[&t, "seguros", "--imagem", &c]);
    assert!(!Path::new(&c).exists());
}
