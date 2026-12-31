//! Roda o `mixer` de verdade: o que sai na tela e o código de saída.

#[path = "../comum.rs"]
mod comum;

use comum::Pasta;
use motor::{Cena, arquivos, formas};
use std::process::Command;

fn mixer(args: &[&str]) -> (bool, String, String) {
    let s = Command::new(env!("CARGO_BIN_EXE_mixer"))
        .args(args)
        .output()
        .unwrap();
    let texto = |b: Vec<u8>| String::from_utf8(b).unwrap();
    (s.status.success(), texto(s.stdout), texto(s.stderr))
}

#[test]
fn ajuda_versao_e_comando_errado() {
    let (certo, ajuda, _) = mixer(&[]);
    assert!(certo && ajuda.contains("mixer analisar ARQUIVO"));
    assert_eq!(mixer(&["--help"]).1, ajuda);
    assert_eq!(
        mixer(&["--version"]).1.trim(),
        concat!("mixer ", env!("CARGO_PKG_VERSION"))
    );
    let (certo, saida, erro) = mixer(&["voar"]);
    assert!(!certo && saida.is_empty() && erro.starts_with("erro: não conheço esse comando"));
}

#[test]
fn cada_comando_chega_no_lugar_certo() {
    for (comando, diz) in [
        ("pre-analisar", "uso: mixer pre-analisar"),
        ("analisar", "uso: mixer analisar"),
        ("rugosidade", "uso: mixer rugosidade"),
        ("frestas", "uso: mixer frestas"),
        ("secao", "uso: mixer secao"),
        ("degrau", "uso: mixer degrau"),
        ("regiao", "uso: mixer regiao"),
        ("render", "uso: mixer render"),
        ("montar", "uso: mixer montar"),
        ("ponto", "uso: mixer ponto"),
        ("regua", "uso: mixer regua"),
        ("novo", "uso: mixer novo"),
        ("corrigir", "uso: mixer corrigir"),
        ("fechar-local", "uso: mixer fechar-local"),
        ("ensaiar", "uso: mixer ensaiar"),
        ("sessao", "uso: mixer sessao"),
        ("desfazer", "uso: mixer desfazer"),
        ("refazer", "uso: mixer refazer"),
        ("versoes", "uso: mixer versoes"),
        ("estado", "uso: mixer estado"),
        ("descartar", "uso: mixer descartar"),
        ("exportar", "uso: mixer exportar"),
        ("comparar", "uso: mixer comparar"),
        ("validar", "uso: mixer validar"),
        ("revisar", "uso: mixer revisar"),
        ("criterio", "uso: mixer criterio"),
        ("travar", "uso: mixer travar"),
        ("aceitar-zona", "uso: mixer aceitar-zona"),
        ("medida", "uso: mixer medida"),
        ("decidir", "uso: mixer decidir"),
        ("ver", "uso: mixer ver"),
        ("diario", "uso: mixer diario"),
        ("historico", "uso: mixer historico"),
        ("insumos", "uso: mixer insumos"),
        ("plugin", "uso: mixer plugin"),
        ("partes", "uso: mixer partes"),
        ("etiquetas", "uso: mixer etiquetas"),
        ("nomear", "uso: mixer nomear"),
        ("area", "uso: mixer area"),
        ("dividir", "uso: mixer dividir"),
        ("juntar", "uso: mixer juntar"),
        ("info", "uso: mixer info"),
        ("importar", "uso: mixer importar"),
        ("pedir", "uso: mixer pedir"),
        ("problemas", "uso: mixer problemas"),
        ("consertar", "uso: mixer consertar"),
        ("imprimir", "uso: mixer imprimir"),
        ("montagem", "uso: mixer montagem"),
        ("primeira", "uso: mixer primeira"),
    ] {
        let (certo, _, erro) = mixer(&[comando]);
        assert!(!certo && erro.contains(diz), "{comando}: {erro}");
    }
}

/// Passos 4.7 e 4.9: na dúvida o programa sai com erro, e quem chama não segue adiante.
#[test]
fn a_area_em_palavras_no_programa_de_verdade() {
    let p = Pasta::nova("comando-area");
    let a = p.em("boneco.mixer");
    arquivos::gravar(&comum::boneco_pintado(), a.as_ref()).unwrap();
    for (nome, cor) in [("camisa", "vermelho"), ("mão direita", "bege direita")] {
        assert!(mixer(&["nomear", &a, nome, cor]).0, "{nome}");
    }
    assert!(mixer(&["nomear", &a, "mão esquerda", "bege - mão direita"]).0);
    let (certo, saida, _) = mixer(&["area", &a, "camisa"]);
    assert!(certo && saida.contains("tamanho: 12 × 8 × 12 mm, 558 mm²"));
    let (certo, saida, erro) = mixer(&["area", &a, "mão"]);
    assert!(!certo && saida.is_empty() && erro.contains("1) mão direita"));
    assert!(erro.contains("2) mão esquerda"), "{erro}");
    let (certo, _, erro) = mixer(&["area", &a, "camisa", "--espera", "até 5 mm"]);
    assert!(!certo && erro.contains("não é o que se esperava"));
}

