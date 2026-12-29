//! `comparar`, `validar`, `revisar` e `criterio` (passo 3.9).

use crate::{
    julgar::{comparar, criterio, revisar, validar},
    testes::{agulha, bola, boneco, boneco_de, comum::Pasta, crescer, curta, diz, gravar, recusa},
    trabalho::{corrigir, estado, novo, versoes},
};
use motor::{Cena, formas};
use std::{fs, path::Path};

const TOPO: &str = r#"{"zona": {"centro": [0, 0, 20], "raio": 6}, "operacoes": [
    {"op": "escalar", "fator": 1.1, "regiao": {"tipo": "esfera", "centro": [0, 0, 20], "raio": 6}}]}"#;

#[test]
fn comparar_versao_com_a_base_e_dois_arquivos() {
    let p = Pasta::nova("j-comparar");
    let t = boneco_de(&p, &agulha(10.0));
    recusa(comparar(&[&t]), "a v00 é a primeira");
    recusa(comparar(&[]), "uso: mixer comparar");
    corrigir(&[&t, TOPO]).unwrap();
    let img = p.em("c.png");
    let r = comparar(&[&t, "--imagem", &img]).unwrap();
    curta(&r);
    diz(&r, &["vértices, até ", "veredito: ok", "imagem "]);
    assert!(Path::new(&img).exists());
    let r = comparar(&[
        &t,
        "--zona",
        r#"{"centro": [0, 0, 0], "raio": 4}"#,
        "--detalhe",
    ])
    .unwrap();
    diz(&r, &["veredito: ", "mudou fora da zona", "\"motivos\""]);

    let (a, b) = (
        gravar(&p, "a.mixer", &bola(10.0)),
        gravar(&p, "b.stl", &bola(10.0)),
    );
    diz(
        &comparar(&[&a, &a]).unwrap(),
        &["nada mudou", "veredito: ok"],
    );
    diz(
        &comparar(&[&a, &b]).unwrap(),
        &["surgiu", "sumiu"].map(|_| "veredito: "),
    );
    diz(
        &comparar(&[&a, &format!("{t}/v01")]).unwrap(),
        &["vértices, até "],
    );
    let furada = {
        let mut c = bola(10.0);
        c.objetos[0].malha.triangulos.pop();
        gravar(&p, "furada.mixer", &c)
    };
    diz(
        &comparar(&[&a, &furada]).unwrap(),
        &["5120 → 5119 triângulos", "quebrou a malha"],
    );
    let mut sobe = bola(10.0);
    sobe.objetos[0]
        .malha
        .posicoes
        .iter_mut()
        .for_each(|p| p[2] += 1.0);
    let sobe = gravar(&p, "sobe.mixer", &sobe);
    diz(
        &comparar(&[&a, &sobe]).unwrap(),
        &["aviso: a figura saiu do chão"],
    );
}

#[test]
fn comparar_mostra_cor_e_peca() {
    let p = Pasta::nova("j-cor");
    let pintada = |c: u8| {
        let mut b = bola(10.0);
        b.objetos[0].malha.cor = vec![[c, 0, 0, 255]; b.objetos[0].malha.posicoes.len()];
        gravar(&p, &format!("{c}.mixer"), &b)
    };
    diz(
        &comparar(&[&pintada(10), &pintada(200)]).unwrap(),
        &["5120 faces com outra cor"],
    );
}

#[test]
fn validar_junta_tudo_e_anota_no_diario() {
    let p = Pasta::nova("j-validar");
    let t = boneco(&p);
    let r = validar(&[&t, "--sem-diario"]).unwrap();
    diz(
        &r,
        &[
            "impede (0): nada",
            "critério: 9 regras, todas ok",
            "v00: validada",
        ],
    );
    assert!(!Path::new(&t).join("DIARIO.md").exists());
    crescer(&t, 1.2);
    let r = validar(&[&t, "--nota", "maior a pedido"]).unwrap();
    curta(&r);
    diz(&r, &["v01 contra v00: ", "v01: validada"]);
    let d = fs::read_to_string(Path::new(&t).join("DIARIO.md")).unwrap();
    diz(&d, &["## v01 — maior a pedido", "v01: validada"]);
    recusa(validar(&[]), "uso: mixer validar");
    criterio(&[&t, "balanco_pct=-5"]).unwrap();
    let e = validar(&[&t]).unwrap_err();
    assert!(matches!(e, crate::saida::Falha::Nao(_)));
    diz(
        &e,
        &["critério: 1 de 9 fora: balanco_pct", "v01: não passou"],
    );
}

