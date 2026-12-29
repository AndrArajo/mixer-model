//! Etapas 7.10 a 7.13: o pacote `fisica`, a área fixa, a força e a queda por nome, e a
//! resposta com um valor por vértice.

use crate::{
    comum::{Pasta, recusou},
    plugin::{chamar, plugin, sessao},
    versoes::bola,
};
use motor::{
    Cena,
    camadas::Config,
    contrato::Uso,
    esforco::{Cargas, Forca, Pior, Queda, empacotar_fisica, pintar_valores},
    formas,
    guia::Guia,
    mapas::cores_de_valores,
    plugin::Plugin,
    regiao::{Forma, Regiao, Regioes},
};
use serde_json::{Value, json};
use std::{fs, path::Path};

fn guia() -> Guia {
    let esfera = |z: f64| {
        Regiao::nova(Forma::Esfera {
            centro: [0.0, 0.0, z],
            raio: 6.0,
        })
    };
    let regioes: Regioes = [
        ("pes".to_owned(), esfera(0.0)),
        ("topo".to_owned(), esfera(20.0)),
    ]
    .into_iter()
    .collect();
    Guia {
        regioes,
        ..Guia::default()
    }
}

fn cargas() -> Cargas {
    Cargas {
        fixas: vec!["pes".into()],
        forcas: vec![Forca {
            area: "topo".into(),
            newtons: [0.0, 0.0, -5.0],
        }],
        queda: Some(Queda {
            area: "topo".into(),
            altura_mm: 800.0,
        }),
    }
}

fn ler(a: &Path) -> Value {
    serde_json::from_slice(&fs::read(a).unwrap()).unwrap()
}

#[test]
fn pacote_traz_unidade_fonte_e_uma_malha_por_peca() {
    let p = Pasta::nova("esforco-pacote");
    let v = json!({"perfis": {"fdm": {"material": {"fontes": {"resistencia_mpa": "ficha do fabricante"}}}}});
    let c = Config::padrao().com("projeto", &v).unwrap();
    let u = Uso::novo(&c, "fdm").unwrap();
    let g = guia();
    let l = empacotar_fisica(
        &bola(),
        &u.perfil,
        &u.encaixes.conferir,
        Some((&cargas(), &g)),
        &p.0,
    );
    assert_eq!(l.unwrap(), ["fisica_00.ply", "fisica.json", "cargas.json"]);
    let f = ler(&p.0.join("fisica.json"));
    assert_eq!(
        (&f["unidades"]["forca"], &f["unidades"]["massa"]),
        (&json!("N"), &json!("g"))
    );
    assert_eq!(f["pecas"][0]["arquivo"], "fisica_00.ply");
    assert_eq!(
        f["material"]["resistencia_mpa"]["fonte"],
        "ficha do fabricante"
    );
    assert_eq!(f["material"]["resistencia_mpa"]["estimado"], false);
    assert_eq!(f["material"]["rigidez_mpa"]["fonte"], "estimado");
    // As áreas viram vértices do PLY.
    let m = motor::arquivos::ler(&p.0.join("fisica_00.ply"), None)
        .unwrap()
        .cena;
    let k = ler(&p.0.join("cargas.json"));
    let nome = &bola().objetos[0].nome;
    let z = |v: &Value| m.objetos[0].malha.posicoes[v.as_u64().unwrap() as usize][2];
    let topo = k["forcas"][0]["vertices"][nome].as_array().unwrap();
    assert!(topo.len() > 5 && topo.iter().all(|v| z(v) > 13.9));
    assert!(
        k["fixas"][0]["vertices"][nome]
            .as_array()
            .unwrap()
            .iter()
            .all(|v| z(v) < 6.1)
    );
    assert_eq!(
        (&k["forcas"][0]["newtons"][2], &k["queda"]["altura_mm"]),
        (&json!(-5.0), &json!(800.0))
    );
    // Sem carga nenhuma, o arquivo dela nem existe.
    let q = Pasta::nova("esforco-sem");
    let l = empacotar_fisica(&bola(), &u.perfil, &u.encaixes.conferir, None, &q.0).unwrap();
    assert_eq!(l.len(), 2);
}

