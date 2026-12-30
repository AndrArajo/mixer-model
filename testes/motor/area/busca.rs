//! Passos 4.3 a 4.7, 4.10 e 4.12: o pedido em palavras vira a área certa, uma
//! pergunta com opções ou uma recusa.

use crate::boneco::{Boneco, boneco, cena, na_camisa, sem_nomes};
use motor::{
    Cena,
    busca::Busca,
    formas,
    regiao::{Forma, Regiao, Regioes},
    terreno::Terreno,
};

fn perto(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// Todas as faces da área passam na prova.
fn so(b: &Boneco, pedido: &str, vale: impl Fn(glam::DVec3) -> bool) -> f64 {
    let a = b.pega(pedido).0;
    for (i, a) in a.iter().enumerate() {
        for f in (0..a.len()).filter(|&f| a[f]) {
            let c = b.t.peles[i].centro(f as u32);
            assert!(vale(c), "{pedido}: pegou {c}");
        }
    }
    b.mm2(&a)
}

#[test]
fn parte_peca_cor_e_conta() {
    let b = boneco();
    for (pedido, mm2) in [
        ("camisa", 558.0),
        ("a Camisa.", 558.0),
        ("camisa - gola", 498.0),
        ("camisa sem a gola", 498.0),
        ("camisa, sem a gola", 498.0),
        ("camisa, tirar a gola", 498.0),
        ("gola", 60.0),
        ("cabeça", 204.0),
        ("cabeça > cabelo", 36.0),
        ("cabelo e calça", 352.0),
        ("mão direita", 271.0),
        ("mao esquerda", 271.0),
        ("mão da esquerda", 271.0),
        ("mão direita + braço direito", 367.0),
        ("tudo - camisa - calça - cabeça", 734.0),
        ("tudo - (camisa + calça) - cabeça", 734.0),
        ("figura", 1812.0),
        ("vermelho", 558.0),
        ("azul", 316.0),
        ("azul + vermelho", 874.0),
        ("cor em 0, -4, 14", 558.0),
        ("cor vermelha", 558.0),
        ("a cor azul", 316.0),
        ("camisa & vermelho", 558.0),
        ("casca em 0, 0, 27", 1812.0),
    ] {
        let deu = b.quanto(pedido);
        assert!(perto(deu, mm2), "{pedido}: {deu} no lugar de {mm2}");
    }
}

#[test]
fn o_lado_e_sempre_o_da_figura() {
    let b = boneco();
    for pedido in [
        "mão direita",
        "bege direita",
        "braço direito",
        "direita & bege",
    ] {
        assert!(so(&b, pedido, |c| c.x < 0.0) > 90.0);
    }
    assert!(so(&b, "mão esquerda", |c| c.x > 0.0) > 90.0);
    // A camisa atravessa o meio da figura: é cortada ali.
    assert!(perto(so(&b, "camisa direita", |c| c.x < 0.0), 279.0));
    let p = b.pergunta("camisa à direita da imagem");
    assert!(p.texto.contains("sempre o da figura"));
    assert_eq!(p.opcoes.len(), 2);
    assert!(p.opcoes[0].pedido.contains("esquerda da figura"));
}

#[test]
fn altura_direcao_e_fatia() {
    let b = boneco();
    assert!(perto(so(&b, "abaixo de 8 mm", |c| c.z <= 8.0), 316.0));
    assert!(perto(so(&b, "cabeça acima de 25 mm", |c| c.z > 25.0), 84.0));
    assert!(so(&b, "calça entre 2 e 4 mm", |c| (2.0..4.0).contains(&c.z)) > 60.0);
    assert!(perto(so(&b, "calça, metade de cima", |c| c.z > 4.0), 128.0));
    assert!(so(&b, "camisa, terço de baixo", |c| c.z <= 12.0) > 150.0);
    let costas = b.pega("camisa + costas").0;
    assert!(b.tem(&costas, [0.5, 4.0, 14.0]) && !b.tem(&costas, [0.5, -4.0, 14.0]));
    let outra = b.pega("camisa + costas - gola").0;
    assert!(b.tem(&outra, [0.5, 4.0, 14.0]) && !b.tem(&outra, [0.5, 3.5, 20.0]));
    let frente = b.pega("camisa frente").0;
    assert!(b.tem(&frente, [0.5, -4.0, 14.0]) && !b.tem(&frente, [0.5, 4.0, 14.0]));
    let topo = b.pega("cabeça virada para cima").0;
    assert!(b.tem(&topo, [0.5, 0.5, 27.0]) && !b.tem(&topo, [0.5, -3.0, 22.0]));
}

#[test]
fn parede_ponto_e_distancia() {
    let b = boneco();
    // Só o que tem 3 mm de grossura ou menos: braços e dedos.
    let fino = so(&b, "parede < 3,5 mm", |c| c.x.abs() >= 6.0);
    assert!(fino > 300.0, "{fino}");
    let grosso = b.pega("camisa, parede maior que 5 mm").0;
    assert!(b.tem(&grosso, [0.5, -4.0, 14.0]));
    // Até 4 mm da ponta de um dedo: nada do vizinho, que está a 1 mm pelo ar.
    let dedo = so(&b, "até 4 mm de -23.5, -1, 16.5", |c| c.y <= -1.0);
    assert!(dedo > 20.0);
    let volta = b.pega("até 3 mm da gola").0;
    assert!(
        !b.tem(&volta, [5.0, 0.5, 20.0]),
        "a volta não tem a própria gola"
    );
    assert!(b.tem(&volta, [0.5, -4.0, 18.5]) && !b.tem(&volta, [0.5, -4.0, 14.0]));
    let parte = b.pega("em 0.5, -4, 14").0;
    assert!(b.tem(&parte, [0.5, -4.0, 14.0]));
    b.recusa("em 100, 100, 100", "não aponta para nada");
    b.recusa("até 2 mm de 50, 0, 0", "não aponta para nada");
}

#[test]
fn a_area_cresce_e_encolhe_ate_a_costura() {
    let b = boneco();
    let mao = b.quanto("mão direita");
    let maior = b.quanto("mão direita, crescer 2 mm");
    // Só há para onde crescer pelo braço, de 12 mm de volta.
    assert!((maior - mao - 24.0).abs() < 4.0, "{maior}");
    assert!(perto(
        b.quanto("mão direita, crescer 2 mm até a costura"),
        mao
    ));
    assert!(perto(
        b.quanto("mão direita, crescer 2 mm, tirar o que passa da costura"),
        mao
    ));
    assert!(perto(
        b.quanto("mão direita, crescer 2 mm, até a costura"),
        mao
    ));
    let menor = b.quanto("camisa, encolher 1 mm");
    assert!(menor > 400.0 && menor < 520.0, "{menor}");
    let lisa = b.quanto("calça, alisar 0,5 mm");
    assert!((lisa - 316.0).abs() < 25.0, "{lisa}");
    assert!(
        perto(b.quanto("bege direita, maior pedaço"), 367.0),
        "sem a meia cabeça"
    );
    assert!(perto(
        b.quanto("camisa, só a metade de cima"),
        b.quanto("camisa, metade de cima")
    ));
}

#[test]
fn tapar_e_maior_pedaco() {
    let mut b = boneco();
    b.nomear("camisa > bolso", |p| {
        p.y == -4.0 && (1.0..4.0).contains(&p.x) && (13.0..16.0).contains(&p.z)
    });
    assert!(perto(b.quanto("camisa - bolso"), 549.0));
    assert!(perto(b.quanto("camisa - bolso, tapar"), 558.0));
    let p = b.quanto("bolso + mão direita, maior pedaço");
    assert!(perto(p, 271.0), "{p}");
}

#[test]
fn pedido_que_serve_para_mais_de_uma_area_vira_pergunta() {
    let b = boneco();
    let p = b.pergunta("mão");
    assert!(p.texto.contains("serve para 2 áreas"));
    let l: Vec<&str> = p.opcoes.iter().map(|o| o.pedido.as_str()).collect();
    assert_eq!(l, ["mão direita", "mão esquerda"]);
    // A nota diz o que muda de uma para a outra.
    assert!(p.opcoes[0].nota.starts_with("direita da figura, "));
    assert!(p.opcoes[1].nota.starts_with("esquerda da figura, "));
    assert!(p.opcoes[0].nota.contains("altura de 14 a 19 mm"));
    assert!(perto(b.quanto("mão, opção 1"), 271.0));
    let texto = b.busca().pedir("mão").unwrap_err().to_string();
    assert!(texto.contains("\n  1) mão direita: ") && texto.contains("opção N"));
    b.recusa("mão, opção 3", "não há opção 3: são 2");
    b.recusa("camisa, opção 1", "não deixou dúvida");
    // Juntar uma cor a uma parte tem dois sentidos.
    let p = b.pergunta("cabeça + vermelho");
    assert_eq!(p.opcoes[1].pedido, "cabeça + (vermelho)");
    assert_eq!(p.opcoes[0].nota, "não pega nada");
    assert!(perto(b.quanto("cabeça + vermelho, opção 2"), 762.0));
}

#[test]
fn na_duvida_recusa() {
    let b = boneco();
    b.recusa("asa", "não conheço \"asa\"");
    b.recusa("camiza", "Seria camisa?");
    b.recusa("camisa & calça", "não sobrou nada");
    b.recusa("camisa verde", "não há verde aqui. As cores são: vermelho");
    b.recusa("furos", "não há a borda dos furos aqui");
    b.recusa("cascas soltas", "nada para pegar");
    b.recusa("cruzamentos", "nada para pegar");
    b.recusa("parte 9999", "não há parte 9999");
    b.recusa("tudo - tudo", "não sobrou nada");
}

#[test]
fn sem_mapa_so_o_que_nao_precisa_de_parte() {
    let c = cena();
    let t = Terreno::novo(c);
    let regioes = Regioes::new();
    let b = Busca {
        t: &t,
        mapa: None,
        regioes: &regioes,
    };
    assert_eq!(b.cena().objetos.len(), 1);
    assert!(b.pedir("vermelho").is_ok());
    for pedido in ["parte 1", "em 0.5, -4, 14", "vermelho, até a costura"] {
        let e = b.pedir(pedido).unwrap_err().to_string();
        assert!(
            e.contains("ainda não foi dividida em partes"),
            "{pedido}: {e}"
        );
    }
    let e = b.pedir("camisa").unwrap_err().to_string();
    assert!(e.contains("Figura"), "{e}");
    let sem = sem_nomes();
    let e = sem.busca().pedir("camisa").unwrap_err().to_string();
    assert!(e.contains("não conheço \"camisa\""));
}

#[test]
fn sem_cor_nao_adivinha() {
    let c = Cena::de("Figura.corpo", formas::casca_solta());
    let t = Terreno::novo(&c);
    let mut regioes = Regioes::new();
    let topo = Forma::Caixa {
        min: [-11.0, -11.0, 19.0],
        max: [11.0, 11.0, 21.0],
    };
    regioes.insert("topo".into(), Regiao::nova(topo.clone()));
    let mut velha = Regiao::nova(topo);
    velha.criada_com = Some(motor::regiao::Tamanho {
        vertices: 4,
        area_mm2: 9.0,
        centro: [0.0; 3],
        minimo: [0.0; 3],
        maximo: [1.0; 3],
    });
    regioes.insert("antiga".into(), velha);
    let b = Busca {
        t: &t,
        mapa: None,
        regioes: &regioes,
    };
    let erro = |p: &str| b.pedir(p).unwrap_err().to_string();
    assert!(erro("vermelho").contains("não tem cor"));
    assert!(erro("#A03020").contains("não tem cor"));
    assert!(erro("cor em 10, 0, 10").contains("não tem cor"));
    let mm2 = |p: &str| t.medir(&b.pedir(p).unwrap().0).unwrap().area_mm2;
    assert!(perto(mm2("topo"), 400.0));
    assert!(perto(mm2("corpo"), mm2("tudo")));
    assert!(mm2("cascas soltas") < 4.0, "só a bolinha");
    assert!(mm2("casca em 14.5, 0, 10") < 4.0);
    assert!(erro("antiga").contains("região antiga: a área tinha"));
}

#[test]
fn casca_que_encosta_em_outra_vira_pergunta() {
    // O erro da v189: o ponto pegou o corpo inteiro no lugar de uma lasca.
    let lasca = crate::comum::blocos([4, 0, 0], [6, 2, 2], &|_| true);
    let corpo = crate::comum::blocos([0, 0, 0], [4, 4, 4], &|_| true);
    let c = Cena::de("Figura", formas::juntar(&[corpo, lasca]));
    let t = Terreno::novo(&c);
    let regioes = Regioes::new();
    let mapa = motor::mapa::Mapa::novo(&t).unwrap();
    let achadas = mapa.achar(&t);
    let b = Busca {
        t: &t,
        mapa: Some((&mapa, &achadas)),
        regioes: &regioes,
    };
    let texto = b.pedir("casca em 4, 1, 1").unwrap_err().to_string();
    assert!(texto.contains("2 cascas passam"), "{texto}");
    let mm2 = |p: &str| t.medir(&b.pedir(p).unwrap().0).unwrap().area_mm2;
    let mut l = [
        mm2("casca em 4, 1, 1, opção 1"),
        mm2("casca em 4, 1, 1, opção 2"),
    ];
    l.sort_by(f64::total_cmp);
    assert!(perto(l[0], 24.0) && perto(l[1], 96.0), "{l:?}");
    let texto = b.pedir("em 4, 1, 1").unwrap_err().to_string();
    assert!(texto.contains("duas superfícies se encostam"), "{texto}");
}

#[test]
fn a_cor_exata_tolera_a_sombra() {
    let b = boneco();
    let cor = motor::cor::em_rgb(b.t.cores().unwrap()[0][0]);
    let [r, g, bl] = cor;
    let a = b.pega(&format!("#{r:02X}{g:02X}{bl:02X}")).0;
    assert!(a[0][0] && b.mm2(&a) >= 316.0);
    let vermelho = b.area(na_camisa);
    assert_eq!(b.pega("cor em 0, -4, 14").0, vermelho);
}
