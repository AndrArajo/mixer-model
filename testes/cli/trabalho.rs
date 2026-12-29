//! Passos 3.4 a 3.11 pela linha de comando.

use super::{
    agulha, bola, boneco, boneco_de, comum::Pasta, crescer, curta, diz, gravar, mover, recusa,
};
use crate::entrega::exportar;
use crate::trabalho::{
    aceitar_zona, corrigir, curto, descartar, desfazer, ensaiar, estado, json_de, medida, novo,
    olhar, refazer, separar, sessao, travar, versoes,
};
use motor::{Cena, arquivos, formas};
use serde_json::json;
use std::{fs, path::Path};

const TOPO: &str = r#"{"centro": [0, 0, 20], "raio": 6}"#;

fn inchar_topo(fator: f64) -> String {
    let area = json!({"tipo": "esfera", "centro": [0, 0, 20], "raio": 6});
    json!({"rotulo": "topo", "zona": {"centro": [0, 0, 20], "raio": 6},
        "operacoes": [{"op": "escalar", "fator": fator, "regiao": area}]})
    .to_string()
}

#[test]
fn nome_pasta_e_versao() {
    let s = |t| {
        let (p, v) = separar(t);
        (p.to_str().unwrap().to_owned(), v)
    };
    assert_eq!(s("boneco"), ("trabalhos/boneco".into(), None));
    assert_eq!(
        s("boneco/v03"),
        ("trabalhos/boneco".into(), Some("v03".into()))
    );
    assert_eq!(s("a/b/v12.mixer"), ("a/b".into(), Some("v12".into())));
    assert_eq!(s("a/volta/"), ("a/volta".into(), None));
    assert_eq!(curto("ação", 2), "aç…");
    assert_eq!(curto("ação", 4), "ação");
}

#[test]
fn novo_comeca_do_arquivo_e_ajusta_a_altura() {
    let p = Pasta::nova("t-novo");
    let a = gravar(&p, "a.stl", &bola(10.0));
    let t = p.em("alto");
    let r = novo(
        &[
            &a,
            "--nome",
            &t,
            "--altura",
            "50",
            "--perfil",
            "fdm_bico02_petg",
        ],
        None,
    )
    .unwrap();
    curta(&r);
    diz(
        &r,
        &[
            "trabalho alto criado, v00",
            "v00 → v01",
            "50.0 × 50.0 × 50.0 mm",
            "aceita",
        ],
    );
    let (t, v) = olhar(&t).unwrap();
    assert_eq!(
        (t.ficha.perfil.as_str(), v.as_str()),
        ("fdm_bico02_petg", "v01")
    );
    assert_eq!(t.versao("v01").unwrap().rotulo, "altura 50 mm");
    // Figura fora do chão: avisa, não conserta calado.
    let voa = Cena::de("V", mover(formas::cubo(5.0), [0.0, 0.0, 3.0]));
    let a = gravar(&p, "voa.mixer", &voa);
    let r = novo(&[&a, "--nome", &p.em("voa")], None).unwrap();
    diz(&r, &["a figura não está no chão, começa em Z = 3.00 mm"]);
    recusa(novo(&[&a], None), "uso: mixer novo");
    recusa(
        novo(&[&a, "--nome", &p.em("x"), "--altura", "0"], None),
        "de 1 a 1000 mm",
    );
    recusa(
        novo(&[&a, "--nome", &p.em("x/v01")], None),
        "não serve de nome",
    );
    recusa(
        novo(&[&a, "--nome", &p.em("voa")], None),
        "já existe um trabalho",
    );
}

#[test]
fn corrigir_responde_o_que_mudou_quanto_e_onde() {
    let p = Pasta::nova("t-corrigir");
    let t = boneco(&p);
    let plano = p.com("plano.json", inchar_topo(1.1));
    let r = corrigir(&[&t, plano.to_str().unwrap()]).unwrap();
    curta(&r);
    diz(
        &r,
        &[
            "escalar: ",
            " vértices, até ",
            " mm em ",
            "altura",
            "veredito: aceita",
            "v00 → v01",
        ],
    );
    let r = corrigir(&[&t, &inchar_topo(1.05), "--rotulo", "de novo", "--detalhe"]).unwrap();
    diz(&r, &["\"maior_mm\"", "\"volume_mm3\""]);
    assert_eq!(
        olhar(&t).unwrap().0.versao("v02").unwrap().rotulo,
        "de novo"
    );
    // De uma versão antiga nasce outro ramo.
    let r = corrigir(&[&format!("{t}/v00"), &inchar_topo(1.2)]).unwrap();
    diz(&r, &["v00 → v03"]);
}

