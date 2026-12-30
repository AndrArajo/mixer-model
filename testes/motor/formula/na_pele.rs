//! O contorno deitado na pele: sulco, relevo e pintura com a medida pedida em toda a volta.

use super::{entre, volume};
use crate::{
    comum::{consta, recusou},
    pedir::Balcao,
};
use glam::DVec3;
use motor::{
    Arvore, Cena, Malha,
    camadas::Config,
    formas,
    obra::Obra,
    plano::Plano,
    regiao::{Forma, Regiao, Regioes},
    solidos::{Conta, combinar},
};
use serde_json::{Value, json};

const R: f64 = 20.0;

/// Uma cabeça: bola de 40 mm com as duas áreas dos olhos.
fn cabeca(nome: &str) -> Balcao {
    com_olhos(
        nome,
        &Cena::de("Figura", formas::esfera([0.0, 0.0, R], R, 5)),
    )
}

fn com_olhos(nome: &str, c: &Cena) -> Balcao {
    let olho = |x: f64| {
        Regiao::nova(Forma::Esfera {
            centro: [x, -18.0, 22.0],
            raio: 7.0,
        })
    };
    let r = Regioes::from([
        ("olho direito".to_owned(), olho(-7.0)),
        ("olho esquerdo".to_owned(), olho(7.0)),
    ]);
    Balcao::com(crate::comum::Pasta::nova(nome), c, &Config::padrao(), &r)
}

fn pedido() -> Value {
    json!({"pedido": "contornar", "em": "olho direito", "marca": "sulco",
           "comprimento": 6, "altura": 3, "largura": 0.8, "profundidade": 0.4})
}

/// A distância até a pele de antes dos vértices que saíram dela, só os do fundo.
fn fundo(antes: &Malha, depois: &Malha, minimo: f64) -> [f64; 3] {
    let a = Arvore::nova(antes);
    let l: Vec<f64> = (depois.posicoes.iter())
        .filter_map(|p| Some(a.mais_perto(DVec3::from(p.map(f64::from)), 5.0)?.distancia))
        .filter(|d| *d > minimo)
        .collect();
    let menor = l.iter().copied().fold(f64::INFINITY, f64::min);
    let maior = l.iter().copied().fold(0.0, f64::max);
    [menor, maior, l.len() as f64]
}

fn malha(b: &Balcao) -> Malha {
    b.s.cena().objetos[0].malha.clone()
}

#[test]
fn sulco_e_relevo_tem_a_mesma_profundidade_em_toda_a_volta() {
    let mut b = cabeca("pele-sulco");
    let antes = malha(&b);
    let v = volume(&antes);
    let a = b.certo(pedido());
    consta(&a.valores, "contorno em ");
    let sulco = malha(&b);
    let [x, y, n] = fundo(&antes, &sulco, 0.05);
    assert!(n > 100.0, "só {n} pontos no fundo");
    entre(x, 0.38, 0.42);
    entre(y, 0.38, 0.42);
    // A volta da elipse de arcos tem uns 14 mm: largura vezes profundidade vezes ela.
    let tirou = v - volume(&sulco);
    entre(tirou, 0.8 * 0.4 * 12.5, 0.8 * 0.4 * 15.5);
    // O mesmo desenho, para fora.
    let mut b = cabeca("pele-relevo");
    let mut p = pedido();
    p["marca"] = json!("relevo");
    b.certo(p);
    let relevo = malha(&b);
    let [x, y, _] = fundo(&antes, &relevo, 0.05);
    entre(x, 0.38, 0.42);
    entre(y, 0.38, 0.42);
    assert!(volume(&relevo) > v + 3.0);
}

#[test]
fn trocar_a_largura_nao_deixa_marca_da_anterior() {
    let mut b = cabeca("pele-troca");
    b.certo(pedido());
    let troca = |l: f64| json!({"pedido": "trocar", "medida": "contorno_largura", "valor": l});
    b.certo(troca(1.2));
    let mut p = pedido();
    p["largura"] = json!(1.2);
    let mut direto = cabeca("pele-direto");
    direto.certo(p);
    assert!(malha(&direto) == malha(&b));
    // Ida e volta dá a figura do primeiro pedido.
    b.certo(troca(0.8));
    let mut primeiro = cabeca("pele-primeiro");
    primeiro.certo(pedido());
    assert!(malha(&primeiro) == malha(&b));
}

