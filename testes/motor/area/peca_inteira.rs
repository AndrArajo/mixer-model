//! A área que é o nome de uma peça: a que nasceu depois do mapa não "saiu do lugar", e a
//! operação de peça inteira age só nela.

use crate::{boneco::cena, pedir::Balcao};
use motor::{Cena, Objeto, formas, plano::Plano, zona::Zona};
use serde_json::{Value, json};

const PINO: &str = "construir peca=zz forma=cilindro diametro=10 altura=4";

fn nomes(b: &Balcao) -> Vec<&str> {
    b.s.cena().objetos.iter().map(|o| &*o.nome).collect()
}

fn canto(c: &Cena, nome: &str) -> [f64; 3] {
    c.malha_no_lugar(c.peca(nome).unwrap()).medir().minimo
}

#[track_caller]
fn faz(b: &mut Balcao, linha: &str) {
    let r = b.seguir(linha).unwrap();
    assert_eq!(r.recusa, None, "{linha}");
}

/// Escreve a linha, que tem de ser recusada com estas palavras e sem mudar a figura.
#[track_caller]
fn nao_faz(b: &mut Balcao, linha: &str, diz: &str) {
    let antes = b.s.cena().clone();
    let motivo = match b.seguir(linha) {
        Err(e) => e,
        Ok(r) => r.recusa.expect(linha).motivo,
    };
    assert!(motivo.contains(diz), "{linha}: {motivo}");
    assert!(*b.s.cena() == antes, "{linha} mudou a figura");
}

fn plano(b: &mut Balcao, v: &Value) -> Result<Vec<String>, String> {
    b.s.corrigir(&Plano::ler(v).unwrap()).map(|r| r.motivos)
}

#[test]
fn peca_nova_se_acha_pelo_nome_dentro_e_longe_da_figura() {
    for (nome, x) in [("nova-longe", 80), ("nova-dentro", 0)] {
        let mut b = Balcao::do_boneco(nome);
        faz(&mut b, &format!("{PINO} x={x}"));
        let antes = b.s.cena().clone();
        faz(&mut b, "em \"zz\": mover x=5");
        let c = b.s.cena();
        assert!((canto(c, "zz")[0] - canto(&antes, "zz")[0] - 5.0).abs() < 1e-3);
        assert!(c.objetos[0] == antes.objetos[0], "{nome}: mexeu na figura");
        // Só um pedaço dela também se acha.
        let cima = Zona::Area("só a metade de cima de zz".into());
        let g = b.s.trabalho.guia().unwrap();
        g.achar(&cima, &[], &c.toda_no_lugar()).unwrap();
        faz(&mut b, "em \"zz\": apagar_peca");
        assert_eq!(nomes(&b), ["Figura"]);
        assert!(b.s.cena().objetos[0] == antes.objetos[0]);
    }
}

/// A peça ganhou nome depois, mas a parte com nome continua conferida, mesmo na conta com ela.
#[test]
fn parte_e_peca_antigas_que_mudaram_continuam_recusadas() {
    const MUDOU: &str = "a superfície mudou demais";
    let mut b = Balcao::do_boneco("nova-antiga");
    faz(&mut b, &format!("{PINO} x=80"));
    let mut c = b.s.cena().clone();
    for p in &mut c.objetos[0].malha.posicoes {
        if p[2] > 20.0 {
            p[2] += 6.0;
        }
    }
    let muda = |c: &Cena, area: &str| {
        let z = Zona::Area(area.into());
        let g = b.s.trabalho.guia().unwrap();
        g.achar(&z, &[], &c.toda_no_lugar()).map(|_| ())
    };
    for area in ["cabeça", "cabeça + zz", "zz + cabeça"] {
        crate::comum::recusou(muda(&c, area), MUDOU);
    }
    assert_eq!(muda(&c, "zz"), Ok(()));
    // Com outro nome, a parte de dentro dela ainda é a de antes.
    c.objetos[0].nome = "Boneco".into();
    crate::comum::recusou(muda(&c, "cabeça"), MUDOU);
    // A mesma peça, trocada por outra forma.
    let mut c = cena().clone();
    c.objetos[0] = Objeto::novo("Figura", formas::cubo(60.0));
    crate::comum::recusou(muda(&c, "Figura"), MUDOU);
}

