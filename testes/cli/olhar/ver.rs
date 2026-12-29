use crate::{
    regiao::regiao,
    testes::{agulha, bola, comum::Pasta, diz, gravar, mover, recusa, tres_pecas, virar},
    ver::{lado_a_lado, montar, ponto, regua, render},
};
use motor::{
    Cena, Imagem, Material, formas,
    tela::{Cor, Tela},
};
use std::path::Path;

fn abrir(a: &str) -> Tela {
    Tela::ler(Path::new(a)).unwrap()
}

/// Quantos pontos da imagem têm uma cor que atende.
fn conta(t: &Tela, f: impl Fn([i32; 3]) -> bool) -> usize {
    t.pontos
        .iter()
        .filter(|p: &&Cor| f(p.map(i32::from)))
        .count()
}

fn vermelho([r, g, b]: [i32; 3]) -> bool {
    r > g + 80 && r > b + 80
}

fn azul([r, g, b]: [i32; 3]) -> bool {
    b > r + 60 && b > g + 30
}

#[test]
fn render_sozinho_faz_seis_vistas_iguais() {
    let p = Pasta::nova("render");
    let a = gravar(&p, "f.mixer", &bola(10.0));
    let s = p.em("s.png");
    let t = render(&[&a, &s, "--lado", "100"]).unwrap();
    let img = abrir(&s);
    diz(
        &t,
        &[
            "6 vista(s)",
            &format!("{} × {} pontos", img.largura, img.altura),
            "mm por ponto",
        ],
    );
    let vistas: Vec<_> = img
        .janelas
        .iter()
        .map(|j| j.camera.vista.as_str())
        .collect();
    assert_eq!(
        vistas,
        [
            "frente", "direita", "costas", "esquerda", "tq_esq", "tq_dir"
        ]
    );
    assert!(
        img.janelas
            .iter()
            .all(|j| j.camera.mm_por_ponto == img.janelas[0].camera.mm_por_ponto)
    );
    // Três colunas é o costume; com uma, a imagem fica em pé.
    assert!(img.largura > img.altura);
    let u = p.em("u.png");
    render(&[&a, &u, "--lado", "100", "--colunas", "1", "--sem-grade"]).unwrap();
    assert!(abrir(&u).altura > 5 * abrir(&u).largura);
}

#[test]
fn render_mostra_de_onde_se_pede() {
    let p = Pasta::nova("render-vistas");
    let a = gravar(&p, "f.mixer", &tres_pecas());
    let s = p.em("s.png");
    let camera = |resto: &[&str]| {
        render(&[&[a.as_str(), s.as_str(), "--lado", "120"][..], resto].concat()).unwrap();
        let t = abrir(&s);
        std::fs::remove_file(&s).unwrap();
        t
    };
    let t = camera(&["--vistas", "topo, baixo", "--direcao", "1,1,-1"]);
    let nomes: Vec<_> = t.janelas.iter().map(|j| j.camera.vista.as_str()).collect();
    assert_eq!(nomes, ["topo", "baixo", "direcao"]);
    let t = camera(&["--close", "30,0,10,6"]);
    assert_eq!(t.janelas.len(), 3);
    assert_eq!(t.janelas[0].camera.centro, [30.0, 0.0, 10.0]);
    assert!((t.janelas[0].camera.mm_por_ponto - 0.1).abs() < 1e-9);
    regiao(&[&a, "criar", "ponta", "--esfera", "35,0,10,3"]).unwrap();
    let t = camera(&[
        "--regiao",
        "ponta",
        "--perspectiva",
        "40",
        "--vistas",
        "frente",
    ]);
    assert!(t.janelas[0].camera.distancia.is_some() && t.janelas[0].camera.centro[0] > 30.0);
    // Só uma peça: a imagem lembra qual.
    let t = camera(&["--peca", "braco", "--vistas", "frente"]);
    assert_eq!(t.janelas[0].pecas, ["Figura.braco"]);
    let t = camera(&["--perspectiva", "40", "--vistas", "frente,topo", "--arame"]);
    assert!(t.janelas.iter().all(|j| j.camera.distancia.is_some()));
}

