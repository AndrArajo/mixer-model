//! Passos 4.4, 4.5, 4.7 e 4.10: o que a pessoa escreve e o que o motor entende.

use motor::{
    frase::{Para, Parada, Pergunta, Vocabulario, escolha, ler, limpo},
    lado::Lado,
};

fn nomes() -> Vocabulario {
    let l = [
        ("cabeça", Lado::Meio),
        ("cabeça > cabelo", Lado::Meio),
        ("cabeça > cabelo > mecha 3", Lado::Esquerda),
        ("cabeça > orelha direita", Lado::Direita),
        ("cabeça > orelha esquerda", Lado::Esquerda),
        ("camisa", Lado::Meio),
        ("camisa > gola", Lado::Meio),
        ("camisa > manga", Lado::Direita),
        ("casaco", Lado::Meio),
        ("casaco > manga", Lado::Esquerda),
        ("tênis > cadarço", Lado::Direita),
        ("bota > cadarço", Lado::Direita),
    ];
    Vocabulario {
        nomes: l.map(|(n, l)| (n.into(), l)).into(),
        pecas: vec!["Figura.base".into(), "Figura.corpo".into()],
        regioes: vec!["zona_dos_olhos".into()],
    }
}

#[track_caller]
fn entendi(pedido: &str) -> String {
    match ler(pedido, &nomes()) {
        Ok(n) => n.to_string(),
        Err(e) => panic!("{pedido}: {e}"),
    }
}

#[track_caller]
fn erro(pedido: &str) -> String {
    match ler(pedido, &nomes()) {
        Err(Parada::Erro(e)) => e,
        r => panic!("{pedido}: devia recusar, e deu {r:?}"),
    }
}

#[track_caller]
fn pergunta(pedido: &str) -> Pergunta {
    match ler(pedido, &nomes()) {
        Err(Parada::Pergunta(p)) => p,
        r => panic!("{pedido}: devia perguntar, e deu {r:?}"),
    }
}

