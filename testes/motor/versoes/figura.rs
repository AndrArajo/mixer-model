//! Itens 8.22, 8.26, 8.27 e 8.31: comparar a figura com o arquivo dela e fazer só o que falta,
//! dentro dos limites. Rodado de novo, não muda nada.

use crate::{
    comum::{Pasta, blocos, boneco_pintado, consta, recusou},
    entre::em,
    pedir::Balcao,
    problemas::estragada,
    versoes::ficha,
};
use motor::{
    Cena, Objeto,
    camadas::Config,
    cumprir::{Cumprida, travar},
    falta::Item,
    figura::{ARQUIVO, Figura},
    formas,
    regiao::{Forma, Regiao, Regioes},
    trabalho::Trabalho,
};
use std::fs;

fn caixa(min: [f64; 3], max: [f64; 3]) -> Regiao {
    Regiao::nova(Forma::Caixa { min, max })
}

/// Duas caixas de 10 mm lado a lado, com 0,2 mm de vão, a da direita 3 mm mais para trás.
fn duas(nome: &str) -> Balcao {
    let cubo = |x: f64, y: f64| em(blocos([0, 0, 0], [10, 10, 10], &|_| true), [x, y, 0.0]);
    let mut c = Cena::de("Figura.a", cubo(-10.0, 0.0));
    c.objetos.push(Objeto::novo("Figura.b", cubo(0.2, 3.0)));
    let regioes = Regioes::from([
        (
            "esquerda".to_owned(),
            caixa([-11.0, -1.0, -1.0], [0.01, 20.0, 11.0]),
        ),
        (
            "direita".to_owned(),
            caixa([0.02, -1.0, -1.0], [20.0, 20.0, 11.0]),
        ),
    ]);
    Balcao::com(Pasta::nova(nome), &c, &Config::padrao(), &regioes)
}

fn falta(l: &[Item]) -> Vec<String> {
    l.iter().filter(|i| !i.passa).map(Item::texto).collect()
}

#[track_caller]
fn completa(c: &Cumprida) {
    assert_eq!(falta(&c.depois), Vec::<String>::new(), "{:?}", c.voltaram);
    assert!(c.pergunta.is_none() && c.parou.is_none());
}

#[test]
fn faz_o_que_falta_e_na_segunda_vez_nada() {
    let mut b = Balcao::novo("figura-faz", &Cena::de("Figura", estragada()));
    let texto = "medidas:\n  final = quase + 2, medida\n  quase = 38, medida\n\
                 regras:\n  furos = 0\n  largura <= 100\nentrega:\n  altura 40\n";
    let l = falta(&b.comparar(texto).unwrap());
    assert_eq!(l.len(), 2, "{l:?}");
    consta(&l, "falta: furos = 0 em tudo · tem 1");
    consta(&l, "falta: altura = 40 mm em tudo · tem ");
    let c = b.cumprir(texto).unwrap();
    completa(&c);
    assert_eq!(c.feitas, ["em tudo: reparar_furos", "preparar altura=40"]);
    assert_eq!(c.faltam().count(), 0);
    let era = b.s.cena().clone();
    let c = b.cumprir(texto).unwrap();
    completa(&c);
    assert!(c.feitas.is_empty() && c.voltaram.is_empty());
    assert_eq!(*b.s.cena(), era);
    // A medida do arquivo entra na conta da regra.
    let l = b
        .comparar(&texto.replace("largura <= 100", "altura >= final + 1"))
        .unwrap();
    consta(&falta(&l), "altura >= 41 mm (final + 1) em tudo");
}

#[test]
fn o_limite_segura_e_diz_por_que() {
    let mut b = Balcao::novo("figura-limite", &Cena::de("Figura", estragada()));
    let era = b.s.cena().clone();
    let com = |l: &str| format!("limites:\n  {l}\nentrega:\n  altura 40\n");
    for (limite, motivo) in [
        ("mover até 2 mm", "passaria do limite `mover até 2 mm`"),
        ("volume até 5%", "passaria do limite `volume até 5%`"),
        ("só em \"topo\"", "topo"),
    ] {
        let r = b.cumprir(&com(limite));
        let l = match r {
            Ok(c) => {
                assert!(c.feitas.is_empty() && c.faltam().count() == 1);
                c.voltaram
            }
            Err(e) => vec![e],
        };
        consta(&l, motivo);
        assert_eq!(*b.s.cena(), era);
    }
    let c = b.cumprir(&com("perguntar preparar")).unwrap();
    let r = c.pergunta.unwrap();
    assert!(
        r.motivo.contains("falta fazer `preparar altura=40`"),
        "{r:?}"
    );
    let c = b.cumprir(&com("tempo 0 s")).unwrap();
    assert!(c.parou.unwrap().contains("tempo"));
    let c = b.cumprir("limites:\n  tentativas 1\nregras:\n  furos = 0\nentrega:\n  altura 40\n");
    let c = c.unwrap();
    assert_eq!(c.feitas.len(), 1);
    assert!(c.parou.unwrap().contains("1 tentativas"));
}

