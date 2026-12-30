//! Itens 8.22, 8.27, 8.31 e 8.81: o arquivo da figura, lido, somado ao modelo da casa e escrito.

use crate::comum::{diz, recusou};
use motor::{
    figura::{Figura, Forca, Pede},
    medida::Fonte,
};

const INTEIRO: &str = r#"usa resina, casa

medidas:
  furo = parede_min * 2 mm, medida, confirmada, encaixe, "com paquímetro"
  parede_min = 0.8 mm, estimada

regras:
  furos = 0 em tudo
  parede >= parede_min em "capa", >= 1.2 desejável
  parede >= 1 em partes onde area > 30 e nome = "fio": engrossar ate=1
  folga entre "cabelo" e "óculos" >= 0.5
  "chapéu" encosta em "cabeça"
  "olho direito" igual a "olho esquerdo" com cor desejável
  "base" alinhado com "corpo" em x
  não mexer em "rosto"
  tirar altura em "pé"

limites:
  mover até 2 mm
  volume até 5%
  triângulos até 20%
  só em "capa", "base"
  tentativas 10
  tempo 300 s
  aceitar parede "é peça de vitrine"
  perguntar separar, encaixar

entrega:
  arquivos stl, 3mf
  separadas
  perfil resina
  bico 0.4 mm
  camada 0.12 mm
  altura 180 mm
  peças 3
  triângulos até 800000
  conferir problemas, medidas, montagem
"#;

#[test]
fn escrito_e_lido_da_o_mesmo() {
    let f = Figura::ler(INTEIRO).unwrap();
    let t = f.escrever(false);
    assert_eq!(Figura::ler(&t).unwrap(), f, "{t}");
    // As medidas saem em ordem de nome; o resto, como se escreveu.
    assert_eq!(t, INTEIRO);
    let m = &f.medidas["furo"];
    assert!(m.confirmada && m.encaixe && m.fonte == Fonte::Medida);
    let Pede::Medida { exige, .. } = &f.regras[1].pede else {
        panic!("{:?}", f.regras[1]);
    };
    assert_eq!(
        [exige[0].forca, exige[1].forca],
        [Forca::Obrigatoria, Forca::Desejavel]
    );
    assert_eq!(f.limites.segundos, Some(300.0));
}

#[test]
fn quem_escreve_tem_liberdade() {
    let f = Figura::ler(
        "regras:\n\
         parede em \"capa\" >= 0.8 obrigatória   # a área pode vir antes\n\
         Altura >= 20mm em \"base\", <= 30 mm: em \"base\": escalar fator=1.1\n\
         \"pé direito\" simétrico ao \"pé esquerdo\" com cor\n\
         \"base\" alinhada com \"corpo\" em Y desejável\n\
         limites:\n\
         mover 2\n\
         volume até 5 %\n\
         tempo 5 min\n\
         entrega:\n\
         juntas\n\
         camada 0.2mm\n",
    )
    .unwrap();
    assert_eq!(f.regras.len(), 4);
    assert_eq!(
        f.regras[1].faz.as_deref(),
        Some("em \"base\": escalar fator=1.1")
    );
    assert!(matches!(&f.regras[2].pede, Pede::Igual { cor: true, .. }));
    let l = &f.limites;
    assert_eq!(
        (l.mover_mm, l.volume_pct, l.segundos),
        (Some(2.0), Some(5.0), Some(300.0))
    );
    assert_eq!(
        (f.entrega.separadas, f.entrega.camada_mm),
        (Some(false), Some(0.2))
    );
    assert_eq!(Figura::ler(&f.escrever(false)).unwrap(), f);
}

