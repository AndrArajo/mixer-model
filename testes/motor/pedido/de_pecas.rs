//! Itens 8.59, 8.60 e 8.82: passar um pedaço para outra peça, ligar um pedaço solto, deitar a
//! peça na mesa, e o aviso do pedaço que ficou de fora da área.

use crate::{
    comum::{AZUL, BEGE, Pasta, VERMELHO, blocos, consta, pintar},
    entre::em,
    pedir::Balcao,
};
use glam::DVec3;
use motor::{
    Cena, Malha, Objeto,
    camadas::Config,
    conferencia::{Regras, conferir},
    contrato::Dado,
    esquecida::esquecida,
    formas,
    mapa::Mapa,
    regiao::{Forma, Regiao, Regioes},
    seguir::Seguida,
    terreno::Terreno,
    zona::Alcance,
};
use std::collections::BTreeMap;

fn caixa(min: [f64; 3], max: [f64; 3]) -> Regiao {
    Regiao::nova(Forma::Caixa { min, max })
}

fn regioes(l: &[(&str, Regiao)]) -> Regioes {
    l.iter()
        .map(|(n, r)| ((*n).to_owned(), r.clone()))
        .collect()
}

fn cena(l: Vec<(&str, Malha)>) -> Cena {
    Cena {
        objetos: l.into_iter().map(|(n, m)| Objeto::novo(n, m)).collect(),
        ..Cena::default()
    }
}

fn balcao(nome: &str, c: &Cena, r: &[(&str, Regiao)]) -> Balcao {
    Balcao::com(Pasta::nova(nome), c, &Config::padrao(), &regioes(r))
}

#[track_caller]
fn faz(b: &mut Balcao, linha: &str) -> Seguida {
    let r = b.seguir(linha).unwrap_or_else(|e| panic!("{linha}: {e}"));
    assert_eq!(r.recusa, None, "{linha}");
    r
}

#[track_caller]
fn nega(b: &mut Balcao, linha: &str, motivo: &str) -> Vec<String> {
    let r = b.seguir(linha).unwrap_or_else(|e| panic!("{linha}: {e}"));
    let r = r.recusa.unwrap_or_else(|| panic!("devia recusar {linha}"));
    assert!(r.motivo.contains(motivo), "esperava {motivo}: {r:?}");
    r.saidas
}

fn volume(b: &Balcao, nome: &str) -> f64 {
    let c = b.s.cena();
    c.objetos[c.peca(nome).unwrap()].malha.medir().volume
}

/// Um cubo de 20 com um cubinho de 4 solto, a 1 mm do alto dele, e outra peça ao lado.
fn com_solto() -> Cena {
    let corpo = blocos([-10, -10, 0], [10, 10, 20], &|_| true);
    let solto = em(blocos([-2, -2, 0], [2, 2, 4], &|_| true), [0.0, 0.0, 21.0]);
    let outra = em(blocos([-5, -5, 0], [5, 5, 10], &|_| true), [30.0, 0.0, 0.0]);
    cena(vec![
        ("Figura", formas::juntar(&[corpo, solto])),
        ("base", outra),
    ])
}