#[test]
fn carga_sem_nome_ou_sem_sentido_e_recusada() {
    let p = Pasta::nova("esforco-ruim");
    let (u, g) = (Uso::padrao().unwrap(), guia());
    let pede = |muda: &dyn Fn(&mut Cargas)| {
        let mut c = cargas();
        muda(&mut c);
        empacotar_fisica(
            &bola(),
            &u.perfil,
            &u.encaixes.conferir,
            Some((&c, &g)),
            &p.0,
        )
    };
    recusou(
        pede(&|c| c.fixas = vec![r#"{"centro": [0,0,0], "raio": 3}"#.into()]),
        "vai pelo nome",
    );
    recusou(pede(&|c| c.fixas = vec!["asa".into()]), "asa");
    recusou(
        pede(&|c| c.queda.as_mut().unwrap().altura_mm = 0.0),
        "maior que zero",
    );
    recusou(
        pede(&|c| c.forcas[0].newtons[0] = f64::NAN),
        "precisam ser números",
    );
}

#[test]
fn valores_viram_mapa_de_cor() {
    let p = Pasta::nova("esforco-valores");
    let c = Cena::de("a", formas::cubo(10.0));
    let grava = |v: Value| {
        let a = p.0.join("v.json");
        fs::write(&a, v.to_string()).unwrap();
        pintar_valores(&c, &a, "MPa", &p.0)
    };
    let feito = grava(json!({"a": [0, 1, 2, 3, 4, 5, 6, null]})).unwrap();
    assert_eq!(feito, ["mapa_frente.png", "mapa_costas.png"]);
    let i = image::open(p.0.join("mapa_frente.png")).unwrap().to_rgb8();
    let azul = i
        .pixels()
        .filter(|p| p[2] > p[0].saturating_add(40))
        .count();
    let quente = i
        .pixels()
        .filter(|p| p[0] > p[2].saturating_add(60))
        .count();
    assert!(azul > 500 && quente > 500, "{azul} e {quente}");
    recusou(
        grava(json!({"a": [1, 2]})),
        "a tem 8 vértices, e vieram 2 valores",
    );
    recusou(grava(json!({"b": [1]})), "não há a peça b");
    recusou(
        grava(json!({"a": [null, null, null, null, null, null, null, null]})),
        "nenhum número",
    );
    recusou(grava(json!([1])), "valores: ");
    let l = cores_de_valores(&[0.0, 1.0, f32::NAN], 0.0, 1.0);
    assert_eq!(l, [[44, 100, 214], [205, 24, 40], [200, 30, 200]]);
}

/// Um plug-in de medida que só pede o corpo da figura.
fn medidor(p: &Pasta, script: &str) -> Plugin {
    plugin(p, "medida", script, json!({"recebe": ["fisica"]}))
}

#[test]
fn plugin_devolve_nota_mapa_e_o_pior_ponto() {
    let p = Pasta::nova("esforco-plugin");
    let nome = bola().objetos[0].nome.clone();
    let n = bola().objetos[0].malha.posicoes.len();
    let valores: Vec<usize> = (0..n).collect();
    p.com("x.json", json!({&*nome: valores}).to_string());
    let resposta = json!({"nota": 2.5, "unidade": "MPa", "texto": "ok", "valores": "v.json",
        "pior": {"peca": nome, "ponto": [0, 0, 20], "valor": 9}});
    let script = format!(
        "[ -f fisica.json ] && [ ! -f recorte.ply ] && cp {} v.json && echo '{resposta}' > resposta.json",
        p.em("x.json")
    );
    let x = medidor(&p, &script);
    let mut s = sessao(&p);
    let nota = chamar(&x).medir(&mut s).unwrap();
    let pior = Pior {
        peca: nome.clone(),
        ponto: [0.0, 0.0, 20.0],
        valor: 9.0,
    };
    assert_eq!((nota.valor, nota.pior.as_ref()), (2.5, Some(&pior)));
    assert_eq!(nota.mapas.len(), 2);
    assert!(
        nota.mapas
            .iter()
            .all(|m| s.trabalho.pasta.join(m).is_file())
    );
    // A nota inteira fica no histórico.
    let fim = json!(s.trabalho.historico.last().unwrap());
    assert_eq!(fim["nota"]["pior"]["valor"], 9.0, "{fim}");
    assert_eq!(fim["nota"]["mapas"].as_array().unwrap().len(), 2);
    let ruim = resposta.to_string().replace(&nome, "Outra");
    let x = medidor(&p, &format!("echo '{ruim}' > resposta.json"));
    recusou(chamar(&x).medir(&mut s), "pior: ");
}

#[test]
fn forca_so_vai_para_quem_recebe_o_corpo() {
    let p = Pasta::nova("esforco-carga");
    let script = "grep -q '\"newtons\"' cargas.json && echo '{\"nota\": 1}' > resposta.json";
    let mut s = sessao(&p);
    let regioes = json!({"topo": {"tipo": "esfera", "centro": [0, 0, 20], "raio": 6},
        "pes": {"tipo": "esfera", "centro": [0, 0, 0], "raio": 6}});
    fs::write(s.trabalho.pasta.join("regioes.json"), regioes.to_string()).unwrap();
    let x = medidor(&p, script);
    let mut c = chamar(&x);
    c.cargas = cargas();
    assert_eq!(c.medir(&mut s).unwrap().valor, 1.0);
    let y = plugin(&p, "medida", script, json!({}));
    let mut c = chamar(&y);
    c.cargas = cargas();
    recusou(c.medir(&mut s), "não recebe área fixa, força nem queda");
}
