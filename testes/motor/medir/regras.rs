//! Passos 7.28 e 7.29: as regras de impressão vêm de fora, com força, limite e área.

use crate::comum::{blocos, consta, recusou};
use motor::{
    Cena, Mesa, Objeto,
    analise::{NAO_MEDIU, Relatorio, analisar_com},
    camadas::Config,
    formas,
    guia::Guia,
    prontas,
    regiao::{Forma, Regiao},
    regra::Forca,
    regras::{MEDIDAS, com_casas, fora_do_limite, medida},
    revisao::{Criterio, Modo},
};
use serde_json::{Value, json};

fn com(cena: &Cena, v: Value) -> Relatorio {
    com_guia(cena, v, &Guia::default())
}

fn com_guia(cena: &Cena, v: Value, g: &Guia) -> Relatorio {
    let c = Config::padrao().com("projeto", &v).unwrap();
    analisar_com(cena, "fdm", &c, g).unwrap().0
}

fn regra(nome: &str, v: Value) -> Value {
    json!({"regras": {nome: v}})
}

fn chapa() -> Cena {
    Cena::de(
        "Figura.chapa",
        blocos([-20, -20, 0], [20, 20, 1], &|_| true),
    )
}

#[test]
fn forca_muda_de_impede_para_avisa_e_desligada() {
    let c = chapa();
    let r = com(&c, json!({}));
    consta(&r.impede, "parede abaixo de 1.2 mm");
    let r = com(&c, regra("paredes_finas", json!({"forca": "avisa"})));
    assert!(r.impede.is_empty());
    consta(&r.avisos, "parede abaixo");
    let r = com(&c, regra("paredes_finas", json!({"forca": "desligada"})));
    assert!(!(r.impede.iter().chain(&r.avisos)).any(|t| t.contains("parede abaixo")));
    // O limite do perfil manda no que é fino.
    let r = com(&c, json!({"perfis": {"fdm": {"parede_min_mm": 0.8}}}));
    assert!(r.impede.is_empty());
}

#[test]
fn regra_nova_junta_medida_limite_e_peca() {
    let mut c = Cena::de("Figura.corpo", formas::cubo(20.0));
    c.objetos
        .push(Objeto::novo("Figura.base", formas::cubo(30.0)));
    let leve = json!({"medida": "volume_mm3", "forca": "impede", "limite": 9000, "diz": "pesada"});
    let r = com(&c, regra("leve", leve.clone()));
    assert_eq!(
        r.impede,
        ["Figura.base: pesada: volume_mm3 27000.00, máximo 9000"]
    );
    let mut so = leve;
    so["pecas"] = json!(["corpo"]);
    let r = com(&c, regra("leve", so));
    assert!(r.impede.is_empty());
    let contato = json!({"medida": "contato_mm2", "forca": "avisa", "limite": 500});
    let r = com(&c, regra("contato", contato));
    consta(&r.avisos, "corpo: contato: contato_mm2 400.00, mínimo 500");
}

#[test]
fn regra_de_area_mede_so_nela() {
    // Um pino de 1,5 mm em cima de um bloco grosso.
    let mut pino = prontas::cone(0.75, 0.75, 10.0, 24);
    pino.posicoes.iter_mut().for_each(|p| p[2] += 10.0);
    let c = Cena::de(
        "Figura",
        formas::juntar(&[formas::caixa(20.0, 20.0, 10.0), pino]),
    );
    let mut g = Guia::default();
    let caixa = |a: f64, b: f64| {
        Regiao::nova(Forma::Caixa {
            min: [-15.0, -15.0, a],
            max: [15.0, 15.0, b],
        })
    };
    g.regioes.insert("ponta".into(), caixa(12.0, 25.0));
    g.regioes.insert("bloco".into(), caixa(-1.0, 9.9));
    let quer = |medida: &str, area: Option<&str>, limite: f64| {
        let mut v = json!({"medida": medida, "forca": "impede", "limite": limite});
        if let Some(a) = area {
            v["area"] = json!(a);
        }
        com_guia(&c, regra("minha", v), &g)
    };
    consta(
        &quer("fio_mm", Some("ponta"), 3.0).impede,
        "minha: fio_mm 2.0",
    );
    let minha = |r: &Relatorio| r.avaliadas.iter().find(|a| a.regra == "minha").cloned();
    assert!(minha(&quer("fio_mm", Some("bloco"), 3.0)).unwrap().certo);
    assert!(minha(&quer("parede_mm", Some("bloco"), 3.0)).unwrap().valor > 5.0);
    // Sem área, vale a peça toda.
    assert!(!minha(&quer("fio_mm", None, 3.0)).unwrap().certo);
    let r = quer("balanco_mm2", None, 1.0);
    assert!(minha(&r).unwrap().valor < 2.0);
    // Área que não existe não passa calada.
    consta(
        &quer("fio_mm", Some("orelha"), 3.0).impede,
        "minha: não deu para medir",
    );
}