#[test]
fn a_operacao_de_peca_inteira_age_so_na_peca_da_area() {
    let mut b = Balcao::do_boneco("inteira");
    faz(&mut b, &format!("{PINO} x=80"));
    faz(
        &mut b,
        "construir peca=yy forma=cilindro diametro=10 altura=4 x=110",
    );
    faz(&mut b, "em \"zz\": renomear nome=\"pino\"");
    assert_eq!(nomes(&b), ["Figura", "pino", "yy"]);
    faz(&mut b, "em \"pino + yy\": agrupar grupo=\"Kit\"");
    let grupos: Vec<_> = b.s.cena().objetos.iter().map(|o| o.grupo.clone()).collect();
    assert_eq!(grupos, [None, Some("Kit".into()), Some("Kit".into())]);
    // A cópia sai da área, como quando se diz só o objeto.
    faz(&mut b, "em \"yy\": duplicar passo=0,40,0");
    assert_eq!(nomes(&b), ["Figura", "pino", "yy", "yy.001"]);
    // Os dois juntos valem quando dizem a mesma coisa.
    faz(&mut b, "em \"yy.001\": apagar_peca objeto=\"yy.001\"");
    for (l, diz) in [
        (
            "em \"pino\": apagar_peca objeto=\"yy\"",
            "o objeto diz yy, e a área \"pino\" fica em pino",
        ),
        (
            "em \"cabeça\": apagar_peca objeto=\"yy\"",
            "fica em Figura: diga um só",
        ),
        (
            "em \"cabeça\": apagar_peca",
            "\"cabeça\" não é o nome de uma peça",
        ),
        (
            "em \"cabeça\": renomear nome=\"x\"",
            "vale para a peça inteira",
        ),
        ("em \"cabeça + pino\": apagar_peca", "Diga qual em objeto"),
        (
            "em \"Figura - cabeça\": travar_peca",
            "não é o nome de uma peça",
        ),
        (
            "em \"Figura + pino + yy\": apagar_peca",
            "não é o nome de uma peça",
        ),
        ("em \"pino + yy\": renomear nome=\"x\"", "uma peça só"),
    ] {
        nao_faz(&mut b, l, diz);
    }
    // A área que só limita a peça dita continua valendo.
    faz(
        &mut b,
        "em \"cabeça\": agrupar objeto=\"Figura\" grupo=\"Corpo\"",
    );
    nao_faz(
        &mut b,
        "apagar_peca",
        "diga qual peça, como objeto=\"yy\" ou em \"yy\"",
    );
    faz(&mut b, "em \"pino + yy\": apagar_peca");
    assert_eq!(nomes(&b), ["Figura"]);
    nao_faz(
        &mut b,
        "em \"Figura\": apagar_peca",
        "Figura é a única peça dela",
    );
    nao_faz(&mut b, "apagar_peca", "Figura é a única peça dela");
}

