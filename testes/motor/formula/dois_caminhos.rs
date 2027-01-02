//! O mesmo desenho num pedido só e em passos separados: a mesma superfície e o mesmo veredito.

use super::usar::Mesa;
use crate::comum::consta;
use motor::{Arvore, Cena, Malha, formas};
use serde_json::{Value, json};

fn vazio(nome: &str) -> Mesa {
    let mut c = Cena::de("Figura", formas::caixa(20.0, 20.0, 30.0));
    c.objetos[0].posicao = [200.0, 0.0, 0.0];
    Mesa::nova(nome, &c)
}

fn criar(passos: &Value) -> Value {
    json!({"op": "peca_formula", "nome": "g", "passos": passos})
}

fn juntar(passo: &Value) -> Value {
    json!({"op": "juntar_formula", "peca": "g", "passos": [passo]})
}

/// Quanto a superfície de uma se afasta da outra, pelos vértices das duas.
fn longe(a: &Malha, b: &Malha) -> f64 {
    let ida = |a: &Malha, b: &Malha| {
        let t = Arvore::nova(b);
        let l = a.posicoes.iter().map(|p| p.map(f64::from).into());
        l.map(|p| t.mais_perto(p, 5.0).map_or(5.0, |q| q.distancia))
            .fold(0.0, f64::max)
    };
    ida(a, b).max(ida(b, a))
}

/// Faz pelos dois caminhos. `None` é aceito; se não, o texto que a recusa tem de trazer, no
/// pedido único e no último passo.
fn pelos_dois(nome: &str, passos: &Value, recusa: Option<&str>) {
    let mut um = vazio(&format!("caminho-{nome}-um"));
    let mut em_partes = vazio(&format!("caminho-{nome}-partes"));
    let l = passos.as_array().unwrap();
    em_partes.certo(criar(&json!([l[0]])));
    for p in &l[1..l.len() - 1] {
        em_partes.certo(juntar(p));
    }
    let ultimo = juntar(&l[l.len() - 1]);
    if let Some(diz) = recusa {
        um.negado(criar(passos), diz);
        em_partes.negado(ultimo, diz);
        return;
    }
    um.certo(criar(passos));
    em_partes.certo(ultimo);
    let d = longe(&um.peca("g").malha, &em_partes.peca("g").malha);
    assert!(d < 1e-3, "{nome}: {d} mm");
}

fn cilindro(d: f64, h: f64) -> Value {
    json!({"nome": "corpo", "forma": {"tipo": "cilindro", "diametro": d, "altura": h}})
}

fn rosca(faz: &str, folga: f64, entrada: f64, z: f64) -> Value {
    json!({"nome": "fio", "faz": faz, "posicao": [0, 0, z], "forma": {"tipo": "rosca",
        "norma": "M20x1.5", "comprimento": 8, "folga": folga, "entrada_topo": entrada}})
}

const FINA: &str = "afinou a parede: ficou fino demais para imprimir";
/// Do eixo ao fundo do fio da barra M20x1.5.
const NUCLEO: f64 = 10.0 - 0.541_265_877 * 1.5;

#[test]
fn o_gabarito_sai_igual_pelos_dois_caminhos() {
    let l = json!([
        cilindro(28.8, 3.0),
        {"nome": "aba", "forma": {"tipo": "caixa", "lados": [18, 9, 2]}, "posicao": [0, -17.9, 0]},
        {"nome": "furo", "faz": "tirar", "forma": {"tipo": "furo", "diametro": 25.6, "altura": 3}},
    ]);
    pelos_dois("gabarito", &l, None);
}

