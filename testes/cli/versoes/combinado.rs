//! Travas e medidas pela linha de comando.

use super::trabalho::{TOPO, inchar_topo};
use crate::{
    combinado::{aceitar_zona, medida, travar},
    entrega::exportar,
    testes::{boneco, comum::Pasta, diz, recusa},
    trabalho::{corrigir, estado},
};

#[test]
fn travar_e_aceitar_zona() {
    let p = Pasta::nova("t-travar");
    let t = boneco(&p);
    recusa(travar(&[&t, "x"]), "uso: mixer travar");
    recusa(travar(&[&t, "topo", "bom"]), "diga a área");
    recusa(
        travar(&[&t, "topo", "bom", "--zona", "tudo"]),
        "use a caixa dela",
    );
    let r = travar(&[&t, "topo", "bom", "--zona", TOPO, "--mao"]).unwrap();
    diz(&r, &["área topo travada"]);
    diz(&estado(&[&t]).unwrap(), &["áreas travadas: topo"]);
    recusa(corrigir(&[&t, &inchar_topo(1.1)]), "editada à mão: bom");
    recusa(aceitar_zona(&[&t, "topo"]), "uso: mixer aceitar-zona");
    diz(
        &aceitar_zona(&[&t, "topo", "mudei de ideia"]).unwrap(),
        &["liberada"],
    );
    travar(&[&t, "topo", "bom", "--zona", TOPO]).unwrap();
    recusa(corrigir(&[&t, &inchar_topo(1.1)]), "aprovada: bom");
}

#[test]
fn medida_com_origem_bloqueia_ou_libera_a_exportacao() {
    let p = Pasta::nova("t-medida");
    let t = boneco(&p);
    assert_eq!(medida(&[&t]).unwrap(), "nenhuma medida anotada");
    recusa(medida(&[&t, "pino", "5"]), "diga de onde veio");
    recusa(medida(&[&t, "pino", "5", "--fonte", "chute"]), "a origem é");
    recusa(
        medida(&[&t, "pino", "5", "--fonte", "calculada"]),
        "só a que o motor mede",
    );
    recusa(
        medida(&[&t, "pino", "-5", "--fonte", "foto"]),
        "maior que zero",
    );
    recusa(medida(&[&t, "pino", "confirmar"]), "não há a medida pino");
    recusa(medida(&[]), "uso: mixer medida");
    let r = medida(&[&t, "pino", "6,2", "--fonte", "foto", "--encaixe"]).unwrap();
    assert_eq!(r, "pino: 6.2 mm, tirada de foto, sem confirmar, de encaixe");
    recusa(
        exportar(&[&t]),
        "medida de encaixe sem confirmação: pino = 6.2 mm",
    );
    recusa(
        exportar(&[&t, "--forcar", "pressa"]),
        "medida de encaixe sem confirmação",
    );
    medida(&[&t, "pino", "confirmar"]).unwrap();
    let r = medida(&[&t, "alto", "calcular", "altura"]).unwrap();
    assert_eq!(r, "alto: 20 mm, calculada pelo motor, sem confirmar");
    recusa(
        medida(&[&t, "x", "calcular", "peso"]),
        "altura, largura ou profundidade",
    );
    assert_eq!(medida(&[&t]).unwrap().lines().count(), 2);
    let r = exportar(&[&t, "--formatos", "stl,3mf"]).unwrap();
    diz(
        &r,
        &[
            "v00 exportada e conferida: ",
            "boneco_v00_20mm.stl",
            "boneco_v00_20mm.3mf",
        ],
    );
    recusa(exportar(&[]), "uso: mixer exportar");
}

#[test]
fn medida_mostra_tambem_as_das_pecas_por_formula() {
    let p = Pasta::nova("t-medida-formula");
    let t = boneco(&p);
    let op = r#"{"op": "peca_formula", "nome": "suporte", "medidas": {"altura": 8,
        "tubo": {"valor": 4, "fonte": "pesquisa", "encaixe": true}, "corpo": "tubo + 6"},
        "passos": [{"nome": "corpo", "forma": {"tipo": "cilindro", "diametro": "corpo",
        "altura": "altura"}}], "posicao": [100, 0, 0]}"#;
    corrigir(&[&t, "--op", op]).unwrap();
    let das_pecas = "suporte: altura: 8 mm, sem origem\n\
                     suporte: corpo: 10 mm = tubo + 6\n\
                     suporte: tubo: 4 mm, achada em pesquisa, sem confirmar, de encaixe";
    assert_eq!(medida(&[&t]).unwrap(), das_pecas);
    // A versão pedida é a que vale.
    assert_eq!(
        medida(&[&format!("{t}/v00")]).unwrap(),
        "nenhuma medida anotada"
    );
    // As do trabalho vêm primeiro, como sempre foram.
    medida(&[&t, "pino", "6,2", "--fonte", "foto"]).unwrap();
    let r = medida(&[&t]).unwrap();
    assert_eq!(
        r,
        format!("pino: 6.2 mm, tirada de foto, sem confirmar\n{das_pecas}")
    );
    // Confirmar a que só existe na peça diz o pedido certo, e ele funciona.
    recusa(
        medida(&[&t, "tubo", "confirmar"]),
        "`trocar peca=\"suporte\" confirmar=tubo`",
    );
    recusa(medida(&[&t, "altura", "confirmar"]), "não tem origem");
    recusa(medida(&[&t, "outra", "confirmar"]), "não há a medida outra");
    crate::linha::linha(&[&t, "trocar peca=\"suporte\" confirmar=tubo"]).unwrap();
    diz(
        &medida(&[&t]).unwrap(),
        &["achada em pesquisa, confirmada, de encaixe"],
    );
}

#[test]
fn muitas_medidas_dao_uma_resposta_curta() {
    let p = Pasta::nova("t-medida-muitas");
    let t = boneco(&p);
    let l: Vec<String> = (10..30).map(|i| format!("\"m{i}\": {i}")).collect();
    let op = format!(
        r#"{{"op": "peca_formula", "nome": "s", "medidas": {{{}}}, "passos": [{{"nome": "c",
        "forma": {{"tipo": "cilindro", "diametro": 9, "altura": 5}}}}], "posicao": [100, 0, 0]}}"#,
        l.join(", ")
    );
    corrigir(&[&t, "--op", &op]).unwrap();
    let r = medida(&[&t]).unwrap();
    assert_eq!(r.lines().count(), 10);
    diz(&r, &["s: m18", "e mais 11 das peças por fórmula (--todas)"]);
    assert_eq!(medida(&[&t, "--todas"]).unwrap().lines().count(), 20);
}
