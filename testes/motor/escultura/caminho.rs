//! O caminho: onde cai cada batida em cada tipo de traço.

use super::{pincel, traco};
use crate::comum::recusou;
use glam::DVec3;
use motor::escultura::{
    caminho::{Batida, sorte},
    pincel::Pincel,
};
use serde_json::{Value, json};

fn tentar(p: &Pincel, pontos: Value, muda: Value) -> Result<Vec<Batida>, String> {
    p.abrir().unwrap();
    traco(pontos, muda).batidas(p)
}

fn bater(p: &Pincel, pontos: Value, muda: Value) -> Vec<Batida> {
    tentar(p, pontos, muda).unwrap()
}

/// Um pincel de raio 2 que bate a cada 0,5 mm.
fn comum(muda: Value) -> Pincel {
    let mut p = pincel(2.0, 0.3, muda);
    p.espacamento = 0.25;
    p
}

fn perto(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} devia ser {b}");
}

#[test]
fn o_continuo_bate_a_passos_iguais_do_comeco_ao_fim() {
    let l = bater(
        &comum(json!({})),
        json!([[0, 0, 0], [3, 0, 0], [3, 4, 0]]),
        json!({}),
    );
    assert_eq!(l.len(), 15);
    for (b, k) in l.iter().zip(0..) {
        let s = f64::from(k) * 0.5;
        let certo = DVec3::new(s.min(3.0), (s - 3.0).max(0.0), 0.0);
        assert!(b.em.distance(certo) < 1e-9, "{} e {certo}", b.em);
        assert_eq!((b.raio, b.forca, b.foge), (2.0, 1.0, None));
    }
    // O que sobra se divide entre todos, e a última cai no fim.
    let l = bater(
        &comum(json!({})),
        json!([[0, 0, 0], [1.2, 0, 0]]),
        json!({"tipo": "linha"}),
    );
    assert_eq!(l.len(), 4);
    perto(l[1].em.x, 0.4);
    perto(l[3].em.x, 1.2);
    // Um ponto só, ou repetido, é uma batida.
    let l = bater(&comum(json!({})), json!([[1, 1, 1], [1, 1, 1]]), json!({}));
    assert_eq!(l.len(), 1);
}

#[test]
fn a_pressao_muda_a_forca_o_raio_ou_os_dois() {
    let pontos = json!([{"em": [0, 0, 0], "pressao": 1}, {"em": [10, 0, 0], "pressao": 0.2}]);
    let com = |que: &str| bater(&comum(json!({"pressao": que})), pontos.clone(), json!({}));
    let (l, u) = (com("forca"), com("ambos"));
    perto(l[l.len() - 1].forca, 0.2);
    perto(l[10].forca, 1.0 - 0.8 * l[10].em.x / 10.0);
    assert!(l.iter().all(|b| b.raio == 2.0));
    // Com o raio menor, os passos encurtam junto: cada um é a mesma parte do raio.
    assert!(u.len() > l.len());
    for p in u.windows(2) {
        let passo = p[0].em.distance(p[1].em);
        perto(p[0].raio, 2.0 * (1.0 - 0.08 * p[0].em.x));
        let meio = (p[0].raio - p[1].raio) / (p[0].raio / p[1].raio).ln();
        assert!((passo / meio - 0.25).abs() < 0.01, "{}", passo / meio);
    }
    assert!(com("raio").iter().all(|b| b.forca == 1.0));
    assert!(com("nada").iter().all(|b| (b.forca, b.raio) == (1.0, 2.0)));
    // Sem pressão nenhuma o raio para no mínimo.
    let fraco = json!([{"em": [0, 0, 0], "pressao": 0}]);
    let p = comum(json!({"pressao": "raio"}));
    assert_eq!(bater(&p, fraco.clone(), json!({}))[0].raio, 0.1);
    recusou(tentar(&comum(json!({})), fraco, json!({})), "pressão zero");
}

#[test]
fn acumulando_toda_batida_tem_a_forca_inteira() {
    for e in [0.05, 0.1, 0.2, 0.5, 1.0, 4.0] {
        for tipo in ["continuo", "linha", "curva"] {
            let com = |acumular: bool| {
                let p = pincel(2.0, 0.3, json!({"acumular": acumular, "espacamento": e}));
                bater(&p, json!([[0, 0, 0], [20, 0, 0]]), json!({"tipo": tipo}))
            };
            let l = com(true);
            assert!(l.iter().all(|b| b.forca == 1.0), "{tipo}, {e}");
            assert_eq!(l, com(false), "{tipo}, {e}");
        }
    }
}