#[test]
fn importar_info_e_casos() {
    let p = Pasta::nova("comando");
    let mut m = formas::cubo(20.0);
    m.posicoes.iter_mut().for_each(|p| p[2] *= 2.0);
    let (a, b) = (p.em("a.stl"), p.em("b.mixer"));
    arquivos::gravar(&Cena::de("x", m), a.as_ref()).unwrap();
    // Com o Y para cima, a peça de 40 mm de altura deita.
    let (certo, saida, _) = mixer(&["importar", &a, &b, "--cima", "y"]);
    assert!(certo && saida.contains("20.0 × 40.0 × 20.0 mm"), "{saida}");
    assert!(
        mixer(&["info", &a, "--cima", "z"])
            .1
            .contains("20.0 × 20.0 × 40.0 mm")
    );
    assert!(mixer(&["info", &b]).1.contains("20.0 × 40.0 × 20.0 mm"));
    assert!(
        mixer(&["casos", &p.em("")])
            .1
            .contains("0 casos nesta máquina")
    );
    let s = Command::new(env!("CARGO_BIN_EXE_mixer"))
        .arg("casos")
        .current_dir(&p.0)
        .output()
        .unwrap();
    assert!(s.status.success());
}

/// Passo 3.9: a ajuda e o `mapa` conhecem todos os comandos.
#[test]
fn ajuda_e_mapa_saem_da_mesma_tabela() {
    let (certo, mapa, _) = mixer(&["mapa"]);
    assert!(certo && mapa.lines().count() <= 10, "{mapa}");
    let ajuda = mixer(&[]).1;
    for c in [
        "novo",
        "corrigir",
        "comparar",
        "validar",
        "revisar",
        "criterio",
        "versoes",
        "descartar",
        "estado",
        "ver",
        "diario",
        "decidir",
        "ref",
        "mapa",
        "ensaiar",
        "insumos",
        "plugin",
    ] {
        assert!(
            ajuda.contains(&format!("mixer {c} ")),
            "a ajuda não tem {c}"
        );
        assert!(
            mapa.split([' ', ',', '\n']).any(|p| p == c),
            "o mapa não tem {c}"
        );
    }
    assert!(mixer(&["ref", "escalar"]).1.contains("fator (obrigatório)"));
    assert!(mixer(&["casos", "a", "b"]).2.contains("uso: mixer casos"));
}

/// Passos 3.3, 3.4 e 3.10 pelo comando de verdade, em processos separados.
#[test]
fn fio_completo_pela_linha_de_comando() {
    use std::{io::Write, process::Stdio};
    let p = Pasta::nova("comando-fio");
    let (a, t) = (p.em("cubo.stl"), p.em("cubo"));
    arquivos::gravar(&Cena::de("x", formas::cubo(20.0)), a.as_ref()).unwrap();
    let (certo, saida, erro) = mixer(&["novo", &a, "--nome", &t, "--altura", "40"]);
    assert!(certo && saida.contains("v00 → v01"), "{saida}{erro}");
    // Recusa sai com erro.
    let quebra = r#"{"op": "escalar", "fator": 1.1}"#;
    let (certo, _, erro) = mixer(&["corrigir", &t, "--op", quebra]);
    assert!(!certo && erro.contains("falta dizer a zona"));
    let mut s = Command::new(env!("CARGO_BIN_EXE_mixer"))
        .args(["sessao", &t])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let pedido = r#"{"zona": "tudo", "operacoes": [{"op": "escalar", "fator": 1.1}]}"#;
    write!(s.stdin.take().unwrap(), "corrigir {pedido}\ngravar maior\n").unwrap();
    let saida = String::from_utf8(s.wait_with_output().unwrap().stdout).unwrap();
    assert!(
        saida.contains("veredito: aceita") && saida.ends_with("v02\n"),
        "{saida}"
    );
    let (certo, saida, erro) = mixer(&["exportar", &t]);
    assert!(certo, "{erro}");
    let stl = saida.trim().rsplit(' ').next().unwrap();
    assert!(mixer(&["info", stl]).1.contains("44.0 × 44.0 × 44.0 mm"));
}

