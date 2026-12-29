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
