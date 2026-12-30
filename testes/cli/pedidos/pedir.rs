//! Passos 8.1 a 8.6, 8.10 a 8.12, 8.15 a 8.17 e 8.34 pela linha de comando.

use crate::{
    area::partes,
    entrega::exportar,
    imprimir::imprimir,
    manual::{decidir, mapa, referencia},
    medir::analisar,
    pedir::{palavras, pedir},
    problemas::consertar,
    sessao::sessao,
    testes::{
        bola, boneco_de,
        comum::{AZUL, BEGE, Pasta, blocos, pintar},
        curta, diz, problemas, recusa,
    },
    trabalho::olhar,
};
use motor::{
    Cena,
    regiao::{Forma, Regiao, Regioes, gravar_regioes},
};
use serde_json::{Value, json};
use std::fs;

/// Um corpo com cabeça e pescoço, de cores diferentes, com a cabeça marcada.
fn pescocudo(p: &Pasta) -> String {
    let m = blocos([-12, -12, 0], [12, 12, 34], &|[x, y, z]| {
        let ate = |n: i32| (-n..n).contains(&x) && (-n..n).contains(&y);
        z < 12 || ate(7) && z < 20 || ate(10) && z >= 20
    });
    let mut c = Cena::de("Figura", m);
    pintar(&mut c, &[AZUL, BEGE], &|p| u16::from(p.z > 16.0));
    let t = boneco_de(p, &c);
    let de = Forma::Caixa {
        min: [-10.5, -10.5, 15.9],
        max: [10.5, 10.5, 40.0],
    };
    let r = Regioes::from([("cabeca".to_owned(), Regiao::nova(de))]);
    gravar_regioes(&p.0.join("boneco/regioes.json"), &r).unwrap();
    t
}

#[test]
fn separa_com_um_pedido_so() {
    let p = Pasta::nova("ped-separar");
    let t = pescocudo(&p);
    let r = pedir(&[&t, "separar", "cabeca", "--simular"]).unwrap();
    curta(&r);
    diz(
        &r,
        &[
            "separar: peça nova Figura.cabeca",
            "risco: ",
            "só simulei",
            "segue a v00",
        ],
    );
    assert_eq!(olhar(&t).unwrap().1, "v00");
    let r = pedir(&[
        &t,
        "separar",
        "cabeca",
        "pinos=1",
        "--rotulo",
        "cabeça solta",
    ])
    .unwrap();
    curta(&r);
    diz(
        &r,
        &[
            "folga entre as faces",
            "destacar: ",
            "pinos: ",
            "montagem: 2 peças fechadas",
            "sai por",
            "v00 → v01, em ",
        ],
    );
    let (tr, v) = olhar(&t).unwrap();
    assert_eq!(tr.versao(&v).unwrap().rotulo, "cabeça solta");
    assert!(tr.cena(&v).unwrap().peca("Figura.cabeca").is_ok());
}

#[test]
fn a_recusa_diz_o_que_da_para_fazer() {
    let p = Pasta::nova("ped-recusa");
    let t = pescocudo(&p);
    let e = pedir(&[&t, "separar", "cabeca", "diametro=14"])
        .unwrap_err()
        .to_string();
    curta(&e);
    diz(
        &e,
        &[
            "não fiz: o pino de 14 mm não cabe",
            "opções:",
            "- diametro=",
            "- encaixe=nenhum",
            "a figura continua como estava: v00",
        ],
    );
    recusa(pedir(&[&t, "separa", "cabeca"]), "Quis dizer separar?");
    recusa(pedir(&[&t, "separar", "cabeca", "folg=1"]), "folga");
    recusa(
        pedir(&[&t, "separar", "cabeca", "folga=1cm"]),
        "é em mm, e veio 1cm",
    );
    recusa(pedir(&[&t, "separar", "a", "b"]), "a área vai entre aspas");
    recusa(
        pedir(&[&t, "separar", "cabeca", "em=b"]),
        "em está duas vezes",
    );
    recusa(
        pedir(&[&t, "separar", "folga=1", "folga=2"]),
        "folga está duas vezes",
    );
    recusa(pedir(&[&t, "preparar", "x"]), "use campo=valor");
    recusa(pedir(&[&t, "separar", "em={x"]), "JSON errado");
    recusa(pedir(&[&t]), "uso: mixer pedir");
    recusa(pedir(&[]), "uso: mixer pedir");
}

