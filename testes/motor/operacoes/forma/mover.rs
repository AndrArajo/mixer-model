//! Passos 5.3 e 5.4: mover, girar, inflar, transformar e espelhar, com os apoios.

use crate::{
    comum::recusou,
    oficina::{caixa, faces, fazer, fazer_em, fazer_nas, perto, recusas, vertices},
};
use glam::DVec3;
use motor::{
    Cena, Objeto,
    camadas::Config,
    contrato::{Registro, Uso},
    formas,
    onde::Curva,
    onde::Onde,
};
use serde_json::{Value, json};

fn cubo() -> Cena {
    Cena::de("Cubo", formas::cubo(10.0))
}

/// Dois cubos de 10 mm; o segundo começa em X = 15.
fn dois() -> Cena {
    let mut c = cubo();
    let mut b = Objeto::novo("Outro", formas::cubo(10.0));
    b.posicao = [20.0, 0.0, 0.0];
    c.objetos.push(b);
    c
}

fn minimo(c: &Cena, op: &str, p: Value) -> [f64; 3] {
    caixa(&fazer_nas(c, op, &p, &[0], &Onde::tudo()).unwrap(), 0)[0]
}

#[test]
fn puxar_nos_eixos_da_cena_da_peca_da_vista_e_da_normal() {
    let mut c = cubo();
    perto(
        minimo(&c, "puxar", json!({"vetor": [1, 2, 3]})),
        [-4.0, -3.0, 3.0],
    );
    // De frente, a direita da tela é +X, e o olho está no -Y.
    let vista = |v| json!({"vetor": v, "orientacao": {"vista": "frente"}});
    perto(minimo(&c, "puxar", vista([1, 0, 0])), [-4.0, -5.0, 0.0]);
    perto(minimo(&c, "puxar", vista([0, 0, 2])), [-5.0, -7.0, 0.0]);
    // A peça virada 90° em Z tem o X dela no +Y da cena.
    let meia = std::f64::consts::FRAC_1_SQRT_2;
    c.objetos[0].rotacao = [0.0, 0.0, meia, meia];
    let local = json!({"vetor": [1, 0, 0], "orientacao": "local"});
    perto(minimo(&c, "puxar", local), [-5.0, -4.0, 0.0]);

    let c = cubo();
    let topo = faces(&c, |p| p.z > 9.9);
    let normal = json!({"vetor": [0, 0, 2], "orientacao": "normal"});
    let d = fazer_em(&c, "puxar", &normal, &topo).unwrap();
    perto(caixa(&d, 0)[1], [5.0, 5.0, 12.0]);
    recusou(
        fazer(&c, "puxar", &normal),
        "a área olha para todos os lados",
    );
    recusou(
        fazer(
            &c,
            "puxar",
            &json!({"vetor": [0, 0, 1], "orientacao": {"vista": "torta"}}),
        ),
        "torta",
    );
    recusas(
        &c,
        &[(
            "puxar",
            json!({"vetor": [0, 0, 2000]}),
            "está fora do limite: de -1000 até 1000",
        )],
    );
}

#[test]
fn o_ima_encaixa_no_passo_e_na_outra_peca() {
    let c = dois();
    let puxa = |v: [f64; 3], ima: Value| json!({"vetor": v, "ima": ima, "referencia": [5, -5, 0]});
    let foi = |v, ima| DVec3::from(minimo(&c, "puxar", puxa(v, ima))) - DVec3::new(-5.0, -5.0, 0.0);
    let igual = |a: DVec3, b: [f64; 3]| perto(a.to_array(), b);
    igual(
        foi([3.2, 0.9, 0.0], json!({"passo_mm": 2})),
        [4.0, 0.0, 0.0],
    );
    igual(
        foi([9.6, 0.2, 0.1], json!({"vertice": 1})),
        [10.0, 0.0, 0.0],
    );
    igual(foi([9.7, 3.0, 0.3], json!({"aresta": 1})), [10.0, 3.0, 0.0]);
    igual(foi([9.7, 3.0, 0.3], json!({"face": 1})), [10.0, 3.0, 0.3]);
    let so = |ima| fazer_nas(&c, "puxar", &puxa([0.0; 3], ima), &[0], &Onde::tudo());
    recusou(
        so(json!({"vertice": 1})),
        "o ímã não achou nada de outra peça",
    );
    recusou(so(json!({"face": 0})), "o ímã precisa de uma medida");
}

