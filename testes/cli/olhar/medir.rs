//! `analisar`, `rugosidade`, `frestas`, `secao` e `degrau`: a resposta curta e a recusa.

use crate::{
    config::separar,
    medir::{analisar, medir_degrau, medir_frestas, medir_rugosidade, medir_secao, pre_analisar},
    regiao::regiao,
    testes::{bola, comum::Pasta, curta, diz, gravar, mover, recusa, tres_pecas, virar},
};
use motor::{Cena, Objeto, analise::Relatorio, formas, tela::Tela};
use std::{fs, path::Path};

#[test]
fn analisar_peca_boa_nao_faz_imagem() {
    let p = Pasta::nova("analisar-boa");
    let a = gravar(
        &p,
        "f.mixer",
        &Cena::de("Figura", formas::caixa(10.0, 10.0, 20.0)),
    );
    diz(
        &pre_analisar(&[&a]).unwrap(),
        &[
            "analisada em",
            "0 impedimento(s), 0 aviso(s)",
            "analise_fdm.json",
        ],
    );
    diz(&pre_analisar(&[&a]).unwrap(), &["já estava pronta"]);
    let t = analisar(&[&a]).unwrap();
    assert!(t.lines().count() <= 10);
    diz(
        &t,
        &[
            "Figura: 10.0 × 10.0 × 20.0 mm, 2.0 cm³",
            "furos 0, cascas 1, arestas ruins 0",
            "contato 100.0 mm², margem de apoio 5.0 mm",
            "impede (0): nada",
            "avisos (0): nada",
            "análise guardada",
        ],
    );
    assert!(!t.contains("imagem"), "{t}");
    // Pedida, sai mesmo sem defeito e com a análise já guardada.
    let img = p.em("i.png");
    diz(
        &analisar(&[&a, "--imagem", &img]).unwrap(),
        &[&format!("imagem {img}")],
    );
    assert_eq!(Tela::ler(Path::new(&img)).unwrap().janelas.len(), 4);
}

#[test]
fn analisar_peca_ruim_mostra_onde() {
    let p = Pasta::nova("analisar-ruim");
    // Casca de bola com 0,8 mm, mais um pedaço solto no ar.
    let m = formas::juntar(&[
        formas::esfera([0.0, 0.0, 10.0], 10.0, 4),
        virar(formas::esfera([0.0, 0.0, 10.0], 9.2, 4)),
        formas::esfera([30.0, 0.0, 10.0], 3.0, 3),
    ]);
    let a = gravar(&p, "f.mixer", &Cena::de("Figura", m));
    let sem = analisar(&[&a, "--sem-imagem"]).unwrap();
    diz(
        &sem,
        &[
            "cascas 3",
            "parede mínima 0.799 mm",
            "mm em ",
            "1 casca(s) solta(s) no ar",
            "parede abaixo de 1.2 mm",
        ],
    );
    assert!(!sem.contains("\nimagem"), "{sem}");
    // A análise estava pronta, a imagem não: abre a figura e mede de novo.
    let img = p.0.join("analise/f/problemas_fdm.png");
    diz(
        &analisar(&[&a]).unwrap(),
        &["análise guardada", "problemas_fdm.png"],
    );
    let antes = std::fs::metadata(&img).unwrap().modified().unwrap();
    analisar(&[&a]).unwrap();
    assert_eq!(
        std::fs::metadata(&img).unwrap().modified().unwrap(),
        antes,
        "vale a que já existe"
    );
}

#[test]
fn analisar_muitas_pecas_cabe_em_dez_linhas() {
    let p = Pasta::nova("analisar-muitas");
    let mut c = Cena::default();
    for i in 0..7 {
        // Cada uma tem três furos e está sem apoio: sobra impedimento.
        c.objetos
            .push(Objeto::novo(format!("Figura.p{i}"), formas::malha_furada()));
    }
    let a = gravar(&p, "f.mixer", &c);
    let t = analisar(&[&a, "--sem-imagem"]).unwrap();
    assert!(t.lines().count() <= 10, "{t}");
    diz(
        &t,
        &["p0: ", "furos 3", "p4: ", "e mais 2 peça(s)", "; e mais "],
    );
    assert!(!t.contains("Figura.") && !t.contains("p5: 2"), "{t}");
}

