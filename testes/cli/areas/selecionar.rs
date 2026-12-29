//! Os comandos `selecionar` e `biblioteca`, e o grupo usado no `corrigir`.

use crate::{
    biblioteca::biblioteca_em,
    selecionar::selecionar,
    testes::{
        comum::{Pasta, boneco_pintado},
        curta, diz, gravar, recusa,
    },
    trabalho::{corrigir, novo},
    ver::render,
};
use motor::{Objeto, formas, tela::Tela, trabalho::Trabalho};
use std::path::Path;

fn boneco(p: &Pasta) -> String {
    let mut c = boneco_pintado();
    let mut chapeu = Objeto::novo("Chapéu", formas::cubo(4.0));
    chapeu.posicao = [0.0, 0.0, 30.0];
    c.objetos.push(chapeu);
    let (entrada, nome) = (gravar(p, "b.mixer", &c), p.em("boneco"));
    novo(&[&entrada, "--nome", &nome], None).unwrap();
    nome
}

#[test]
fn escolher_guardar_e_usar_o_grupo() {
    let p = Pasta::nova("selecionar");
    let nome = boneco(&p);
    let img = p.em("grupo.png");
    let r = selecionar(&[
        &nome,
        "ponto:0,-3,26.5",
        "parecidos:normal",
        "&peca:Figura",
        "--guardar",
        "rosto",
        "--imagem",
        &img,
        "--vistas",
        "frente",
        "--lado",
        "200",
    ])
    .unwrap();
    curta(&r);
    diz(
        &r,
        &[
            "face(s), ",
            " em Figura",
            "grupo rosto guardado, peso 1",
            "1 vista(s)",
        ],
    );
    assert!(Path::new(&img).exists());
    recusa(
        selecionar(&[&nome, "tudo", "--guardar", "rosto"]),
        "numa peça só",
    );
    recusa(
        selecionar(&[&nome, "ponto:0,0,27", "--guardar", "rosto"]),
        "use --somar para juntar ou --trocar",
    );
    // Vértices do alto da cabeça, com peso, somados em duas vezes.
    let v = ["--modo", "vertice", "--guardar", "alto"];
    let pede = |l: &[&str]| selecionar(&[&[nome.as_str()], l, &v[..]].concat());
    pede(&["ponto:0,0,27", "--peso", "0.5"]).unwrap();
    pede(&["ponto:1,0,27", "--somar"]).unwrap();
    let r = selecionar(&[&nome, "grupo:alto", "--modo", "vertice"]).unwrap();
    diz(&r, &["2 vértice(s)"]);
    let op = r#"{"op": "puxar", "vetor": [0, 0, 1]}"#;
    let r = corrigir(&[&nome, "--op", op, "--area", "alto"]).unwrap();
    diz(&r, &["2 vértices"]);
    let t = Trabalho::abrir(Path::new(&nome)).unwrap();
    let feito = motor::sessao::Sessao::continuar(t).unwrap();
    let l = &feito.cena().objetos[0].malha.posicoes;
    for alto in [[0.0, 0.0, 27.5], [1.0, 0.0, 28.0]] {
        assert!(l.contains(&alto), "{alto:?}");
    }
    recusa(pede(&["ponto:0,0,20", "--modo", "face", "--somar"]), "");
    pede(&["ponto:3,0,27", "--trocar"]).unwrap();
    diz(
        &selecionar(&[&nome, "grupo:alto", "--modo", "vertice"]).unwrap(),
        &["1 vértice(s)"],
    );
    let arestas = selecionar(&[
        &nome,
        "viva:30",
        "--modo",
        "aresta",
        "--imagem",
        &p.em("a.png"),
        "--lado",
        "200",
    ]);
    diz(&arestas.unwrap(), &["aresta(s)"]);
}