#[test]
fn a_ponta_do_fio_nao_e_parede() {
    for (nome, l) in [
        (
            "26",
            json!([cilindro(26.0, 8.0), rosca("tirar", 0.2, 0.0, 0.0)]),
        ),
        (
            "chanfro",
            json!([cilindro(26.0, 8.0), rosca("tirar", 0.2, 1.0, 0.0)]),
        ),
        (
            "40",
            json!([cilindro(40.0, 8.0), rosca("tirar", 0.2, 0.0, 0.0)]),
        ),
        (
            "macho",
            json!([cilindro(40.0, 4.0), rosca("unir", 0.2, 1.0, 4.0)]),
        ),
        (
            "conjunto",
            json!([cilindro(26.0, 8.0),
            {"nome": "grupo", "faz": "tirar", "forma": {"tipo": "conjunto", "passos": [rosca("unir", 0.2, 0.0, 0.0)]}}]),
        ),
    ] {
        pelos_dois(nome, &l, None);
    }
}

#[test]
fn a_parede_que_sobra_do_fio_e_medida() {
    // Sobra 0,5 mm entre o fundo do fio e o outro lado.
    let furo = json!([cilindro(21.4, 8.0), rosca("tirar", 0.2, 0.0, 0.0)]);
    pelos_dois("fio-furo", &furo, Some(FINA));
    let meio = 2.0 * (NUCLEO - 0.2 - 0.5);
    let broca = json!({"nome": "broca", "faz": "tirar", "posicao": [0, 0, 4],
        "forma": {"tipo": "furo", "diametro": meio, "altura": 8}});
    let macho = json!([cilindro(40.0, 4.0), rosca("unir", 0.2, 0.0, 4.0), broca]);
    pelos_dois("fio-macho", &macho, Some(FINA));
    // Com 2 mm de sobra, passa.
    let mut grosso = macho.clone();
    grosso[2]["forma"]["diametro"] = json!(meio - 3.0);
    pelos_dois("fio-grosso", &grosso, None);
}

#[test]
fn parede_fina_e_recusada_num_pedido_so_e_em_passos() {
    let l = json!([
        cilindro(10.0, 5.0),
        {"nome": "furo", "faz": "tirar", "forma": {"tipo": "furo", "diametro": 9.5, "altura": 5}},
    ]);
    pelos_dois("fina", &l, Some(FINA));
    // Com o motivo escrito, passa.
    let mut m = vazio("caminho-aceita");
    let plano = json!({"aceitar": {"parede": "é só prova"}, "operacoes": [criar(&l)]});
    let r = m.s.corrigir(&motor::plano::Plano::ler(&plano).unwrap());
    let r = r.unwrap();
    assert_eq!(r.motivos, Vec::<String>::new());
    consta(&r.avisos, "parede fina aceita");
}

#[test]
fn trocar_a_medida_confere_a_mesma_parede() {
    let mut m = vazio("caminho-trocar");
    let mut l = json!([cilindro(26.0, 8.0), rosca("tirar", 0.2, 0.0, 0.0)]);
    l[0]["forma"]["diametro"] = json!("d");
    let mut p = criar(&l);
    p["medidas"] = json!({"d": 26});
    m.certo(p);
    let d = |d: f64| json!({"op": "trocar_medida", "peca": "g", "medidas": {"d": d}});
    m.certo(d(30.0));
    m.negado(d(21.4), FINA);
}

#[test]
fn parte_no_ar_e_recusada_em_passos_como_no_pedido_so() {
    let longe = json!({"nome": "longe", "forma": {"tipo": "cilindro", "diametro": 4, "altura": 3},
        "posicao": [50, 0, 0]});
    let soltas = "saiu em 2 partes soltas";
    pelos_dois("solta", &json!([cilindro(20.0, 5.0), longe]), Some(soltas));
    // Trocar a medida também não solta a parte.
    let mut m = vazio("caminho-solta-trocar");
    let mut perto = longe.clone();
    perto["posicao"][0] = json!("x");
    let mut p = criar(&json!([cilindro(20.0, 5.0), perto]));
    p["medidas"] = json!({"x": 10});
    m.certo(p.clone());
    let troca = json!({"op": "trocar_medida", "peca": "g", "medidas": {"x": 50}});
    m.negado(troca.clone(), soltas);
    // A que nasceu solta de propósito aceita as duas coisas.
    let mut m = vazio("caminho-solta-aceita");
    p["soltas"] = json!(true);
    m.certo(p);
    m.certo(troca);
    let mut outra = longe;
    outra["nome"] = json!("outra");
    outra["posicao"] = json!([0, 60, 0]);
    m.certo(juntar(&outra));
}

