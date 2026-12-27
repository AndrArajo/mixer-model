//! Passo 5.5: as peças como objetos.

use crate::{
    comum::{VERMELHO, recusou},
    oficina::{caixa, faces, fazer, fazer_em, fazer_nas, na_peca, perto, recusas},
};
use glam::{DAffine3, DVec3};
use motor::{Cena, Objeto, formas, onde::Onde};
use serde_json::json;

/// Um cubo de 10 mm no zero e um de 4 em (20, 0, 5), filho dele, virado e aumentado.
fn par() -> Cena {
    let mut c = Cena::de("Corpo", formas::cubo(10.0));
    let mut b = Objeto::novo("Mão", formas::cubo(4.0));
    b.posicao = [20.0, 0.0, 5.0];
    b.rotacao = glam::DQuat::from_rotation_z(0.5).to_array();
    b.escala = [1.5; 3];
    b.pai = Some(0);
    c.objetos.push(b);
    c
}

fn nomes(c: &Cena) -> Vec<&str> {
    c.objetos.iter().map(|o| o.nome.as_str()).collect()
}

#[test]
fn duplicar_e_apagar() {
    let c = par();
    let d = na_peca(
        &c,
        "Mão",
        "duplicar",
        &json!({"vezes": 2, "passo": [0, 9, 0]}),
    )
    .unwrap();
    assert_eq!(nomes(&d), ["Corpo", "Mão", "Mão.001", "Mão.002"]);
    let (a, b) = (caixa(&d, 1)[0], caixa(&d, 3)[0]);
    perto(b, [a[0], a[1] + 18.0, a[2]]);
    let d = na_peca(&d, "Mão.001", "apagar_peca", &json!({})).unwrap();
    assert_eq!(nomes(&d), ["Corpo", "Mão", "Mão.002"]);
    let sem_pai = na_peca(&c, "Corpo", "apagar_peca", &json!({})).unwrap();
    assert_eq!(
        (nomes(&sem_pai), sem_pai.objetos[0].pai),
        (vec!["Mão"], None)
    );
    perto(caixa(&sem_pai, 0)[0], caixa(&c, 1)[0]);
    recusas(
        &c,
        &[
            ("apagar_peca", json!({}), "isso apagaria a figura inteira"),
            ("duplicar", json!({"vezes": 0}), "fora do limite"),
        ],
    );
}

#[test]
fn juntar_e_separar_por_casca_material_e_area() {
    let mut c = par();
    crate::comum::pintar(&mut c, &[VERMELHO, [1.0; 4]], &|_| 0);
    c.objetos[1].malha.material.fill(1);
    let volume = |c: &Cena| -> f64 {
        (0..c.objetos.len())
            .map(|i| c.malha_no_lugar(i).medir().volume)
            .sum()
    };
    let j = fazer(&c, "juntar", &json!({"nome": "Tudo"})).unwrap();
    assert_eq!(nomes(&j), ["Tudo"]);
    assert!((volume(&j) - volume(&c)).abs() < 0.01);
    for por in ["cascas", "material"] {
        let s = fazer(&j, "separar", &json!({"por": por, "nome": "Mão"})).unwrap();
        assert_eq!(nomes(&s), ["Tudo", "Mão"], "{por}");
        perto(caixa(&s, 1)[0], caixa(&c, 1)[0]);
    }
    let longe = faces(&j, |p| p.x > 12.0);
    let s = fazer_em(&j, "separar", &json!({}), &longe).unwrap();
    assert_eq!(s.objetos[1].malha.triangulos.len(), 12);
    let s = fazer_em(&j, "separar", &json!({"copiar": true}), &longe).unwrap();
    let n = |i: usize| s.objetos[i].malha.triangulos.len();
    assert_eq!((n(0), n(1)), (24, 12));

    recusou(
        na_peca(&c, "Mão", "juntar", &json!({})),
        "duas peças ou mais",
    );
    recusou(
        fazer(&j, "separar", &json!({})),
        "diga a área que vira peça",
    );
    recusou(
        fazer(&c, "separar", &json!({"por": "cascas"})),
        "não há o que separar",
    );
    let po: Vec<_> = (0..201)
        .map(|i| formas::esfera([f64::from(i) * 3.0, 0.0, 0.0], 1.0, 0))
        .collect();
    recusou(
        fazer(
            &Cena::de("Pó", formas::juntar(&po)),
            "separar",
            &json!({"por": "cascas"}),
        ),
        "seriam 201 peças",
    );
}

#[test]
fn a_maior_casca_e_a_que_fica() {
    let m = formas::juntar(&[
        formas::esfera([30.0, 0.0, 0.0], 1.0, 1),
        formas::cubo(20.0),
        formas::esfera([40.0, 0.0, 0.0], 2.0, 1),
    ]);
    let s = fazer(&Cena::de("A", m), "separar", &json!({"por": "cascas"})).unwrap();
    assert_eq!(nomes(&s), ["A", "A.001", "A.002"]);
    assert_eq!(s.objetos[0].malha.triangulos.len(), 12);
    perto(caixa(&s, 2)[1], [42.0, 2.0, 2.0]);
}