#[test]
fn duas_obrigatorias_que_nao_cabem_viram_pergunta() {
    let mut b = duas("figura-conflito");
    // Sem olhar a figura.
    let c = b.cumprir("regras:\n  parede >= 2, <= 1\n").unwrap();
    assert!(c.pergunta.unwrap().motivo.contains("não tem como passar"));
    let c = b.cumprir("regras:\n  não mexer em \"direita\"\n  \"direita\" igual a \"esquerda\"\n");
    let p = c.unwrap().pergunta.unwrap();
    assert!(p.motivo.contains("não cabem juntas"));
    consta(&p.saidas, "\"esquerda\" igual a \"direita\"");
    let c = b
        .cumprir("regras:\n  não mexer em \"direita\"\n  altura >= 20 em \"direita\": mover z=1\n");
    assert!(c.unwrap().pergunta.is_some());
    // Só tentando: crescer até a altura passa da largura.
    let era = b.s.cena().clone();
    let texto = "regras:\n  largura <= 21\nentrega:\n  altura 20\n";
    let c = b.cumprir(texto).unwrap();
    let p = c.pergunta.unwrap();
    assert!(
        p.motivo.contains("altura = 20") && p.motivo.contains("largura <= 21"),
        "{p:?}"
    );
    consta(&c.voltaram, "deixar de passar");
    assert_eq!(*b.s.cena(), era);
    // Com a largura desejável, a altura vai, e a resposta diz quanto a largura ficou devendo.
    let c = b
        .cumprir(&texto.replace("<= 21", "<= 21 desejável"))
        .unwrap();
    assert!(c.pergunta.is_none() && c.faltam().count() == 0);
    consta(
        &falta(&c.depois),
        "desejável: largura <= 21 mm em tudo (desejável) · tem 40.4 mm",
    );
}

#[test]
fn as_regras_entre_duas_areas() {
    let mut b = duas("figura-pares");
    let l = b.comparar(
        "regras:\n  folga entre \"direita\" e \"esquerda\" >= 0.5\n  \
         \"direita\" encosta em \"esquerda\"\n  \
         \"direita\" alinhado com \"esquerda\" em y\n  \
         \"direita\" igual a \"esquerda\"\n  x >= 4 em \"direita\"\n  \
         parede >= 5 em \"direita\"\n  parede >= 11 em \"direita\" desejável\n",
    );
    recusou(l, "já há uma regra");
    let regras = "regras:\n  folga entre \"direita\" e \"esquerda\" >= 0.5\n  \
                  \"direita\" encosta em \"esquerda\"\n  \
                  \"direita\" alinhado com \"esquerda\" em y\n  \
                  \"direita\" igual a \"esquerda\"\n  x >= 4 em \"direita\"\n  \
                  parede >= 5 em \"direita\", >= 11 desejável\n  \
                  não mexer em \"esquerda\"\n  furos = 0 em \"nada\"\n  \
                  diametro > 3 em \"direita\"\n";
    let l = b.comparar(regras).unwrap();
    let t = falta(&l);
    consta(
        &t,
        "falta: folga entre \"direita\" e \"esquerda\" >= 0.5 mm · tem 0.2 mm",
    );
    consta(&t, "\"direita\" encosta em \"esquerda\" · a 0.2 mm");
    consta(&t, "\"direita\" alinhado com \"esquerda\" em y · 3 mm fora");
    consta(
        &t,
        "desejável: parede >= 11 mm em \"direita\" (desejável) · tem 10 mm",
    );
    consta(&t, "furos = 0 em \"nada\" · não deu para medir");
    consta(&t, "não é um tubo, pino ou furo redondo");
    consta(
        &t,
        "\"direita\" igual a \"esquerda\" · metade dos pontos a mais de",
    );
    assert_eq!(t.len(), 7, "{t:?}");
    let t = falta(&b.comparar("entrega:\n  peças 3\n").unwrap());
    assert_eq!(
        t,
        ["falta: peças 3 · tem 2 → separe uma parte: `em \"ÁREA\": separar`"]
    );
    consta(
        &falta(&b.comparar("entrega:\n  peças 1\n").unwrap()),
        "junte peças",
    );
    let c = b
        .cumprir("regras:\n  \"direita\" alinhado com \"esquerda\" em y\n")
        .unwrap();
    completa(&c);
    assert_eq!(c.feitas, ["em \"direita\": mover y=-3"]);
    // Escrita na regra, a ação é a de quem escreveu.
    let c = b
        .cumprir("regras:\n  \"direita\" encosta em \"esquerda\": mover x=-0.16\n")
        .unwrap();
    completa(&c);
    assert_eq!(c.feitas, ["em \"direita\": mover x=-0.16"]);
    let c = b
        .cumprir("regras:\n  area >= 900 em \"direita\"\n")
        .unwrap();
    let t: Vec<String> = c.faltam().map(Item::texto).collect();
    consta(&t, "escreva a ação depois de `:`");
}

