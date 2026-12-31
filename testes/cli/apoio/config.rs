//! Etapas 7.26 a 7.33 pela linha de comando: a pasta de quem usa, as camadas e de onde veio
//! cada número. Cada teste roda na sua linha, e a configuração pedida vale só nela.

use crate::{
    config::{ativa, config, config_de, guardar, perfil_de, separar},
    testes::{boneco, comum::Pasta, curta, diz, recusa},
};
use serde_json::{Value, json};
use std::fs;

const PERFIS: &str = r#"{"formato": 1, "padrao": "minha",
  "perfis": {"minha": {"herda": "fdm", "parede_min_mm": 2.0}}}"#;

fn com(p: &Pasta, mais: &[&str]) {
    let pasta = p.em("cfg");
    let mut a = vec!["config", "--config", &pasta];
    a.extend(mais);
    separar(&a).unwrap();
}

#[test]
fn a_pasta_pedida_vale_e_mostra_de_onde_veio() {
    let p = Pasta::nova("cfg-pasta");
    p.com("cfg/perfis.json", PERFIS);
    let pasta = p.em("cfg");
    let ficam = separar(&[
        "info",
        "--config",
        &pasta,
        "a.stl",
        "--ajustar",
        "perfis.minha.camada_mm=0.1",
    ]);
    assert_eq!(ficam.unwrap(), ["info", "a.stl"]);
    let c = ativa().unwrap();
    assert_eq!(c.perfil_padrao(), "minha");
    let q = c.perfil("minha").unwrap();
    assert_eq!((q.parede_min_mm, q.camada_mm, q.bico_mm), (2.0, 0.1, 0.4));
    let t = config(&[]).unwrap();
    curta(&t);
    diz(
        &t,
        &[
            "cfg (--config)",
            "perfil padrão minha",
            "perfis.minha.parede_min_mm = 2.0 · projeto",
            "perfis.minha.camada_mm = 0.1 · pedido",
        ],
    );
    diz(
        &config(&["parede_min"]).unwrap(),
        &["perfis.fdm.parede_min_mm = 1.2 · motor"],
    );
    diz(&config(&["asa"]).unwrap(), &["nenhum valor com asa"]);
    assert!(config(&["--tudo"]).unwrap().lines().count() > 60);
    diz(&config(&["perfis"]).unwrap(), &["e mais ", "(--tudo)"]);
    recusa(config(&["a", "b"]), "uso: mixer config");
}

#[test]
fn sem_pasta_volta_ao_padrao() {
    separar(&["info"]).unwrap();
    let t = config(&[]).unwrap();
    diz(
        &t,
        &["nenhuma: valem os padrões do motor", "nada foi mudado"],
    );
    assert_eq!(ativa().unwrap().perfil("fdm").unwrap().parede_min_mm, 1.2);
    recusa(config(&["conferir"]), "não há o que conferir");
    recusa(
        guardar("perfis", &json!({})),
        "não há pasta de configuração",
    );
}

#[test]
fn pedido_torto_e_recusado() {
    recusa(separar(&["info", "--config"]), "falta a pasta");
    recusa(separar(&["info", "--ajustar"]), "falta o valor");
    recusa(separar(&["info", "--ajustar", "parede"]), "caminho=valor");
    separar(&["info", "--config", "/nao/existe"]).unwrap();
    recusa(ativa(), "--config: não há a pasta /nao/existe");
    separar(&["info", "--ajustar", "perfis.fdm.parede_minima=2"]).unwrap();
    recusa(ativa(), "parede_min_mm");
}

#[test]
fn conferir_acha_o_erro_antes_de_usar() {
    let p = Pasta::nova("cfg-conferir");
    p.com("cfg/perfis.json", PERFIS);
    com(&p, &[]);
    diz(&config(&["conferir"]).unwrap(), &["(projeto): 0 erro(s)"]);
    p.com(
        "cfg/encaixes.json",
        r#"{"formato": 1, "pino": {"diametro": 5}, "cupom": {"relevo_mm": 900}}"#,
    );
    let e = config(&["conferir"]).unwrap_err();
    diz(&e, &["2 erro(s)", "diametro_mm", "relevo_mm"]);
    fs::remove_file(p.em("cfg/encaixes.json")).unwrap();
    p.com(
        "cfg/perfis.json",
        r#"{"formato": 1, "perfis": {"so": {"bico_mm": 0.6}}}"#,
    );
    diz(&config(&["conferir"]).unwrap(), &["nota: "]);
}