#[test]
fn o_outro_lado_sai_espelhado_com_as_mesmas_medidas() {
    let mut b = cabeca("pele-espelho");
    let mut p = pedido();
    p["espelhar"] = json!("olho esquerdo");
    p["giro"] = json!(15);
    b.certo(p);
    let m = malha(&b);
    let v = volume(&formas::esfera([0.0, 0.0, R], R, 5)) - volume(&m);
    let de_um = |sinal: f64| {
        let l = m.posicoes.iter().map(|p| DVec3::from(p.map(f64::from)));
        let l = l.filter(|p| p.x * sinal > 0.0 && p.distance(DVec3::new(0.0, 0.0, R)) < R - 0.35);
        let (mut a, mut b) = (DVec3::INFINITY, DVec3::NEG_INFINITY);
        l.for_each(|p| {
            let p = DVec3::new(p.x * sinal, p.y, p.z);
            (a, b) = (a.min(p), b.max(p));
        });
        [a, b]
    };
    let (x, y) = (de_um(1.0), de_um(-1.0));
    for k in 0..2 {
        assert!(x[k].distance(y[k]) < 0.3, "{x:?} {y:?}");
    }
    assert!(v > 6.0, "{v}");
    let f = b.s.cena().objetos[0].formula.clone().unwrap();
    assert_eq!(f.passos.len(), 2);
}

#[test]
fn pintura_so_troca_a_cor() {
    let mut b = cabeca("pele-pintura");
    let antes = malha(&b);
    let mut p = pedido();
    p["marca"] = json!("pintura");
    b.negado(p.clone(), "pintura não tem profundidade");
    p.as_object_mut().unwrap().remove("profundidade");
    p["cor"] = json!([0.5, 0.0, 0.0]);
    b.certo(p);
    let c = b.s.cena();
    let m = &c.objetos[0].malha;
    entre(volume(m), volume(&antes) - 0.05, volume(&antes) + 0.05);
    let cor = c
        .materiais
        .iter()
        .position(|m| m.cor == [0.5, 0.0, 0.0, 1.0])
        .unwrap();
    let area: f64 = (0..m.triangulos.len())
        .filter(|&f| usize::from(m.material[f]) == cor)
        .map(|f| {
            let [a, b, c] = m.cantos(f).map(DVec3::from);
            (b - a).cross(c - a).length() / 2.0
        })
        .sum();
    entre(area, 0.8 * 12.5, 0.8 * 15.5);
}

#[test]
fn a_sobrancelha_e_uma_curva_aberta() {
    let mut b = cabeca("pele-aberta");
    let antes = malha(&b);
    b.certo(
        json!({"pedido": "contornar", "em": "olho direito", "marca": "sulco", "largura": 0.8,
        "profundidade": 0.4, "aberta": true, "nome": "sobrancelha", "medidas": {"meia": 3},
        "curva": {"pontos": [{"em": ["0 - meia", 0], "por": [0, 1]}, ["meia", 0]]}}),
    );
    let [x, y, _] = fundo(&antes, &malha(&b), 0.05);
    entre(x, 0.38, 0.42);
    entre(y, 0.38, 0.42);
}

#[test]
fn o_que_nao_cabe_ou_dobra_e_recusado_com_o_lugar() {
    let mut b = cabeca("pele-recusa");
    let mut p = pedido();
    p["comprimento"] = json!(30);
    b.negado(p, "não cabe na área: sai dela em ");
    let mut p = pedido();
    p["x"] = json!(5);
    b.negado(p, "não cabe na área");
    let mut p = pedido();
    p.as_object_mut().unwrap().remove("altura");
    b.negado(p, "diga comprimento e altura, ou a curva");
    let mut p = pedido();
    p.as_object_mut().unwrap().remove("profundidade");
    b.negado(p, "diga a profundidade");
    let mut p = pedido();
    p["em"] = json!("figura inteira");
    assert!(b.pedir(p).map_or(true, |a| a.recusa.is_some()));
    let mut p = pedido();
    p["cor"] = json!([1, 0, 0]);
    b.negado(p, "a cor só vale na pintura");
    let solto = json!({"op": "peca_formula", "nome": "x", "passos": [{"forma": {
        "tipo": "na_pele", "curva": {"circulo": 3}, "largura": 1, "profundidade": 0.4,
        "centro": [0, 0, 0], "normal": [0, 0, 1]}}]});
    recusou(
        b.s.registro
            .chamar_com(
                "peca_formula",
                &{
                    let mut s = solto.clone();
                    s.as_object_mut().unwrap().remove("op");
                    s
                },
                &motor::contrato::Uso::novo(&Config::padrao(), "fdm").unwrap(),
            )
            .and_then(|c| c.aplicar_em(&mut Cena::default(), &[], &motor::onde::Onde::tudo())),
        "só entra numa peça que já existe",
    );
}

