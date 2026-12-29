//! Etapas 7.9, 7.20, 7.31 e 7.33 pela linha de comando: exportar com o escritor de quem usa,
//! com os cuidados ao lado e com os números de quando a versão foi feita.

use crate::{
    config::separar,
    entrega::exportar,
    testes::{boneco, comum::Pasta, crescer, diz, recusa},
};
use serde_json::json;
use std::fs;

/// Um plug-in que grava `.meu` na pasta de configuração de quem usa.
fn escritor(p: &Pasta, tipo: &str) {
    let grava = if tipo == "arquivo" {
        json!(["meu"])
    } else {
        json!([])
    };
    let f = json!({
        "nome": "meu_fatiador", "versao": "1", "licenca": "MIT", "descricao": "teste",
        "tipo": tipo, "comando": ["sh", "rodar.sh"], "recebe": [], "devolve": [],
        "usa_gpu": false, "custa_dinheiro": false, "manda_para_fora": false,
        "tempo_limite_s": 20, "parametros": {"type": "object"}, "exemplo": {}, "grava": grava,
    });
    p.com("cfg/plugins/meu_fatiador/plugin.json", f.to_string());
    p.com(
        "cfg/plugins/meu_fatiador/rodar.sh",
        "cd \"$1\"\ncp pedido.json feito.meu\necho '{\"arquivo\": \"feito.meu\"}' > resposta.json\n",
    );
    p.com(
        "cfg/perfis.json",
        r#"{"formato": 1, "perfis": {"fdm": {"extra": {"bandeja": "azul"}}}}"#,
    );
}

fn com(p: &Pasta) {
    separar(&["exportar", "--config", &p.em("cfg")]).unwrap();
}

#[test]
fn exportador_de_quem_usa_recebe_o_perfil_com_o_extra() {
    let p = Pasta::nova("ent-meu");
    escritor(&p, "arquivo");
    com(&p);
    let t = boneco(&p);
    let forcar = ["--forcar", "bola no teste"];
    let r = exportar(&[&[t.as_str(), "--formatos", "meu,stl"][..], &forcar].concat()).unwrap();
    diz(&r, &["v00 exportada", ".meu", ".stl"]);
    let feito = fs::read_dir(p.em("boneco/saida")).unwrap();
    let feito = feito.map(|f| f.unwrap().path());
    let feito = feito
        .into_iter()
        .find(|f| f.extension().is_some_and(|e| e == "meu"));
    let texto = fs::read_to_string(feito.unwrap()).unwrap();
    diz(&texto, &["\"bandeja\"", "azul", "\"acao\"", "gravar"]);
    recusa(
        exportar(&[&t, "--formatos", "xyz"]),
        "não gravo xyz, e nenhum plug-in",
    );
    recusa(
        exportar(&[&t, "--com", "nenhum"]),
        "não há o plug-in nenhum",
    );
}

#[test]
fn plugin_que_nao_grava_e_recusado() {
    let p = Pasta::nova("ent-nota");
    escritor(&p, "medida");
    com(&p);
    let t = boneco(&p);
    recusa(
        exportar(&[&t, "--com", "meu_fatiador"]),
        "meu_fatiador não grava arquivo",
    );
}

#[test]
fn o_3mf_leva_os_cuidados_ao_lado() {
    let p = Pasta::nova("ent-cuidados");
    separar(&["exportar"]).unwrap();
    let t = boneco(&p);
    let r = exportar(&[&t, "--formatos", "3mf,stl,obj,ply,glb", "--forcar", "teste"]).unwrap();
    diz(&r, &["exportada e conferida", "e mais 2"]);
    let l = fs::read_dir(p.em("boneco/saida")).unwrap();
    let mut l = l.map(|f| f.unwrap().path());
    let txt = l
        .find(|f| f.to_string_lossy().ends_with("_cuidados.txt"))
        .unwrap();
    diz(
        &fs::read_to_string(txt).unwrap(),
        &["Bico 0,4", "Compensação de contorno"],
    );
}

#[test]
fn versao_antiga_sai_com_os_numeros_dela() {
    let p = Pasta::nova("ent-antiga");
    p.com(
        "cfg/perfis.json",
        r#"{"formato": 1, "perfis": {"fdm": {"camada_mm": 0.12}}}"#,
    );
    com(&p);
    let t = boneco(&p);
    crescer(&t, 1.2);
    p.com(
        "cfg/perfis.json",
        r#"{"formato": 1, "perfis": {"fdm": {"camada_mm": 0.2}}}"#,
    );
    let pede = |mais: &[&str]| {
        let _ = fs::remove_dir_all(p.em("boneco/saida"));
        let r = exportar(
            &[
                &[t.as_str(), "--formatos", "3mf", "--forcar", "teste"],
                mais,
            ]
            .concat(),
        );
        let l = fs::read_dir(p.em("boneco/saida")).unwrap();
        let mut l = l.map(|f| f.unwrap().path());
        let txt = l.find(|f| f.to_string_lossy().ends_with(".txt")).unwrap();
        (r.unwrap(), fs::read_to_string(txt).unwrap())
    };
    let (r, cuidados) = pede(&[]);
    diz(&r, &["usei os números de quando ela foi feita"]);
    diz(&cuidados, &["camada 0,12"]);
    let (r, cuidados) = pede(&["--config-atual"]);
    assert!(!r.contains("usei os números"));
    diz(&cuidados, &["camada 0,2"]);
}

#[test]
fn cada_peca_no_seu_arquivo() {
    let p = Pasta::nova("ent-separadas");
    separar(&["exportar"]).unwrap();
    let t = crate::testes::boneco_de(&p, &crate::testes::tres_pecas());
    let r = exportar(&[&t, "--forcar", "teste"]).unwrap();
    assert!(!r.contains(", "), "um arquivo só: {r}");
    let r = exportar(&[&t, "--forcar", "teste", "--separadas"]).unwrap();
    let l: Vec<&str> = r.lines().next().unwrap().split(", ").collect();
    // A terceira é uma guia escondida: não vai para a impressora.
    assert_eq!(l.len(), 2, "{r}");
    assert!(!r.contains("guia"), "{r}");
    for a in l {
        let a = a.rsplit(": ").next().unwrap();
        let m = motor::arquivos::ler(a.as_ref(), None).unwrap().cena;
        assert!(m.objetos[0].malha.medir().minimo[2].abs() < 1e-5, "{a}");
    }
}