#[test]
fn pontos_ancorado_e_aerografo() {
    let p = comum(json!({}));
    let l = bater(&p, json!([[0, 0, 0], [9, 0, 0]]), json!({"tipo": "pontos"}));
    assert_eq!(l.iter().map(|b| b.em.x).collect::<Vec<_>>(), [0.0, 9.0]);
    let l = bater(
        &p,
        json!([[1, 0, 0], [1, 3, 4]]),
        json!({"tipo": "ancorado"}),
    );
    assert_eq!((l.len(), l[0].em, l[0].raio), (1, DVec3::X, 5.0));
    // Anda 4 mm em um segundo, para meio segundo e volta em meio.
    let mao = json!([
        {"em": [0, 0, 0], "t": 1}, {"em": [4, 0, 0], "t": 2},
        {"em": [4, 0, 0], "t": 2.5}, {"em": [0, 0, 0], "t": 3},
    ]);
    let l = bater(&p, mao, json!({"tipo": {"aerografo": {"por_segundo": 4}}}));
    let x: Vec<f64> = l.iter().map(|b| b.em.x).collect();
    let certo = [0.0, 1.0, 2.0, 3.0, 4.0, 4.0, 4.0, 2.0, 0.0];
    assert_eq!(x.len(), certo.len());
    x.iter().zip(certo).for_each(|(a, b)| perto(*a, b));
}

#[test]
fn a_curva_passa_em_todos_os_pontos_sem_bico() {
    let pontos = [
        [0.0, 0.0, 0.0],
        [5.0, 0.0, 0.0],
        [5.0, 5.0, 0.0],
        [12.0, 5.0, 3.0],
    ];
    let mut p = comum(json!({}));
    p.espacamento = 0.05;
    let l = bater(&p, json!(pontos), json!({"tipo": "curva"}));
    for q in pontos.map(DVec3::from) {
        let d = l
            .iter()
            .map(|b| b.em.distance(q))
            .fold(f64::INFINITY, f64::min);
        assert!(d < 0.051, "passa a {d} de {q}");
    }
    for t in l.windows(3) {
        let (a, b) = (
            (t[1].em - t[0].em).normalize(),
            (t[2].em - t[1].em).normalize(),
        );
        assert!(a.dot(b) > 0.95, "bico em {}", t[1].em);
    }
    // Pontos em linha, a distâncias iguais, dão a reta.
    let l = bater(
        &p,
        json!([[0, 0, 0], [3, 0, 0], [6, 0, 0]]),
        json!({"tipo": "curva"}),
    );
    assert!(
        l.iter()
            .all(|b| b.em.y == 0.0 && b.em.x >= 0.0 && b.em.x <= 6.0)
    );
    let l = bater(&p, json!([[0, 0, 0], [3, 0, 0]]), json!({"tipo": "curva"}));
    perto(l[l.len() - 1].em.x, 3.0);
}

#[test]
fn o_estabilizador_segura_o_zigue_zague() {
    let mao: Vec<[f64; 3]> = (0..41)
        .map(|k| [f64::from(k), f64::from(k % 2), 0.0])
        .collect();
    let desvio = |forca: f64, folga: f64| {
        let s = json!({"estabilizador": {"forca": forca, "folga_mm": folga}});
        let l = bater(&comum(json!({})), json!(mao), s);
        let l = l.iter().filter(|b| b.em.x > 10.0).map(|b| b.em.y);
        let (a, b) = l.fold((f64::INFINITY, f64::NEG_INFINITY), |m, y| {
            (m.0.min(y), m.1.max(y))
        });
        b - a
    };
    let (nada, meio, forte) = (desvio(0.0, 0.0), desvio(0.5, 0.0), desvio(0.9, 0.0));
    assert!(
        nada > 0.8 && meio < 0.7 * nada && forte < 0.3 * meio,
        "{nada} {meio} {forte}"
    );
    // Dentro da folga, o pincel não sai do lugar.
    let s = json!({"estabilizador": {"forca": 0.0, "folga_mm": 5.0}});
    let l = bater(&comum(json!({})), json!([[0, 0, 0], [4, 0, 0]]), s);
    assert_eq!(l.len(), 1);
}

#[test]
fn o_tremor_sai_da_semente_e_fica_no_disco() {
    // Os dois primeiros números da sequência para a semente 1234567, do código de referência.
    assert_eq!(sorte(1_234_567, 0), 6_457_827_717_110_365_317);
    assert_eq!(sorte(1_234_567, 1), 3_203_168_211_198_807_973);
    let com = |semente: u64| {
        let t = json!({"tremor": {"parte": 0.5, "semente": semente}});
        bater(&comum(json!({})), json!([[0, 0, 0], [500, 0, 0]]), t)
    };
    let l = com(7);
    assert_eq!(l, com(7));
    // A distância e o lado saem, os dois, da semente.
    let outra = com(8);
    for i in [0, 1] {
        let iguais = l.iter().zip(&outra);
        let iguais = iguais.filter(|(a, b)| a.foge.unwrap()[i] == b.foge.unwrap()[i]);
        assert_eq!(iguais.count(), 0);
    }
    let foge: Vec<[f64; 2]> = l.iter().map(|b| b.foge.unwrap()).collect();
    assert!(foge.iter().all(|f| f[0] <= 1.0));
    // Por igual no disco: metade cai dentro de 0,707 do raio, e um quarto em cada lado.
    let parte = |f: &dyn Fn(&[f64; 2]) -> bool| {
        foge.iter().filter(|x| f(x)).count() as f64 / foge.len() as f64
    };
    assert!((parte(&|f| f[0] < 0.5_f64.sqrt()) - 0.5).abs() < 0.06);
    assert!((parte(&|f| f[1] < std::f64::consts::FRAC_PI_2) - 0.25).abs() < 0.06);
}