#[test]
fn a_cor_tambem_conta_como_igual() {
    let regioes = Regioes::from([
        (
            "punho".to_owned(),
            caixa([-25.0, -5.0, 13.0], [-13.5, 5.0, 20.0]),
        ),
        (
            "luva".to_owned(),
            caixa([13.5, -5.0, 13.0], [25.0, 5.0, 20.0]),
        ),
    ]);
    let c = boneco_pintado();
    let mut b = Balcao::com(Pasta::nova("figura-cor"), &c, &Config::padrao(), &regioes);
    let l = b
        .comparar("regras:\n  \"punho\" igual a \"luva\"\n")
        .unwrap();
    assert!(l[0].passa, "{l:?}");
    let texto = "regras:\n  \"punho\" igual a \"luva\" com cor\n";
    let l = b.comparar(texto).unwrap();
    if !l[0].passa {
        assert_eq!(l[0].tem, "a cor é outra");
        completa(&b.cumprir(texto).unwrap());
    }
}

#[test]
fn nao_mexer_vira_trava_e_a_versao_guarda_o_que_valia() {
    let p = Pasta::nova("figura-casa");
    let (casa, onde) = (p.0.join("mixer"), p.0.join("t"));
    fs::create_dir_all(casa.join("figuras")).unwrap();
    let escreve = |n: &str, t: &str| fs::write(casa.join("figuras").join(n), t).unwrap();
    escreve("resina.txt", "usa base\nregras:\n  parede >= 0.8\n");
    escreve("base.txt", "regras:\n  furos = 0\n");
    escreve("volta.txt", "usa volta\n");
    let config = Config::padrao().com_pasta("projeto", &casa).unwrap();
    let c = Cena::de("Figura", formas::esfera([0.0, 0.0, 15.0], 15.0, 4));
    let mut t = Trabalho::criar_com(&onde, ficha(), &c, &config).unwrap();
    assert_eq!(t.figura().unwrap(), None);
    let minha = |texto: &str| fs::write(onde.join(ARQUIVO), texto).unwrap();
    minha("usa volta\n");
    recusou(t.figura(), "usa a si mesmo");
    minha("usa sumiu\n");
    recusou(t.figura(), "não achei o modelo da casa sumiu");
    minha("regras:\n  errado\n");
    recusou(t.figura(), "linha 2");
    minha("usa resina\nregras:\n  não mexer em \"topo\"\n");
    let f = t.figura().unwrap().unwrap();
    assert_eq!(f.regras.len(), 3);
    let e = f.escrever(true);
    assert!(e.contains("furos = 0 em tudo   # de base"), "{e}");

    // A área precisa existir; a trava entra uma vez só.
    recusou(travar(&mut t, &f), "topo");
    let topo = caixa([-20.0, -20.0, 25.0], [20.0, 20.0, 31.0]);
    let regioes = Regioes::from([("topo".to_owned(), topo)]);
    motor::regiao::gravar_regioes(&onde.join("regioes.json"), &regioes).unwrap();
    assert_eq!(travar(&mut t, &f).unwrap(), ["topo"]);
    assert!(travar(&mut t, &f).unwrap().is_empty());
    assert!(t.travas().unwrap().contains_key("topo"));

    // O modelo da casa muda, e a versão feita antes continua com o que valia nela.
    let v = t.gravar(&c, Some("v00"), "x", "", vec![]).unwrap();
    escreve("base.txt", "regras:\n  furos = 2\n");
    let antiga = t.figura_da(&v).unwrap().unwrap().escrever(false);
    assert!(antiga.contains("furos = 0 em tudo"), "{antiga}");
    assert!(
        t.figura()
            .unwrap()
            .unwrap()
            .escrever(false)
            .contains("furos = 2")
    );
    assert_eq!(t.figura_da("v00").unwrap(), None);
    assert_eq!(Figura::ler(&antiga).unwrap().regras.len(), 3);
}