#[test]
fn o_que_se_escreve_e_o_que_se_entende() {
    for (pedido, quer) in [
        ("tudo", "a figura inteira"),
        ("a figura inteira", "a figura inteira"),
        ("Camisa", "camisa"),
        ("camisa + costas", "camisa, só a face das costas"),
        (
            "camisa + costas - gola",
            "camisa, só a face das costas, sem camisa > gola",
        ),
        ("camisa costas", "camisa, só a face das costas"),
        (
            "camisa - (gola + manga direita)",
            "camisa, sem (camisa > gola mais camisa > manga)",
        ),
        ("gola & frente", "camisa > gola, só a face da frente"),
        ("camisa & casaco", "o que camisa e casaco têm em comum"),
        ("camisa sem costas", "camisa, sem a face das costas"),
        ("cabelo", "cabeça > cabelo"),
        ("camisa gola", "camisa > gola"),
        ("gola da camisa", "camisa > gola"),
        ("mecha 3 do cabelo", "cabeça > cabelo > mecha 3"),
        ("orelha direita", "cabeça > orelha direita"),
        ("orelha da direita", "cabeça > orelha direita"),
        (
            "orelhas",
            "cabeça > orelha direita mais cabeça > orelha esquerda",
        ),
        ("manga esquerda", "casaco > manga"),
        ("base", "a peça Figura.base"),
        ("zona_dos_olhos", "a região zona_dos_olhos"),
        ("parte 12", "parte 12"),
        ("#12 + 14", "parte 12 mais parte 14"),
        ("as partes 3 e 4", "parte 3 mais parte 4"),
        ("em 1.5, -2, 30", "a parte em 1.5, -2, 30"),
        ("no ponto 1, 2, 3", "a parte em 1, 2, 3"),
        ("casca em 1, 2, 3", "a casca em 1, 2, 3"),
        ("até 8 mm da gola", "até 8 mm em volta de camisa > gola"),
        (
            "a menos de 3 mm da gola",
            "até 3 mm em volta de camisa > gola",
        ),
        ("até 2,5 mm de 1, 2, 3", "até 2,5 mm do ponto 1, 2, 3"),
        ("vermelho", "o que é vermelho, na figura toda"),
        (
            "vermelho + azul",
            "o que é vermelho, na figura toda mais o que é azul, na figura toda",
        ),
        ("camisa #A03020", "camisa, só a cor #A03020"),
        (
            "camisa, cor em 1, 2, 3",
            "camisa, só a cor do ponto 1, 2, 3",
        ),
        (
            "camisa esquerda da figura",
            "camisa, só a parte à esquerda da figura",
        ),
        (
            "acima de 100 mm",
            "a altura acima de 100 mm, na figura toda",
        ),
        (
            "corpo entre 10 e 20,5 mm",
            "a peça Figura.corpo, só a altura de 10 a 20,5 mm",
        ),
        (
            "base abaixo de 3",
            "a peça Figura.base, só a altura abaixo de 3 mm",
        ),
        ("camisa, metade de cima", "camisa, só a metade de cima"),
        (
            "terço da direita da camisa",
            "camisa, só o terço da direita da figura",
        ),
        (
            "quarto de baixo do cabelo",
            "cabeça > cabelo, só o quarto de baixo",
        ),
        ("camisa virada para cima", "camisa, só a face de cima"),
        (
            "parede < 1,2 mm",
            "a parede abaixo de 1,2 mm, na figura toda",
        ),
        (
            "parede mais fina que 1 mm",
            "a parede abaixo de 1 mm, na figura toda",
        ),
        (
            "espessura de mais de 5 mm",
            "a parede acima de 5 mm, na figura toda",
        ),
        (
            "gola, parede entre 1 e 2 mm",
            "camisa > gola, só a parede de 1 a 2 mm",
        ),
        ("furos", "a borda dos furos, na figura toda"),
        ("arestas ruins", "as arestas ruins, na figura toda"),
        (
            "cruzamentos do corpo",
            "a peça Figura.corpo, só as faces que se cruzam",
        ),
        ("lascas soltas", "as cascas soltas, na figura toda"),
        ("gola, crescer 1 mm", "camisa > gola, mais 1 mm em volta"),
        (
            "gola, crescer 1 mm até a costura",
            "camisa > gola, mais 1 mm em volta até a costura",
        ),
        (
            "gola, encolher 0,5 mm",
            "camisa > gola, menos 0,5 mm na borda",
        ),
        (
            "gola, alisar a borda",
            "camisa > gola, com a borda alisada em 0,5 mm",
        ),
        (
            "gola, alisar 1 mm",
            "camisa > gola, com a borda alisada em 1 mm",
        ),
        (
            "gola, tapar buracos",
            "camisa > gola, com os buracos tapados",
        ),
        (
            "gola, só o maior pedaço",
            "camisa > gola, só o maior pedaço",
        ),
        (
            "gola, tirar o que passa da costura",
            "camisa > gola, sem o que passa da costura",
        ),
        (
            "gola, até a costura",
            "camisa > gola, sem o que passa da costura",
        ),
        (
            "camisa, tirar as costas",
            "camisa, sem (camisa, só a face das costas)",
        ),
        ("camisa, tirar a gola", "camisa, sem camisa > gola"),
        (
            "camisa - frente vermelha",
            "camisa, sem camisa, só a face da frente, só o que é vermelho",
        ),
    ] {
        let deu = entendi(pedido);
        // O parêntese só importa onde muda a conta.
        let sem = |t: &str| t.replace(['(', ')'], "");
        assert_eq!(sem(&deu), sem(quer), "{pedido}");
    }
}

#[test]
fn a_mesma_palavra_para_duas_coisas_vira_pergunta() {
    let l = |p: &Pergunta| -> Vec<String> { p.opcoes.iter().map(|o| o.pedido.clone()).collect() };
    let p = pergunta("orelha");
    assert_eq!(p.texto, "\"orelha\" serve para 2 áreas:");
    assert_eq!(
        l(&p),
        ["cabeça > orelha direita", "cabeça > orelha esquerda"]
    );
    // Cada opção já é o pedido inteiro, pronto para repetir.
    let p = pergunta("tudo - manga, crescer 1 mm");
    assert_eq!(l(&p)[0], "tudo - camisa > manga, crescer 1 mm");
    assert!(ler(&l(&p)[0], &nomes()).is_ok());
    // Os dois cadarços são da direita: o lado não resolve.
    assert_eq!(pergunta("cadarço direito").opcoes.len(), 2);

    let p = pergunta("camisa + vermelho - gola");
    assert_eq!(
        l(&p),
        ["camisa & vermelho - gola", "camisa + (vermelho) - gola"]
    );
    assert_eq!(
        entendi(&l(&p)[1]),
        "camisa mais o que é vermelho, na figura toda, sem camisa > gola"
    );

    let p = pergunta("camisa à esquerda da tela");
    assert_eq!(p.opcoes[0].pedido, "camisa à direita da figura");
    assert_eq!(
        p.opcoes[0].nota,
        "direita da figura, à esquerda na vista de frente"
    );
    // Um nome só, mas não com as palavras ditas.
    let p = pergunta("mecha");
    assert_eq!(l(&p), ["cabeça > cabelo > mecha 3"]);
    assert!(p.texto.contains("só um nome parecido"));
}