#[test]
fn balanco_por_area_soma_o_que_fica_no_ar() {
    let mut aba = formas::caixa(20.0, 10.0, 2.0);
    aba.posicoes.iter_mut().for_each(|p| p[2] += 10.0);
    let c = Cena::de(
        "Figura",
        formas::juntar(&[formas::caixa(5.0, 5.0, 10.0), aba]),
    );
    let v = json!({"medida": "balanco_mm2", "forca": "avisa", "limite": 50});
    let r = com(&c, regra("aba", v));
    consta(&r.avisos, "aba: balanco_mm2 200.00, máximo 50");
}

#[test]
fn toda_medida_tem_conta_e_nome_certo() {
    let r = com(&chapa(), json!({}));
    for m in MEDIDAS {
        assert_eq!(medida(m.nome).unwrap().nome, m.nome);
        assert!(!m.diz.is_empty());
        let limite = if m.pelo_menos { -1.0 } else { 1e12 };
        let v = json!({"medida": m.nome, "forca": "avisa", "limite": limite});
        let x = com(&chapa(), regra("tentativa", v));
        assert!(
            x.avaliadas
                .iter()
                .any(|a| a.regra == "tentativa" && a.certo),
            "{}",
            m.nome
        );
    }
    recusou(medida("tonba").map(|_| ()), "Quis dizer tomba?");
    assert!(r.regras["furos"].forca == Forca::Impede);
}

#[test]
fn mesa_guardada_deita_a_peca_ou_e_recusada() {
    // Uma chapa em pé: deitada no lado certo ela fica firme.
    let mut c = Cena::de("Figura.placa", formas::caixa(3.0, 40.0, 60.0));
    let r = com(&c, json!({}));
    assert_eq!(r.pecas[0].deitada_mm.map(f64::round), [3.0, 40.0, 60.0]);
    c.objetos[0].mesa = Some(Mesa {
        normal: [-1.0, 0.0, 0.0],
    });
    let r = com(&c, json!({}));
    let p = &r.pecas[0];
    assert!((p.deitada_mm[2] - 3.0).abs() < 1e-4, "{:?}", p.deitada_mm);
    assert!((p.apoio.area_mm2 - 2400.0).abs() < 0.1);
    assert!(
        (p.apoio.centro_de_massa[2] - 30.0).abs() < 1e-3,
        "volta para a figura"
    );
    assert_eq!(p.mesa_errada, "");
    // Um lado que não encosta plano não é apoio.
    let n = 0.5_f64.sqrt();
    c.objetos[0].mesa = Some(Mesa {
        normal: [-n, 0.0, -n],
    });
    consta(&com(&c, json!({})).impede, "encostam na mesa guardada");
    let g = 1.0_f64.to_radians();
    c.objetos[0].mesa = Some(Mesa {
        normal: [-g.cos(), 0.0, -g.sin()],
    });
    let v = json!({"perfis": {"fdm": {"base_tolerancia_mm": 2.0}}});
    consta(&com(&c, v).impede, "1.00° torto");
}

#[test]
fn partes_soltas_de_proposito_nao_estao_no_ar() {
    let mut l = formas::cubo(6.0);
    l.posicoes.iter_mut().for_each(|p| p[0] += 20.0);
    let mut c = Cena::de("Figura.pinos", formas::juntar(&[formas::cubo(10.0), l]));
    assert_eq!(com(&c, json!({})).pecas[0].cascas_no_ar, 1);
    c.objetos[0].soltas = true;
    assert_eq!(com(&c, json!({})).pecas[0].cascas_no_ar, 0);
    // A que não encosta na mesa continua no ar.
    let m = &mut c.objetos[0].malha;
    let n = m.posicoes.len() / 2;
    m.posicoes[n..].iter_mut().for_each(|p| p[2] += 5.0);
    assert_eq!(com(&c, json!({})).pecas[0].cascas_no_ar, 1);
}

