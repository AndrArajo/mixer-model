//! `insumos` e `plugin` pela linha de comando (passos 3.12 e 3.20).

use super::{bola, boneco, comum::Pasta, curta, diz, gravar, recusa};
use crate::{
    plugin::{insumos, plugin, plugin_em},
    saber::{decidir, mapa, referencia},
    trabalho::{corrigir, desfazer, ensaiar, olhar, sessao},
};
use serde_json::{Value, json};
use std::{fs, path::Path};

const TOPO: &str = r#"{"centro": [0, 0, 20], "raio": 6}"#;

/// Escreve um plug-in em `sh` na pasta `plugins` do teste.
fn escrever(p: &Pasta, nome: &str, tipo: &str, script: &str, muda: Value) {
    let mut f = json!({
        "nome": nome, "versao": "1.2", "licenca": "MIT", "descricao": "de teste", "tipo": tipo,
        "comando": ["sh", "rodar.sh"], "recebe": ["recorte"],
        "devolve": if tipo == "operacao" { json!(["forma"]) } else { json!([]) },
        "usa_gpu": false, "custa_dinheiro": false, "manda_para_fora": false, "tempo_limite_s": 20,
        "parametros": {"type": "object"}, "exemplo": {},
    });
    for (k, v) in muda.as_object().unwrap() {
        f[k] = v.clone();
    }
    p.com(&format!("plugins/{nome}/plugin.json"), f.to_string());
    p.com(
        &format!("plugins/{nome}/rodar.sh"),
        format!("cd \"$1\"\n{script}\n"),
    );
}

fn chamar(p: &Pasta, args: &[&str]) -> Result<String, String> {
    plugin_em(args, &p.0.join("plugins"), &p.0).map_err(|e| e.to_string())
}

const NOTA: &str = r#"echo '{"nota": 9, "unidade": "pontos", "texto": "ok"}' > resposta.json"#;
const IGUAL: &str =
    r#"cp recorte.ply a.ply; echo '{"malha": "a.ply", "alvo": "a.ply"}' > resposta.json"#;

#[test]
fn insumos_monta_o_pacote() {
    let p = Pasta::nova("p-insumos");
    let t = boneco(&p);
    let saida = p.em("pacote");
    let r = insumos(&[
        &t, "--zona", TOPO, "--saida", &saida, "--vistas", "topo", "--lado", "64",
    ])
    .unwrap();
    curta(&r);
    diz(
        &r,
        &[
            "Figura: ",
            "na borda que não pode se mexer",
            "parede mínima ",
            "arquivos em ",
        ],
    );
    let n: usize = r
        .lines()
        .last()
        .unwrap()
        .split(' ')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(
        fs::read_dir(&saida).unwrap().count(),
        n,
        "o número dito é o que está lá"
    );
    let r = insumos(&[&t, "--zona", TOPO, "--partes", "recorte"]).unwrap();
    diz(&r, &["3 arquivos em ", "insumos/v00_001"]);
    recusa(insumos(&[&t]), "diga a área");
    recusa(
        insumos(&[&t, "--zona", TOPO, "--partes", "alma"]),
        "recorte, textura, vistas, mapas e fisica",
    );
    recusa(
        insumos(&[&t, "--zona", TOPO, "--lado", "9"]),
        "entre 64 e 4000",
    );
    recusa(insumos(&[]), "uso: mixer insumos");
}

#[test]
fn listar_mostra_a_ficha_e_o_defeito() {
    let p = Pasta::nova("p-listar");
    diz(&chamar(&p, &["listar"]).unwrap(), &["nenhum plug-in em "]);
    escrever(
        &p,
        "caro",
        "medida",
        "",
        json!({"custa_dinheiro": true, "manda_para_fora": true, "usa_gpu": true}),
    );
    p.com("plugins/ruim/plugin.json", "{");
    let r = chamar(&p, &["listar"]).unwrap();
    diz(
        &r,
        &[
            "caro 1.2 (medida, MIT): de teste · usa GPU · custa dinheiro · manda o modelo para fora",
            "ruim: com defeito: ",
        ],
    );
    recusa(plugin(&[]), "uso: mixer plugin");
}