#[test]
fn nome_grupo_e_pai() {
    let c = par();
    let d = na_peca(&c, "Mão", "renomear", &json!({"nome": " Punho "})).unwrap();
    assert_eq!(nomes(&d), ["Corpo", "Punho"]);
    recusou(
        na_peca(&c, "Mão", "renomear", &json!({"nome": "Corpo"})),
        "já há uma peça Corpo",
    );
    recusou(
        na_peca(&c, "Mão", "renomear", &json!({"nome": " "})),
        "precisa de um nome",
    );
    recusou(fazer(&c, "renomear", &json!({"nome": "X"})), "uma peça só");

    let d = fazer(&c, "agrupar", &json!({"grupo": "figura"})).unwrap();
    assert!(
        d.objetos
            .iter()
            .all(|o| o.grupo.as_deref() == Some("figura"))
    );
    let d = fazer(&d, "agrupar", &json!({})).unwrap();
    assert!(d.objetos.iter().all(|o| o.grupo.is_none()));
    recusou(
        fazer(&c, "agrupar", &json!({"grupo": " "})),
        "o grupo precisa de um nome",
    );

    // Soltar e prender de novo não tira ninguém do lugar.
    let solta = na_peca(&c, "Mão", "parentear", &json!({})).unwrap();
    assert_eq!(solta.objetos[1].pai, None);
    perto(caixa(&solta, 1)[0], caixa(&c, 1)[0]);
    let presa = na_peca(&solta, "Mão", "parentear", &json!({"pai": "Corpo"})).unwrap();
    assert_eq!(presa.objetos[1].pai, Some(0));
    recusou(
        na_peca(&c, "Corpo", "parentear", &json!({"pai": "Mão"})),
        "Corpo seria pai de si mesmo",
    );
    recusou(na_peca(&c, "Mão", "parentear", &json!({"pai": "Pé"})), "Pé");
}

#[test]
fn origem_e_transformacao_nao_mexem_na_forma() {
    let c = par();
    let antes = [caixa(&c, 0), caixa(&c, 1)];
    let mesma = |d: &Cena| {
        for (i, a) in antes.iter().enumerate() {
            perto(caixa(d, i)[0], a[0]);
            perto(caixa(d, i)[1], a[1]);
        }
    };
    let d = na_peca(&c, "Corpo", "mudar_origem", &json!({"para": "topo"})).unwrap();
    mesma(&d);
    perto(d.matriz(0).translation.to_array(), [0.0, 0.0, 10.0]);
    let d = na_peca(&c, "Mão", "aplicar_transformacao", &json!({})).unwrap();
    mesma(&d);
    assert!(d.matriz(1).abs_diff_eq(DAffine3::IDENTITY, 1e-9));
    recusas(
        &c,
        &[
            ("mudar_origem", json!({}), "falta para"),
            ("mudar_origem", json!({"para": "nariz"}), "para"),
            (
                "aplicar_transformacao",
                json!({"giro": 1}),
                "não conheço giro",
            ),
        ],
    );
}

#[test]
fn alinhar_e_apoiar() {
    let mut c = par();
    c.objetos[1].pai = None;
    let em_z = |c: &Cena| [caixa(c, 0)[0][2], caixa(c, 1)[0][2]];
    let com = json!({"eixo": "x", "lado": "minimo", "com": "Corpo"});
    let d = na_peca(&c, "Mão", "alinhar", &com).unwrap();
    assert!((caixa(&d, 1)[0][0] + 5.0).abs() < 1e-4);
    let topo = json!({"eixo": "z", "lado": "maximo", "em_mm": 30});
    let d = fazer(&c, "alinhar", &topo).unwrap();
    assert!((0..2).all(|i| (caixa(&d, i)[1][2] - 30.0).abs() < 1e-4));

    let alto = fazer(&c, "puxar", &json!({"vetor": [0, 0, 7]})).unwrap();
    let j = fazer(&alto, "apoiar_no_chao", &json!({})).unwrap();
    assert!((em_z(&j)[0]).abs() < 1e-4 && (em_z(&j)[1] - 5.0).abs() < 1e-4);
    let cada = fazer(&alto, "apoiar_no_chao", &json!({"cada_uma": true})).unwrap();
    assert!(em_z(&cada).iter().all(|z| z.abs() < 1e-4));
    // O filho vai junto com o pai, uma vez só.
    let com_pai = fazer(&par(), "puxar", &json!({"vetor": [0, 0, 7]})).unwrap();
    let j = fazer(&com_pai, "apoiar_no_chao", &json!({})).unwrap();
    assert!((em_z(&j)[1] - 5.0).abs() < 1e-4);

    let dois = json!({"eixo": "x", "com": "Corpo", "em_mm": 1});
    recusas(
        &c,
        &[
            ("alinhar", dois, "use com ou em_mm, um só"),
            ("alinhar", json!({"eixo": "x", "com": "Pé"}), "Pé"),
            ("apoiar_no_chao", json!({"cada_uma": 1}), "true ou false"),
        ],
    );
}