#[test]
fn o_trabalho_tem_a_dele() {
    let p = Pasta::nova("cfg-trabalho");
    let t = boneco(&p);
    p.com("cfg/perfis.json", PERFIS);
    p.com(
        "boneco/mixer/perfis.json",
        r#"{"formato": 1, "perfis": {"fdm": {"camada_mm": 0.24}}}"#,
    );
    com(&p, &[]);
    let arquivo = format!("{t}/v00.mixer");
    let c = config_de(&arquivo).unwrap();
    assert_eq!(c.perfil("fdm").unwrap().camada_mm, 0.24);
    assert_eq!(ativa().unwrap().perfil("fdm").unwrap().camada_mm, 0.16);
    // O perfil com que o trabalho nasceu vale no lugar do padrão da pasta; o pedido vale mais.
    assert_eq!(perfil_de(&arquivo, None, &c), "fdm");
    assert_eq!(perfil_de(&arquivo, Some("minha"), &c), "minha");
    assert_eq!(perfil_de("solta.stl", None, &c), "minha");
    diz(
        &config(&["camada_mm", "--trabalho", &t]).unwrap(),
        &["= 0.24 · trabalho"],
    );
    diz(
        &config(&["conferir", "--trabalho", &t]).unwrap(),
        &["(projeto): 0", "(trabalho): 0"],
    );
}

#[test]
fn guardar_muda_so_o_que_foi_dito() {
    let p = Pasta::nova("cfg-guardar");
    p.com("cfg/perfis.json", PERFIS);
    com(&p, &[]);
    let v = json!({"formato": 1, "perfis": {"minha": {"folgas": {"pino": 0.25}}}});
    let onde = guardar("perfis", &v).unwrap();
    let lido: Value = serde_json::from_slice(&fs::read(&onde).unwrap()).unwrap();
    assert_eq!(lido["perfis"]["minha"]["parede_min_mm"], 2.0);
    assert_eq!(lido["padrao"], "minha");
    let c = ativa().unwrap();
    let q = c.perfil("minha").unwrap();
    assert_eq!(c.encaixes().unwrap().folga("pino", &q).unwrap(), 0.25);
    // Arquivo que ainda não existe nasce; número fora do limite não chega a ele.
    let v = json!({"formato": 1, "pino": {"em_pe_diametro_min_mm": 6}});
    guardar("encaixes", &v).unwrap();
    assert_eq!(
        ativa()
            .unwrap()
            .encaixes()
            .unwrap()
            .pino
            .em_pe_diametro_min_mm,
        6.0
    );
    let v = json!({"formato": 1, "pino": {"em_pe_diametro_min_mm": 900}});
    recusa(guardar("encaixes", &v), "em_pe_diametro_min_mm");
    assert_eq!(
        ativa()
            .unwrap()
            .encaixes()
            .unwrap()
            .pino
            .em_pe_diametro_min_mm,
        6.0
    );
}

/// Arquivo solto com `--rosca`: o que depende de onde ela fica não é medido, e não impede.
#[test]
fn rosca_sem_lugar_nao_vira_parede_fina() {
    let bloco = serde_json::json!({
        "perfis": {"fdm": {"rosca": {"camada_mm": 0.12}}},
        "regras": {"fora": {"medida": "parede_abaixo_do_minimo_fora_da_rosca_pct",
                            "forca": "impede", "limite": 0.5, "diz": "parede fina"}}
    });
    let c = motor::camadas::Config::padrao()
        .com("teste", &bloco)
        .unwrap();
    let forca = |c: &motor::camadas::Config| {
        let l = c.regras().unwrap();
        l.into_iter().find(|r| r.0 == "fora").unwrap().1.forca
    };
    let com = crate::config::com_rosca(c.clone(), "fdm", true).unwrap();
    assert_eq!(forca(&com), motor::regra::Forca::Desligada);
    assert_eq!(com.perfil("fdm").unwrap().camada_mm, 0.12);
    // Sem dizer que há rosca, a peça inteira conta, e a regra continua valendo.
    let sem = crate::config::com_rosca(c, "fdm", false).unwrap();
    assert_eq!(forca(&sem), motor::regra::Forca::Impede);
}