#[test]
fn render_recusa_pedido_errado() {
    let p = Pasta::nova("render-ruim");
    let a = gravar(&p, "f.mixer", &bola(10.0));
    let s = p.em("s.png");
    for (resto, diz) in [
        (&["--lado", "10"][..], "entre 64 e 4000"),
        (&["--perspectiva", "170"], "entre 5 e 100 graus"),
        (&["--close", "0,0,0,0"], "raio maior que zero"),
        (&["--close", "0,0,0,5", "--regiao", "x"], "não os dois"),
        (&["--vistas", "lado"], "não conheço a vista lado"),
        (&["--vistas", ","], "nenhuma vista pedida"),
        (&["--direcao", "0,0,0"], "não pode ser zero"),
        (&["--modo", "raio-x"], "não conheço o modo raio-x"),
        (&["--modo", "diferenca"], "andam juntos"),
        (&["--modo", "cinza", "--contra", "x"], "andam juntos"),
        (&["--contra", "nada.mixer"], "nada.mixer"),
        (
            &["--contra", a.as_str(), "--escala", "0"],
            "--escala precisa ser maior",
        ),
        (&["--corte", "y"], "esperava algo como y=0"),
        (&["--corte", "w=3"], "esperava algo como y=0"),
        (&["--corte", "y=meio"], "esperava algo como y=0"),
        (&["--referencia", "nada.png"], "nada.png"),
        (
            &["--referencia", "x.png", "--referencia-altura", "0"],
            "maior que zero",
        ),
        (&["--perfil", "resina"], "não conheço o perfil"),
        (&["--colunas", "0"], "--colunas precisa ser 1 ou mais"),
        (&["--regiao", "x"], "não há região x"),
    ] {
        recusa(
            render(&[&[a.as_str(), s.as_str()][..], resto].concat()),
            diz,
        );
        assert!(!Path::new(&s).exists(), "{resto:?} deixou imagem");
    }
    recusa(render(&[&a]), "uso: mixer render");
    recusa(render(&[]), "uso: mixer render");
}

#[test]
fn render_pinta_o_que_o_modo_pede() {
    let p = Pasta::nova("render-modos");
    let desenho = |cena: &Cena, resto: &[&str]| {
        let _ = std::fs::remove_file(p.em("f.mixer"));
        let a = gravar(&p, "f.mixer", cena);
        let s = p.em("s.png");
        let padrao = [
            a.as_str(),
            s.as_str(),
            "--vistas",
            "frente",
            "--lado",
            "160",
        ];
        let t = render(&[&padrao[..], resto].concat()).unwrap();
        (t, abrir(&s))
    };
    let (_, cinza) = desenho(&bola(10.0), &[]);
    assert_eq!(conta(&cinza, vermelho) + conta(&cinza, azul), 0);

    // Casca de bola com 0,8 mm: toda fina. A legenda desce uma linha por item.
    let casca = Cena::de(
        "x",
        formas::juntar(&[
            formas::esfera([0.0; 3], 10.0, 4),
            virar(formas::esfera([0.0; 3], 9.2, 4)),
        ]),
    );
    let (_, t) = desenho(&casca, &["--modo", "espessura"]);
    assert!(conta(&t, vermelho) > 3000);
    assert!(
        t.altura > cinza.altura + 40,
        "{} {}",
        t.altura,
        cinza.altura
    );
    let (_, t) = desenho(&casca, &["--modo", "problemas"]);
    assert!(conta(&t, vermelho) > 3000);
    let furada = Cena::de("x", formas::malha_furada());
    let (_, t) = desenho(&furada, &["--modo", "problemas"]);
    assert!(
        conta(&t, |[r, g, b]| r > g + 60 && b > g + 60) > 20,
        "furo em roxo"
    );

    let maior = gravar(&p, "maior.mixer", &bola(10.5));
    let menor = gravar(&p, "menor.mixer", &bola(9.5));
    let (texto, t) = desenho(&bola(10.0), &["--contra", &maior]);
    diz(
        &texto,
        &[
            "100.00% dos vértices mudaram",
            "de 0.5",
            "para dentro a 0.000 mm para fora",
        ],
    );
    assert!(conta(&t, azul) > 3000 && conta(&t, vermelho) < 200);
    let (texto, t) = desenho(
        &bola(10.0),
        &["--contra", &menor, "--modo", "diferenca", "--escala", "0.5"],
    );
    diz(&texto, &["de 0.000 para dentro a 0.5"]);
    assert!(conta(&t, vermelho) > 3000);
    let longe = gravar(
        &p,
        "longe.mixer",
        &Cena::de("x", mover(formas::cubo(5.0), [90.0; 3])),
    );
    diz(
        &desenho(&bola(10.0), &["--contra", &longe]).0,
        &["vértices a mais de 5 mm"],
    );
}