#[test]
fn recusa_volta_e_diz_por_que() {
    let p = Pasta::nova("t-recusa");
    let t = boneco(&p);
    let r = corrigir(&[
        &t,
        "--op",
        r#"{"op": "escalar", "fator": 1.1}"#,
        "--zona",
        TOPO,
    ]);
    let e = r.unwrap_err().to_string();
    curta(&e);
    diz(
        &e,
        &[
            "veredito: recusada, voltou sozinha",
            "mudou fora da zona",
            "continua como estava: v00",
        ],
    );
    recusa(
        corrigir(&[&t, "--op", r#"{"op": "escalar", "fator": 1.1}"#]),
        "falta dizer a zona",
    );
    recusa(
        corrigir(&[&t, &inchar_topo(1.1), "--zona", "tudo"]),
        "o plano já diz a zona",
    );
    recusa(corrigir(&[&t, "[1", "--zona", "tudo"]), "JSON errado");
    recusa(
        corrigir(&[&t, "[]", "--zona", "tudo"]),
        "o plano já diz a zona",
    );
    recusa(corrigir(&[&t]), "uso: mixer corrigir");
    recusa(
        corrigir(&[&t, "x", "--zona", "tudo", "--regiao", "r"]),
        "x: ",
    );
    recusa(
        corrigir(&[&t, "--op", "{}", "--zona", "tudo", "--regiao", "r"]),
        "não os dois",
    );
    recusa(
        corrigir(&[
            &t,
            "--op",
            r#"{"op":"escalar","fator":2}"#,
            "--regiao",
            "pe",
        ]),
        "não há região pe",
    );
    recusa(json_de(&p.em("nada.json")), "nada.json");
    recusa(
        json_de(p.com("ruim.json", "{").to_str().unwrap()),
        "ruim.json",
    );
    assert_eq!(olhar(&t).unwrap().0.versoes().count(), 1);
}

/// Achado no eudes47: a proposta recusada sobre a v01 tinha tirado o trabalho da v04.
#[test]
fn recusa_e_consulta_nao_mudam_a_versao_atual() {
    let p = Pasta::nova("t-atual");
    let t = boneco(&p);
    for f in [1.1, 1.05] {
        corrigir(&[&t, &inchar_topo(f)]).unwrap();
    }
    desfazer(&[&t]).unwrap();
    let antes = olhar(&t).unwrap().0.estado;
    assert_eq!((antes.atual.as_str(), antes.refazer.len()), ("v01", 1));
    let v00 = format!("{t}/v00");
    let tudo = r#"{"op": "escalar", "fator": 1.1}"#;
    let r = corrigir(&[&v00, "--op", tudo, "--zona", TOPO]);
    recusa(r, "a figura continua como estava: v00");
    exportar(&[&v00, "--forcar", "só para ver"]).unwrap();
    crate::julgar::validar(&[&v00]).unwrap();
    crate::plugin::insumos(&[&v00, "--zona", TOPO, "--partes", "recorte"]).unwrap();
    assert_eq!(olhar(&t).unwrap().0.estado, antes);
}

#[test]
fn resposta_longa_e_cortada() {
    let p = Pasta::nova("t-longa");
    let t = boneco(&p);
    let op = json!({"op": "escalar", "fator": 1.01});
    let plano = json!({"zona": "tudo", "x1": 1, "operacoes": vec![op; 6]}).to_string();
    let r = corrigir(&[&t, &plano]).unwrap();
    curta(&r);
    diz(
        &r,
        &[
            "e mais 3 operação(ões)",
            "aviso: o plano tem x1, que não uso",
        ],
    );
}

#[test]
fn edicao_a_mao_entra_e_trava_a_area() {
    let p = Pasta::nova("t-mao");
    let t = boneco(&p);
    let mut c = bola(10.0);
    let l = &mut c.objetos[0].malha.posicoes;
    l.iter_mut()
        .filter(|p| p[2] > 18.5)
        .for_each(|p| p[2] += 0.4);
    // Volta de outro programa em STL, sem o nome da peça.
    let a = gravar(&p, "editado.stl", &c);
    let mao = |extra: &[&str]| corrigir(&[&[&t[..], "--mao", &a], extra].concat());
    recusa(mao(&[]), "diga o que foi feito à mão com --motivo");
    recusa(mao(&["--motivo", "topete"]), "diga onde mexeu");
    let baixo = r#"{"centro": [0, 0, 0], "raio": 4}"#;
    recusa(
        mao(&["--motivo", "topete", "--zona", baixo]),
        "mudou fora da zona",
    );
    let r = mao(&["--motivo", "topete", "--zona", TOPO]).unwrap();
    diz(
        &r,
        &["edição à mão: ", "v00 → v01", "área travada: mao_v01"],
    );
    recusa(
        corrigir(&[&t, &inchar_topo(1.1)]),
        "área travada mao_v01 (editada à mão: topete)",
    );
    aceitar_zona(&[&t, "mao_v01", "refazer o topete"]).unwrap();
    corrigir(&[&t, &inchar_topo(1.1)]).unwrap();
}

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
fn desfazer_refazer_e_listar() {
    let p = Pasta::nova("t-desfazer");
    let t = boneco(&p);
    crescer(&t, 1.1);
    crescer(&t, 1.1);
    assert_eq!(desfazer(&[&t]).unwrap(), "voltou para a v01");
    assert_eq!(refazer(&[&t]).unwrap(), "foi para a v02");
    recusa(refazer(&[&t]), "não há o que refazer");
    recusa(descartar(&[&t, "feio"]), "diga a versão");
    recusa(descartar(&[&t]), "uso: mixer descartar");
    let r = descartar(&[&format!("{t}/v02"), "ficou", "feio"]).unwrap();
    diz(&r, &["v02 descartada; a atual é a v01"]);
    let l = versoes(&[&t]).unwrap();
    diz(
        &l,
        &[
            "v00 base",
            "v01 (de v00) escalar ← atual",
            "v02 (de v01) escalar · descartada: ficou feio",
        ],
    );
    for _ in 0..8 {
        crescer(&t, 1.01);
    }
    let l = versoes(&[&t]).unwrap();
    curta(&l);
    diz(&l, &["e mais 3 antes destas (--todas)"]);
    assert_eq!(versoes(&[&t, "--todas"]).unwrap().lines().count(), 11);
}

#[test]
fn estado_diz_onde_parou_e_o_que_falta() {
    let p = Pasta::nova("t-estado");
    let t = boneco(&p);
    let r = estado(&[&t]).unwrap();
    diz(
        &r,
        &[
            "boneco: perfil fdm, critério basico, 1 versão(ões)",
            "atual: v00 base",
        ],
    );
    assert!(!r.contains("veio de"));
    crescer(&t, 1.1);
    medida(&[&t, "pino", "5", "--fonte", "foto", "--encaixe"]).unwrap();
    let mut s = Vec::new();
    let pedido = json!({"zona": "tudo", "operacoes": [{"op": "escalar", "fator": 1.1}]});
    sessao(&[&t], format!("corrigir {pedido}\n").as_bytes(), &mut s).unwrap();
    fs::write(Path::new(&t).join("estado.json.x"), "").unwrap();
    let r = estado(&[&t]).unwrap();
    curta(&r);
    diz(
        &r,
        &[
            "veio de: v00",
            "rascunho: 1 passo(s) sem gravar",
            "falta confirmar, e bloqueia a exportação: pino = 5 mm",
            "último: tentativa 2: aceita",
        ],
    );
    fs::write(Path::new(&t).join("estado.json"), "{").unwrap();
    diz(&estado(&[&t]).unwrap(), &["aviso: estado.json perdido"]);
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
fn exportar_figura_ruim_pede_motivo() {
    let p = Pasta::nova("t-forcar");
    let a = gravar(&p, "furada.mixer", &Cena::de("F", formas::malha_furada()));
    let t = p.em("furada");
    novo(&[&a, "--nome", &t], None).unwrap();
    recusa(exportar(&[&t]), "não exportei: ");
    let r = exportar(&[&format!("{t}/v00"), "--forcar", "só para ver"]).unwrap();
    diz(&r, &["forçada, apesar de: "]);
}

#[test]
fn ensaiar_compara_opcoes_sem_criar_versao() {
    let p = Pasta::nova("t-ensaiar");
    let t = boneco_de(&p, &agulha(10.0));
    let plano = p.com("p.json", inchar_topo(1.1));
    let plano = plano.to_str().unwrap();
    let outro = p.com("q.json", r#"{"op": "escalar", "fator": 2}"#);
    let img = p.em("e.png");
    let r = ensaiar(&[
        &t,
        plano,
        "--variar",
        "escalar.fator=1.05,1.1,9",
        "--mais",
        outro.to_str().unwrap(),
        "--imagem",
        &img,
    ])
    .unwrap();
    curta(&r);
    diz(
        &r,
        &[
            "A escalar.fator=1.05: aceita: ",
            "B escalar.fator=1.1: aceita: ",
            "C escalar.fator=9: recusada: ",
            "D ",
            "não começou: ",
            "nenhuma versão criada, segue a v00",
        ],
    );
    assert!(Path::new(&img).exists());
    assert_eq!(olhar(&t).unwrap().0.versoes().count(), 1);
    // A opção escolhida já está escrita, é só usar.
    let b = Path::new(&t).join("ensaios/001/B.json");
    diz(
        &corrigir(&[&t, b.to_str().unwrap()]).unwrap(),
        &["v00 → v01"],
    );
    let r = ensaiar(&[
        &t,
        r#"{"op":"escalar","fator":1.1,"zona":"tudo"}"#,
        "--variar",
        "escalar.fator=1.01,1.02",
        "--variar",
        "escalar.zona=tudo",
    ]);
    diz(
        &r.unwrap(),
        &[
            "A escalar.fator=1.01 escalar.zona=tudo: aceita",
            "ensaios/002",
        ],
    );
    recusa(
        ensaiar(&[&t, plano, "--variar", "escalar.fator=1,2,3,4,5,6,7"]),
        "são 7 opções; cabem 6",
    );
    recusa(
        ensaiar(&[&t, plano, "--variar", "escalar.cor=1"]),
        "não achei escalar.cor no plano",
    );
    recusa(
        ensaiar(&[&t, plano, "--variar", "escalar=1"]),
        "não achei escalar no plano",
    );
    recusa(
        ensaiar(&[&t, plano, "--variar", "x"]),
        "--variar é op.campo=v1,v2",
    );
    recusa(ensaiar(&[&t]), "uso: mixer ensaiar");
}

#[test]
fn sessao_recebe_varios_comandos() {
    let p = Pasta::nova("t-sessao");
    let t = boneco(&p);
    let bom = json!({"zona": "tudo", "operacoes": [{"op": "escalar", "fator": 1.1}]});
    let roda = |comandos: &str| {
        let mut s = Vec::new();
        sessao(&[&t], comandos.as_bytes(), &mut s).unwrap();
        String::from_utf8(s).unwrap()
    };
    let r = roda(&format!(
        "info\n\ncorrigir {bom}\ncorrigir {}\ncorrigir {{\ndesfazer\nrefazer\nonde\nvoar\najuda\n",
        json!({"zona": serde_json::from_str::<serde_json::Value>(TOPO).unwrap(), "operacoes": [{"op": "escalar", "fator": 1.1}]})
    ));
    diz(
        &r,
        &[
            "1 peça(s), 5120 triângulos, de Z = 0.0 a 20.0 mm",
            "veredito: aceita",
            "v00 + 1 passo(s) sem gravar",
            "veredito: recusada",
            "erro: JSON errado",
            "erro: não conheço voar",
            "gravar [rótulo]",
            "fica o rascunho: ",
        ],
    );
    recusa(
        corrigir(&[&t, &bom.to_string()]),
        "há um rascunho de 1 passo(s)",
    );
    let r = roda(&format!("corrigir {bom}\ngravar dois passos\nsair\ninfo\n"));
    diz(&r, &["recuperei o rascunho: v00 + 1 passo(s)", "\nv01\n"]);
    assert!(!r.contains("peça(s)"), "nada depois do sair");
    assert_eq!(
        olhar(&t).unwrap().0.versao("v01").unwrap().rotulo,
        "dois passos"
    );
    roda(&format!("corrigir {bom}\n"));
    assert_eq!(
        descartar(&[&t, "rascunho"]).unwrap(),
        "rascunho apagado: 1 passo(s)"
    );
}

#[test]
fn trabalho_consertado_avisa() {
    let p = Pasta::nova("t-conserto");
    let t = boneco(&p);
    crescer(&t, 1.1);
    let h = Path::new(&t).join("historico.jsonl");
    let texto = fs::read_to_string(&h).unwrap();
    let sem_a_ultima: Vec<&str> = texto.lines().take(2).collect();
    fs::write(&h, sem_a_ultima.join("\n") + "\n").unwrap();
    crescer(&t, 1.1);
    let l = versoes(&[&t]).unwrap();
    diz(&l, &["v01 (de v00) recuperada", "v02 (de v01)"]);
    let stl = arquivos::ler(&Path::new(&t).join("v02.mixer"), None).unwrap();
    assert!((stl.cena.objetos[0].malha.medir().maximo[2] - 24.2).abs() < 1e-3);
}