#[test]
fn a_linha_curta_vira_o_mesmo_pedido() {
    let mut b = cabeca("pele-linha");
    let s = b.seguir("em \"olho direito\": contornar marca=sulco comprimento=6 altura=3 largura=0.8 profundidade=0.4")
        .unwrap();
    assert_eq!(s.recusa, None);
    let mut c = cabeca("pele-linha-2");
    c.certo(pedido());
    assert!(malha(&b) == malha(&c));
}

/// Pele de escultura tem lasca e tremido mais finos do que a linha: não é dobra.
#[test]
fn pele_aspera_nao_e_dobra() {
    let mut c = Cena::de("Figura", formas::esfera([0.0, 0.0, R], R, 6));
    for (i, p) in c.objetos[0].malha.posicoes.iter_mut().enumerate() {
        let treme = (i * 7919 % 101) as f32 / 101.0 * 0.0016;
        for (k, p) in p.iter_mut().enumerate() {
            let meio = if k == 2 { R as f32 } else { 0.0 };
            *p = meio + (*p - meio) * (1.0 + treme);
        }
    }
    let mut b = com_olhos("pele-aspera", &c);
    let antes = malha(&b);
    let mut p = pedido();
    p["profundidade"] = json!(0.6);
    b.certo(p);
    let [menor, maior, n] = fundo(&antes, &malha(&b), 0.3);
    assert!(n > 100.0 && (menor - 0.6).abs() < 0.02 && (maior - 0.6).abs() < 0.02);
}

/// Uma fresta estreita e funda corta a pele: a volta que a cruza ficaria pela metade.
#[test]
fn a_volta_que_nao_e_uma_pele_so_e_recusada() {
    let cabeca = Obra::de(&formas::esfera([0.0, 0.0, R], R, 6));
    let mut fresta = formas::caixa(60.0, 8.0, 0.1);
    for p in &mut fresta.posicoes {
        p[1] -= 19.0;
        p[2] += 22.7;
    }
    let mut o = combinar(&cabeca, &Obra::de(&fresta), Conta::Subtrair)
        .unwrap()
        .obra;
    o.compactar();
    let mut b = com_olhos("pele-fresta", &Cena::de("Figura", o.malha()));
    b.negado(pedido(), "a pele não é uma só na volta toda: em ");
}

/// A figura mudou por baixo: longe ou bem embaixo do contorno, ele é posto de novo na forma de
/// agora, com a mesma profundidade. Onde não dá mais, é recusado e diz por quê.
#[test]
fn a_figura_que_muda_leva_o_contorno_ou_diz_por_que_nao() {
    let mut b = cabeca("pele-por-baixo");
    b.certo(pedido());
    let puxar = |centro: [f64; 3], vetor: [f64; 3], raio: f64| {
        Plano::ler(&json!({"operacoes": [{"op": "puxar", "zona": "tudo",
            "vetor": vetor, "regiao": {"tipo": "esfera", "centro": centro, "raio": raio}}]}))
        .unwrap()
    };
    for (centro, vetor) in [
        ([0.0, 20.0, 20.0], [0.0, 1.0, 0.0]),
        ([-7.0, -18.6, 22.0], [0.0, -1.0, 0.0]),
    ] {
        let antes = b.s.cena().objetos[0].casca.clone().unwrap().malha;
        let r = b.s.corrigir(&puxar(centro, vetor, 6.0)).unwrap();
        assert_eq!(r.motivos, Vec::<String>::new());
        let o = b.s.cena().objetos[0].clone();
        let pele = o.casca.unwrap().malha;
        assert!(pele != antes && o.formula.is_some());
        let [x, y, n] = fundo(&pele, &o.malha, 0.05);
        assert!(n > 100.0);
        entre(x, 0.38, 0.42);
        entre(y, 0.38, 0.42);
    }
    // Uma ponta fina bem na linha: o sulco deixaria a parede dela fina demais.
    let mut b = cabeca("pele-ponta");
    b.certo(pedido());
    let antes = malha(&b);
    let ponta =
        b.s.corrigir(&puxar([-4.2, -19.0, 22.0], [0.0, -4.0, 0.0], 1.5));
    consta(
        &ponta.unwrap().motivos,
        "afinou a parede: ficou fino demais para imprimir",
    );
    assert!(malha(&b) == antes);
}