fn do_solto() -> [(&'static str, Regiao); 2] {
    [
        ("fio", caixa([-3.0, -3.0, 20.5], [3.0, 3.0, 26.0])),
        ("costado", caixa([-11.0, -11.0, -1.0], [-9.5, 11.0, 19.5])),
    ]
}

#[test]
fn o_pedaco_solto_muda_de_peca_sem_corte() {
    let mut b = balcao("pecas-passar", &com_solto(), &do_solto());
    let r = faz(&mut b, "em \"fio\": passar para=base");
    consta(&r.passos[0].valores, "sem corte");
    assert!((volume(&b, "base") - 1064.0).abs() < 1e-3);
    assert!((volume(&b, "Figura") - 8000.0).abs() < 1e-3);
    nega(&mut b, "em \"fio\": passar para=base", "já é de base");
    nega(&mut b, "em tudo: passar para=base", "não a figura inteira");
    nega(&mut b, "em \"costado\": passar para=nada", "nada");
}

#[test]
fn o_pedaco_preso_e_cortado_e_fundido_na_outra() {
    let coluna = blocos([-5, -5, 0], [5, 5, 20], &|_| true);
    let chapeu = em(blocos([-5, -5, 0], [5, 5, 6], &|_| true), [0.0, 0.0, 20.0]);
    let c = cena(vec![("Figura", coluna), ("chapeu", chapeu)]);
    let alto = ("alto", caixa([-6.0, -6.0, 12.0], [6.0, 6.0, 20.0]));
    let mut b = balcao("pecas-preso", &c, &[alto]);
    let r = faz(&mut b, "em \"alto\": passar peca=Figura para=chapeu");
    consta(&r.passos[0].valores, "corte reto na emenda");
    assert!(
        (volume(&b, "Figura") - 1200.0).abs() < 1.0,
        "{}",
        volume(&b, "Figura")
    );
    assert!(
        (volume(&b, "chapeu") - 1400.0).abs() < 1.0,
        "{}",
        volume(&b, "chapeu")
    );
    assert_eq!(b.s.cena().objetos.len(), 2);
}

/// O alto de uma coluna, com um braço fino que sai dele para um bloco que não é da área. O
/// corte reto passa por baixo do braço e levaria o bloco junto.
#[test]
fn o_corte_reto_que_levaria_o_braco_vira_corte_pela_borda() {
    let figura = blocos([-20, -20, 0], [40, 20, 26], &|[x, y, z]| {
        let coluna = x < 20 && z < 20;
        let braco = (20..25).contains(&x) && (-2..2).contains(&y) && z == 11;
        let bloco = x >= 25 && (-7..8).contains(&y) && z >= 11;
        coluna || braco || bloco
    });
    let base = em(blocos([0, 0, 0], [5, 5, 5], &|_| true), [90.0, 0.0, 0.0]);
    let c = cena(vec![("Figura", figura), ("base", base)]);
    let alto = ("alto", caixa([-21.0, -21.0, 10.0], [20.5, 21.0, 20.5]));
    let mut b = balcao("pecas-curvo", &c, &[alto]);
    // O corte deu certo: quem recusa é a emenda, porque as duas peças não se encostam.
    nega(
        &mut b,
        "em \"alto\": passar para=base aceitando parede \"teste\"",
        "não se encostam",
    );
}

/// A peça que recebe tem duas cascas no mesmo lugar, uma de cada cor. O pedaço chega com a cor
/// dele, e as que já estavam lá não mudaram.
#[test]
fn so_o_pedaco_que_chega_traz_cor_nova() {
    let cubo = |x: f64| em(formas::cubo(10.0), [x, 0.0, 0.0]);
    let faces = cubo(0.0).triangulos.len();
    // Cada peça com os lugares dos cubos dela e a cor de cada um.
    let monta = |pecas: &[(&str, &[f64], &[u16])]| {
        let malha = |x: &[f64]| formas::juntar(&x.iter().map(|&x| cubo(x)).collect::<Vec<_>>());
        let mut c = cena(pecas.iter().map(|p| (p.0, malha(p.1))).collect());
        pintar(&mut c, &[AZUL, BEGE, VERMELHO], &|_| 0);
        for (o, p) in c.objetos.iter_mut().zip(pecas) {
            o.malha.material = p.2.iter().flat_map(|&cor| vec![cor; faces]).collect();
        }
        c
    };
    let antes = monta(&[
        ("base", &[0.0, 0.0, 30.0], &[0, 1, 0]),
        ("pedaco", &[60.0], &[2]),
    ]);
    let ver = |cores: &[u16]| {
        let depois = monta(&[("base", &[0.0, 0.0, 30.0, 60.0], cores)]);
        let regras = Regras {
            zona: &Alcance::tudo(),
            travas: &BTreeMap::new(),
            altera: &[Dado::Pecas, Dado::Forma, Dado::Triangulos],
            mudanca_max_mm: 500.0,
            parede_min_mm: None,
        };
        conferir(&antes, &depois, &regras).motivos
    };
    assert_eq!(ver(&[0, 1, 0, 2]), Vec::<String>::new());
    // A cor do que já era da peça continua sem poder mudar.
    consta(&ver(&[0, 1, 2, 2]), "a cor mudou, sem isso estar declarado");
}

#[test]
fn o_pedaco_solto_fica_preso_por_um_cilindro() {
    let mut b = balcao("pecas-ligar", &com_solto(), &do_solto());
    let l = nega(
        &mut b,
        "em \"fio\": ligar a=Figura ate=0.5",
        "a mais de 0.5 mm",
    );
    consta(&l, "um valor maior em ate");
    nega(&mut b, "em \"costado\": ligar a=Figura", "já está presa");
    let r = faz(&mut b, "em \"fio\": ligar a=Figura diametro=2");
    consta(&r.passos[0].valores, "ligação de 1.00 mm");
    // Um cilindro de 2 mm por 1 mm de vão.
    let ganhou = volume(&b, "Figura") - 8064.0;
    assert!((2.8..3.3).contains(&ganhou), "{ganhou}");
    nega(&mut b, "em \"fio\": ligar a=Figura", "já está presa");
}

#[test]
fn ligar_uma_peca_inteira_faz_dela_parte_da_outra() {
    let corpo = blocos([-10, -10, 0], [10, 10, 20], &|_| true);
    let solto = em(blocos([-3, -3, 0], [3, 3, 6], &|_| true), [0.0, 0.0, 22.0]);
    let c = cena(vec![("Figura", corpo), ("brinco", solto)]);
    let r = [
        ("brinco todo", caixa([-4.0, -4.0, 21.0], [4.0, 4.0, 29.0])),
        ("as duas", caixa([-20.0, -20.0, -1.0], [20.0, 20.0, 40.0])),
    ];
    let mut b = balcao("pecas-ligar-inteira", &c, &r);
    let l = nega(
        &mut b,
        "em \"as duas\": ligar a=Figura",
        "passa por 2 peças",
    );
    consta(&l, "peca=brinco");
    nega(
        &mut b,
        "em \"brinco todo\": ligar a=brinco",
        "não tem mais nada",
    );
    let r = faz(&mut b, "em \"brinco todo\": ligar a=Figura");
    consta(&r.passos[0].valores, "diâmetro");
    consta(&r.passos[0].valores, "brinco passa a ser parte de Figura");
    assert_eq!(b.s.cena().objetos.len(), 1);
}

#[test]
fn a_peca_deita_no_lado_que_se_pede() {
    let r = [
        ("frente", caixa([-11.0, -11.0, 0.5], [11.0, -9.5, 19.5])),
        ("volta", caixa([-11.0, -11.0, 2.0], [11.0, 11.0, 18.0])),
        ("nada", caixa([90.0, 90.0, 90.0], [91.0, 91.0, 91.0])),
    ];
    let mut b = balcao("pecas-deitar", &com_solto(), &r);
    let lado = |b: &Balcao| {
        let c = b.s.cena();
        let m = c.objetos[c.peca("Figura").unwrap()].mesa.unwrap();
        DVec3::from(m.normal)
    };
    let r = faz(&mut b, "deitar \"Figura\" com \"frente\" na mesa");
    consta(&r.passos[0].valores, "deita em \"frente\"");
    assert!(lado(&b).dot(-DVec3::Y) > 0.99, "{}", lado(&b));
    let r = faz(&mut b, "deitar \"Figura\" na mesa");
    consta(&r.passos[0].valores, "em pé");
    assert!(lado(&b).dot(-DVec3::Z) > 0.99);
    nega(
        &mut b,
        "deitar \"Figura\" com \"volta\" na mesa",
        "olha para vários lados",
    );
    assert!(
        b.seguir("deitar \"Figura\" com \"nada\" na mesa")
            .map_or(true, |r| r.recusa.is_some())
    );
}

/// Uma bola com uma touca bege, um remendo sem nome dentro dela e o resto azul.
fn touca(cor_do_remendo: [f32; 4]) -> (Cena, Mapa) {
    let mut c = Cena::de("Figura", formas::esfera([0.0, 0.0, 15.0], 15.0, 5));
    let remendo = |p: DVec3| p.distance(DVec3::new(0.0, -7.0, 28.0)) < 3.0;
    pintar(
        &mut c,
        &[AZUL, BEGE, cor_do_remendo],
        &|p| match p.z > 20.0 {
            true if remendo(p) => 2,
            true => 1,
            false => 0,
        },
    );
    let t = Terreno::novo(&c);
    let mut m = Mapa::novo(&t).unwrap();
    let mut a = m.achar(&t);
    let quais = t.onde(|i, f| {
        let p = t.peles[i].centro(f);
        p.z > 20.0 && !remendo(p)
    });
    m.nomear(&t, &mut a, "touca", &quais, "teste", false)
        .unwrap();
    drop(t);
    (c, m)
}

#[test]
fn o_remendo_que_ficou_de_fora_e_avisado() {
    let (c, m) = touca(VERMELHO);
    let t = Terreno::novo(&c);
    let a = m.achar(&t);
    let area = t.onde(|i, f| m.nome_de(a.rotulos[i][f as usize]) == Some("touca"));
    let e = esquecida(&t, &m, &a, &area).expect("o remendo está cercado pela touca");
    assert!((15.0..45.0).contains(&e.area_mm2) && !e.mesma_cor, "{e:?}");
    assert!(
        DVec3::from(e.centro).distance(DVec3::new(0.0, -7.0, 28.0)) < 2.0,
        "{e:?}"
    );
    // Com ele dentro, não falta nada; o resto da bola é grande demais para ser esquecimento.
    let toda = t.onde(|i, f| t.peles[i].centro(f).z > 20.0);
    assert_eq!(esquecida(&t, &m, &a, &toda), None);
}

#[test]
fn o_aviso_traz_a_linha_pronta_de_incluir() {
    let (c, m) = touca(VERMELHO);
    let mut b = Balcao::com_mapa(Pasta::nova("pecas-fora"), &c, &m);
    let r = faz(&mut b, "em \"touca\": inflar mm=0.2");
    let f = r.de_fora.expect("o remendo ficou de fora");
    assert!(
        f.diz.contains("ao lado de \"touca\"") && f.diz.contains("cercado"),
        "{}",
        f.diz
    );
    assert!(
        f.linhas[0].starts_with("em \"parte ") && f.linhas[0].contains("inflar"),
        "{f:?}"
    );
    assert!(
        f.linhas[1].starts_with("nomear \"touca\" = \"touca + parte "),
        "{f:?}"
    );
    // A linha pronta é uma linha que se segue.
    faz(&mut b, &f.linhas[0]);
    // Simulando nada foi feito: a linha pronta pega as duas partes.
    let r = faz(&mut b, "simular em \"touca\": inflar mm=0.2");
    let f = r.de_fora.expect("o remendo segue de fora");
    assert!(f.linhas[0].contains("\"touca + parte "), "{f:?}");
}