#[test]
fn analisar_recusa_pedido_errado() {
    recusa(analisar(&[]), "uso: mixer analisar");
    recusa(pre_analisar(&["a", "b"]), "uso: mixer pre-analisar");
    recusa(analisar(&["a", "--foto"]), "não conheço --foto");
    recusa(analisar(&["nada.mixer"]), "nada.mixer");
}

#[test]
fn rugosidade_por_esfera_e_por_regiao() {
    let p = Pasta::nova("rugosidade");
    let a = gravar(&p, "f.mixer", &tres_pecas());
    // Só o braço está na área: a peça de fora não aparece.
    let t = medir_rugosidade(&[&a, "--esfera", "35,0,10,3"]).unwrap();
    assert_eq!(t.lines().count(), 1);
    diz(&t, &["braco: ", "triângulos, aresta ", "facetado "]);
    regiao(&[&a, "criar", "ponta", "--esfera", "35,0,10,3"]).unwrap();
    assert_eq!(medir_rugosidade(&[&a, "--regiao", "ponta"]).unwrap(), t);
    regiao(&[&a, "criar", "lado", "--caixa", "25,-9,0,30,9,20"]).unwrap();
    recusa(
        medir_rugosidade(&[&a, "--regiao", "lado"]),
        "só mede região do tipo esfera",
    );
    recusa(medir_rugosidade(&[&a]), "diga a área");
    recusa(
        medir_rugosidade(&[&a, "--esfera", "0,0,90,1"]),
        "não há superfície nessa área",
    );
    // Área com um triângulo só: o que não dá para medir vira traço.
    let c = gravar(&p, "c.mixer", &Cena::de("Figura", formas::cubo(20.0)));
    diz(
        &medir_rugosidade(&[&c, "--esfera", "3,-3,20,2"]).unwrap(),
        &["listras –/–/–°"],
    );
}

#[test]
fn frestas_por_peca() {
    let p = Pasta::nova("frestas");
    let vao = |v: f64| {
        formas::juntar(&[
            formas::esfera([0.0; 3], 8.0, 3),
            virar(formas::esfera([0.0; 3], 8.0 + v, 3)),
            formas::esfera([0.0; 3], 14.0, 3),
        ])
    };
    let mut c = Cena::de("Figura.a", vao(0.4));
    c.objetos
        .push(Objeto::novo("Figura.b", mover(vao(3.0), [40.0, 0.0, 0.0])));
    let a = gravar(&p, "f.mixer", &c);
    let t = medir_frestas(&[&a]).unwrap();
    diz(
        &t,
        &[
            "a: ",
            "lugar(es) com fresta até 1 mm, menor 0.4",
            "mm em ",
            "\nb: nenhuma fresta até 1 mm",
        ],
    );
    diz(
        &medir_frestas(&[&a, "--peca", "b", "--max", "4"]).unwrap(),
        &["b: ", "comum 3.0"],
    );
    for ruim in ["0", "26", "-1"] {
        recusa(medir_frestas(&[&a, "--max", ruim]), "entre 0,02 e 25 mm");
    }
    recusa(medir_frestas(&[]), "uso: mixer frestas");
}