#[test]
fn vale_igual_no_plano_e_no_pedido_em_json() {
    let mut b = Balcao::do_boneco("inteira-json");
    faz(&mut b, &format!("{PINO} x=80"));
    faz(
        &mut b,
        "construir peca=yy forma=cilindro diametro=10 altura=4 x=110",
    );
    let apaga = json!({"op": "apagar_peca"});
    let zz = json!({"area": "zz"});
    // Zona na operação e no plano, como em `corrigir --op` e `corrigir --area`.
    let na_op = json!({"operacoes": [{"op": "apagar_peca", "zona": zz}]});
    assert_eq!(plano(&mut b, &na_op), Ok(vec![]));
    assert_eq!(nomes(&b), ["Figura", "yy"]);
    let no_plano = json!({"zona": {"area": "yy"}, "operacoes": [apaga]});
    assert_eq!(plano(&mut b, &no_plano), Ok(vec![]));
    assert_eq!(nomes(&b), ["Figura"]);
    // Números não dizem peça nenhuma: sem objeto, não se adivinha.
    faz(&mut b, &format!("{PINO} x=80"));
    let caixa = json!({"caixa": [[70, -10, -1], [90, 10, 10]]});
    let r = plano(
        &mut b,
        &json!({"zona": caixa, "operacoes": [{"op": "travar_peca"}]}),
    );
    crate::comum::recusou(r, "a área não é o nome de uma peça");
    let r = plano(
        &mut b,
        &json!({"zona": caixa, "operacoes": [{"op": "travar_peca", "objeto": "zz"}]}),
    );
    assert_eq!(r, Ok(vec![]));
    // Num plano com mais operações, a área é delas: quem diz o objeto não briga com ela.
    let misto = json!({"zona": {"area": "cabeça"}, "operacoes": [
        {"op": "escalar", "objeto": "Figura", "fator": 1.01}, {"op": "travar_peca", "objeto": "zz", "travar": false}]});
    assert_eq!(plano(&mut b, &misto), Ok(vec![]));
}

/// Falar da figura inteira com peças novas nela também não é superfície fora do lugar.
#[test]
fn peca_nova_nao_atrapalha_o_pedido_da_figura_inteira() {
    let mut b = Balcao::do_boneco("nova-tudo");
    for (p, x) in [("zz", 80), ("yy", 110)] {
        faz(
            &mut b,
            &format!("construir peca={p} forma=cilindro diametro=10 altura=4 x={x}"),
        );
    }
    let g = b.s.trabalho.guia().unwrap();
    let muda = |c: &Cena, a: &str| {
        let z = Zona::Area(a.into());
        g.achar(&z, &[], &c.toda_no_lugar()).map(|_| ())
    };
    let mut c = b.s.cena().clone();
    for a in ["a figura", "a figura - cabeça", "a figura + zz"] {
        assert_eq!(muda(&c, a), Ok(()), "{a}");
    }
    // Uma peça antiga sumiu: a de nome novo pode ser ela, e a conta volta a valer.
    c.objetos[0].nome = "Boneco".into();
    crate::comum::recusou(muda(&c, "a figura"), "mudou demais");
}

/// `peça zz` é a peça zz, a não ser que uma área tenha esse nome escrito.
#[test]
fn a_palavra_peca_antes_do_nome_vale_o_mesmo() {
    let mut b = Balcao::do_boneco("peca-dita");
    faz(&mut b, &format!("{PINO} x=80"));
    let antes = b.s.cena().clone();
    faz(&mut b, "em \"peça zz\": mover x=5");
    faz(&mut b, "em \"a peça ZZ\": mover x=5");
    let c = b.s.cena();
    assert!((canto(c, "zz")[0] - canto(&antes, "zz")[0] - 10.0).abs() < 1e-3);
    assert!(c.objetos[0] == antes.objetos[0]);
    let achada = |b: &Balcao, area: &str| {
        let z = Zona::Area(area.into());
        let g = b.s.trabalho.guia().unwrap();
        g.achar(&z, &[], &b.s.cena().toda_no_lugar())
            .map(|a| a.pecas)
    };
    assert_eq!(achada(&b, "peça zz"), Ok(vec![1]));
    assert_eq!(achada(&b, "Figura + peça zz"), achada(&b, "Figura + zz"));
    crate::comum::recusou(achada(&b, "peça zy"), "não conheço");
    faz(&mut b, "em \"peça zz\": apagar_peca");
    assert_eq!(nomes(&b), ["Figura"]);
    // Uma peça que se chama assim, por inteiro, vence.
    for (p, x) in [("zz", 80), ("peça zz", 110)] {
        faz(
            &mut b,
            &format!("construir peca=\"{p}\" forma=cilindro diametro=10 altura=4 x={x}"),
        );
    }
    assert_eq!(achada(&b, "peça zz"), Ok(vec![2]));
    assert_eq!(achada(&b, "zz"), Ok(vec![1]));
}