#[test]
fn girar_em_volta_de_cada_ponto_e_eixo() {
    let c = dois();
    let gira = |centro: Value| {
        let p = json!({"graus": 90, "eixo": "y", "centro": centro});
        fazer_nas(&c, "girar", &p, &[1], &Onde::tudo()).unwrap()
    };
    // Em volta de Y, +X vai para -Z.
    perto(caixa(&gira(json!("meio")), 1)[0], [15.0, -5.0, 0.0]);
    perto(caixa(&gira(json!("base")), 1)[0], [20.0, -5.0, -5.0]);
    perto(caixa(&gira(json!("peca")), 1)[0], [20.0, -5.0, -5.0]);
    perto(caixa(&gira(json!("topo")), 1)[0], [10.0, -5.0, 5.0]);
    perto(caixa(&gira(json!("origem")), 1)[0], [0.0, -5.0, -25.0]);
    perto(caixa(&gira(json!([15, 0, 0])), 1)[0], [15.0, -5.0, -10.0]);

    // O topo gira na própria normal e o resto do cubo fica.
    let c = cubo();
    let topo = faces(&c, |p| p.z > 9.9);
    let normal = json!({"graus": 45, "eixo": "normal", "centro": "borda"});
    let d = fazer_em(&c, "girar", &normal, &topo).unwrap();
    let canto = 5.0 * 2.0_f64.sqrt();
    perto(caixa(&d, 0)[1], [canto, canto, 10.0]);
    let em_x = json!({"graus": 90, "eixo": "x", "centro": "meio"});
    assert!(fazer(&c, "girar", &em_x).is_ok());
    recusas(
        &c,
        &[
            (
                "girar",
                json!({"graus": 5, "eixo": [0, 0, 0]}),
                "a direção não pode ser 0,0,0",
            ),
            ("girar", json!({"graus": 400}), "fora do limite"),
        ],
    );
}

#[test]
fn a_queda_da_area_tem_o_desenho_pedido() {
    let c = Cena::de("Chapa", motor::prontas::grade(20.0, 20.0, [20, 20]));
    let perto_do_meio = |p: DVec3| p.length() < 6.0;
    let r = crate::oficina::grupo(&c, motor::selecao::Modo::Face, perto_do_meio);
    // Sem o peso do grupo, a queda sai da distância até a borda.
    let motor::regiao::Forma::Grupo { .. } = r.forma else {
        panic!("devia ser um grupo")
    };
    let zona = motor::zona::Zona::ler(&json!({"tipo": "esfera", "centro": [0, 0, 0], "raio": 6}));
    let limite = zona.unwrap().achar(&c, &Default::default(), 0.0).unwrap();
    let altura = |curva: &str| -> f64 {
        let p = json!({"vetor": [0, 0, 1], "regiao": {"queda_mm": 4, "curva": curva}});
        let d = fazer_em(&c, "puxar", &p, &limite.onde(true)).unwrap();
        let m = &d.objetos[0].malha.posicoes;
        assert!(m.iter().all(|p| p[0].hypot(p[1]) < 6.0 || p[2] == 0.0));
        assert!((d.objetos[0].malha.medir().maximo[2] - 1.0).abs() < 1e-6);
        let p = m.iter().find(|p| p[0] == 4.0 && p[1] == 0.0).unwrap();
        f64::from(p[2])
    };
    let l = [
        "aguda",
        "linear",
        "suave",
        "inversa",
        "raiz",
        "esfera",
        "constante",
    ]
    .map(altura);
    assert!(l.iter().all(|a| *a > 0.0 && *a <= 1.0), "{l:?}");
    assert!(l[0] < l[1] && l[1] < l[3] && l[3] < l[5], "{l:?}");
    assert!(l[1] < l[4] && l[6] == 1.0, "{l:?}");
    for c in [Curva::Suave, Curva::Esfera, Curva::Raiz, Curva::Inversa] {
        assert_eq!((c.em(0.0), c.em(1.0)), (0.0, 1.0));
    }
    let p = json!({"vetor": [0, 0, 1], "regiao": {"queda_mm": 4}});
    recusou(fazer(&c, "puxar", &p), "a zona é a figura inteira");
}