#[test]
fn testar_usa_uma_pasta_que_some() {
    let p = Pasta::nova("p-testar");
    escrever(&p, "nota", "medida", NOTA, json!({}));
    assert_eq!(
        chamar(&p, &["testar", "nota"]).unwrap(),
        "nota 1.2: deu nota 9 pontos"
    );
    escrever(&p, "ruim", "medida", "exit 1", json!({}));
    recusa(chamar(&p, &["testar", "ruim"]), "ruim: o programa falhou");
    let sobrou = fs::read_dir(&p.0).unwrap().filter(|a| {
        a.as_ref()
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".teste")
    });
    assert_eq!(sobrou.count(), 0);
    recusa(chamar(&p, &["testar", "nada"]), "não há o plug-in nada");
}

#[test]
fn rodar_cada_tipo() {
    let p = Pasta::nova("p-rodar");
    let t = boneco(&p);
    escrever(&p, "nota", "medida", NOTA, json!({}));
    escrever(&p, "mira", "alvo", IGUAL, json!({}));
    escrever(
        &p,
        "igual",
        "operacao",
        &IGUAL.replace(r#", "alvo": "a.ply""#, ""),
        json!({}),
    );
    let zona = ["--zona", TOPO];
    let rodar =
        |nome: &str, mais: &[&str]| chamar(&p, &[&["rodar", nome, &t][..], &zona, mais].concat());
    assert_eq!(
        rodar("nota", &["--parametros", "{}"]).unwrap(),
        "nota 9 pontos\nok"
    );
    diz(
        &rodar("mira", &[]).unwrap(),
        &["alvo a até 0.00 mm da v00, guardado em alvos/"],
    );
    let e = rodar("igual", &[]).unwrap_err();
    diz(
        &e,
        &[
            "veredito: recusada",
            "não mudou nada",
            "continua como estava: v00",
        ],
    );
    recusa(chamar(&p, &["rodar", "nota", &t]), "diga a área");
    recusa(chamar(&p, &["cancelar", &t]), "nenhum plug-in rodando");
    assert_eq!(olhar(&t).unwrap().0.versoes().count(), 1);
}

#[test]
fn autorizar_e_so_para_esta_vez() {
    let p = Pasta::nova("p-autorizar");
    let t = boneco(&p);
    escrever(
        &p,
        "nuvem",
        "medida",
        NOTA,
        json!({"manda_para_fora": true, "custa_dinheiro": true}),
    );
    let rodar = |mais: &[&str]| {
        chamar(
            &p,
            &[&["rodar", "nuvem", &t, "--zona", TOPO][..], mais].concat(),
        )
    };
    recusa(rodar(&[]), "Só o dono da figura autoriza");
    recusa(rodar(&["--autorizar", "fora"]), "custa dinheiro");
    recusa(rodar(&["--autorizar", "tudo"]), "só existe fora e dinheiro");
    assert!(rodar(&["--autorizar", "fora,dinheiro"]).is_ok());
    recusa(rodar(&[]), "nuvem não rodou");
}

#[test]
fn cancelar_pela_linha_de_comando() {
    let p = Pasta::nova("p-cancelar");
    let t = boneco(&p);
    fs::create_dir_all(Path::new(&t).join("pedidos/001_x")).unwrap();
    fs::write(Path::new(&t).join("pedidos/001_x/rodando"), "-1").unwrap();
    assert_eq!(chamar(&p, &["cancelar", &t]).unwrap(), "mandei parar 1");
}

#[test]
fn converter_formato_por_plugin() {
    let p = Pasta::nova("p-arquivo");
    let script = r#"if grep -q '"ler"' pedido.json; then cp entrada.xyz a.ply; echo '{"arquivo": "a.ply"}' > resposta.json
        else cp cena.ply s.xyz; echo '{"arquivo": "s.xyz"}' > resposta.json; fi"#;
    escrever(
        &p,
        "xyz",
        "arquivo",
        script,
        json!({"le": ["xyz"], "grava": ["xyz"], "recebe": []}),
    );
    let (a, b, c) = (
        gravar(&p, "a.mixer", &bola(10.0)),
        p.em("b.xyz"),
        p.em("c.stl"),
    );
    diz(
        &chamar(&p, &["rodar", "xyz", &a, &b]).unwrap(),
        &["5120 triângulos gravados em "],
    );
    diz(
        &chamar(&p, &["rodar", "xyz", &b, &c]).unwrap(),
        &["5120 triângulos gravados em "],
    );
    assert!(Path::new(&c).exists());
    let t = boneco(&p);
    recusa(
        chamar(&p, &["rodar", "xyz", &t, "--zona", TOPO]),
        "uso: mixer plugin rodar NOME ENTRADA SAIDA",
    );
}

#[test]
fn o_exemplo_cria_versao_conferida() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../plugins");
    if !raiz.join("inflar").exists() {
        return; // Sem a pasta de plug-ins, o resto segue igual.
    }
    let p = Pasta::nova("p-inflar");
    let t = boneco(&p);
    let rodar = |mm: &str| {
        let parametros = format!(r#"{{"mm": {mm}}}"#);
        plugin_em(
            &[
                "rodar",
                "inflar",
                &t,
                "--zona",
                TOPO,
                "--parametros",
                &parametros,
                "--rotulo",
                "topete",
            ],
            &raiz,
            &p.0,
        )
    };
    let r = rodar("0.5").unwrap();
    curta(&r);
    diz(
        &r,
        &["inflar: ", "até 0.50 mm", "veredito: aceita", "v00 → v01"],
    );
    recusa(rodar("5"), "está fora do limite");
    let (t, _) = olhar(&t).unwrap();
    assert_eq!(t.versao("v01").unwrap().rotulo, "topete");
}

/// Etapas 7.10 a 7.13: o corpo da figura, a força por área com nome e o plug-in de tombar.
#[test]
fn corpo_da_figura_e_graus_ate_tombar() {
    let p = Pasta::nova("p-fisica");
    let t = boneco(&p);
    let saida = p.em("corpo");
    let r = insumos(&[&t, "--partes", "fisica", "--saida", &saida]).unwrap();
    diz(&r, &["2 arquivos em "]);
    let v: Value = serde_json::from_slice(&fs::read(p.em("corpo/fisica.json")).unwrap()).unwrap();
    assert!(v["figura"]["massa_g"].as_f64().unwrap() > 1.0);
    let regioes = r#"{"topo": {"tipo": "esfera", "centro": [0, 0, 20], "raio": 6}}"#;
    fs::write(p.em("boneco/regioes.json"), regioes).unwrap();
    let saida = p.em("corpo2");
    let com = |mais: &[&str]| {
        insumos(&[&[t.as_str(), "--partes", "fisica", "--saida", &saida], mais].concat())
    };
    recusa(com(&["--forca", "topo"]), "--forca: \"ÁREA=X,Y,Z\"");
    recusa(com(&["--forca", "topo=1,2"]), "em newtons");
    recusa(com(&["--forca", "topo=a,b,c"]), "em newtons");
    recusa(com(&["--queda", "topo=1,2"]), "--queda: ");
    let r = com(&[
        "--forca",
        "topo=0,0,-5; topo=1,0,0",
        "--fixa",
        "topo",
        "--queda",
        "topo=500",
    ]);
    diz(&r.unwrap(), &["3 arquivos em "]);
    recusa(
        insumos(&[&t, "--zona", TOPO, "--partes", "recorte", "--fixa", "topo"]),
        "vão com --partes fisica",
    );
    let saida = p.em("tudo");
    let r = insumos(&[
        &t,
        "--zona",
        TOPO,
        "--partes",
        "recorte,fisica",
        "--saida",
        &saida,
    ]);
    diz(&r.unwrap(), &["na borda", "arquivos em"]);

    // Um medidor que devolve o pior ponto e os valores.
    let n = super::bola(10.0).objetos[0].malha.posicoes.len();
    let valores = json!({&*super::bola(10.0).objetos[0].nome: vec![1.0; n]});
    p.com("v.json", valores.to_string());
    let nome = &super::bola(10.0).objetos[0].nome;
    let script = format!(
        r#"cp {} v.json; echo '{{"nota": 7, "unidade": "MPa", "valores": "v.json", "pior": {{"peca": "{nome}", "ponto": [1, 2, 3], "valor": 8}}}}' > resposta.json"#,
        p.em("v.json")
    );
    escrever(
        &p,
        "forte",
        "medida",
        &script,
        json!({"recebe": ["fisica"]}),
    );
    let r = chamar(&p, &["rodar", "forte", &t]).unwrap();
    diz(
        &r,
        &[
            "nota 7 MPa",
            "pior: 8 MPa em",
            "1.0,2.0,3.0",
            "mapa_frente.png",
        ],
    );
    escrever(&p, "area", "medida", NOTA, json!({}));
    recusa(chamar(&p, &["rodar", "area", &t]), "diga a área");
}

/// O exemplo que vai com o projeto: um bloco de 20 × 20 × 40 tomba a 26,6 graus.
#[test]
fn tombar_responde_em_graus() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../plugins");
    if !raiz.join("tombar").exists() {
        return;
    }
    let p = Pasta::nova("p-tombar");
    let bloco = motor::Cena::de("Figura", motor::formas::caixa(20.0, 20.0, 40.0));
    let t = super::boneco_de(&p, &bloco);
    let r = plugin_em(&["rodar", "tombar", &t], &raiz, &p.0).unwrap();
    diz(
        &r,
        &[
            "nota 26.6 graus",
            "antes de tombar",
            "pior: 26.6 graus em Figura",
        ],
    );
}

