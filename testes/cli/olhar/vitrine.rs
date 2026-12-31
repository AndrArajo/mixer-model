//! Item 8.54: a vitrine, com cada peça na cor dela também no corte.

use super::super::impressao::pecas::{cilindro, encaixe};
use crate::{
    testes::{
        comum::{Pasta, diz},
        gravar, recusa,
    },
    ver::render,
    vitrine::vitrine,
};
use motor::{
    Cena,
    tela::{Cor, Tela},
};
use serde_json::json;
use std::{fs, path::Path};

/// Um furo com um pino dentro, em dois arquivos.
fn dois(p: &Pasta) -> [String; 2] {
    let mut c = encaixe(0.3);
    let pino = c.objetos.pop().unwrap();
    c.objetos[0].nome = "base".into();
    [
        gravar(p, "base.stl", &c),
        gravar(p, "pino.stl", &Cena::de("pino", pino.malha)),
    ]
}

/// Quantos pontos têm o tom desta cor, mais claros ou mais escuros.
fn com_tom(t: &Tela, cor: Cor) -> usize {
    let tom = |c: Cor| {
        let maior = f64::from(*c.iter().max().unwrap()).max(1.0);
        c.map(|x| f64::from(x) / maior)
    };
    let quer = tom(cor);
    let perto = |c: &&Cor| tom(**c).iter().zip(quer).all(|(a, b)| (a - b).abs() < 0.04);
    t.pontos.iter().filter(perto).count()
}

#[test]
fn cada_peca_tem_a_sua_cor_no_corte() {
    let p = Pasta::nova("vitrine");
    let [a, b] = dois(&p);
    let (saida, pasta) = (p.em("v.png"), p.em("quadros"));
    let pecas = format!("base={a}:#2060D0");
    let com = format!("pino={b}:#D04020");
    let l = [
        saida.as_str(),
        "--pecas",
        &pecas,
        "--com",
        &com,
        "--quadros",
        &pasta,
    ];
    diz(&vitrine(&l).unwrap(), &["1 peça(s) e 1 contraparte(s)"]);
    let quadro = |n: &str| Tela::ler(Path::new(&format!("{pasta}/{n}.png"))).unwrap();
    let (azul, vermelho) = ([0x20, 0x60, 0xD0], [0xD0, 0x40, 0x20]);
    let corte = quadro("corte");
    assert!(com_tom(&corte, azul) > 200 && com_tom(&corte, vermelho) > 100);
    // A contraparte só aparece no corte.
    assert_eq!(com_tom(&quadro("cima"), vermelho), 0);
    assert!(com_tom(&quadro("cima"), azul) > 200 && com_tom(&quadro("baixo"), azul) > 200);
    let rotulada = corte.pontos[2];
    assert_eq!(rotulada, [255; 3]);

    let sem = p.em("sem.png");
    let l = [&l[1..], &["--sem-rotulo"]].concat();
    vitrine(&[&[sem.as_str()], &l[..]].concat()).unwrap();
    assert_ne!(quadro("corte").pontos[2], [255; 3]);
    let alturas = [&saida, &sem].map(|a| Tela::ler(Path::new(a)).unwrap().altura);
    assert!(
        alturas[0] > alturas[1],
        "a legenda some com o rótulo: {alturas:?}"
    );
}

#[test]
fn vitrine_do_projeto_e_o_que_ela_recusa() {
    let p = Pasta::nova("vitrine-proj");
    let [a, b] = dois(&p);
    let arq = p.em("projeto.json");
    let v = json!({"formato": 1, "pecas": {"base": {"stl": "base.stl"}},
                   "contrapartes": {"pino": {"stl": "pino.stl"}}});
    fs::write(&arq, v.to_string()).unwrap();
    let s = p.em("v.png");
    let t = vitrine(&[&s, "--projeto", &arq, "--corte", "0,0,5;0,-1,0"]).unwrap();
    diz(&t, &["1 peça(s) e 1 contraparte(s)"]);
    // Com rosca, a contraparte vai para a fase; um cilindro liso cabe em qualquer uma.
    let mut v = v;
    v["encaixes"] = json!([{"peca": "base", "contraparte": "pino", "tipo": "rosca",
                            "passo": 1.0, "eixo": [0, 0, 1]}]);
    fs::write(&arq, v.to_string()).unwrap();
    assert!(vitrine(&[&s, "--projeto", &arq]).is_ok());

    recusa(vitrine(&[&s]), "uso");
    let com = |l: &[&str]| vitrine(&[&[s.as_str(), "--pecas"], l].concat());
    let base = format!("base={a}");
    recusa(com(&[&format!("{base}:#XYZ")]), "não é cor");
    recusa(com(&[&a]), "esperava NOME=ARQUIVO");
    recusa(com(&[";"]), "nenhuma peça");
    recusa(
        com(&[&base, "--com", &format!("base={b}")]),
        "aparece duas vezes",
    );
    recusa(
        com(&[&base, "--corte", "0,0,500;0,0,1"]),
        "não passa por peça nenhuma",
    );
    recusa(com(&[&base, "--corte", "torto"]), "--corte: esperava");
    recusa(com(&[&base, "--lado", "5"]), "entre 64 e 4000");
}

#[test]
fn render_sem_rotulo() {
    let p = Pasta::nova("sem-rotulo");
    let a = gravar(&p, "c.stl", &Cena::de("c", cilindro(5.0, 0.0, 9.0)));
    let canto = |l: &[&str]| {
        let s = p.em("r.png");
        render(&[&[a.as_str(), &s, "--direcao", "1,1,-1", "--lado", "200"], l].concat()).unwrap();
        Tela::ler(Path::new(&s)).unwrap().pontos[2]
    };
    assert_eq!(canto(&[]), [255; 3]);
    assert_ne!(canto(&["--sem-rotulo"]), [255; 3]);
}

/// O que a vitrine usa vale em qualquer `render`: várias peças com cor, o miolo de cada uma,
/// um plano qualquer e as vistas separadas.
#[test]
fn render_de_varias_pecas() {
    let p = Pasta::nova("render-varias");
    let [a, b] = dois(&p);
    let (s, pasta) = (p.em("r.png"), p.em("vistas"));
    let pecas = format!("base={a}:#2060D0;pino={b}:#D04020");
    let l = [
        s.as_str(),
        "--pecas",
        &pecas,
        "--vistas",
        "frente",
        "--corte",
        "0,0,0;0,-1,0",
    ];
    let com = |mais: &[&str]| render(&[&l[..], mais].concat());
    com(&["--miolo", "peca", "--quadros", &pasta]).unwrap();
    let t = Tela::ler(Path::new(&format!("{pasta}/frente.png"))).unwrap();
    let azul = com_tom(&t, [0x20, 0x60, 0xD0]);
    assert!(azul > 200 && com_tom(&t, [0xD0, 0x40, 0x20]) > 100);
    com(&["--sem-rotulo"]).unwrap();
    let t = Tela::ler(Path::new(&s)).unwrap();
    assert!(
        com_tom(&t, [0x20, 0x60, 0xD0]) < azul / 4,
        "sem --miolo, é a cor de sempre"
    );
    recusa(com(&["--miolo", "roxo"]), "igual ou peca");
    recusa(com(&["--peca", "pino"]), "vai sem --peca");
    recusa(com(&["--mapas", &pasta]), "uso");
}
