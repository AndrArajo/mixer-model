//! Passos 7.26, 7.27 e 7.33: a configuração de fora, em camadas, e o número do formato.

use crate::comum::{Pasta, consta, recusou};
use motor::camadas::Config;
use serde_json::{Value, json};
use std::path::PathBuf;

fn pasta(p: &Pasta, nome: &str, arquivos: &[(&str, Value)]) -> PathBuf {
    for (a, v) in arquivos {
        p.com(&format!("{nome}/{a}.json"), v.to_string());
    }
    p.0.join(nome)
}

fn origem(c: &Config, campo: &str) -> (Value, String) {
    let l = c.linhas();
    let x = l.into_iter().find(|x| x.0 == campo);
    let x = x.unwrap_or_else(|| panic!("falta {campo}"));
    (x.1, x.2)
}

#[test]
fn a_de_fabrica_abre_inteira() {
    let c = Config::padrao();
    assert_eq!(c.perfil_padrao(), "fdm");
    assert_eq!(c.perfis(), ["fdm", "fdm_bico02_petg", "fdm_bico04_petg"]);
    for n in c.perfis() {
        assert!(c.perfil(&n).unwrap().parede_min_mm > 0.0);
    }
    assert_eq!(c.encaixes().unwrap().tipo("pino").unwrap().folga_mm, 0.3);
    assert!(c.regras().unwrap().len() >= 18);
    recusou(
        c.perfil("resina9"),
        "não conheço o perfil resina9. Existem: fdm",
    );
    recusou(
        c.encaixes().unwrap().tipo("cola").map(|_| ()),
        "não conheço o encaixe cola",
    );
}

#[test]
fn quatro_camadas_e_a_mais_forte_vale() {
    let p = Pasta::nova("cam-quatro");
    let com = |mm: f64| json!({"formato": 1, "perfis": {"fdm": {"parede_min_mm": mm}}});
    let c = Config::padrao();
    let campo = "perfis.fdm.parede_min_mm";
    assert_eq!(origem(&c, campo), (json!(1.2), "motor".into()));
    let c = c
        .com_pasta("projeto", &pasta(&p, "a", &[("perfis", com(1.3))]))
        .unwrap();
    assert_eq!(origem(&c, campo), (json!(1.3), "projeto".into()));
    let pedido = json!({"perfis": {"fdm": {"parede_min_mm": 1.5}}});
    let c = c.com("pedido", &pedido).unwrap();
    // O trabalho entra depois, e o pedido continua por cima.
    let c = c
        .com_pasta("trabalho", &pasta(&p, "b", &[("perfis", com(1.4))]))
        .unwrap();
    assert_eq!(c.perfil("fdm").unwrap().parede_min_mm, 1.5);
    assert_eq!(origem(&c, campo).1, "pedido");
    // O que ninguém mudou segue de fábrica, e quem herda leva a mudança.
    assert_eq!(c.perfil("fdm").unwrap().parede_recomendada_mm, 1.6);
    let (v, de) = origem(&c, "perfis.fdm_bico04_petg.bico_mm");
    assert_eq!((v, de.as_str()), (json!(0.4), "motor, perfil fdm"));
    // Pasta que não existe não muda nada.
    let igual = Config::padrao()
        .com_pasta("projeto", &p.0.join("nada"))
        .unwrap();
    assert_eq!(igual, Config::padrao());
}

#[test]
fn impressora_e_material_juntam_dois_perfis() {
    let v = json!({"padrao": "minha", "perfis": {
        "impressora": {"bico_mm": 0.6, "camada_mm": 0.3, "linha_mm": 0.65},
        "tpu": {"densidade_g_cm3": 1.21, "material": {"nome": "TPU"}},
        "minha": {"herda": ["fdm", "impressora", "tpu"], "descricao": "minha impressora",
                  "extra": {"cama": [220, 220]}},
    }});
    let c = Config::padrao().com("projeto", &v).unwrap();
    let p = c.perfil(&c.perfil_padrao()).unwrap();
    assert_eq!((p.bico_mm, p.densidade_g_cm3), (0.6, 1.21));
    assert_eq!((p.material.nome.as_str(), p.parede_min_mm), ("TPU", 1.2));
    assert_eq!(p.extra["cama"], json!([220, 220]));
    let (_, de) = origem(&c, "perfis.minha.camada_mm");
    assert_eq!(de, "projeto, perfil impressora");
    // Um pedaço sozinho não serve, e diz por quê.
    recusou(c.perfil("tpu"), "Para partir de um pronto");
}