#[test]
fn o_tracejado_liga_e_desliga_em_mm() {
    let t = json!({"tracejado": {"cheio_mm": 2, "vao_mm": 3}});
    let l = bater(&comum(json!({})), json!([[0, 0, 0], [10, 0, 0]]), t);
    let x: Vec<f64> = l.iter().map(|b| (b.em.x * 10.0).round() / 10.0).collect();
    assert_eq!(x, [0.0, 0.5, 1.0, 1.5, 5.0, 5.5, 6.0, 6.5, 10.0]);
}

#[test]
fn recusa_o_traco_impossivel() {
    let p = comum(json!({}));
    let dois = json!([[0, 0, 0], [5, 0, 0]]);
    let nao = |pontos: Value, muda: Value, diz: &str| recusou(tentar(&p, pontos, muda), diz);
    nao(json!([]), json!({}), "tem 0 pontos");
    nao(
        json!([[0, 0, 0]]),
        json!({"tipo": "linha"}),
        "pede 2 pontos",
    );
    nao(
        json!([[0, 0, 0]]),
        json!({"tipo": "curva"}),
        "pede 2 pontos ou mais",
    );
    nao(
        json!([[0, 0, 0], [0, 0, 60]]),
        json!({"tipo": "ancorado"}),
        "raio do traço",
    );
    nao(
        json!([{"em": [0, 0, 0], "pressao": 1.2}]),
        json!({}),
        "pressão do ponto 1",
    );
    nao(
        dois.clone(),
        json!({"tipo": {"aerografo": {"por_segundo": 5}}}),
        "pede `t`",
    );
    let volta = json!([{"em": [0, 0, 0], "t": 2}, {"em": [5, 0, 0], "t": 1}]);
    nao(
        volta,
        json!({"tipo": {"aerografo": {"por_segundo": 5}}}),
        "não volta atrás",
    );
    let ar = json!([{"em": [0, 0, 0], "t": 0}, {"em": [5, 0, 0], "t": 1e9}]);
    nao(
        ar.clone(),
        json!({"tipo": {"aerografo": {"por_segundo": 5}}}),
        "limite é 5000",
    );
    nao(
        ar,
        json!({"tipo": {"aerografo": {"por_segundo": 0}}}),
        "por_segundo = 0",
    );
    nao(json!([[0, 0, 0], [1e6, 0, 0]]), json!({}), "limite é 5000");
    nao(
        json!([[0, 0, 0], [1e6, 0, 0], [0, 9, 0]]),
        json!({"tipo": "curva"}),
        "limite é 5000",
    );
    nao(
        json!([[0, 0, 0], [1e300, 0, 0]]),
        json!({}),
        "limite é 5000",
    );
    let s = json!({"estabilizador": {"forca": 0.5}});
    nao(json!([[0, 0, 0], [1e6, 0, 0]]), s, "limite é 5000");
    nao(
        dois.clone(),
        json!({"estabilizador": {"forca": 1}}),
        "força do estabilizador",
    );
    nao(
        dois.clone(),
        json!({"tremor": {"parte": 2}}),
        "parte do tremor",
    );
    nao(
        dois.clone(),
        json!({"tracejado": {"cheio_mm": 0, "vao_mm": 1}}),
        "cheio_mm = 0",
    );
    let t = json!({"tipo": "pontos", "tracejado": {"cheio_mm": 1, "vao_mm": 1}});
    nao(dois, t, "tracejado só vale");
    let mut t = traco(json!([[0, 0, 0]]), json!({}));
    t.pontos = vec![motor::escultura::caminho::Ponto::So([f64::NAN, 0.0, 0.0])];
    recusou(t.batidas(&p), "ponto 1 do traço não é");
}

#[test]
fn recusa_o_pincel_fora_do_limite() {
    recusou(pincel(0.05, 1.0, json!({})).abrir(), "raio_mm = 0.05");
    recusou(
        pincel(f64::NAN, 1.0, json!({"raio_mm": 60})).abrir(),
        "raio_mm = 60",
    );
    recusou(pincel(1.0, 0.0, json!({})).abrir(), "sem ser zero");
    recusou(pincel(1.0, 10.1, json!({})).abrir(), "vai de -10 a 10");
    recusou(
        pincel(1.0, 1.0, json!({"espacamento": 0.01})).abrir(),
        "espacamento = 0.01",
    );
}