#[test]
fn o_erro_diz_a_linha_e_o_que_cabe() {
    let e =
        Figura::ler("regras:\n  furos = 0\n  parede 0.8\n\nlimites:\n  mover -1\n").unwrap_err();
    diz(&e, &["linha 3: depois de parede vai", "linha 6: "]);
    for (t, motivo) in [
        ("furos = 0", "antes dela falta dizer o bloco"),
        ("regras:\n  parde > 1", "não conheço parde"),
        ("regras:\n  nome = \"x\"", "nome é texto"),
        (
            "regras:\n  parede > 1\n  parede > 2",
            "já há uma regra para isso",
        ),
        (
            "regras:\n  parede > 1 em \"a\", > 2 em \"b\"",
            "uma área só",
        ),
        ("regras:\n  parede != 1", "vai <, <=, >, >= ou ="),
        ("regras:\n  parede > 0,8", "decimal vai com ponto"),
        ("regras:\n  não mexer em rosto", "entre aspas"),
        ("regras:\n  não tocar em \"rosto\"", "vai `mexer em"),
        (
            "regras:\n  não mexer em \"rosto\": mover z=1",
            "não tem ação",
        ),
        (
            "regras:\n  folga de \"a\" e \"b\" > 1",
            "entre \"A\" e \"B\"",
        ),
        ("regras:\n  folga entre \"a\", \"b\" > 1", "faltou `e`"),
        (
            "regras:\n  folga entre \"a\" e \"b\" > 1 em \"c\"",
            "tire o `em`",
        ),
        ("regras:\n  \"a\" perto de \"b\"", "vai `encosta em`"),
        ("regras:\n  \"a\" alinhado com \"b\" em w", "x, y ou z"),
        ("regras:\n  furos = 0:", "vai a ação"),
        ("regras:\n  > 1", "não entendi a regra"),
        ("medidas:\n  a = 1", "de onde veio a"),
        ("medidas:\n  a = 1, calculada", "só pelo motor"),
        ("medidas:\n  a = 1, foto\n  a = 2, foto", "duas vezes"),
        ("medidas:\n  a = 1, foto 3", "sobrou"),
        ("limites:\n  pular 3", "não conheço este limite"),
        ("limites:\n  tentativas 1.5", "número inteiro"),
        ("limites:\n  aceitar cor \"x\"", "só se aceita antes"),
        ("limites:\n  aceitar parede", "o motivo"),
        ("entrega:\n  cor azul", "não conheço isto na entrega"),
        ("entrega:\n  conferir tudo", "não conheço a conferência"),
        ("entrega:\n  arquivos 3", "um formato"),
    ] {
        recusou(Figura::ler(t), motivo);
    }
}

#[test]
fn a_figura_muda_so_o_que_escreve_do_modelo_da_casa() {
    let casa = "medidas:\n  a = 1, foto\n  b = 2, foto\n\
                regras:\n  furos = 0\n  parede >= 0.8\n  altura >= 10 em \"pé\"\n\
                limites:\n  mover até 2\n  perguntar unir\n  aceitar parede \"casa\"\n\
                entrega:\n  arquivos stl\n  bico 0.4\n  altura 100\n";
    let minha = "usa casa\nmedidas:\n  a = 3, medida\n\
                 regras:\n  parede >= 1.2\n  tirar altura em \"pé\"\n  não mexer em \"rosto\"\n\
                 limites:\n  mover até 1\n\
                 entrega:\n  arquivos 3mf\n";
    let f = Figura::ler(minha)
        .unwrap()
        .sobre("casa", &Figura::ler(casa).unwrap());
    let t = f.escrever(true);
    diz(
        &t,
        &[
            "a = 3 mm, medida\n",
            "b = 2 mm, foto   # de casa",
            "furos = 0 em tudo   # de casa",
            "parede >= 1.2 em tudo\n",
            "mover até 1 mm",
            "perguntar unir",
            "aceitar parede \"casa\"",
            "arquivos 3mf",
            "bico 0.4 mm",
        ],
    );
    assert!(
        !t.contains("pé") && !t.contains("usa ") && !t.contains("0.8"),
        "{t}"
    );
    // Guardada na versão, já não depende do modelo.
    let guardada = f.sem_origem();
    assert_eq!(Figura::ler(&guardada.escrever(false)).unwrap(), guardada);
    // A altura da entrega também é uma regra, se nenhuma outra a diz.
    let l = f.com_a_entrega().regras;
    assert_eq!(l.last().unwrap().pede.escrever(), "altura = 100 em tudo");
    let com = Figura::ler("regras:\n  altura = 50\nentrega:\n  altura 100").unwrap();
    assert_eq!(com.com_a_entrega().regras.len(), 1);
}
