//! Etapa 7.8: o diagnóstico diz onde está cada problema, e o plano só mexe ali.

use crate::{comum::blocos, entre::em, versoes::ficha};
use motor::{
    Cena, Malha,
    analise::{Relatorio, analisar, analisar_com},
    camadas::Config,
    contrato::Uso,
    formas,
    imprimir::{Achado, diagnosticar, plano},
    plano::Plano,
    sessao::Sessao,
    trabalho::Trabalho,
};
use serde_json::json;

fn olhar(r: &Relatorio) -> Vec<Achado> {
    diagnosticar(r, &Uso::padrao().unwrap().perfil, 3)
}

fn de(m: Malha) -> Vec<Achado> {
    olhar(&analisar(&Cena::de("Figura", m), "fdm").unwrap().0)
}

fn um<'a>(l: &'a [Achado], op: &str) -> &'a Achado {
    let e = |a: &&Achado| a.conserto.as_ref().is_some_and(|c| c["op"] == op);
    l.iter()
        .find(e)
        .unwrap_or_else(|| panic!("falta {op} em {l:?}"))
}

/// Um bloco com uma chapa de 1 mm em pé em cima dele.
fn chapa() -> Malha {
    blocos([-15, -15, 0], [15, 15, 25], &|[x, y, z]| {
        z < 10 || (x == 0 && y.abs() < 10)
    })
}

#[test]
fn peca_boa_nao_tem_o_que_consertar() {
    let l = de(formas::caixa(30.0, 30.0, 10.0));
    assert!(l.is_empty(), "{l:?}");
    assert_eq!(plano(&l), None);
}

#[test]
fn parede_fina_vira_engrossar_so_ali() {
    let l = de(chapa());
    let a = um(&l, "engrossar");
    assert!(a.impede && a.problema.contains("parede de 1.00 mm, mínimo 1.2"));
    let c = a.centro.unwrap();
    assert!(c[2] > 14.0 && c[0].abs() < 1.0, "{c:?}");
    assert!(a.em_texto().contains("% da altura") && a.em_texto().contains("→ engrossar"));
    let conserto = a.conserto.as_ref().unwrap();
    assert_eq!(
        (&conserto["objeto"], &conserto["minimo_mm"]),
        (&json!("Figura"), &json!(1.2))
    );
    assert!(conserto["zona"]["raio"].as_f64().unwrap() < 20.0);
}

#[test]
fn furo_solto_e_ponta_tem_cada_um_o_seu_conserto() {
    let mut m = formas::esfera([0.0, 0.0, 14.0], 15.0, 4);
    m.triangulos.remove(300);
    let farelo = em(formas::cubo(3.0), [40.0, 0.0, 5.0]);
    let l = de(formas::juntar(&[m, farelo]));
    let f = um(&l, "reparar_furos");
    assert!(f.impede && f.tamanho_mm.unwrap() > 1.0);
    assert!(
        um(&l, "remover_fragmentos")
            .problema
            .contains("1 pedaço(s) solto(s)")
    );
    let base = l
        .iter()
        .find(|a| a.como.starts_with("achatar_base"))
        .unwrap();
    assert!(base.problema.contains("mm²"));
    let p = plano(&l).unwrap();
    let ops: Vec<&str> = (p["operacoes"].as_array().unwrap().iter())
        .map(|o| o["op"].as_str().unwrap())
        .collect();
    assert_eq!(
        ops.first(),
        Some(&"reparar_furos"),
        "a malha fecha primeiro"
    );
    assert_eq!(ops.last(), Some(&"achatar_base"));
    // O mesmo conserto não vai duas vezes.
    assert_eq!(ops.iter().filter(|o| **o == "achatar_base").count(), 1);
    assert!(Plano::ler(&p).is_ok());
}

/// Problema que é escolha de quem imprime aparece sem operação.
#[test]
fn o_que_o_motor_nao_conserta_diz_o_que_fazer() {
    let bloco = blocos([-3, -10, 0], [30, 10, 30], &|[x, y, z]| {
        z > 24 || (x < 3 && y.abs() < 3)
    });
    let l = de(bloco);
    let sem: Vec<&Achado> = l.iter().filter(|a| a.conserto.is_none()).collect();
    let tem = |t: &str| {
        sem.iter()
            .any(|a| a.como.contains(t) || a.problema.contains(t))
    };
    assert!(tem("não para em pé") && tem("suporte aqui"), "{l:?}");
    let mut c = Cena::de("base", formas::caixa(105.0, 60.0, 8.0));
    for p in &mut c.objetos[0].malha.posicoes {
        if p[2] > 4.0 {
            p[2] += p[0] * 0.00768;
        }
    }
    let pino = em(crate::entre::cilindro(2.5, 7.9, 11.0), [10.0, 0.0, 0.0]);
    c.objetos[0].malha = formas::juntar(&[c.objetos[0].malha.clone(), pino]);
    let l = olhar(&analisar(&c, "fdm").unwrap().0);
    let sem = l.iter().map(|a| format!("{}|{}", a.problema, a.como));
    let sem = sem.collect::<Vec<_>>().join("\n");
    assert!(
        sem.contains("5 degrau(s)") && sem.contains("paralela à mesa"),
        "{sem}"
    );
    assert!(
        sem.contains("pino em pé Ø5.0") && sem.contains("use pino solto"),
        "{sem}"
    );
}

#[test]
fn a_forca_e_a_regra_sao_as_de_quem_configurou() {
    let com = |v: serde_json::Value| {
        let c = Config::padrao()
            .com("projeto", &json!({ "regras": v }))
            .unwrap();
        let cena = Cena::de("Figura", chapa());
        let guia = motor::guia::Guia::default();
        olhar(&analisar_com(&cena, "fdm", &c, &guia).unwrap().0)
    };
    let l = com(json!({"paredes_finas": {"forca": "avisa"}}));
    assert!(!um(&l, "engrossar").impede);
    let l =
        com(json!({"paredes_finas": {"forca": "desligada"}, "fios_finos": {"forca": "desligada"}}));
    assert!(l.iter().all(|a| !a.como.contains("engrossar")), "{l:?}");
    // Regra própria, que o motor não sabe consertar, também aparece.
    let l = com(json!({"baixinha": {"medida": "altura_mm", "forca": "impede", "limite": 20}}));
    let a = l
        .iter()
        .find(|a| a.como == "veja a regra baixinha")
        .unwrap();
    assert!(a.impede && a.conserto.is_none());
}

/// O plano roda de verdade e deixa a peça melhor.
#[test]
fn o_plano_passa_pela_conferencia() {
    let p = crate::comum::Pasta::nova("imprimir");
    let mut m = formas::esfera([0.0, 0.0, 14.0], 15.0, 4);
    m.triangulos.remove(300);
    let c = Cena::de("Figura", m);
    let l = olhar(&analisar(&c, "fdm").unwrap().0);
    let mut s = Sessao::abrir(Trabalho::criar(&p.0.join("t"), ficha(), &c).unwrap()).unwrap();
    let r = s
        .corrigir(&Plano::ler(&plano(&l).unwrap()).unwrap())
        .unwrap();
    assert_eq!(r.motivos, Vec::<String>::new());
    let depois = olhar(&analisar(&s.cena().clone().no_lugar(), "fdm").unwrap().0);
    assert!(depois.iter().all(|a| !a.impede), "{depois:?}");
}