#[test]
fn render_textura_referencia_e_corte() {
    let p = Pasta::nova("render-textura");
    Tela::nova(8, 8, [220, 20, 20])
        .gravar(&p.0.join("cor.png"))
        .unwrap();
    let mut c = bola(10.0);
    c.objetos[0].malha.uv = vec![[[0.5; 2]; 3]; c.objetos[0].malha.triangulos.len()];
    c.imagens = vec![Imagem {
        nome: "cor".into(),
        dados: std::fs::read(p.em("cor.png")).unwrap(),
    }];
    c.materiais = vec![Material {
        imagem: Some(0),
        ..Material::novo("cor")
    }];
    let (a, s) = (gravar(&p, "f.mixer", &c), p.em("s.png"));
    let base = [
        a.as_str(),
        s.as_str(),
        "--vistas",
        "frente",
        "--lado",
        "160",
    ];
    render(&[&base[..], &["--modo", "textura"]].concat()).unwrap();
    assert!(conta(&abrir(&s), vermelho) > 5000);

    render(
        &[
            &base[..],
            &[
                "--referencia",
                &p.em("cor.png"),
                "--referencia-altura",
                "20",
                "--referencia-desvio",
                "3,0",
            ],
        ]
        .concat(),
    )
    .unwrap();
    assert!(
        conta(&abrir(&s), vermelho) > 1000,
        "a imagem aparece no fundo"
    );

    // Some a metade da frente: aparece o miolo, laranja.
    let laranja = |[r, _, b]: [i32; 3]| r > b + 60;
    render(&[&base[..], &["--corte", "-y=0"]].concat()).unwrap();
    let t = abrir(&s);
    assert!(conta(&t, laranja) > 5000);
    let c = t.janelas[0].corte.unwrap();
    assert_eq!((c.ponto, c.normal), ([0.0; 3], [0.0, -1.0, 0.0]));
    diz(
        &ponto(&[&s, "80,80"]).unwrap(),
        &["miolo aberto pelo corte"],
    );
}

#[test]
fn render_grava_os_mapas_da_vista() {
    let p = Pasta::nova("render-mapas");
    let a = gravar(&p, "f.mixer", &bola(10.0));
    regiao(&[&a, "criar", "topo", "--esfera", "0,0,20,6"]).unwrap();
    let m = p.em("mapas");
    let t = render(&[
        &a,
        "--mapas",
        &m,
        "--vistas",
        "frente,topo",
        "--areas",
        "topo",
        "--lado",
        "100",
    ])
    .unwrap();
    diz(
        &t,
        &[
            "6 arquivos da vista frente em",
            "6 arquivos da vista topo em",
        ],
    );
    assert_eq!(std::fs::read_dir(&m).unwrap().count(), 12);
    recusa(
        render(&[&a, "--mapas", &m, "--areas", "pe"]),
        "não há região pe",
    );
    // Mapas e imagem no mesmo pedido.
    let s = p.em("s.png");
    let t = render(&[&a, &s, "--mapas", &m, "--vistas", "frente", "--lado", "100"]).unwrap();
    diz(&t, &["6 arquivos", "1 vista(s)"]);
}

#[test]
fn montar_recorta_amplia_e_da_nome() {
    let p = Pasta::nova("montar");
    let img = |nome: &str, l, a, cor| {
        Tela::nova(l, a, cor).gravar(&p.0.join(nome)).unwrap();
        p.em(nome)
    };
    let (a, b, s) = (
        img("a.png", 100, 60, [200, 0, 0]),
        img("b.png", 40, 60, [0, 0, 200]),
        p.em("s.png"),
    );
    diz(
        &montar(&[&s, &a, &b]).unwrap(),
        &["2 imagem(ns) em", "146 × 60 pontos"],
    );
    diz(
        &montar(&[&s, &a, &b, "--colunas", "1"]).unwrap(),
        &["100 × 126 pontos"],
    );
    diz(
        &montar(&[&s, &a, "--recorte", "0.5,0,1,0.5", "--ampliar", "2"]).unwrap(),
        &["100 × 60 pontos"],
    );
    diz(
        &montar(&[&s, &a, "--max", "50"]).unwrap(),
        &["50 × 30 pontos"],
    );
    diz(
        &montar(&[&s, &a, "--max", "500"]).unwrap(),
        &["100 × 60 pontos"],
    );
    montar(&[&s, &a, &b, "--rotulos", " |DEPOIS"]).unwrap();
    let t = abrir(&s);
    assert_eq!(t.pontos[0], [200, 0, 0], "rótulo vazio não cobre nada");
    assert_eq!(t.pontos[106], [255; 3], "a segunda tem rótulo");
    // Imagem larga ganha letra maior.
    let grande = img("g.png", 600, 80, [0; 3]);
    montar(&[&s, &grande, "--rotulos", "A"]).unwrap();
    assert_eq!(abrir(&s).pontos[20 * 600], [255; 3]);

    recusa(montar(&[]), "uso: mixer montar");
    recusa(montar(&[&s]), "uso: mixer montar");
    recusa(
        montar(&[&s, &a, "--recorte", "0.5,0,0.2,1"]),
        "--recorte: os números",
    );
    recusa(montar(&[&s, &a, "--ampliar", "99"]), "entre 0,05 e 16");
    recusa(montar(&[&s, "nada.png"]), "nada.png");
}