#[test]
fn erro_diz_o_caminho_e_sugere() {
    let c = Config::padrao();
    let ruim = |v: Value, diz: &str| recusou(c.com("projeto", &v), diz);
    let fdm = |v: Value| json!({"perfis": {"fdm": v}});
    ruim(
        fdm(json!({"parede_mim_mm": 1})),
        "perfis.fdm.parede_mim_mm: não conheço este campo. Quis dizer parede_min_mm?",
    );
    ruim(fdm(json!({"cor_da_mesa": 1})), "vai em extra");
    ruim(fdm(json!({"infill": 7})), "infill");
    ruim(
        fdm(json!({"brim": {"lugar": "em cima"}})),
        "perfis.fdm.brim.lugar",
    );
    ruim(fdm(json!(3)), "perfis.fdm precisa ser um grupo");
    ruim(json!({"perfis": 1}), "perfis precisa ser um grupo");
    ruim(json!({"perfis": {"a.b": {}}}), "não serve de nome");
    ruim(json!([1]), "precisa ser um grupo de campos");
    ruim(json!({"perfil": {}}), "Quis dizer perfis?");
    ruim(json!({"padrao": 3}), "precisa ser o nome de um perfil");
    ruim(json!({"padrao": "nada"}), "não conheço o perfil nada");
    ruim(
        json!({"perfis": {"x": {"herda": "nada"}}}),
        "não conheço o perfil nada",
    );
    ruim(
        json!({"perfis": {"x": {"herda": "y"}, "y": {"herda": "x"}}}),
        "herda dele mesmo",
    );
    let enc = |v: Value| json!({"encaixes": v});
    ruim(enc(json!({"padrao": "cola"})), "não conheço o encaixe cola");
    ruim(
        enc(json!({"tipos": {"pino": {"folga_mm": 0.9}}})),
        "fora do que ele mesmo aceita",
    );
    ruim(enc(json!({"cupom": {"folgas_mm": []}})), "de 1 a 9");
    ruim(enc(json!({"tipos": {"novo": {}}})), "encaixes");
    let regra = |v: Value| json!({"regras": v});
    ruim(
        regra(json!({"furos": {"forca": "avisa"}})),
        "protege a malha",
    );
    // Valer só para uma peça que não existe seria o mesmo que desligar.
    ruim(
        regra(json!({"furos": {"pecas": ["nada"]}})),
        "protege a malha",
    );
    ruim(regra(json!({"furos": {"medida": "tomba"}})), "não muda");
    ruim(
        regra(json!({"faces_que_se_cruzam": {"forca": "desligada"}})),
        "protege a malha",
    );
    ruim(
        regra(json!({"x": {"medida": "beleza", "forca": "avisa", "limite": 1}})),
        "não conheço a medida beleza",
    );
    ruim(
        regra(json!({"x": {"medida": "tomba", "forca": "avisa", "limite": 1, "area": "capa"}})),
        "não se mede numa área",
    );
    ruim(regra(json!({"x": {"medida": "tomba"}})), "regras.x");
    ruim(regra(json!({"x": 1})), "regras.x precisa ser um grupo");
}

#[test]
fn arquivos_velhos_abrem_e_novos_demais_nao() {
    let p = Pasta::nova("cam-formato");
    let c = Config::padrao();
    let abre = |nome: &str, arquivo: &str, v: Value| {
        c.com_pasta("projeto", &pasta(&p, nome, &[(arquivo, v)]))
    };
    // Antes do número: um perfil ao lado do outro.
    let velha = json!({"resina": {"parede_min_mm": 0.5, "descricao": "resina"}, "_nota": "minha"});
    let v = abre("velha", "perfis", velha)
        .unwrap()
        .perfil("resina")
        .unwrap();
    assert_eq!((v.parede_min_mm, v.bico_mm), (0.5, 0.4));
    recusou(
        abre("nova", "perfis", json!({"formato": 9, "perfis": {}})),
        "é do formato 9",
    );
    recusou(
        abre("texto", "regras", json!({"formato": "um", "regras": {}})),
        "número inteiro",
    );
    recusou(abre("lista", "regras", json!([])), "precisa ser um grupo");
    recusou(
        abre("falta", "regras", json!({"formato": 1})),
        "falta regras",
    );
    recusou(
        abre("sobra", "regras", json!({"formato": 1, "regra": {}})),
        "não conheço regra",
    );
    p.com("quebrada/encaixes.json", "{");
    recusou(c.com_pasta("projeto", &p.0.join("quebrada")), "JSON errado");
    std::fs::create_dir_all(p.0.join("pasta/regras.json")).unwrap();
    recusou(c.com_pasta("projeto", &p.0.join("pasta")), "regras.json");
}