/// Item 8.32, com um terminal de verdade: Tab completa e a seta para cima repete.
#[test]
fn as_teclas_do_terminal_da_linha() {
    use std::{io::Write, process::Stdio, thread::sleep, time::Duration};
    let p = Pasta::nova("comando-teclas");
    let (a, t) = (p.em("cubo.stl"), p.em("cubo"));
    arquivos::gravar(&Cena::de("x", formas::cubo(20.0)), a.as_ref()).unwrap();
    assert!(mixer(&["novo", &a, "--nome", &t]).0);
    let comando = format!("{} linha {t}", env!("CARGO_BIN_EXE_mixer"));
    let mut c = Command::new("script")
        .args(["-qec", &comando, "/dev/null"])
        .env("TERM", "xterm")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut e = c.stdin.take().unwrap();
    // A última é Ctrl-C, que só limpa a linha, e depois Ctrl-D, que sai.
    for teclas in ["em tu\t: mov\t z=1\r", "\x1b[A\r", "lixo\x03", "\x04"] {
        sleep(Duration::from_secs(2));
        e.write_all(teclas.as_bytes()).unwrap();
        e.flush().unwrap();
    }
    let s = c.wait_with_output().unwrap();
    let s = String::from_utf8_lossy(&s.stdout);
    assert!(
        s.contains("v00 + 2 passo(s) sem gravar") && s.contains("fica o rascunho"),
        "{s}"
    );
}

/// 0 passa, 1 não passa, 2 erro de uso ou de configuração, nos comandos novos.
#[test]
fn o_codigo_de_saida_dos_pedidos() {
    let codigo = |args: &[&str]| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_mixer"));
        c.args(args).output().unwrap().status.code().unwrap()
    };
    let p = Pasta::nova("comando-codigo");
    let (inteira, furada) = (p.em("inteira.mixer"), p.em("furada.mixer"));
    let mut m = formas::cubo(20.0);
    arquivos::gravar(&Cena::de("Figura", m.clone()), inteira.as_ref()).unwrap();
    m.triangulos.pop();
    arquivos::gravar(&Cena::de("Figura", m), furada.as_ref()).unwrap();
    let (boa, ruim) = (p.em("boa"), p.em("ruim"));
    assert_eq!(codigo(&["novo", &inteira, "--nome", &boa]), 0);
    assert_eq!(codigo(&["novo", &furada, "--nome", &ruim]), 0);

    assert_eq!(codigo(&["problemas", &boa]), 0);
    assert_eq!(codigo(&["problemas", &ruim]), 1);
    assert_eq!(codigo(&["problemas", &ruim, "P1"]), 0);
    // Um pino mais largo que o corte não cabe, e um valor fora do campo é erro de uso.
    let cima = r#"{"caixa": [[-20, -20, 10], [20, 20, 30]]}"#;
    let separar = |d: &str| codigo(&["pedir", &boa, "separar", cima, "nome=Figura.cima", d]);
    assert_eq!(separar("diametro=19"), 1);
    assert_eq!(separar("diametro=900"), 2);
    for uso in [
        &["pedir", &boa, "engrosar"][..],
        &["pedir"],
        &["consertar", &ruim, "P99"],
        &["problemas", "nao-existe"],
        &["problemas", &boa, "--config", "nao-existe"],
    ] {
        assert_eq!(codigo(uso), 2, "{uso:?}");
    }
    // Os da v0.7.0 também (item 8.44).
    for antigo in [
        &["voar"][..],
        &["analisar"],
        &["info", "--config", "nao-existe"],
    ] {
        assert_eq!(codigo(antigo), 2, "{antigo:?}");
    }
}

fn codigo(args: &[&str]) -> i32 {
    let mut c = Command::new(env!("CARGO_BIN_EXE_mixer"));
    c.args(args).output().unwrap().status.code().unwrap()
}

