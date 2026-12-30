//! Itens 8.20, 8.57 e 8.58: o que cada pergunta responde, e a medida levada de uma área a outra.

use crate::{
    boneco::{boneco, cena},
    comum::{consta, recusou},
    pedir::Balcao,
    problemas::estragada,
};
use motor::{
    Cena, formas,
    guia::Guia,
    linha::{Nomes, Pergunta},
    mostrar::{Fontes, Resposta, Valor, mostrar},
};

fn pergunta(posta: &Cena, guia: &Guia, t: &str) -> Result<Resposta, String> {
    mostrar(
        &Pergunta::ler(t)?,
        &Fontes {
            posta,
            guia,
            nomes: &Nomes::default(),
            problemas: &|| Ok(Vec::new()),
            versoes: Vec::new(),
            atual: "",
        },
    )
}

fn no_boneco(t: &str) -> Result<Resposta, String> {
    let b = boneco();
    let guia = Guia {
        regioes: b.regioes,
        mapa: Some(b.mapa),
        ..Guia::default()
    };
    pergunta(cena(), &guia, t)
}

#[track_caller]
fn certo(t: &str) -> Resposta {
    no_boneco(t).unwrap_or_else(|e| panic!("{t}: {e}"))
}

#[track_caller]
fn numero(v: &Valor) -> f64 {
    match v {
        Valor::Numero(n) => *n,
        v => panic!("esperava um número, e veio {v:?}"),
    }
}

/// O único número da resposta.
#[track_caller]
fn so_um(t: &str) -> f64 {
    let r = certo(t);
    assert_eq!((r.linhas.len(), r.linhas[0].len()), (1, 1), "{t}");
    numero(&r.linhas[0][0])
}

#[track_caller]
fn perto(a: f64, b: f64) {
    assert!((a - b).abs() < 0.02, "{a} e {b}");
}

#[test]
fn responde_so_o_que_se_pediu() {
    let r = certo(
        "mostrar nome, area de partes onde nome = \"calça\" em ordem de area decrescente até 2",
    );
    assert_eq!((r.linhas.len(), r.total), (2, 5));
    assert_eq!(
        r.texto(),
        "partes[2]{nome,area}:\n  calça,80\n  calça,80\n2 de 5: `até 5` mostra todas · area em mm²"
    );
    // Sem `até`, cabe em 10 linhas.
    let r = certo("mostrar partes");
    assert_eq!((r.linhas.len(), r.total), (8, 61));
    assert!(r.texto().lines().count() <= 10);
    let r = certo("mostrar partes onde area > 9999");
    assert_eq!(
        (r.linhas.len(), r.texto().lines().next()),
        (0, Some("partes[0]{parte,nome,parede,area}:"))
    );
}

#[test]
fn faz_as_contas() {
    perto(
        so_um("mostrar somar area de partes onde nome = \"calça\""),
        316.0,
    );
    perto(
        so_um("mostrar maior area de partes onde nome = \"calça\""),
        80.0,
    );
    perto(
        so_um("mostrar menor area de partes onde nome = \"calça\""),
        48.0,
    );
    perto(
        so_um("mostrar média area de partes onde nome = \"calça\""),
        63.2,
    );
    perto(so_um("mostrar contar de partes"), 61.0);
    perto(so_um("mostrar contar de partes onde area > 9999"), 0.0);
    assert_eq!(
        certo("mostrar menor area de partes onde area > 9999").linhas,
        [[Valor::Nada]]
    );
    let r = certo(
        "mostrar contar, somar area de partes por nome em ordem de somar area decrescente até 99",
    );
    assert_eq!(r.colunas, ["nome", "contar", "somar area"]);
    let soma: f64 = r.linhas.iter().map(|l| numero(&l[1])).sum();
    perto(soma, 61.0);
    assert!(
        r.linhas
            .windows(2)
            .all(|l| numero(&l[0][2]) >= numero(&l[1][2]))
    );
}

#[test]
fn junta_cruza_e_tira() {
    let conta = |t: &str| so_um(&format!("mostrar contar de {t}"));
    let (a, b) = ("(partes onde area > 40)", "(partes onde nome = \"calça\")");
    let (na, nb) = (conta(a), conta(b));
    let (ou, e) = (
        conta(&format!("{a} unir {b}")),
        conta(&format!("{a} cruzar {b}")),
    );
    // A mesma parte não aparece duas vezes.
    perto(ou, na + nb - e);
    perto(conta(&format!("{a} tirar {b}")), na - e);
}

#[test]
fn mede_uma_area_e_as_pecas() {
    let r = certo("mostrar area, largura, x, lado, furos, pedacos, diametro de \"mão direita\"");
    let l = &r.linhas[0];
    perto(numero(&l[0]), 271.0);
    assert!(numero(&l[2]) < -14.0);
    assert_eq!(l[3], Valor::Texto("direita".into()));
    perto(numero(&l[5]), 1.0);
    assert_eq!(l[6], Valor::Nada);
    let r = certo("mostrar peca, nome, parte, altura de peças");
    assert_eq!(r.linhas[0][0], r.linhas[0][1]);
    assert_eq!(r.linhas[0][2], Valor::Nada);
    recusou(no_boneco("mostrar \"asa\""), "asa");
}