#[test]
fn esconder_e_travar() {
    let c = par();
    let d = na_peca(&c, "Mão", "esconder", &json!({})).unwrap();
    assert_eq!([d.objetos[0].visivel, d.objetos[1].visivel], [true, false]);
    let d = na_peca(&d, "Mão", "esconder", &json!({"esconder": false})).unwrap();
    assert!(d.objetos[1].visivel);
    recusou(
        fazer(&c, "esconder", &json!({})),
        "não sobraria nenhuma peça à vista",
    );
    let d = na_peca(&c, "Mão", "travar_peca", &json!({})).unwrap();
    assert!(d.objetos[1].travado && !d.objetos[0].travado);
    let d = fazer_nas(
        &d,
        "travar_peca",
        &json!({"travar": false}),
        &[1],
        &Onde::tudo(),
    )
    .unwrap();
    assert!(!d.objetos[1].travado);
    recusas(
        &c,
        &[("travar_peca", json!({"travar": "sim"}), "true ou false")],
    );
    assert_eq!(DVec3::from(c.objetos[1].posicao).x, 20.0);
}

/// Pela sessão, com a conferência: a peça nova não "andou", e a travada não sai.
#[test]
fn a_conferencia_entende_peca_nova_renomeada_e_junta() {
    let p = crate::comum::Pasta::nova("pecas-sessao");
    // Uma peça já aberta: juntar não pode ser culpado por isso.
    let mut c = par();
    c.objetos[1].malha.triangulos.pop();
    let t = motor::trabalho::Trabalho::criar(&p.0.join("t"), crate::versoes::ficha(), &c).unwrap();
    let mut s = motor::sessao::Sessao::abrir(t).unwrap();
    let mut pede = |op: serde_json::Value| -> Result<(Cena, motor::sessao::Resultado), String> {
        let v = json!({"operacoes": [op]});
        let r = s.corrigir(&motor::plano::Plano::ler(&v).unwrap())?;
        if r.motivos.is_empty() {
            Ok((s.cena().clone(), r))
        } else {
            Err(r.motivos.join("; "))
        }
    };
    let (d, _) = pede(json!({"op": "renomear", "objeto": "Corpo", "nome": "Tronco"})).unwrap();
    assert_eq!(
        (nomes(&d), d.objetos[1].pai),
        (vec!["Tronco", "Mão"], Some(0))
    );
    let (d, r) = pede(json!({"op": "duplicar", "objeto": "Mão", "passo": [9, 0, 0]})).unwrap();
    assert_eq!(nomes(&d), ["Tronco", "Mão", "Mão.001"]);
    assert_eq!(r.medidas[0].1.mudanca.maior_mm, 0.0);
    crate::comum::consta(
        &r.avisos,
        "a peça nova Mão.001 não está fechada: 3 arestas de borda",
    );
    pede(json!({"op": "criar", "forma": {"tipo": "cubo", "lados": [3, 3, 3]}, "posicao": [0, 90, 0]})).unwrap();
    pede(json!({"op": "travar_peca", "objeto": "Mão.001"})).unwrap();
    for op in ["apagar_peca", "inflar"] {
        recusou(
            pede(
                json!({"op": op, "objeto": "Mão.001", "mm": 1, "zona": "tudo"})
                    .as_object()
                    .map(|o| {
                        o.iter()
                            .filter(|(k, _)| op == "inflar" || *k != "mm")
                            .map(|(k, v)| (k.clone(), v.clone()))
                            .collect()
                    })
                    .unwrap(),
            ),
            "está travada",
        );
    }
    pede(json!({"op": "travar_peca", "objeto": "Mão.001", "travar": false})).unwrap();
    let (d, r) = pede(json!({"op": "juntar", "objeto": ["Tronco", "Mão", "Mão.001"]})).unwrap();
    assert_eq!(nomes(&d), ["Tronco", "Cubo"]);
    let [a, b] = r.medidas[0].1.mudanca.volume_mm3;
    assert!((a - b).abs() < 1e-6);
    let (d, _) =
        pede(json!({"op": "separar", "objeto": "Tronco", "por": "cascas", "nome": "Parte"}))
            .unwrap();
    assert_eq!(d.objetos.len(), 4);
    let (d, _) = pede(json!({"op": "apagar_peca", "objeto": "Cubo"})).unwrap();
    assert_eq!(d.objetos.len(), 3);
}