#[test]
fn conferir_junta_todos_os_erros_e_nota_o_incompleto() {
    let p = Pasta::nova("cam-conferir");
    let c = Config::padrao();
    let ruim = json!({"formato": 1, "perfis": {"fdm": {"bico": 1, "camada": 2}}});
    let (erros, _) = c.conferir_pasta("projeto", &pasta(&p, "a", &[("perfis", ruim)]));
    assert_eq!(erros.len(), 2, "{erros:?}");
    let so_parte = json!({"formato": 1, "perfis": {"tpu": {"densidade_g_cm3": 1.2}}});
    let (erros, notas) = c.conferir_pasta("projeto", &pasta(&p, "b", &[("perfis", so_parte)]));
    assert!(erros.is_empty());
    consta(&notas, "outro pode herdar dele");
    consta(
        &c.conferir_pasta("projeto", &p.0.join("nada")).0,
        "não existe",
    );
}

#[test]
fn o_fatiador_vai_inteiro_e_a_pasta_de_plugins_entra() {
    let p = Pasta::nova("cam-fatiador");
    let v = json!({"formato": 1, "perfis": {"fdm": {"fatiador": {
        "Metadata/Slic3r_PE.config": {"arquivo": "prusa.ini"}, "Metadata/a.json": {"x": 1, "y": 2},
    }}}});
    let a = pasta(&p, "a", &[("perfis", v)]);
    recusou(Config::padrao().com_pasta("projeto", &a), "prusa.ini");
    p.com("a/prusa.ini", "; brim_width = 0\n");
    std::fs::create_dir_all(a.join("plugins")).unwrap();
    let c = Config::padrao().com_pasta("projeto", &a).unwrap();
    let f = c.perfil("fdm").unwrap().fatiador;
    assert_eq!(f["Metadata/Slic3r_PE.config"], "; brim_width = 0\n");
    assert_eq!(f["Metadata/a.json"], json!({"x": 1, "y": 2}));
    assert_eq!(c.plugins().collect::<Vec<_>>(), [a.join("plugins")]);
}

#[test]
fn a_guardada_volta_com_os_mesmos_numeros() {
    let v = json!({"perfis": {"fdm": {"parede_min_mm": 0.9}},
        "regras": {"nova": {"medida": "massa_g", "forca": "impede", "limite": 10}}});
    let c = Config::padrao().com("projeto", &v).unwrap();
    let g = c.guardada("fdm").unwrap();
    let hoje = Config::padrao();
    let volta = hoje.de_guardada(&g).unwrap();
    assert_eq!(volta.perfil("fdm").unwrap(), c.perfil("fdm").unwrap());
    assert_eq!(volta.regras().unwrap(), c.regras().unwrap());
    assert_eq!(volta.digital("fdm").unwrap(), c.digital("fdm").unwrap());
    assert_ne!(hoje.digital("fdm").unwrap(), c.digital("fdm").unwrap());
    // De um motor que ainda não tinha um campo: ele vem de fábrica.
    let mut velha = g.clone();
    let p = velha["perfis"]["fdm"].as_object_mut().unwrap();
    p.remove("entre_pecas_mm");
    let p = hoje.de_guardada(&velha).unwrap().perfil("fdm").unwrap();
    assert_eq!((p.parede_min_mm, p.entre_pecas_mm), (0.9, 5.0));
    // E o mesmo com um perfil de nome próprio, que o motor não tem.
    let minha = json!({"perfis": {"minha": {"herda": "fdm", "parede_min_mm": 0.7}}});
    let c = Config::padrao().com("projeto", &minha).unwrap();
    let mut velha = c.guardada("minha").unwrap();
    let p = velha["perfis"]["minha"].as_object_mut().unwrap();
    p.remove("entre_pecas_mm");
    let p = hoje.de_guardada(&velha).unwrap().perfil("minha").unwrap();
    assert_eq!((p.parede_min_mm, p.entre_pecas_mm), (0.7, 5.0));
    recusou(hoje.de_guardada(&Value::Null), "vazia");
    recusou(hoje.de_guardada(&json!({"formato": 99})), "motor mais novo");
}

#[test]
fn a_folga_do_cupom_vale_no_lugar_da_do_tipo() {
    let v = json!({"perfis": {"fdm": {"folgas": {"pino": 0.5}}}});
    let c = Config::padrao().com("projeto", &v).unwrap();
    let (e, p) = (c.encaixes().unwrap(), c.perfil("fdm").unwrap());
    assert_eq!(e.folga("pino", &p).unwrap(), 0.5);
    assert_eq!(e.folga("livre", &p).unwrap(), 0.4);
    let [a, b] = e.aceita("pino", &p).unwrap();
    assert!((a - 0.35).abs() < 1e-9 && (b - 0.65).abs() < 1e-9);
}