#[test]
fn inflar_engorda_por_igual_e_tem_limite() {
    let c = Cena::de("Bola", formas::esfera([0.0; 3], 10.0, 4));
    let d = fazer(&c, "inflar", &json!({"mm": 0.5})).unwrap();
    for p in &d.objetos[0].malha.posicoes {
        let r = DVec3::from(p.map(f64::from)).length();
        assert!((r - 10.5).abs() < 0.001, "{r}");
    }
    let regiao = json!({"tipo": "caixa", "min": [-20, -20, 5], "max": [20, 20, 20], "borda": 0});
    let d = fazer(&c, "inflar", &json!({"mm": 0.5, "regiao": regiao})).unwrap();
    perto(caixa(&d, 0)[1], [10.0, 10.0, 10.5]);
    recusas(&c, &[("inflar", json!({"mm": 60}), "fora do limite")]);
}

#[test]
fn transformar_acerta_altura_chao_e_centro() {
    let c = dois();
    let p = json!({"altura_mm": 20, "centralizar_xy": true, "mover": [1, 0, 0]});
    let d = fazer(&c, "transformar", &p).unwrap();
    perto(caixa(&d, 0)[0], [-29.0, -10.0, 0.0]);
    perto(caixa(&d, 1)[1], [31.0, 10.0, 20.0]);
    let chapa = Cena::de("Chapa", motor::prontas::grade(5.0, 5.0, [1, 1]));
    recusou(
        fazer(&chapa, "transformar", &json!({"altura_mm": 5})),
        "a figura não tem altura para esticar",
    );
    recusas(
        &c,
        &[("transformar", json!({"altura_mm": 5000}), "fora do limite")],
    );
}

#[test]
fn espelhar_troca_o_lado_da_peca_inteira() {
    let mut c = dois();
    c.objetos[1].malha.posicoes[0][2] = 1.0;
    let volume = c.objetos[1].malha.medir().volume;
    let p = json!({"eixo": "x", "centro": "origem"});
    let d = fazer_nas(&c, "espelhar", &p, &[1], &Onde::tudo()).unwrap();
    perto(caixa(&d, 1)[0], [-25.0, -5.0, 0.0]);
    assert!((d.objetos[1].malha.medir().volume - volume).abs() < 1e-3);
    let topo = faces(&c, |p| p.z > 9.9 && p.x < 10.0);
    recusou(
        fazer_em(&c, "espelhar", &p, &topo),
        "espelhar vira a peça inteira",
    );
}