/// As cópias rodam em volta do 0,0: longe da bola, os quatro bicos ficam no ar.
#[test]
fn bicos_soltos_em_volta_do_zero_sao_recusados() {
    let l = json!([
        {"nome": "corpo", "forma": {"tipo": "esfera", "diametro": 10}, "posicao": [60, 0, 0]},
        {"nome": "bicos", "forma": {"tipo": "cilindro", "diametro": 2, "altura": 8},
         "posicao": [3, 0, 0], "repetir": {"vezes": 4, "gira": 90}},
    ]);
    pelos_dois("bicos", &l, Some("saiu em 5 partes soltas"));
}

/// Uma placa de 40 × 40 com a face de cima em duas metades: sete pontos, e o do meio sobe `h`.
fn placa(h: f32) -> Malha {
    let p = [[0., 0.], [40., 0.], [40., 40.], [0., 40.]];
    let em = |z: f32| p.map(|[x, y]: [f32; 2]| [x, y, z]);
    let mut posicoes = [em(0.0), em(3.0)].concat();
    posicoes.push([20.0, 20.0, 3.0 + h]);
    let mut triangulos = vec![[0, 2, 1], [0, 3, 2]];
    for k in 0..4 {
        let n = (k + 1) % 4;
        triangulos.extend([[k, n, n + 4], [k, n + 4, k + 4], [k + 4, n + 4, 8]]);
    }
    Malha {
        posicoes,
        triangulos,
        ..Default::default()
    }
}

#[test]
fn defeito_longe_da_formula_e_visto() {
    use glam::{DAffine3, DVec3};
    use motor::formula::fora_da_caixa::mudou_fora;
    // A fórmula mexeu só num canto.
    let caixa = [DVec3::splat(-5.0), DVec3::splat(5.0)];
    let fora = |a: &Malha, b: &Malha| mudou_fora([a, b], &DAffine3::IDENTITY, caixa);
    let lisa = placa(0.0);
    assert_eq!(fora(&lisa, &lisa), None);
    // Um vértice a menos no meio de um plano: outros triângulos, a mesma superfície.
    let mut sem_meio = lisa.clone();
    sem_meio.posicoes.pop();
    sem_meio.triangulos.retain(|t| t[2] != 8);
    sem_meio.triangulos.extend([[4, 5, 6], [4, 6, 7]]);
    assert_eq!(fora(&lisa, &sem_meio), None);
    assert_eq!(fora(&sem_meio, &lisa), None);
    // O vértice andou 0,02 mm.
    let (n, p) = fora(&lisa, &placa(0.02)).unwrap();
    assert!(n > 0 && p.z > 2.99, "{n} em {p}");
    // Os mesmos vértices, e só a diagonal da face virou: num canto 0,04 mm mais alto, o meio
    // dela anda 0,02 mm.
    let mut a = sem_meio;
    a.posicoes[6][2] += 0.04;
    let mut b = a.clone();
    let k = b.triangulos.len() - 2;
    b.triangulos[k] = [4, 5, 7];
    b.triangulos[k + 1] = [5, 6, 7];
    assert_eq!(a.posicoes, b.posicoes);
    assert!(fora(&a, &b).is_some());
    // O mesmo defeito dentro da caixa é da fórmula.
    let toda = [DVec3::splat(-50.0), DVec3::splat(50.0)];
    assert_eq!(mudou_fora([&a, &b], &DAffine3::IDENTITY, toda), None);
}