#[test]
fn ponto_volta_para_a_figura() {
    let p = Pasta::nova("ponto");
    let a = gravar(&p, "f.mixer", &tres_pecas());
    let s = p.em("s.png");
    render(&[
        &a,
        &s,
        "--close",
        "30,0,10,8",
        "--vistas",
        "frente",
        "--lado",
        "160",
    ])
    .unwrap();
    // O meio da imagem é o meio do braço: raio 5, então y = -5 e 10 mm de espessura.
    let t = ponto(&[&s, "80,80"]).unwrap();
    diz(&t, &["Figura.braco", "normal ", "-1.00", "espessura 9.9"]);
    let n: Vec<f64> = t
        .split(' ')
        .next()
        .unwrap()
        .split(',')
        .map(|n| n.parse().unwrap())
        .collect();
    assert!(
        (n[0] - 30.0).abs() < 0.1 && (n[1] + 5.0).abs() < 0.05 && (n[2] - 10.0).abs() < 0.1,
        "{t}"
    );
    assert_eq!(ponto(&[&s, "80,80", "80,90"]).unwrap().lines().count(), 2);
    recusa(ponto(&[&s, "1.5,150.5"]), "cai no fundo");
    recusa(ponto(&[&s, "900,5"]), "não cai em nenhuma vista");
    recusa(ponto(&[]), "uso: mixer ponto");
    recusa(ponto(&[&s]), "de 1 a 9 pontos");
    recusa(ponto(&[&s, "80"]), "esperava 2 número(s)");
    Tela::nova(9, 9, [0; 3])
        .gravar(&p.0.join("lisa.png"))
        .unwrap();
    recusa(
        ponto(&[&p.em("lisa.png"), "1,1"]),
        "não tem os dados da câmera",
    );

    // Peça grossa demais para medir.
    let g = gravar(&p, "g.mixer", &bola(20.0));
    render(&[&g, &s, "--vistas", "frente", "--lado", "100"]).unwrap();
    diz(
        &ponto(&[&s, "50,50"]).unwrap(),
        &["espessura acima de 25 mm"],
    );
}

#[test]
fn regua_mede_reta_e_angulo() {
    assert_eq!(
        regua(&["0,0,0", "3,4,0"]).unwrap(),
        "5.000 mm (x 3.000, y 4.000, z 0.000)"
    );
    diz(
        &regua(&["1,0,0", "0,0,0", "0,2,0"]).unwrap(),
        &["1.000 mm", "\n2.000 mm", "\nângulo 90.00°"],
    );
    recusa(regua(&["0,0,0", "0,0,0", "1,0,0"]), "mesmo lugar");
    recusa(regua(&["0,0,0"]), "uso: mixer regua");
    recusa(regua(&[]), "uso: mixer regua");
    recusa(regua(&["0,0", "1,1,1"]), "esperava 3 número(s)");

    let p = Pasta::nova("regua");
    let (a, s) = (
        gravar(&p, "f.mixer", &Cena::de("x", formas::cubo(20.0))),
        p.em("s.png"),
    );
    render(&[
        &a,
        &s,
        "--close",
        "0,0,10,10",
        "--vistas",
        "frente",
        "--lado",
        "200",
    ])
    .unwrap();
    // 100 pontos a 0,1 mm cada.
    assert_eq!(
        regua(&[&s, "50,100", "150,100"]).unwrap(),
        "10.000 mm (x 10.000, y 0.000, z 0.000)"
    );
}

#[test]
fn lado_a_lado_cabe_a_maior_figura() {
    let p = Pasta::nova("lado-a-lado");
    let s = p.em("s.png");
    let l = vec![
        ("antes".into(), agulha(5.0)),
        ("depois".into(), agulha(10.0)),
    ];
    lado_a_lado(l, Path::new(&s)).unwrap();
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
