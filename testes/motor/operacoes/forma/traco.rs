//! O traço de pincel como operação: pincel salvo, peça, área, trava e refazer noutra versão.

use crate::{
    comum::{Pasta, recusou},
    oficina::{fazer, fazer_em, na_peca, recusas, vertices},
    pedir::Balcao,
};
use glam::DVec3;
use motor::{
    Cena, Malha,
    camadas::Config,
    contrato::{Registro, Uso},
    cumprir::travar,
    figura::Figura,
    formas::{caixa, esfera, juntar},
    onde::Onde,
    plano::Plano,
    refeitos::refazer_passos,
    zona::Zona,
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

fn bola() -> Cena {
    Cena::de("Bola", esfera([0.0; 3], 10.0, 5))
}

/// Um toque no topo da bola, com o pincel dado.
fn toque(pincel: Value) -> Value {
    json!({"tracos": [{"pincel": pincel, "pontos": [[0, 0, 10]]}]})
}

fn topo(c: &Cena) -> f64 {
    c.malha_no_lugar(0).medir().maximo[2]
}

#[test]
fn o_pincel_vem_pelo_nome_inteiro_ou_com_o_que_muda() {
    let c = bola();
    let em = |p: Value| topo(&fazer(&c, "traco", &toque(p)).unwrap()) - 10.0;
    assert!((em(json!("relevo")) - 0.3).abs() < 0.01);
    assert!((em(json!({"base": "relevo", "efeito": {"mm": 0.5}})) - 0.5).abs() < 0.01);
    let inteiro = json!({"raio_mm": 3, "efeito": {"tipo": "relevo", "mm": 0.7}});
    assert!((em(inteiro) - 0.7).abs() < 0.01);
    recusas(
        &c,
        &[
            ("traco", toque(json!("relevu")), "Quis dizer relevo?"),
            (
                "traco",
                toque(json!({"base": "nada"})),
                "não conheço o pincel nada",
            ),
            ("traco", toque(json!({"base": 3})), "base é o nome"),
            ("traco", toque(json!(3)), "um nome ou um grupo"),
            ("traco", toque(json!({"raio_mm": 2})), "efeito"),
            (
                "traco",
                toque(json!({"base": "vinco", "raio_mm": 99})),
                "raio_mm",
            ),
            ("traco", json!({"tracos": []}), "tracos"),
        ],
    );
    let dois = json!({"tracos": [
        {"pincel": "relevo", "pontos": [[0, 0, 10]]},
        {"pincel": "relevo", "pontos": [[0, 0, 40]]}]});
    recusou(fazer(&c, "traco", &dois), "traço 2 de 2: não há superfície");
}

#[test]
fn com_duas_pecas_perto_o_motor_pergunta() {
    let mut c = bola();
    let mut outra = Cena::de("Outra", esfera([0.0, 0.0, 21.0], 10.0, 5));
    c.objetos.append(&mut outra.objetos);
    let mut longe = Cena::de("Longe", caixa(5.0, 5.0, 5.0));
    longe.objetos[0].posicao = [100.0, 0.0, 0.0];
    c.objetos.append(&mut longe.objetos);
    let p = toque(json!("relevo"));
    recusou(fazer(&c, "traco", &p), "mais de uma peça: Bola, Outra");
    let feita = na_peca(&c, "Outra", "traco", &p).unwrap();
    let mudou = |i: usize| c.objetos[i].malha.posicoes != feita.objetos[i].malha.posicoes;
    assert_eq!([0, 1, 2].map(mudou), [false, true, false]);
    let fora = json!({"tracos": [{"pincel": "relevo", "pontos": [[0, 50, 0]]}]});
    recusou(
        fazer(&c, "traco", &fora),
        "nenhuma peça tem superfície a até 2 mm",
    );
    // De lado, só uma está ao alcance.
    let lado = json!({"tracos": [{"pincel": "relevo", "pontos": [[10, 0, 0]]}]});
    let feita = fazer(&c, "traco", &lado).unwrap();
    assert_ne!(feita.objetos[0].malha.posicoes, c.objetos[0].malha.posicoes);
}

#[test]
fn a_area_segura_o_traco_ate_a_borda() {
    let c = bola();
    let p = toque(json!({"base": "relevo", "raio_mm": 4}));
    let subiu = |onde: &Onde| {
        let feita = fazer_em(&c, "traco", &p, onde).unwrap();
        let pares = c.objetos[0].malha.posicoes.iter();
        let l = pares.zip(&feita.objetos[0].malha.posicoes);
        let l = l.map(|(a, b)| (a[0], (b[2] - a[2]).max((b[0] - a[0]).abs())));
        l.collect::<Vec<_>>()
    };
    let maior = |l: &[(f32, f32)]| l.iter().map(|x| x.1).fold(0.0, f32::max);
    // Vértices escolhidos à mão andam por inteiro, e os outros nada.
    let l = subiu(&vertices(&c, |p| p.x > 0.0));
    assert!(l.iter().all(|x| x.0 > 0.0 || x.1 == 0.0) && maior(&l) > 0.28);
    // Numa caixa, o traço some aos poucos até a borda dela.
    let caixa_da_area = json!({"caixa": [[0, -20, -20], [20, 20, 20]]});
    let zona = Zona::ler(&caixa_da_area).unwrap();
    let area = zona
        .achar(&c.toda_no_lugar(), &BTreeMap::new(), 0.0)
        .unwrap();
    let l = subiu(&area.onde(false));
    assert!(l.iter().all(|x| x.0 >= 0.0 || x.1 == 0.0));
    let perto_da_borda = l.iter().filter(|x| (0.0..0.5).contains(&x.0));
    assert!(perto_da_borda.clone().count() > 10 && perto_da_borda.into_iter().all(|x| x.1 < 0.03));
    assert!((0.05..0.2).contains(&maior(&l)), "{}", maior(&l));
    let nada = vertices(&c, |p| p.z < -5.0);
    recusou(fazer_em(&c, "traco", &p, &nada), "todos presos");
    let mut duas = c.clone();
    duas.objetos
        .append(&mut Cena::de("Longe", caixa(5.0, 5.0, 5.0)).objetos);
    duas.objetos[1].posicao = [100.0, 0.0, 0.0];
    let so_longe = vertices(&duas, |p| p.x > 50.0);
    recusou(
        fazer_em(&duas, "traco", &p, &so_longe),
        "a área não passa por Bola",
    );
}

#[test]
fn o_traco_nao_faz_a_peca_atravessar_ela_mesma() {
    // Duas bolas da mesma peça com 0,1 mm entre elas.
    let m = juntar(&[esfera([0.0; 3], 10.0, 5), esfera([0.0, 0.0, 20.1], 10.0, 5)]);
    let c = Cena::de("Bola", m);
    let de_baixo = |mm: f64| {
        let pincel = json!({"raio_mm": 4, "efeito": {"tipo": "relevo", "mm": mm}});
        json!({"tracos": [{"pincel": pincel, "pontos": [[0, 0, 9.9]]}]})
    };
    assert!(fazer(&c, "traco", &de_baixo(0.05)).is_ok());
    recusou(
        fazer(&c, "traco", &de_baixo(2.0)),
        "atravessar outra parte de Bola",
    );
}

#[test]
fn encostar_de_leve_na_outra_parte_so_recua() {
    // A ponta de uma lasca a 0,2 mm da bola: poucos pontos chegam nela.
    let ponta = Malha {
        posicoes: vec![
            [0.0, 0.0, 10.2],
            [0.3, 0.0, 12.0],
            [-0.3, 0.3, 12.0],
            [-0.3, -0.3, 12.0],
        ],
        triangulos: vec![[0, 2, 1], [0, 3, 2], [0, 1, 3], [1, 2, 3]],
        ..Malha::default()
    };
    let c = Cena::de("Bola", juntar(&[esfera([0.0; 3], 10.0, 6), ponta]));
    let p = json!({"raio_mm": 5, "efeito": {"tipo": "relevo", "mm": 0.25}});
    let feita = fazer(&c, "traco", &toque(p)).unwrap();
    let n = feita.objetos[0].malha.posicoes.len() - 4;
    let l = feita.objetos[0].malha.posicoes[..n].iter();
    let perto = l.filter(|p| p[0].hypot(p[1]) < 0.02);
    assert!(perto.clone().count() > 0 && perto.into_iter().all(|p| p[2] < 10.21));
}

fn config(p: &Path, pinceis: Value) -> Result<Config, String> {
    std::fs::write(p.join("pinceis.json"), pinceis.to_string()).unwrap();
    Config::padrao().com_pasta("projeto", p)
}

#[test]
fn o_pincel_salvo_vem_da_pasta_de_configuracao() {
    let p = Pasta::nova("pinceis");
    let meu = json!({"raio_mm": 3, "efeito": {"tipo": "relevo", "mm": 0.9},
        "queda": {"curva": [[0, 0], [0.5, 0.8], [1, 1]], "miolo": 0.1}});
    // Um novo, e um de fábrica com um campo trocado.
    let v = json!({"formato": 1, "pinceis": {"meu": meu, "vinco": {"raio_mm": 0.7}}});
    let c = config(&p.0, v).unwrap();
    assert_eq!(c.pinceis()["vinco"]["raio_mm"], 0.7);
    assert_eq!(c.pinceis()["vinco"]["queda"]["curva"], "aguda");
    let uso = Uso::novo(&c, "fdm").unwrap();
    let mut cena = bola();
    let r = Registro::default();
    let feita = r.chamar_com("traco", &toque(json!("meu")), &uso).unwrap();
    feita.aplicar_em(&mut cena, &[0], &Onde::tudo()).unwrap();
    assert!((topo(&cena) - 10.9).abs() < 0.01);
    for (ruim, diz) in [
        (json!({"meu": {"raio_mm": 3}}), "pinceis.meu"),
        (json!({"vinco": {"raio_mm": 300}}), "raio_mm"),
        (json!({"vinco": {"raoi_mm": 3}}), "Quis dizer raio_mm?"),
        (
            json!({"vinco": {"queda": {"curva": [[0, 0], [0, 1]]}}}),
            "sempre crescendo",
        ),
    ] {
        recusou(config(&p.0, json!({"formato": 1, "pinceis": ruim})), diz);
    }
}

#[test]
fn o_pedido_guardado_leva_o_pincel_inteiro() {
    let p = Pasta::nova("pinceis-extenso");
    let com = |mm: f64| {
        let meu = json!({"raio_mm": 3, "efeito": {"tipo": "relevo", "mm": mm}});
        config(&p.0, json!({"formato": 1, "pinceis": {"meu": meu}})).unwrap()
    };
    let mut pedido = toque(json!("meu"));
    pedido["op"] = json!("traco");
    let plano = Plano::ler_com(&pedido, &com(0.9)).unwrap();
    let guardado = plano.guardado(&Registro::default());
    let pincel = &guardado["operacoes"][0]["tracos"][0]["pincel"];
    assert_eq!(
        (&pincel["raio_mm"], &pincel["efeito"]["mm"]),
        (&json!(3.0), &json!(0.9))
    );
    // Mudar o salvo não muda o traço guardado.
    let de_novo = Plano::ler_com(&guardado, &com(0.1)).unwrap();
    assert_eq!(de_novo.guardado(&Registro::default()), guardado);
    assert_eq!(
        de_novo.operacoes[0].parametros,
        plano.operacoes[0].parametros
    );
    // Nome que não existe fica como está, para quem faz o traço recusar.
    pedido["tracos"][0]["pincel"] = json!("sumiu");
    let plano = Plano::ler_com(&pedido, &com(0.1)).unwrap();
    assert_eq!(
        plano.operacoes[0].parametros["tracos"][0]["pincel"],
        "sumiu"
    );
}

#[test]
fn na_sessao_o_traco_desfaz_refaz_noutra_versao_e_a_trava_vale() {
    let c = bola();
    let mut b = Balcao::novo("traco-sessao", &c);
    let mut passo = |linha: &str| {
        let r = b.seguir(linha).unwrap();
        assert_eq!(r.recusa, None, "{linha}");
        b.s.gravar(None).unwrap()
    };
    let v1 = passo(r#"traco tracos=[{"pincel":"relevo","pontos":[[0,0,10],[3,0,9.5]]}]"#);
    let v2 =
        passo(r#"traco tracos=[{"pincel":"vinco","tipo":"linha","pontos":[[-3,0,9.5],[-3,3,9]]}]"#);
    let bits = |c: &Cena| -> Vec<_> {
        let l = c.objetos[0].malha.posicoes.iter();
        l.map(|p| p.map(f32::to_bits)).collect()
    };
    let feita = bits(b.s.cena());
    b.s.ir("v00").unwrap();
    assert_eq!(bits(b.s.cena()), bits(&c));
    // Os mesmos traços sobre a mesma figura dão os mesmos bits.
    let feitos = refazer_passos(&mut b.s, [&v1, &v2, "v00"])
        .unwrap()
        .unwrap();
    assert_eq!(feitos.len(), 2);
    assert_eq!(bits(b.s.cena()), feita);
    b.s.gravar(None).unwrap();
    b.s.ir("v00").unwrap();
    let f = Figura::ler("regras:\n  não mexer em \"Bola\"\n").unwrap();
    travar(&mut b.s.trabalho, &f).unwrap();
    let r = b.seguir(r#"traco tracos=[{"pincel":"relevo","pontos":[[0,0,10]]}]"#);
    assert!(r.unwrap().recusa.unwrap().motivo.contains("travada"));
    assert_eq!(bits(b.s.cena()), bits(&c));
}

#[test]
fn dois_tracos_iguais_no_pedido_somam_o_dobro() {
    let c = bola();
    for acumular in [false, true] {
        let pincel = json!({"base": "relevo", "acumular": acumular});
        let um = json!({"pincel": pincel, "pontos": [[-3, 0, 9.5], [0, 0, 10], [3, 0, 9.5]]});
        let subiu = |n: usize| {
            let p = json!({"tracos": vec![um.clone(); n]});
            topo(&fazer(&c, "traco", &p).unwrap()) - 10.0
        };
        assert!((subiu(1) - 0.3).abs() < 0.01 && (subiu(2) - 0.6).abs() < 0.02);
    }
}

#[test]
fn a_folga_e_a_caixa_cobrem_as_batidas_que_somam() {
    let c = bola();
    // Oito batidas de 1 mm no mesmo lugar: sobem mais do que o raio e a altura de uma só.
    let traco = |n: usize, acumular: bool, tipo: &str| {
        let pincel = json!({"raio_mm": 3, "efeito": {"tipo": "relevo", "mm": 1},
            "acumular": acumular});
        json!({"tracos": [{"pincel": pincel, "tipo": tipo, "pontos": vec![[0, 0, 10]; n]}]})
    };
    let r = Registro::default();
    let folga = |p: &Value| r.chamar("traco", p).unwrap().folga();
    assert!((folga(&traco(8, true, "pontos")) - 8.01).abs() < 1e-9);
    assert!((folga(&traco(8, false, "pontos")) - 1.01).abs() < 1e-9);
    assert!((folga(&traco(8, true, "continuo")) - 1.01).abs() < 1e-9);
    // Mais do que o teto o traço não anda: ele é recusado.
    assert!((folga(&traco(30, true, "pontos")) - 10.0).abs() < 1e-9);
    recusas(&c, &[("traco", traco(11, true, "pontos"), "até 10 mm")]);
    let mut b = Balcao::novo("traco-soma", &c);
    let p = traco(8, true, "pontos");
    let r = b.seguir(&format!("traco tracos={}", p["tracos"])).unwrap();
    assert_eq!(r.recusa, None);
    let andou = topo(b.s.cena()) - 10.0;
    assert!((andou - 8.0).abs() < 0.01 && andou <= folga(&p), "{andou}");
}

#[test]
fn o_manual_diz_o_que_soma_e_o_teto() {
    let manual = Registro::default().contrato("traco").unwrap().manual();
    for diz in [
        "acumular",
        "aerografo",
        "outro traço",
        "até 10 mm por traço",
    ] {
        assert!(manual.contains(diz), "falta {diz}: {manual}");
    }
}

#[test]
fn a_peca_fora_do_lugar_tambem_recebe_o_traco() {
    let mut c = bola();
    c.objetos[0].posicao = [30.0, 0.0, 5.0];
    let p = json!({"tracos": [{"pincel": "relevo", "pontos": [[30, 0, 15]]}]});
    let feita = fazer(&c, "traco", &p).unwrap();
    assert!((topo(&feita) - 15.3).abs() < 0.01);
    assert_eq!(DVec3::from(feita.objetos[0].posicao).x, 30.0);
}