#[test]
fn espelhar_regiao_copia_o_outro_lado() {
    let mut c = Cena::de("Chapa", motor::prontas::grade(20.0, 20.0, [20, 20]));
    // Um calombo só do lado direito da figura.
    for p in &mut c.objetos[0].malha.posicoes {
        let d = f64::from(p[0] + 5.0).hypot(f64::from(p[1]));
        p[2] = (2.0 * (1.0 - d / 3.0).max(0.0)) as f32;
    }
    let lado = vertices(&c, |p| p.x > 0.5);
    let d = fazer_em(&c, "espelhar_regiao", &json!({"plano_x": 0}), &lado).unwrap();
    let em = |c: &Cena, x: f32| {
        let l = &c.objetos[0].malha.posicoes;
        l.iter()
            .find(|p| (p[0] - x).abs() < 1e-3 && p[1].abs() < 1e-3)
            .unwrap()[2]
    };
    assert_eq!(em(&c, 5.0), 0.0);
    assert!((em(&d, -5.0) - 2.0).abs() < 1e-4);
    assert!((em(&d, 5.0) - 2.0).abs() < 1e-4);
    assert_eq!(c.objetos[0].malha.triangulos, d.objetos[0].malha.triangulos);

    let plano = json!({"ponto": [0, 0, 0], "normal": [2, 0, 0]});
    assert_eq!(
        fazer_em(&c, "espelhar_regiao", &json!({"plano": plano}), &lado).unwrap(),
        d
    );
    let zero = json!({"ponto": [0, 0, 0], "normal": [0, 0, 0]});
    for (p, diz) in [
        (
            json!({"plano_x": 0, "plano": plano}),
            "plano_x ou plano, um só",
        ),
        (
            json!({"plano": zero}),
            "a normal do plano não pode ser 0,0,0",
        ),
        (
            json!({"plano_x": 8, "max_mm": 1}),
            "o outro lado do espelho é diferente demais",
        ),
    ] {
        recusou(fazer_em(&c, "espelhar_regiao", &p, &lado), diz);
    }
    recusou(
        fazer(&c, "espelhar_regiao", &json!({"plano_x": 0})),
        "diga a área que vai ficar igual",
    );
}

/// Espelhar não muda parede nenhuma: a conferência compara cada ponto com ele mesmo.
#[test]
fn a_sessao_aceita_a_figura_no_espelho() {
    let p = crate::comum::Pasta::nova("espelho-sessao");
    let mut fina = formas::cubo(10.0);
    // Uma parede fina de um lado só: sem par no outro, o espelho a põe onde era grosso.
    fina.posicoes
        .iter_mut()
        .for_each(|q| q[0] = if q[0] > 0.0 { 5.0 } else { 4.5 });
    let grossa = formas::cubo(10.0);
    let c = Cena::de("Par", formas::juntar(&[fina, grossa.clone()]));
    let mut c2 = c.clone();
    let n = c2.objetos[0].malha.posicoes.len();
    let longe = c2.objetos[0].malha.posicoes[n / 2..].iter_mut();
    longe.for_each(|q| q[0] -= 6.0);
    let t = motor::trabalho::Trabalho::criar(&p.0.join("t"), crate::versoes::ficha(), &c2).unwrap();
    let mut s = motor::sessao::Sessao::abrir(t).unwrap();
    let mut pede = |op: serde_json::Value| {
        let v = json!({"operacoes": [op]});
        s.corrigir(&motor::plano::Plano::ler(&v).unwrap())
            .unwrap()
            .motivos
    };
    let m =
        pede(json!({"op": "transformar", "mover": [0, 0, 1], "zona": {"area": "acima de 5 mm"}}));
    assert!(
        m[0].contains("transformar vale para a peça inteira"),
        "{m:?}"
    );
    let m = pede(json!({"op": "espelhar", "eixo": "x", "zona": "tudo"}));
    assert!(m.is_empty(), "{m:?}");
}

#[test]
fn cada_movimento_sabe_andar_menos() {
    let menores = |op: &str, p: Value| {
        let r = Registro::default();
        let uso = Uso::novo(&Config::padrao(), "fdm").unwrap();
        r.chamar_com(op, &p, &uso).unwrap().menores()
    };
    let l = menores("puxar", json!({"vetor": [4, 0, -2]}));
    assert_eq!(l[1], json!({"vetor": [2.0, 0.0, -1.0]}));
    assert_eq!(l.len(), 3);
    assert!(menores("puxar", json!({"vetor": [0, 0, 0]})).is_empty());
    for (op, campo, p) in [
        ("girar", "graus", json!({"graus": -40})),
        ("inflar", "mm", json!({"mm": -2})),
    ] {
        let era = p[campo].as_f64().unwrap();
        let l = menores(op, p.clone());
        assert!(!l.is_empty(), "{op}");
        for v in l {
            let v = v[campo].as_f64().unwrap();
            assert!(v < 0.0 && v > era, "{op}: {v}");
        }
    }
}
