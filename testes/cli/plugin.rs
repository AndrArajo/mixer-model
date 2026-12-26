//! `insumos` e `plugin` pela linha de comando (passos 3.12 e 3.20).

use super::{bola, boneco, comum::Pasta, curta, diz, gravar, recusa};
use crate::{
    plugin::{insumos, plugin, plugin_em},
    trabalho::olhar,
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
    plugin_em(args, &p.0.join("plugins"), &p.0)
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
        "recorte, textura, vistas e mapas",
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