#[test]
fn acha_quem_encosta_quem_esta_perto_e_os_pares() {
    let r = certo(
        "mostrar a.nome, b.nome, folga de (partes onde nome = \"mão direita\") a com (partes onde \
         nome = \"braço direito\") b onde a encosta em b",
    );
    assert!(!r.linhas.is_empty());
    for l in &r.linhas {
        assert_eq!(l[0], Valor::Texto("mão direita".into()));
        perto(numero(&l[2]), 0.0);
    }
    // Uma mão está a 28 mm da outra.
    let maos = "(partes onde nome = \"mão direita\") a com (partes onde nome = \"mão esquerda\") b";
    let r = certo(&format!(
        "mostrar contar de {maos} onde a perto de b até 27 mm"
    ));
    assert_eq!(r.linhas, [[Valor::Numero(0.0)]]);
    consta(&r.notas, "sem par");
    let r = certo(&format!(
        "mostrar menor folga de {maos} onde a perto de b até 29 mm"
    ));
    perto(numero(&r.linhas[0][0]), 28.0);

    let r = certo(&format!(
        "mostrar a.nome, b.nome, a.area, b.area, folga de {maos} onde a par de b e folga >= 0 até 99"
    ));
    assert!(!r.linhas.is_empty());
    for l in &r.linhas {
        assert_eq!(l[1], Valor::Texto("mão esquerda".into()));
        // Cada mão foi dividida do jeito dela.
        assert!((numero(&l[2]) - numero(&l[3])).abs() < 5.0, "{l:?}");
        assert!(numero(&l[4]) >= 27.9);
    }
    // O que não tem o outro lado aparece.
    let r = certo(
        "mostrar a.nome, b.nome, b.area de (partes onde nome = \"mão direita\") a com (partes onde \
         nome = \"camisa\") b onde a par de b",
    );
    assert_eq!(
        r.linhas[0][1..],
        [Valor::Texto("sem par".into()), Valor::Nada]
    );
    // O par não sai duas vezes, uma de cada lado.
    let um = so_um(&format!(
        "mostrar contar de {maos} onde a par de b e folga >= 0"
    ));
    let m = "partes onde nome é um de \"mão direita\", \"mão esquerda\"";
    perto(
        so_um(&format!(
            "mostrar contar de ({m}) a com ({m}) b onde a par de b e folga >= 0"
        )),
        um,
    );
    let n = so_um(
        "mostrar contar de (partes onde nome = \"calça\") a com (partes onde nome = \"calça\") b onde a na mesma peça de b",
    );
    perto(n, 10.0);
    recusou(
        no_boneco("mostrar partes a com partes b onde a encosta em b e em \"mão direita\""),
        "na condição de cada uma",
    );
}

#[test]
fn so_o_redondo_tem_diametro() {
    let guia = Guia::default();
    let c = Cena::de("Tubo", formas::tubo(5.0, 3.0, 20.0, 64));
    // Por dentro e por fora, são dois diâmetros: não dá para escolher.
    let r = pergunta(&c, &guia, "mostrar diametro de peças").unwrap();
    assert_eq!(r.linhas, [[Valor::Nada]]);
    let c = Cena::de("Pino", formas::tubo(5.0, 4.9, 20.0, 64));
    let r = pergunta(&c, &guia, "mostrar diametro de peças").unwrap();
    assert!((numero(&r.linhas[0][0]) - 9.9).abs() < 0.1, "{r:?}");
    recusou(pergunta(&c, &guia, "mostrar partes"), "rode `partes`");
}

#[test]
fn mostra_problemas_e_versoes() {
    let mut b = Balcao::novo("mostrar-problemas", &Cena::de("Figura", estragada()));
    let todos = b.mostrar("mostrar contar de problemas").unwrap();
    let n = numero(&todos.linhas[0][0]);
    assert!(n > 1.0);
    let r = b
        .mostrar("mostrar codigo, tipo, peca, texto, lugar, como, impede, seguro, valor, limite de problemas até 99")
        .unwrap();
    perto(r.linhas.len() as f64, n);
    assert_eq!(r.linhas[0][2], Valor::Texto("Figura".into()));
    let dentro = b
        .mostrar("mostrar contar de problemas onde em \"tudo\"")
        .unwrap();
    assert!(numero(&dentro.linhas[0][0]) <= n);
    assert!(b.s.passos().is_empty());
    let r = b
        .mostrar("mostrar versao, atual, rotulo, base, descricao de versões")
        .unwrap();
    assert_eq!(
        r.linhas[0][..2],
        [Valor::Texto("v00".into()), Valor::Texto("sim".into())]
    );
    recusou(
        b.mostrar("mostrar versões onde em \"tudo\""),
        "não fica numa área",
    );
}

#[test]
fn leva_a_medida_de_uma_area_a_outra() {
    let mut b = Balcao::do_boneco("mostrar-levar");
    let r = b
        .seguir("em \"mão direita\": mover z=altura de \"mão esquerda\" / 40")
        .unwrap();
    assert_eq!(r.recusa, None);
    consta(&r.notas, "altura de \"mão esquerda\": ");
    consta(&r.notas, "nesta área, altura é ");
    b.s.desfazer().unwrap();
    // Engrossar não afina.
    let r = b
        .seguir("em \"camisa\": engrossar ate=parede de \"mão direita\" / 10")
        .unwrap();
    assert!(r.recusa.unwrap().motivo.contains("já passa da medida"));
    recusou(
        b.seguir("em \"camisa\": engrossar ate=parede de \"Camisa\""),
        "é a própria área",
    );
    recusou(
        b.seguir("em \"camisa\": engrossar ate=diametro de \"mão direita\""),
        "redondo",
    );
    let r = b
        .mostrar("mostrar contar de partes onde area > area de \"mão direita\" / 100")
        .unwrap();
    consta(&r.notas, "area de \"mão direita\": 271 mm²");
    // Num plano só de operações também.
    let r = b
        .seguir("em \"mão direita\": escalar fator=1 + altura de \"mão esquerda\" / 1000")
        .unwrap();
    assert_eq!(r.recusa, None);
    consta(&r.notas, "nesta área, altura é ");
}