#[test]
fn escolher_pela_imagem() {
    let p = Pasta::nova("selecionar-imagem");
    let nome = boneco(&p);
    let img = p.em("v.png");
    let figura = p.em("b.mixer");
    render(&[&figura, &img, "--vistas", "frente,costas", "--lado", "300"]).unwrap();
    let t = Tela::ler(Path::new(&img)).unwrap();
    let em = |vista: &str, q: [f64; 3]| {
        let j = t.janelas.iter().find(|j| j.camera.vista == vista).unwrap();
        let q = j.camera.projetar(q.into()).unwrap();
        let x = (q.x - j.dentro[0]) * j.escala + j.x;
        let y = (q.y - j.dentro[1]) * j.escala + j.y;
        format!("{x:.1},{y:.1}")
    };
    let (a, b) = (
        em("frente", [-3.1, 0.0, 27.1]),
        em("frente", [3.1, 0.0, 20.9]),
    );
    let na = |passo: &str, mais: &[&str]| {
        selecionar(&[&[nome.as_str(), passo, "--na", &img], mais].concat())
    };
    let n = |r: Result<String, String>| -> usize {
        r.unwrap().split(' ').next().unwrap().parse().unwrap()
    };
    let caixa = format!("caixa:{a},{b}");
    let frente = n(na(&caixa, &[]));
    assert!(frente > 0 && n(na(&caixa, &["--atravessar"])) > frente);
    let meio = em("frente", [0.0, 0.0, 24.0]);
    assert_eq!(n(na(&format!("clique:{meio}"), &[])), 1);
    assert!(n(na(&format!("circulo:{meio},20"), &[])) > 1);
    let laco = format!("laco:{a};{b};{}", em("frente", [-3.1, 0.0, 20.9]));
    assert!(n(na(&laco, &[])) > 1);
    recusa(
        na(
            &format!("caixa:{a},{}", em("costas", [0.0, 0.0, 24.0])),
            &[],
        ),
        "dentro de uma vista só",
    );
    recusa(na("clique:9999,9999", &[]), "não está em nenhuma vista");
    let corte = p.em("corte.png");
    render(&[
        &figura, &corte, "--vistas", "frente", "--lado", "300", "--corte", "y=0",
    ])
    .unwrap();
    let t = Tela::ler(Path::new(&corte)).unwrap();
    let j = t.janelas.iter().find(|j| j.corte.is_some()).unwrap();
    let ponto = format!("clique:{},{}", j.x + j.largura / 2.0, j.y + j.altura / 2.0);
    recusa(
        selecionar(&[&nome, &ponto, "--na", &corte]),
        "esta imagem tem um corte",
    );
}

#[test]
fn escolher_com_erro_explica() {
    let p = Pasta::nova("selecionar-erro");
    let nome = boneco(&p);
    recusa(selecionar(&[]), "uso: mixer selecionar");
    recusa(selecionar(&[&nome]), "diga o que selecionar");
    recusa(selecionar(&[&nome, "borda"]), "nada foi escolhido");
    recusa(
        selecionar(&[&nome, "tudo", "--peso", "2"]),
        "--peso vai de 0 a 1",
    );
    recusa(selecionar(&[&nome, "tudo", "--modo", "cor"]), "face");
    recusa(selecionar(&[&nome, "area:nariz"]), "nariz");
    let r = selecionar(&[&nome, "area:vermelho"]).unwrap();
    diz(&r, &["face(s)"]);
    std::fs::write(
        Path::new(&nome).join("regioes.json"),
        r#"{"bola": {"tipo": "esfera", "centro": [0, 0, 24], "raio": 4}}"#,
    )
    .unwrap();
    recusa(
        selecionar(&[
            &nome,
            "grupo:bola",
            "&ponto:0,-3,24",
            "--guardar",
            "bola",
            "--somar",
        ]),
        "é uma área, e não um grupo",
    );
}

#[test]
fn a_biblioteca_guarda_lista_e_apaga() {
    let p = Pasta::nova("biblioteca-cli");
    let nome = boneco(&p);
    let pasta = p.0.join("prontas");
    let b = |l: &[&str]| biblioteca_em(l, &pasta);
    diz(&b(&[]).unwrap(), &["a biblioteca está vazia"]);
    diz(
        &b(&["guardar", &nome, "Chapéu", "cartola"]).unwrap(),
        &["\"pronta\":\"cartola\""],
    );
    b(&["guardar", &p.em("b.mixer"), "Figura", "boneco"]).unwrap();
    diz(
        &b(&[]).unwrap(),
        &["2 peça(s): boneco (", "cartola (4.0 × 4.0 × 4.0 mm)"],
    );
    recusa(b(&["guardar", &nome, "Chapéu", "cartola"]), "já há cartola");
    recusa(b(&["guardar", &nome, "Pé", "x"]), "Pé");
    diz(
        &b(&["apagar", "boneco"]).unwrap(),
        &["boneco saiu da biblioteca"],
    );
    recusa(b(&["apagar", "boneco"]), "há: cartola");
    recusa(b(&["guardar"]), "uso: mixer biblioteca");
    assert!(crate::biblioteca::biblioteca(&["voar"]).is_err());
}
