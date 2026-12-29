//! `regiao` pela linha de comando.

use crate::{
    regiao::regiao,
    testes::{bola, comum::Pasta, diz, gravar, recusa, tres_pecas},
};
use motor::formas;

#[test]
fn regiao_criar_listar_trocar_e_apagar() {
    let p = Pasta::nova("regiao");
    let a = gravar(&p, "f.mixer", &tres_pecas());
    diz(&regiao(&[&a]).unwrap(), &["nenhuma região em"]);
    diz(
        &regiao(&[
            &a,
            "criar",
            "ponta",
            "--esfera",
            "35,0,10,4",
            "--peca",
            "braco",
        ])
        .unwrap(),
        &["região ponta: ", "guardada em"],
    );
    recusa(
        regiao(&[&a, "criar", "ponta", "--casca", "30,0,15"]),
        "já existe; use --trocar",
    );
    regiao(&[&a, "criar", "ponta", "--casca", "30,0,15", "--trocar"]).unwrap();
    regiao(&[&a, "criar", "base", "--caixa", "-11,-11,-1,11,11,1"]).unwrap();
    let t = regiao(&[&a]).unwrap();
    diz(&t, &["base: 4 vértices, 400.0 mm²", "ponta: 642 vértices"]);

    // A mesma lista em outra figura: uma mudou de tamanho e a outra sumiu.
    let mut c = tres_pecas();
    c.objetos[1].posicao = [90.0, 0.0, 10.0];
    c.objetos[0].malha = formas::cubo(12.0);
    let b = gravar(&p, "g.mixer", &c);
    diz(
        &regiao(&[&b]).unwrap(),
        &["base: 4 vértices, 144.0 mm² · a área tinha 400.0"],
    );

    diz(
        &regiao(&[&a, "apagar", "ponta"]).unwrap(),
        &["região ponta apagada; ficaram 1"],
    );
    recusa(regiao(&[&a, "apagar", "ponta"]), "Existem: base");
    recusa(regiao(&[]), "uso: mixer regiao");
    recusa(regiao(&[&a, "mudar", "base"]), "uso: mixer regiao");
    recusa(
        regiao(&[&a, "criar", "nada", "--esfera", "0,0,90,1"]),
        "não pegou nenhum vértice",
    );
    // Área que existe na outra figura e não nesta.
    let onde = p.em("outra.json");
    regiao(&[
        &b,
        "criar",
        "longe",
        "--esfera",
        "90,0,10,6",
        "--regioes",
        &onde,
    ])
    .unwrap();
    diz(
        &regiao(&[&a, "--regioes", &onde]).unwrap(),
        &["longe: a área não pegou nenhum vértice"],
    );
}

#[test]
fn regiao_por_cor_e_por_pontos() {
    let p = Pasta::nova("regiao-cor");
    let mut c = bola(10.0);
    let m = &mut c.objetos[0].malha;
    m.cor = m
        .posicoes
        .iter()
        .map(|p| {
            if p[2] > 10.0 {
                [220, 30, 30, 255]
            } else {
                [30, 30, 220, 255]
            }
        })
        .collect();
    let a = gravar(&p, "f.mixer", &c);
    let criar =
        |nome: &str, resto: &[&str]| regiao(&[&[a.as_str(), "criar", nome][..], resto].concat());
    let vertices = |t: String| -> usize {
        t.split(": ")
            .nth(1)
            .unwrap()
            .split(' ')
            .next()
            .unwrap()
            .parse()
            .unwrap()
    };
    let cor = vertices(criar("a", &["--cor", "220,30,30"]).unwrap());
    let em = vertices(criar("b", &["--cor-em", "0,0,20", "--tolerancia", "0.1"]).unwrap());
    assert_eq!(cor, em);
    let perto = vertices(criar("c", &["--cor", "220,30,30", "--limite", "0,0,20,5"]).unwrap());
    assert!(perto > 0 && perto < cor / 2);

    let pontos = "[[0, 0, 20], [1, 0, 19.9]]";
    p.com("a.json", pontos);
    p.com("b.json", format!("{{\"pontos\": {pontos}}}"));
    let pura = vertices(criar("d", &["--pontos", &p.em("a.json"), "--tolerancia", "2"]).unwrap());
    let antiga = vertices(criar("e", &["--pontos", &p.em("b.json"), "--tolerancia", "2"]).unwrap());
    assert!(pura == antiga && pura > 0);

    recusa(criar("f", &[]), "diga uma forma, e só uma");
    recusa(
        criar("f", &["--casca", "0,0,20", "--esfera", "0,0,20,5"]),
        "diga uma forma, e só uma",
    );
    recusa(criar("f", &["--cor", "300,0,0"]), "0 a 255");
    recusa(
        criar("f", &["--cor", "1,1,1", "--cor-em", "0,0,20"]),
        "não os dois",
    );
    recusa(criar("f", &["--pontos", &p.em("nada.json")]), "nada.json");
    p.com("c.json", "[1, 2]");
    recusa(criar("f", &["--pontos", &p.em("c.json")]), "c.json");
    recusa(
        criar("f", &["--esfera", "0,0,20,5", "--peca", "Braco"]),
        "não há peça Braco",
    );
}