#[test]
fn secao_diz_se_aguenta() {
    let p = Pasta::nova("secao");
    let mut c = Cena::de("Figura.corpo", formas::cubo(20.0));
    c.objetos.push(Objeto::novo(
        "Figura.pino",
        mover(formas::caixa(1.5, 4.0, 30.0), [40.0, 0.0, 0.0]),
    ));
    let a = gravar(&p, "f.mixer", &c);
    let ok = "corpo: área 400.00 mm², diâmetro de 20.00 a 28.28 mm, ok";
    assert_eq!(medir_secao(&[&a, "0,0,10", "z"]).unwrap(), ok);
    assert_eq!(medir_secao(&[&a, "0,0,10", "0,0,-2"]).unwrap(), ok);
    diz(
        &medir_secao(&[&a, "0,0,10", "x"]).unwrap(),
        &["área 400.00"],
    );
    diz(
        &medir_secao(&[&a, "0,0,10", "y"]).unwrap(),
        &["área 400.00"],
    );
    // O ponto está na segunda peça, e o limite vem do perfil.
    diz(
        &medir_secao(&[&a, "40,0,10", "z"]).unwrap(),
        &[
            "pino: área 6.00",
            "de 1.50 a 4.27 mm, abaixo do mínimo de 2 mm",
        ],
    );
    diz(
        &medir_secao(&[&a, "40,0,10", "z", "--perfil", "fdm_bico02_petg"]).unwrap(),
        &["mm, ok"],
    );
    recusa(
        medir_secao(&[&a, "0,0,90", "z"]),
        "o plano não corta a peça",
    );
    recusa(medir_secao(&[&a, "13,0,10", "z"]), "nesse corte");
    // Peça furada bem no corte: recusa com o nome dela, mesmo havendo outras.
    let mut furada = c.clone();
    let m = &mut furada.objetos[0].malha;
    let lado = |t: &[u32; 3]| t.iter().all(|&v| m.posicoes[v as usize][0] > 9.0);
    let t = m.triangulos.iter().position(lado).unwrap();
    m.triangulos.remove(t);
    let b = gravar(&p, "g.mixer", &furada);
    let erros: Vec<String> = ["-1,-1,10", "-1,1,10", "1,-1,10", "1,1,10"]
        .iter()
        .filter_map(|q| medir_secao(&[&b, q, "z"]).err())
        .collect();
    assert_eq!(erros.len(), 4);
    assert!(
        erros
            .iter()
            .any(|e| e.starts_with("corpo: a malha está aberta")),
        "{erros:?}"
    );
    recusa(medir_secao(&[&a, "0,0,10"]), "uso: mixer secao");
    recusa(medir_secao(&[&a, "0,0,10", "w"]), "esperava 3 número(s)");
    recusa(medir_secao(&[&a, "0,0", "z"]), "esperava 3 número(s)");
}

#[test]
fn degrau_na_borda_da_regiao() {
    let p = Pasta::nova("degrau");
    let a = gravar(&p, "f.mixer", &bola(10.0));
    regiao(&[&a, "criar", "topo", "--esfera", "0,0,20,6"]).unwrap();
    regiao(&[&a, "criar", "tudo", "--esfera", "0,0,10,90"]).unwrap();
    let t = medir_degrau(&[&a, "--regiao", "topo"]).unwrap();
    diz(&t, &["Figura: ", "pontos da borda, salto 0.0", "maior 0.0"]);
    recusa(
        medir_degrau(&[&a, "--regiao", "tudo"]),
        "pega a peça inteira",
    );
    recusa(medir_degrau(&[&a]), "diga a emenda com --regiao");
    recusa(medir_degrau(&[&a, "--regiao", "x"]), "não há região x");
}

/// Itens 8.53 e 8.67: o lado vale só na conta, e com `--saida` nada nasce ao lado da figura.
#[test]
fn analisa_no_lado_dito_e_grava_so_onde_se_pediu() {
    separar(&[]).unwrap();
    let p = Pasta::nova("ana-lado");
    let bola = Cena::de("bola", formas::esfera([0.0; 3], 10.0, 3));
    let a = gravar(&p, "bola.stl", &bola);
    let json = p.em("r.json");
    let t = analisar(&[&a, "--lado", "0,0,-1", "--saida", &json]).unwrap();
    curta(&t);
    diz(&t, &["só 3.7 mm² planos encostam", "g maciça", "r.json"]);
    let r: Relatorio = serde_json::from_slice(&fs::read(&json).unwrap()).unwrap();
    assert_eq!(r.problemas[0].regra, "mesa_errada");
    assert!(r.pecas[0].balanco.area_mm2 > 100.0);
    let mut l: Vec<_> = fs::read_dir(&p.0).unwrap().collect();
    assert_eq!(l.len(), 2, "{l:?}");
    // Sem `--saida` ela fica guardada, e outro lado é outra conta.
    let guardada = |lado: &str| {
        let t = analisar(&[&a, "--lado", lado, "--sem-imagem"]).unwrap();
        t.contains("análise guardada")
    };
    assert!(!guardada("0,0,-1") && guardada("0,0,-1") && !guardada("1,0,0"));
    l.clear();
    recusa(analisar(&[&a, "--saida", &a]), "o próprio arquivo");
    recusa(analisar(&[&a, "--lado", "1,2"]), "--lado");
    recusa(analisar(&[&a, "--rosca"]), "camada de rosca");
}