#[test]
fn revisar_da_a_nota_e_guarda_a_decisao() {
    let p = Pasta::nova("j-revisar");
    let t = boneco(&p);
    let r = revisar(&[&t]).unwrap();
    curta(&r);
    diz(
        &r,
        &["v00, modo basico. critério: 9 regras", "furos 0.0/0.0"],
    );
    assert!(!r.contains("-0.0"));
    corrigir(&[&t, TOPO]).unwrap();
    recusa(revisar(&[&t, "--reprovar", " "]), "o motivo da reprovação");
    recusa(
        revisar(&[&t, "--aprovar", "a", "--reprovar", "b"]),
        "--aprovar ou --reprovar",
    );
    recusa(revisar(&[]), "uso: mixer revisar");
    assert_eq!(
        revisar(&[&t, "--reprovar", "torto"]).unwrap(),
        "v01 reprovada: torto"
    );
    diz(&versoes(&[&t]).unwrap(), &["reprovada: torto"]);
    // Aprovar uma mudança local trava a área dela.
    let r = revisar(&[&t, "--aprovar", "lindo"]).unwrap();
    diz(
        &r,
        &["v01 aprovada, e a área dela ficou travada com o nome v01"],
    );
    diz(
        &versoes(&[&t]).unwrap(),
        &["v01 (de v00) escalar · aprovada"],
    );
    diz(&estado(&[&t]).unwrap(), &["áreas travadas: v01"]);
    recusa(corrigir(&[&t, TOPO]), "área travada v01 (aprovada: lindo)");
    diz(
        &revisar(&[&t, "--aprovar", "de novo"]).unwrap(),
        &["a área não foi travada"],
    );
    // Mudança na figura inteira não tem área para travar.
    let u = p.em("outro");
    novo(&[&p.em("bola.mixer"), "--nome", &u], None).unwrap();
    crescer(&u, 1.1);
    assert_eq!(revisar(&[&u, "--aprovar", "ok"]).unwrap(), "v01 aprovada");
}

#[test]
fn a_zona_pode_estar_na_operacao() {
    let p = Pasta::nova("j-zona-op");
    let t = boneco(&p);
    let op = r#"{"op": "escalar", "fator": 1.1, "regiao": {"tipo": "esfera", "centro": [0, 0, 20], "raio": 6}}"#;
    corrigir(&[&t, op]).unwrap();
    diz(
        &revisar(&[&t, "--aprovar", "bom"]).unwrap(),
        &["ficou travada"],
    );
}

#[test]
fn criterio_guarda_modo_e_limites() {
    let p = Pasta::nova("j-criterio");
    let a = gravar(&p, "f.mixer", &Cena::de("F", formas::malha_furada()));
    let t = p.em("f");
    novo(&[&a, "--nome", &t], None).unwrap();
    assert_eq!(
        criterio(&[&t]).unwrap(),
        "critério basico: nenhum limite próprio"
    );
    diz(&revisar(&[&t]).unwrap(), &["todas ok"]);
    assert_eq!(
        criterio(&[&t, "avancado", "furos=0.5"]).unwrap(),
        "critério avancado: furos=0.5"
    );
    diz(&revisar(&[&t]).unwrap(), &["modo avancado", "fora: furos"]);
    assert_eq!(
        criterio(&[&t]).unwrap(),
        "critério avancado: furos=0.5",
        "ficou guardado"
    );
    criterio(&[&t, "basico"]).unwrap();
    recusa(criterio(&[&t, "beleza=1"]), "não conheço a regra beleza");
    recusa(criterio(&[&t, "furos=x"]), "o limite precisa ser um número");
    recusa(criterio(&[&t, "talvez"]), "não entendi talvez");
    recusa(criterio(&[]), "uso: mixer criterio");
}