#[test]
fn pedido_que_nao_se_entende_e_recusado() {
    for (pedido, diz) in [
        ("", "está vazio"),
        ("camisa +", "acaba no meio"),
        ("camisa + & gola", "não entendi \"& gola\""),
        ("camisa cabelo", "falta um sinal"),
        ("(camisa + gola", "falta fechar um parêntese"),
        ("camisa) + gola", "sobrou \") + gola\""),
        ("camisa % gola", "não entendi o sinal %"),
        ("asa", "não conheço \"asa\". Existem: "),
        ("camiza", "Seria camisa?"),
        ("gola, crescer", "falta dizer quantos mm"),
        ("gola, crescer 2 cm", "a medida é em mm, e não em cm"),
        ("cima", "sozinho não basta"),
        ("camisa virada para a gola", "virado para onde?"),
        ("metade da camisa", "metade de onde?"),
        ("entre 20 e 10 mm", "não sobra nada"),
        ("parede 3 mm", "parede de quanto?"),
        ("cor", "cor de onde?"),
        ("casca", "casca de onde?"),
        ("até 3 mm", "de quê?"),
        ("camisa, gola", "depois da vírgula vem um ajuste"),
        ("#xy", "não é parte (#12) nem cor"),
    ] {
        let e = erro(pedido);
        assert!(
            e.contains(diz),
            "{pedido}: esperava \"{diz}\", veio \"{e}\""
        );
    }
    let vazio = Vocabulario::default();
    let e = ler("asa", &vazio).unwrap_err().to_string();
    assert!(e.contains("nada tem nome nesta figura ainda"));
}

#[test]
fn opcao_no_fim_do_pedido() {
    assert_eq!(escolha("camisa, opção 2"), ("camisa", Some(2)));
    assert_eq!(escolha("mão opcao 1"), ("mão", Some(1)));
    assert_eq!(escolha("camisa"), ("camisa", None));
    assert_eq!(escolha("camisa, opção 1,5").1, None);
    assert_eq!(limpo("  Óculos do JOÃO "), "oculos do joao");
}

#[test]
fn pergunta_com_muitas_opcoes_cabe_na_tela() {
    let v = Vocabulario {
        nomes: (1..=12)
            .map(|n| (format!("cabelo {n} > mecha"), Lado::Meio))
            .collect(),
        ..Vocabulario::default()
    };
    let t = ler("mecha", &v).unwrap_err().to_string();
    assert!(t.contains("serve para 12 áreas") && t.contains("e mais 5"));
    assert!(t.lines().count() <= 10, "{t}");
    let erro: String = Parada::from("não deu").into();
    assert_eq!(erro, "não deu");
}

/// A figura olha para -Y: a direita dela é -X.
#[test]
fn cada_lado_aponta_para_onde_a_figura_diz() {
    for (palavra, nome, para, vetor) in [
        ("frente", "da frente", Para::Frente, [0.0, -1.0, 0.0]),
        ("costas", "das costas", Para::Costas, [0.0, 1.0, 0.0]),
        ("cima", "de cima", Para::Cima, [0.0, 0.0, 1.0]),
        ("baixo", "de baixo", Para::Baixo, [0.0, 0.0, -1.0]),
        (
            "direita",
            "da direita da figura",
            Para::Direita,
            [-1.0, 0.0, 0.0],
        ),
        (
            "esquerda",
            "da esquerda da figura",
            Para::Esquerda,
            [1.0, 0.0, 0.0],
        ),
    ] {
        assert_eq!(para.vetor(), vetor, "{palavra}");
        let deu = entendi(&format!("camisa virada para a {palavra}"));
        assert_eq!(deu, format!("camisa, só a face {nome}"));
    }
}

/// Só o que fala da figura inteira passa a falar da parte. O que já tem nome continua igual.
#[test]
fn o_pedido_feito_para_uma_parte_fala_dela() {
    for (pedido, quer) in [
        ("tudo", "parte 5"),
        ("camisa", "camisa"),
        ("vermelho", "parte 5, só o que é vermelho"),
        ("tudo - gola", "parte 5, sem camisa > gola"),
        ("tudo sem costas", "parte 5, sem a face das costas"),
        ("camisa + tudo", "camisa mais parte 5"),
        ("tudo & casaco", "o que parte 5 e casaco têm em comum"),
        ("tudo, crescer 1 mm", "parte 5, mais 1 mm em volta"),
        ("até 8 mm da gola", "até 8 mm em volta de camisa > gola"),
    ] {
        let no = ler(pedido, &nomes()).unwrap().na_parte(5);
        assert_eq!(no.to_string(), quer, "{pedido}");
    }
}
