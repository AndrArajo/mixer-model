//! O texto com medidas entre chaves.

use super::{com, letras::fonte_com, volume};
use crate::comum::{Pasta, recusou};
use motor::{Malha, contrato::Uso, formula::Formula};
use serde_json::{Value, json};

/// Um texto recém-escrito, já marcado.
fn escrito(texto: &str, medidas: Value) -> Result<Formula, String> {
    let forma = json!({"tipo": "texto", "texto": texto, "altura": 8, "espessura": 1});
    let mut f = com(medidas, json!([{"forma": forma}]));
    f.marcar_textos(None)?;
    f.abastecer(&Uso::padrao()?)?;
    f.ler_letras()?;
    Ok(f)
}

fn malha(texto: &str, medidas: Value) -> Result<Malha, String> {
    Ok(escrito(texto, medidas)?.gerar()?.malha)
}

#[test]
fn a_medida_entra_no_texto_como_numero() {
    let folga = {
        let uso = Uso::padrao().unwrap();
        uso.encaixes.folga("pino", &uso.perfil).unwrap()
    };
    let conta = format!("{:.2}", 25.5 + 2.0 * folga);
    for (modelo, aro, sai) in [
        ("{aro}", 25.5, "25.5"),
        ("{aro}", 25.0, "25"),
        ("{aro}", 100.0, "100"),
        ("{aro:.1f}", 25.0, "25.0"),
        ("{aro:.0f}", 25.5, "26"),
        ("{aro:.1f}", 0.15, "0.2"),
        ("{aro:.6f}", 1.5, "1.500000"),
        ("{aro:.1f}", -0.04, "0.0"),
        ("{aro:.1f}", -1.25, "-1.3"),
        ("{-aro}", 0.0, "0"),
        ("D{aro} x {aro * 2:.1f}", 3.0, "D3 x 6.0"),
        ("{aro + 2 * folga(pino):.2f}", 25.5, &conta),
    ] {
        let certo = malha(sai, json!({})).unwrap();
        assert!(
            malha(modelo, json!({"aro": aro})).unwrap() == certo,
            "{modelo} com {aro} não deu {sai}"
        );
    }
    volume(&malha("{aro:.1f}", json!({"aro": 25.5})).unwrap());
}

#[test]
fn a_chave_dobrada_e_a_chave_de_verdade() {
    // A letra do motor não tem chave: a recusa mostra qual letra ela foi procurar.
    let p = Pasta::nova("modelo-chave");
    p.com("f.ttf", fonte_com(b'{', 1));
    let forma = json!({"tipo": "texto", "texto": "{{", "altura": 8, "espessura": 1, "fonte": p.em("f.ttf")});
    let mut f = com(json!({}), json!([{"forma": forma}]));
    f.marcar_textos(None).unwrap();
    f.ler_letras().unwrap();
    let uma = f.gerar().unwrap().malha.medir();
    // Um quadrado só, e não dois lado a lado.
    assert!(uma.maximo[0] - uma.minimo[0] < 5.0, "{:?}", uma.maximo);
}

#[test]
fn chave_errada_e_recusada_com_exemplo() {
    let m = || json!({"aro": 25.5});
    for (texto, diz) in [
        ("{arO1}", "não há a medida arO1"),
        ("{aroo}", "Quis dizer aro? Escreva"),
        ("{aro:.7f}", "de .0f a .6f"),
        ("{aro:x}", "não entendi o formato"),
        ("{aro:.+2f}", "não entendi o formato"),
        ("{aro", "que não fecha"),
        ("aro}", "sem a { dela"),
        ("{}", "em {}"),
        ("{aro +}", "em {aro +}"),
    ] {
        recusou(malha(texto, m()), diz);
        recusou(malha(texto, m()), "{aro:.1f}");
    }
    recusou(malha("{aro}", json!({"aro": 2e9})), "grande demais");
}

#[test]
fn sessenta_letras_valem_para_o_texto_pronto() {
    let conta = "{aro + 0 + 0 + 0 + 0 + 0 + 0 + 0 + 0 + 0 + 0 + 0 + 0 + 0 + 0 + 0:.1f}";
    assert!(conta.len() > 60);
    malha(conta, json!({"aro": 25.5})).unwrap();
    recusou(malha(&"A".repeat(61), json!({})), "cabem até 60");
    malha(&"A".repeat(60), json!({})).unwrap();
    let cheio = format!("{}{{aro}}", "A".repeat(57));
    recusou(malha(&cheio, json!({"aro": 25.5})), "tem 61 letras");
}

/// Fórmula guardada antes das medidas no texto não ganha a marca, mesmo com a medida de igual nome.
#[test]
fn a_chave_de_uma_formula_antiga_continua_letra() {
    let p = Pasta::nova("modelo-antigo");
    p.com("f.ttf", fonte_com(b'{', 3));
    let guardada = json!({"medidas": {"x": 3.0}, "passos": [{"forma": {"tipo": "texto",
        "texto": "{|}", "altura": 8.0, "espessura": 1.0, "fonte": p.em("f.ttf")}}]});
    let mut f: Formula = serde_json::from_value(guardada.clone()).unwrap();
    assert_eq!(json!(f), guardada);
    f.abastecer(&Uso::padrao().unwrap()).unwrap();
    f.ler_letras().unwrap();
    let malha = f.gerar().unwrap().malha;
    assert_eq!(
        f.letras[&p.em("f.ttf")].len(),
        3,
        "só as três letras do texto"
    );
    f.trocar(&[("x".to_owned(), 4.0.into())].into()).unwrap();
    assert!(f.gerar().unwrap().malha == malha);
    // Devolvida por um plug-in, o texto que já era literal continua; o novo é lido.
    let mut volta = f.clone();
    volta.marcar_textos(Some(&f)).unwrap();
    assert!(volta == f);
    recusou(f.marcar_textos(None), "texto \"{|}\"");
}

#[test]
fn com_medida_no_texto_a_fonte_guarda_os_numeros() {
    let p = Pasta::nova("modelo-fonte");
    p.com("f.ttf", fonte_com(b'7', 2));
    let forma = json!({"tipo": "texto", "texto": "{n}", "altura": 8, "espessura": 1, "fonte": p.em("f.ttf")});
    let conjunto = json!([{"forma": {"tipo": "conjunto", "passos": [{"forma": forma}]}}]);
    let mut f = com(json!({"n": 7}), conjunto);
    f.marcar_textos(None).unwrap();
    f.ler_letras().unwrap();
    let guardadas: Vec<char> = f.letras[&p.em("f.ttf")].keys().copied().collect();
    assert_eq!(guardadas, ['7', '8'], "o que a fonte tem dos números");
    let antes = f.gerar().unwrap().malha;
    std::fs::remove_file(p.em("f.ttf")).unwrap();
    // Outra máquina, sem o arquivo.
    f.trocar(&[("n".to_owned(), 77.0.into())].into()).unwrap();
    f.ler_letras().unwrap();
    assert!(f.gerar().unwrap().malha != antes);
    f.trocar(&[("n".to_owned(), 5.0.into())].into()).unwrap();
    recusou(f.ler_letras(), "fonte ");
}

#[test]
fn a_medida_usada_so_no_texto_conta_como_usada() {
    let f = escrito("{aro + folga(pino)}", json!({"aro": 3})).unwrap();
    assert!(f.folgas.contains_key("pino"));
    assert_eq!(f.usa(), ["aro", "folga(pino)"]);
}