/// Item 8.44: 0 passa, 1 não passa, 2 erro de uso ou de configuração, em todos os comandos.
#[test]
fn erro_de_uso_e_de_configuracao_saem_com_2() {
    let p = Pasta::nova("comando-codigos");
    let a = p.em("a.mixer");
    let mut c = Cena::de("base", formas::caixa(20.0, 20.0, 5.0));
    let mut alto = formas::caixa(10.0, 10.0, 5.0);
    alto.posicoes.iter_mut().for_each(|p| p[2] += 4.0);
    c.objetos.push(motor::Objeto::novo("topo", alto));
    arquivos::gravar(&c, a.as_ref()).unwrap();
    for erro in [
        &["voar"][..],
        &["analisar"],
        &["analisar", "nao-existe.stl"],
        &["info", "--config", "nao-existe"],
        &["analisar", &a, "--perfil", "nao-existe"],
        &["pecas-conferir", &a, "--tipo", "nao-existe"],
        &[
            "pecas-conferir",
            &a,
            "--ajustar",
            "encaixes.tipos.pino.aceita=[0,1]",
        ],
        &["exportar", &p.em("nada")],
        &["validar", &p.em("nada")],
        &["config", "conferir", "--config", "nao-existe"],
    ] {
        assert_eq!(codigo(erro), 2, "{erro:?}");
    }
    // As peças se atravessam, e uma não sai da outra: a conta foi feita, e a resposta é não.
    assert_eq!(codigo(&["pecas-conferir", &a, "--tipo", "colado"]), 1);
    assert_eq!(codigo(&["pecas-conferir", &a, "base", "topo"]), 1);
    assert_eq!(codigo(&["analisar", &a, "--sem-imagem"]), 0, "só mede");
    let (fina, t) = (p.em("fina.mixer"), p.em("t"));
    let chapa = Cena::de("Figura", formas::caixa(30.0, 30.0, 0.7));
    arquivos::gravar(&chapa, fina.as_ref()).unwrap();
    let (certo, _, erro) = mixer(&["novo", &fina, "--nome", &t]);
    assert!(certo, "{erro}");
    assert_eq!(codigo(&["exportar", &t]), 1, "a parede não deixa");
    assert_eq!(codigo(&["exportar", &t, "--formatos", "xyz"]), 2);
    let stl = p.em("fina.stl");
    arquivos::gravar(&chapa, stl.as_ref()).unwrap();
    assert_eq!(codigo(&["info", &stl, "--cima=y"]), 0);
}

/// Item 8.45: `--help` em cada comando mostra o uso dele, e nada acontece.
#[test]
fn todo_comando_tem_ajuda() {
    let ajuda = mixer(&[]).1;
    let nomes = ajuda.lines().filter_map(|l| l.strip_prefix("  mixer "));
    let nomes: Vec<&str> = nomes.map(|l| l.split(' ').next().unwrap()).collect();
    assert!(nomes.len() > 50, "{nomes:?}");
    for n in nomes {
        let (certo, saida, erro) = mixer(&[n, "--help"]);
        assert!(certo && erro.is_empty(), "{n}: {erro}");
        assert!(saida.contains(&format!("mixer {n}")), "{n}: {saida}");
    }
    let t = mixer(&["pecas-conferir", "x", "--help"]).1;
    assert!(
        t.contains("--eixo X,Y,Z") && t.contains("recusa apertado"),
        "{t}"
    );
    // Valor colado vale também no que serve para todos.
    let t = mixer(&[
        "config",
        "parede_min",
        "--ajustar=perfis.fdm.parede_min_mm=1.7",
    ])
    .1;
    assert!(t.contains("1.7"), "{t}");
}

/// Os testes de dentro do `mixer` desenham pequeno, para correr: ver `olhar::lado_padrao`. O
/// tamanho de verdade, e o que uma mudança pequena mostra nele, se prova aqui.
#[test]
fn a_imagem_sem_tamanho_pedido_sai_no_tamanho_de_verdade() {
    let p = Pasta::nova("comando-imagem");
    let (a, t) = (p.em("a.mixer"), p.em("t"));
    let mut c = Cena::de("cubo", formas::cubo(20.0));
    let mut caroco = formas::cubo(1.0);
    (caroco.posicoes.iter_mut()).for_each(|p| *p = [p[0] + 5.0, p[1] - 11.0, p[2] + 10.0]);
    c.objetos.push(motor::Objeto::novo("caroço", caroco));
    arquivos::gravar(&c, a.as_ref()).unwrap();
    let tamanho = |a: &str| image::image_dimensions(a).unwrap();
    let b = p.em("b.png");
    let (certo, saida, erro) = mixer(&["render", &a, &b, "--vistas", "frente"]);
    assert!(
        certo && saida.contains("1 vista(s), 800 × 800"),
        "{saida}{erro}"
    );
    assert_eq!(tamanho(&b), (800, 800));
    assert!(mixer(&["novo", &a, "--nome", &t]).0);
    // Só o caroço sobe: duas linhas de três vistas inteiras e mais duas de perto, de 500 cada.
    let (c, so_ele) = (p.em("c.png"), "em \"caroço\": mover z=0.5");
    let (certo, saida, erro) = mixer(&["linha", &t, so_ele, "--simular", "--imagem", &c]);
    assert!(certo, "{saida}{erro}");
    let (largura, altura) = tamanho(&c);
    assert!(largura > 1500 && altura > 1900, "{largura} × {altura}");
}