#[test]
fn a_revisao_segue_a_forca_e_as_regras_de_fora() {
    let c = chapa();
    let avancado = Criterio {
        modo: Modo::Avancado,
        ..Criterio::default()
    };
    let fora = |v: Value| -> Vec<String> {
        let l = avancado.revisar(&com(&c, v), None);
        l.into_iter().filter(|r| !r.certo).map(|r| r.nome).collect()
    };
    assert_eq!(fora(json!({})), ["paredes_finas"]);
    assert!(fora(regra("paredes_finas", json!({"forca": "desligada"}))).is_empty());
    assert!(fora(regra("paredes_finas", json!({"forca": "avisa"}))).is_empty());
    assert!(fora(regra("paredes_finas", json!({"limite": 50}))).is_empty());
    let alta = |forca: &str| {
        json!({"regras": {
            "paredes_finas": {"forca": "avisa"},
            "alta": {"medida": "largura_mm", "forca": forca, "limite": 30},
        }})
    };
    assert_eq!(fora(alta("impede")), ["alta"]);
    assert!(fora(alta("avisa")).is_empty());
}

/// Item 8.68: as casas aparecem até a diferença ser vista, e param em 4.
#[test]
fn o_numero_perto_do_limite_mostra_a_diferenca() {
    let ver = |v: f64, l: f64| fora_do_limite(v, l, "mm", "mínimo");
    assert_eq!(ver(0.3, 0.1), "0.30 mm, mínimo 0.1");
    assert_eq!(ver(0.075, 0.08), "0.075 mm, mínimo 0.08");
    assert_eq!(ver(0.0751, 0.08), "0.075 mm, mínimo 0.08");
    assert_eq!(ver(0.0797, 0.08), "0.0797 mm, mínimo 0.08");
    assert_eq!(ver(-0.0003, 0.0), "-0.0003 mm, mínimo 0");
    // Limite que veio de uma soma.
    assert_eq!(ver(0.05, 0.1 - 0.02), "0.05 mm, mínimo 0.08");
    // Menor do que cabe em 4 casas.
    for (v, l) in [(-0.000_002, 0.0), (0.099_99, 0.1)] {
        assert_eq!(
            ver(v, l),
            format!("menos de 0.0001 mm abaixo do mínimo {l}")
        );
    }
    assert_eq!(
        fora_do_limite(2.000_01, 2.0, "", "máximo"),
        "menos de 0.0001 acima do máximo 2"
    );
    assert_eq!(com_casas(-0.000_002, 0.3), "0.00");
}

/// Item 8.48: cada frase de `impede` e de `avisos` tem o código dela, na mesma ordem.
#[test]
fn todo_impedimento_e_aviso_tem_codigo_valor_e_limite() {
    let mut c = chapa();
    c.objetos
        .push(Objeto::novo("Figura.alto", formas::caixa(3.0, 3.0, 60.0)));
    let v = json!({"regras": {
        "leve": {"medida": "massa_g", "forca": "impede", "limite": 0.01},
        "fina": {"medida": "parede_mm", "forca": "avisa", "limite": 1.5}}});
    let r = com(&c, v);
    for (l, impede) in [(&r.impede, true), (&r.avisos, false)] {
        let p: Vec<_> = r.problemas.iter().filter(|p| p.impede == impede).collect();
        assert_eq!(p.len(), l.len(), "{l:?}");
        for (p, t) in p.iter().zip(l) {
            assert_eq!(*t, format!("{}: {}", p.peca, p.problema));
            assert!(p.valor.is_some() && p.limite.is_some(), "{p:?}");
        }
    }
    let um = |q: &str| r.problemas.iter().find(|p| p.regra == q).unwrap();
    assert_eq!(
        (um("leve").limite, um("leve").unidade.as_str()),
        (Some(0.01), "g")
    );
    let f = um("fina");
    assert!((f.valor.unwrap() - 1.0).abs() < 1e-3 && f.centro.is_some());
    // O lugar que a regra não mede vem do diagnóstico.
    let f = um("paredes_finas");
    assert!(f.centro.is_some() && f.conserto.is_some(), "{f:?}");
    // Regra que não se conseguiu medir também tem código.
    let v = json!({"medida": "parede_mm", "forca": "impede", "limite": 1.0, "area": "o nariz"});
    let r = com(&chapa(), regra("nariz", v));
    consta(&r.impede, "não deu para medir");
    let p = &r.problemas[0];
    assert_eq!((p.regra.as_str(), p.impede), (NAO_MEDIU, true));
}