#[test]
fn o_mesmo_pedido_em_json() {
    let p = Pasta::nova("ped-json");
    let t = pescocudo(&p);
    let j = r#"{"pedido": "alisar", "em": "cabeca", "vezes": 2}"#;
    let r = pedir(&[&t, j]).unwrap();
    diz(&r, &["alisar: vezes 2", "suavizar: ", "v00 → v01"]);
    let a = p.com("p.json", r#"{"pedido": "mover", "em": "tudo", "z": 1}"#);
    let r = pedir(&[&t, a.to_str().unwrap()]).unwrap();
    diz(&r, &["mover: z 1 mm", "v01 → v02"]);
    let area = r#"{"centro": [0, 0, 34], "raio": 6}"#;
    let r = pedir(&[&t, "mover", area, "z=0.5"]).unwrap();
    diz(&r, &["puxar: ", "v02 → v03"]);
}

#[test]
fn sem_area_o_separar_propoe() {
    let p = Pasta::nova("ped-propor");
    let t = pescocudo(&p);
    fs::remove_file(p.0.join("boneco/mapa.json")).unwrap();
    recusa(pedir(&[&t, "separar"]), "falta o mapa das partes");
    partes(&[&t]).unwrap();
    let r = pedir(&[&t, "separar"]).unwrap();
    curta(&r);
    diz(
        &r,
        &[
            "corte(s) que valem a pena",
            "cor própria",
            "contato ",
            "nada foi cortado",
        ],
    );
    // A linha que ele sugere funciona.
    assert_eq!(olhar(&t).unwrap().1, "v00");

    let lisa = Pasta::nova("ped-propor-lisa");
    let t = boneco_de(&lisa, &Cena::de("Figura", motor::formas::cubo(20.0)));
    partes(&[&t]).unwrap();
    diz(
        &pedir(&[&t, "separar"]).unwrap(),
        &["não achei corte que valha a pena"],
    );
}

#[test]
fn pedir_dentro_da_sessao() {
    let p = Pasta::nova("ped-sessao");
    let t = pescocudo(&p);
    let mut saida = Vec::new();
    let linhas = "pedir alisar \"cabeca\" vezes=1 --simular\n\
                  pedir separar 'cabeca' encaixe=nenhum\n\
                  pedir separar cabeca diametro=14\n\
                  pedir separar\n\
                  desfazer\npedir voar\najuda\nsair\n";
    sessao(&[&t], linhas.as_bytes(), &mut saida).unwrap();
    let s = String::from_utf8(saida).unwrap();
    diz(
        &s,
        &[
            "risco: ",
            "montagem: 2 peças fechadas",
            "v00 + 1 passo(s) sem gravar",
            "erro: ",
            "não conheço o pedido voar",
            "pedir VERBO",
        ],
    );
    assert_eq!(
        palavras(r#"a "b c" d='e f' "" {"x": "y z"}"#),
        ["a", "b c", "d=e f", "", r#"{"x": "y z"}"#]
    );
    assert!(palavras("  ").is_empty());
}

#[test]
fn o_manual_comeca_pelos_pedidos() {
    let r = referencia(&[]).unwrap();
    curta(&r);
    diz(
        &r,
        &[
            "comece pelos pedidos (pedir): consertar, separar, unir",
            "vértice e face à mão",
            "as operações (corrigir)",
            "escalar: ",
        ],
    );
    let r = referencia(&["engrossar"]).unwrap();
    diz(
        &r,
        &[
            "ate (opcional)",
            "exemplo: pedir NOME engrossar",
            "a operação:",
            "minimo_mm",
        ],
    );
    diz(&referencia(&["unir"]).unwrap(), &["pecas (obrigatório)"]);
    diz(&referencia(&["escalar"]).unwrap(), &["fator (obrigatório)"]);
    let r = decidir(&["cortar a cabeça para imprimir em partes"]).unwrap();
    curta(&r);
    assert!(r.starts_with("pedir NOME separar"), "{r}");
    let r = mapa(&[]).unwrap();
    curta(&r);
    diz(
        &r,
        &["pedidos: pedir, linha, figura, problemas, consertar · verbos: consertar, separar"],
    );
    diz(&mapa(&["encaixar"]).unwrap(), &["pedido encaixar: "]);
}

/// Os plug-ins de mentira do trabalho, e as regras que os escolhem.
fn de_fora(p: &Pasta, regras: &Value, problemas: &str) {
    let ficha = |nome: &str, mais: Value| {
        let mut f = json!({
            "nome": nome, "versao": "1.2", "licenca": "MIT", "descricao": "de teste",
            "comando": ["sh", "rodar.sh"], "recebe": [], "devolve": [], "usa_gpu": false,
            "custa_dinheiro": false, "manda_para_fora": false, "tempo_limite_s": 20,
            "parametros": {"type": "object"}, "exemplo": {},
        });
        f.as_object_mut()
            .unwrap()
            .extend(mais.as_object().unwrap().clone());
        p.com(
            &format!("boneco/mixer/plugins/{nome}/plugin.json"),
            f.to_string(),
        );
    };
    let l = json!([
        {"nome": "olheiro", "tipo": "detector", "descricao": "acha pontas"},
        {"nome": "fiscal", "tipo": "validador", "descricao": "simula a impressão"},
        {"nome": "levantar", "tipo": "pedido", "descricao": "sobe uma área",
         "serve_para": ["chapéu"], "recebe": ["recorte"]},
        {"nome": "lixa", "tipo": "operacao", "descricao": "lixa a ponta", "recebe": ["recorte"],
         "devolve": ["forma"], "jeito_de": "consertar"},
    ]);
    ficha("teste", json!({"oferece": l}));
    let script = format!(
        "cd \"$1\"\ncase $(cat pedido.json) in\n\
         *'\"pedido\"'*) echo '{{\"plano\": [{{\"op\": \"puxar\", \"vetor\": [0, 0, 0.5], \
         \"regiao\": {{\"tipo\": \"esfera\", \"centro\": [0, 0, 20], \"raio\": 6}}}}]}}' ;;\n\
         *) echo '{{\"problemas\": [{problemas}]}}' ;;\nesac > resposta.json\n"
    );
    p.com("boneco/mixer/plugins/teste/rodar.sh", script);
    p.com("boneco/mixer/regras.json", regras.to_string());
}

const PONTA: &str = r#"{"codigo": "ponta", "peca": "Figura", "texto": "ponta que quebra", "valor": 1, "limite": 0, "unidade": "pontas", "onde": [0, 0, 20], "raio_mm": 5, "impede": true, "causa": "fina no alto", "como": "alisar", "conserto": {"op": "suavizar", "iteracoes": 2}}"#;

#[test]
fn detector_e_validador_entram_em_tudo_o_que_confere() {
    let p = Pasta::nova("ped-fora");
    let t = boneco_de(&p, &bola(10.0));
    let v00 = format!("{t}/v00.mixer");
    let impedia = analisar(&[&v00, "--sem-imagem"]).unwrap();
    assert!(!impedia.contains("ponta que quebra"));

    let regras = json!({"formato": 1, "detectores": ["teste.olheiro"],
        "validadores": ["teste.fiscal"]});
    de_fora(&p, &regras, PONTA);
    // A análise guardada de antes não vale mais: agora há quem olhe.
    let r = analisar(&[&v00, "--sem-imagem"]).unwrap();
    diz(&r, &["ponta que quebra (teste.olheiro)"]);
    diz(&imprimir(&[&t]).unwrap(), &["ponta que quebra"]);
    let r = problemas(&[&t, "--tudo"]).unwrap();
    diz(&r, &["ponta que quebra"]);
    let linha = r.lines().find(|l| l.contains("ponta que quebra")).unwrap();
    let codigo = linha.split(' ').next().unwrap();
    let r = problemas(&[&t, codigo]).unwrap();
    diz(
        &r,
        &[
            "medida: 1.00 pontas, limite 0 pontas (regra teste.ponta)",
            "causa provável: fina no alto",
            "quem achou: teste.",
            "você decide",
        ],
    );
    let e = exportar(&[&t]).unwrap_err();
    diz(&e, &["não exportei: ", "ponta que quebra"]);

    // Consertado por fora: a lixa não deixa malha, e a recusa diz isso.
    let e = consertar(&[&t, codigo, "com=teste.lixa"])
        .unwrap_err()
        .to_string();
    diz(&e, &["teste.lixa"]);
    recusa(consertar(&[&t, "com=teste.lixa"]), "uso: mixer consertar");
    recusa(
        consertar(&[&t, codigo, "com=teste.olheiro"]),
        "não há plug-in teste.olheiro do tipo operacao",
    );
}

#[test]
fn a_versao_de_antes_tambem_passa_pelo_validador_de_hoje() {
    let p = Pasta::nova("ped-antiga");
    let t = boneco_de(&p, &bola(10.0));
    let regras = json!({"formato": 1, "validadores": ["teste.fiscal"]});
    de_fora(&p, &regras, PONTA);
    recusa(exportar(&[&t]), "ponta que quebra");
    // Sem o programa, a exportação para, e não passa em branco.
    fs::remove_dir_all(p.0.join("boneco/mixer/plugins")).unwrap();
    let e = exportar(&[&t]).unwrap_err();
    diz(
        &e,
        &[
            "não há plug-in teste.fiscal",
            "tire o nome dele de validadores",
        ],
    );
    recusa(problemas(&[&t]), "não dá para dizer se a figura passa");
    recusa(
        analisar(&[&format!("{t}/v00.mixer")]),
        "não há plug-in teste.fiscal",
    );
}

#[test]
fn pedido_de_fora_na_linha_de_comando() {
    let p = Pasta::nova("ped-novo");
    let t = boneco_de(&p, &bola(10.0));
    de_fora(&p, &json!({"formato": 1, "detectores": []}), "");
    let area = r#"{"centro": [0, 0, 20], "raio": 7}"#;
    let r = pedir(&[&t, "teste.levantar", area]).unwrap();
    diz(
        &r,
        &["montado por teste.levantar 1.2", "puxar: ", "v00 → v01"],
    );
    recusa(pedir(&[&t, "teste.levanta", area]), "teste.levantar");
}
