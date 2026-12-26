//! Leitura das versões e dos casos que o conversor grava.

use crate::comum::{Pasta, gravar_versao};
use motor::{
    Cena, Imagem, Material, Objeto, arquivos,
    caso::{abrir_versao, ler_caso},
    formas::{cubo, esfera},
};
use serde_json::{Value, json};
use std::{fs, path::Path};

fn cena() -> Cena {
    let mut corpo = cubo(20.0);
    corpo.uv = vec![[[0.0, 0.25], [1.0, 0.0], [0.5, 1.0]]; 12];
    corpo.material = (0..12).map(|t| t % 2).collect();
    let mut c = Cena::de("Figura.corpo", corpo);
    let mut braco = Objeto::novo("Figura.braco", esfera([0.0; 3], 5.0, 2));
    braco.posicao = [30.0, -2.5, 8.0];
    braco.rotacao = [0.5, 0.5, 0.5, 0.5];
    braco.escala = [2.0, 1.0, 0.5];
    braco.visivel = false;
    braco.malha.material = vec![1; braco.malha.triangulos.len()];
    c.objetos.push(braco);
    c.imagens = vec![Imagem {
        nome: "pele".into(),
        dados: b"bytes da imagem".to_vec(),
    }];
    c.materiais = vec![
        Material {
            cor: [0.5, 0.25, 1.0, 1.0],
            ..Material::novo("roupa")
        },
        Material {
            imagem: Some(0),
            ..Material::novo("pele")
        },
    ];
    c
}

/// Muda o `versao.json` já gravado.
fn mudar(pasta: &Path, f: impl FnOnce(&mut Value)) {
    let a = pasta.join("versao.json");
    let mut v = serde_json::from_slice(&fs::read(&a).unwrap()).unwrap();
    f(&mut v);
    fs::write(a, v.to_string()).unwrap();
}

#[test]
fn versao_do_conversor_abre_igual() {
    let (p, c) = (Pasta::nova("versao"), cena());
    let v = gravar_versao(&p.0, "a_v01", &c);
    assert_eq!(abrir_versao(&v).unwrap(), c);
    // A pasta também vale onde vale um arquivo.
    let l = arquivos::ler(&v, None).unwrap();
    assert_eq!((l.cena, l.avisos.len()), (c, 0));
}

#[test]
fn material_vazio_e_imagem_que_falta() {
    let p = Pasta::nova("versao-material");
    let v = gravar_versao(&p.0, "a_v01", &cena());
    mudar(&v, |v| {
        // Espaço vazio na lista de materiais da peça, e cor fora de 0 a 1.
        v["objetos"][0]["materiais"][0] =
            json!({"nome": null, "cor": [2.0, -1.0, 0.5, 1.0], "imagem_cor": null});
        v["objetos"][1]["materiais"] = json!([]);
        v["imagens"] = json!([{"nome": "pele", "falta": "sumiu.png"}]);
    });
    let c = abrir_versao(&v).unwrap();
    assert!(c.imagens.is_empty());
    assert_eq!(c.materiais[0].nome, "sem material");
    assert_eq!(c.materiais[0].cor, [1.0, 0.0, 0.5, 1.0]);
    assert_eq!(c.materiais[1].imagem, None, "a imagem não existe mais");
    assert!(c.objetos[1].malha.material.is_empty());
}

#[test]
fn versao_que_nao_bate_e_recusada() {
    let p = Pasta::nova("versao-ruim");
    type Troca = fn(&mut Value);
    let casos: [(&str, Troca); 7] = [
        ("converta de novo", |v| v["formato"] = json!(1)),
        ("tamanho errado", |v| v["objetos"][0]["vertices"] = json!(7)),
        ("caixa diferente", |v| {
            v["objetos"][0]["conferencia"]["maximo"][2] = json!(20.5)
        }),
        ("volume diferente", |v| {
            v["objetos"][0]["conferencia"]["volume"] = json!(8001.0)
        }),
        ("material que não existe", |v| {
            v["objetos"][0]["materiais"].as_array_mut().unwrap().pop();
        }),
        ("matriz torta", |v| {
            v["objetos"][1]["matriz"][0][1] = json!(0.7)
        }),
        ("versao.json", |v| *v = json!({"formato": 2})),
    ];
    for (i, (esperado, troca)) in casos.into_iter().enumerate() {
        let v = gravar_versao(&p.0, &format!("a_v{i}"), &cena());
        mudar(&v, troca);
        let e = abrir_versao(&v).unwrap_err();
        assert!(e.contains(esperado), "{esperado}: {e}");
    }
    let v = gravar_versao(&p.0, "a_v99", &cena());
    fs::remove_file(v.join("1.bin")).unwrap();
    assert!(abrir_versao(&v).unwrap_err().contains("1.bin"));
    assert!(abrir_versao(&p.0.join("nada")).is_err());
}

#[test]
fn caso_precisa_do_plano() {
    let p = Pasta::nova("caso");
    p.com(
        "c/caso.json",
        r#"{"antes": "a_v01", "depois": "a_v02", "motivo": "teste", "operacoes": ["engrossar"]}"#,
    );
    assert!(ler_caso(&p.0.join("c")).unwrap_err().contains("plano.json"));
    p.com("c/plano.json", "{torto");
    assert!(ler_caso(&p.0.join("c")).is_err());
    p.com("c/plano.json", "{}");
    let c = ler_caso(&p.0.join("c")).unwrap();
    assert_eq!((c.antes.as_str(), c.depois.as_str()), ("a_v01", "a_v02"));
    assert_eq!(
        (c.motivo.as_str(), c.operacoes),
        ("teste", vec!["engrossar".to_owned()])
    );
}