/// Passos 8.14 e 8.18: a operação de fora pelos mesmos comandos das do motor.
#[test]
fn operacao_de_fora_nos_comandos_de_sempre() {
    let p = Pasta::nova("p-plano");
    let t = boneco(&p);
    let mut alta = bola(10.0);
    for q in &mut alta.objetos[0].malha.posicoes {
        q[2] += if q[2] > 19.0 { 0.5 } else { 0.0 };
    }
    let ply = gravar(&p, "alta.ply", &alta);
    let script = format!(r#"cp {ply} a.ply; echo '{{"malha": "a.ply"}}' > resposta.json"#);
    // A pasta de plug-ins do próprio trabalho.
    let raiz = Pasta(p.0.join("boneco/mixer"));
    escrever(
        &raiz,
        "topo",
        "operacao",
        &script,
        json!({"custa_dinheiro": true}),
    );
    let op = r#"{"op": "topo.topo", "zona": "tudo"}"#;
    recusa(corrigir(&[&t, "--op", op]), "Só o dono da figura autoriza");
    recusa(
        corrigir(&[&t, "--op", op, "--autorizar", "tudo"]),
        "só existe fora e dinheiro",
    );
    let r = ensaiar(&[&t, op, "--autorizar", "dinheiro"]).unwrap();
    curta(&r);
    diz(&r, &["A : aceita: ", "até 0.50 mm"]);
    let guardado = fs::read_to_string(p.em("boneco/ensaios/001/A.json")).unwrap();
    diz(&guardado, &["\"usa\"", "\"topo\": \"1.2\""]);
    let r = corrigir(&[&t, "--op", op, "--autorizar", "dinheiro"]).unwrap();
    diz(&r, &["topo.topo: ", "veredito: aceita", "v00 → v01"]);
    let mut saida = Vec::new();
    // Recusada não deixa passo: o desfazer volta uma versão, e o refazer a traz de novo.
    let linhas = format!("corrigir {op}\ndesfazer\nrefazer\nsair\n");
    sessao(
        &[&t, "--autorizar", "dinheiro"],
        linhas.as_bytes(),
        &mut saida,
    )
    .unwrap();
    diz(
        &String::from_utf8(saida).unwrap(),
        &["v01", "não mudou nada"],
    );
    diz(&desfazer(&[&t]).unwrap(), &["voltou para a v00"]);
}

/// O que há na pasta de quem configurou aparece no manual, na busca e no mapa.
#[test]
fn a_de_fora_aparece_no_manual() {
    let p = Pasta::nova("p-manual");
    escrever(
        &p,
        "chapeu",
        "operacao",
        "",
        json!({"descricao": "põe chapéu", "serve_para": ["cartola"]}),
    );
    p.com("plugins/ruim/plugin.json", "{");
    let pasta = p.0.to_str().unwrap();
    crate::config::separar(&["--config", pasta]).unwrap();
    diz(
        &referencia(&["chapeu.chapeu"]).unwrap(),
        &["chapeu.chapeu: põe chapéu", "altera: forma"],
    );
    diz(
        &decidir(&["quero uma cartola"]).unwrap(),
        &["chapeu.chapeu: põe chapéu · nunca usada aqui"],
    );
    let r = mapa(&[]).unwrap();
    curta(&r);
    diz(&r, &["chapeu.chapeu", "plug-ins: chapeu, ruim"]);
    diz(&mapa(&["chapéu"]).unwrap(), &["operação chapeu.chapeu"]);
    crate::config::separar(&[]).unwrap();
    recusa(referencia(&["chapeu.chapeu"]), "não há o plug-in chapeu");
}
