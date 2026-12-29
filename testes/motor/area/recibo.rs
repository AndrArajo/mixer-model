//! Passos 4.8 e 4.9: o recibo da área e a expectativa conferida contra ele.

use crate::{
    boneco::{Boneco, boneco},
    comum::{blocos, consta, recusou},
};
use motor::{
    Cena,
    busca::Busca,
    lado::Lado,
    recibo::{Expectativa, Recibo},
    regiao::Regioes,
    terreno::Terreno,
};

fn recibo(b: &Boneco, pedido: &str) -> Recibo {
    let (a, no) = b.pega(pedido);
    Recibo::novo(&b.busca(), &no, &a).unwrap()
}

/// O que não bate, para um pedido e uma expectativa.
fn confere(b: &Boneco, pedido: &str, espera: &str) -> Vec<String> {
    let (a, no) = b.pega(pedido);
    let r = Recibo::novo(&b.busca(), &no, &a).unwrap();
    let e = Expectativa::ler(espera).unwrap();
    e.conferir(&b.busca(), &a, &r).unwrap()
}

#[test]
fn o_recibo_diz_o_que_a_area_pegou() {
    let b = boneco();
    let r = recibo(&b, "mão direita");
    assert_eq!(r.entendi, "mão direita");
    assert_eq!(r.partes, [("mão direita".to_owned(), 100.0)]);
    assert_eq!((r.lado, r.pedacos), (Lado::Direita, 1));
    assert!((r.tamanho.area_mm2 - 271.0).abs() < 1e-6);
    assert_eq!(r.vizinhas, [("braço direito".to_owned(), 12.0)]);
    assert!(r.alertas.is_empty(), "{:?}", r.alertas);
    let t = r.to_string();
    for diz in [
        "entendi: mão direita",
        "pega: mão direita 100%",
        "lado: direita da figura, à esquerda na vista de frente",
        "tamanho: 10 × 6 × 5 mm, 271 mm², altura de 14 a 19 mm",
        "pedaços: 1",
        "vizinhas: braço direito 12 mm",
    ] {
        assert!(t.contains(diz), "falta \"{diz}\" em:\n{t}");
    }
    let r = recibo(&b, "gola + calça");
    assert_eq!(r.pedacos, 2);
    assert!(r.to_string().contains("pedaços: 2, o maior com 84% dela"));
    // O nome do pedido vale, e não o de dentro dele.
    assert_eq!(recibo(&b, "camisa").partes, [("camisa".to_owned(), 100.0)]);
}

#[test]
fn o_recibo_alerta_o_que_e_estranho() {
    let b = boneco();
    let r = recibo(&b, "em 0.5, -4, 14, crescer 5 mm");
    consta(&r.alertas, "partes");
    let r = recibo(&b, "tudo - gola");
    consta(&r.alertas, "é quase a figura inteira");
    assert!(recibo(&b, "tudo").alertas.is_empty());
    let r = recibo(&b, "acima de 14 mm");
    assert!(r.partes.len() > 5 && r.to_string().contains("e mais"));
    assert!(r.to_string().lines().count() <= 10);
}

#[test]
fn o_recibo_alerta_quem_atravessou_a_parede() {
    let c = Cena::de("Figura", blocos([0, 0, 0], [20, 20, 1], &|_| true));
    let t = Terreno::novo(&c);
    let regioes = Regioes::new();
    let b = Busca {
        t: &t,
        mapa: None,
        regioes: &regioes,
    };
    let no = b.pedir("tudo").unwrap().1;
    // Uma esfera no ar pega os dois lados da chapa: é o erro que se quer ver.
    let bola = t.onde(|i, f| {
        let c = t.peles[i].centro(f);
        c.distance([10.0, 10.0, 0.5].into()) < 4.0
    });
    let r = Recibo::novo(&b, &no, &bola).unwrap();
    consta(&r.alertas, "atravessou a parede: 9");
    assert_eq!(
        r.partes,
        [("Figura".to_owned(), 100.0)],
        "sem mapa, é a peça"
    );
    let (certo, no) = b.pedir("até 4 mm de 10, 10, 1").unwrap();
    assert!(Recibo::novo(&b, &no, &certo).unwrap().alertas.is_empty());
    recusou(Recibo::novo(&b, &no, &t.nada()), "a área está vazia");
}

#[test]
fn a_expectativa_que_bate() {
    let b = boneco();
    for espera in [
        "um pedaço, só a mão direita, até 15 mm",
        "1 pedaço; sem a mão esquerda.",
        "10 mm",
        "pelo menos 9 mm, no máximo 11 mm",
        "270 mm²",
        "pelo menos 200 mm2",
        "até dois pedaços",
        "somente bege",
    ] {
        assert_eq!(confere(&b, "mão direita", espera), [""; 0], "{espera}");
    }
}

#[test]
fn a_expectativa_que_nao_bate_diz_por_que() {
    let b = boneco();
    for (pedido, espera, diz) in [
        ("mão direita", "até 5 mm", "tem 10.0 mm, e não até 5 mm"),
        ("mão direita", "pelo menos 20 mm", "e não pelo menos 20 mm"),
        ("mão direita", "50 mm²", "tem 271 mm², e não de 45 a 55 mm²"),
        (
            "mão direita",
            "só a mão esquerda",
            "100% da área está fora de \"a mão esquerda\"",
        ),
        ("camisa", "sem a gola", "11% da área é de \"a gola\""),
        ("gola + calça", "um pedaço", "são 2 pedaços, e não 1"),
        ("camisa", "dois pedaços", "são 1 pedaços, e não 2"),
    ] {
        let l = confere(&b, pedido, espera);
        assert_eq!(l.len(), 1, "{pedido}, {espera}: {l:?}");
        assert!(l[0].contains(diz), "esperava \"{diz}\", veio \"{}\"", l[0]);
    }
    let l = confere(&b, "camisa", "um pedaço, até 5 mm, até 10 mm²");
    assert_eq!(l.len(), 2, "diz tudo que não bate, e não só o primeiro");
}

#[test]
fn expectativa_que_nao_se_entende_e_erro() {
    // Uma conferência que não confere nada enganaria quem pediu.
    recusou(Expectativa::ler(""), "vazia");
    recusou(
        Expectativa::ler("um pedaço, bonita"),
        "não entendi \"bonita\"",
    );
    recusou(Expectativa::ler("até 15"), "não entendi");
    recusou(Expectativa::ler("até 15 cm"), "não entendi");
    recusou(Expectativa::ler("até"), "não entendi");
    let b = boneco();
    let (a, no) = b.pega("camisa");
    let r = Recibo::novo(&b.busca(), &no, &a).unwrap();
    let e = Expectativa::ler("só a mão").unwrap();
    recusou(
        e.conferir(&b.busca(), &a, &r),
        "na expectativa: \"mão\" serve para 2",
    );
}
