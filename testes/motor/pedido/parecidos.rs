//! Itens 8.59, 8.62, 8.78 e 8.84: igualar, aumentar, ir para um ponto, voltar uma área para
//! como era numa versão, e consertar o que passa numa condição.

use crate::{
    comum::{Pasta, VERMELHO, boneco_pintado, consta, recusou},
    pedir::Balcao,
    problemas::estragada,
};
use motor::{
    Cena,
    camadas::Config,
    formas,
    regiao::{Forma, Regiao, Regioes},
};

const LUGARES: [(&str, [f64; 3]); 3] = [
    ("olho direito", [-7.5, -12.0, 20.0]),
    ("olho esquerdo", [7.5, -12.0, 20.0]),
    ("nuca", [0.0, 14.0, 20.0]),
];

/// Uma bola de raio 15 com dois olhos e uma nuca marcados.
fn bola(nome: &str) -> Balcao {
    let regioes: Regioes = LUGARES
        .into_iter()
        .map(|(n, centro)| {
            (
                n.to_owned(),
                Regiao::nova(Forma::Esfera { centro, raio: 4.0 }),
            )
        })
        .collect();
    let c = Cena::de("Figura", formas::esfera([0.0, 0.0, 15.0], 15.0, 5));
    Balcao::com(Pasta::nova(nome), &c, &Config::padrao(), &regioes)
}

/// Até onde a superfície vai, do meio da bola, perto do lugar com esse nome.
fn longe(b: &Balcao, nome: &str) -> f64 {
    let c = LUGARES.iter().find(|x| x.0 == nome).unwrap().1;
    let d = |a: [f64; 3], b: [f64; 3]| {
        a.iter()
            .zip(b)
            .map(|(a, b)| (a - b).powi(2))
            .sum::<f64>()
            .sqrt()
    };
    let l = b.s.cena().malhas().flat_map(|m| m.posicoes.clone());
    l.map(|p| p.map(f64::from))
        .filter(|p| d(*p, c) < 3.0)
        .map(|p| d(p, [0.0, 0.0, 15.0]))
        .fold(0.0, f64::max)
}

#[track_caller]
fn faz(b: &mut Balcao, linha: &str) -> Vec<String> {
    let r = b.seguir(linha).unwrap_or_else(|e| panic!("{linha}: {e}"));
    assert_eq!(r.recusa, None, "{linha}");
    r.passos.into_iter().flat_map(|p| p.valores).collect()
}

#[track_caller]
fn nega(b: &mut Balcao, linha: &str, motivo: &str) -> Vec<String> {
    let r = b.seguir(linha).unwrap_or_else(|e| panic!("{linha}: {e}"));
    let r = r.recusa.unwrap_or_else(|| panic!("devia recusar {linha}"));
    assert!(r.motivo.contains(motivo), "esperava {motivo}: {r:?}");
    r.saidas
}

#[test]
fn um_olho_fica_igual_ao_outro() {
    let mut b = bola("parecidos-olho");
    nega(
        &mut b,
        "em \"olho direito\": igual a \"olho esquerdo\"",
        "já têm a mesma forma",
    );
    faz(&mut b, "em \"olho esquerdo\": inflar mm=1");
    let (era, modelo) = (longe(&b, "olho direito"), longe(&b, "olho esquerdo"));
    assert!((era - 15.0).abs() < 0.05 && modelo > 15.8, "{era} {modelo}");
    let l = faz(&mut b, "em \"olho direito\": igual a \"olho esquerdo\"");
    consta(&l, "achado pelas duas áreas");
    consta(&l, "só a forma");
    let ficou = longe(&b, "olho direito");
    assert!((ficou - modelo).abs() < 0.15, "{ficou} e {modelo}");
    assert!((longe(&b, "olho esquerdo") - modelo).abs() < 1e-6);
}

#[test]
fn valor_forte_demais_oferece_um_menor_que_passa() {
    let mut b = Balcao::do_boneco("parecidos-forte");
    for linha in [
        "em \"braço direito\": escalar fator=0.1",
        "em \"braço direito\": aumentar -90%",
    ] {
        let saidas = nega(&mut b, linha, "afinou a parede");
        consta(&saidas, "aceitando parede");
    }
    nega(
        &mut b,
        "em \"cabelo\": ir para 0,0,27",
        "já está nesse lugar",
    );
}

#[test]
fn a_cor_vai_junto_quando_se_pede() {
    let mut c = boneco_pintado();
    let m = &mut c.objetos[0].malha;
    for f in 0..m.triangulos.len() {
        if m.cantos(f).iter().all(|p| p[0] > 14.0) {
            m.material[f] = 1;
        }
    }
    let caixa = |min, max| Regiao::nova(Forma::Caixa { min, max });
    let regioes = Regioes::from([
        (
            "luva".to_owned(),
            caixa([13.5, -5.0, 13.0], [25.0, 5.0, 20.0]),
        ),
        (
            "mão nua".to_owned(),
            caixa([-25.0, -5.0, 13.0], [-13.5, 5.0, 20.0]),
        ),
    ]);
    let mut b = Balcao::com(
        Pasta::nova("parecidos-cor"),
        &c,
        &Config::padrao(),
        &regioes,
    );
    let l = faz(&mut b, "em \"mão nua\": igual a \"luva\" com cor");
    consta(&l, "com a cor");
    let c = b.s.cena();
    let m = &c.objetos[0].malha;
    let vermelhas = |lado: f64| {
        let l = (0..m.triangulos.len()).filter(|&f| m.cantos(f).iter().all(|p| p[0] * lado > 14.0));
        let l: Vec<_> = l
            .map(|f| c.materiais[usize::from(m.material[f])].cor)
            .collect();
        (l.iter().filter(|c| **c == VERMELHO).count(), l.len())
    };
    let (a, todas) = vermelhas(-1.0);
    assert!(a == todas && todas > 50, "{a} de {todas}");
    assert_eq!(vermelhas(1.0), (a, todas));
}

#[test]
fn areas_diferentes_demais_nao_viram_espelho() {
    let c = boneco_pintado();
    let caixa = |min, max| Regiao::nova(Forma::Caixa { min, max });
    let regioes = Regioes::from([
        (
            "luva".to_owned(),
            caixa([13.5, -5.0, 13.0], [25.0, 5.0, 20.0]),
        ),
        (
            "resto".to_owned(),
            caixa([-24.5, -5.0, -1.0], [12.5, 5.0, 28.0]),
        ),
    ]);
    let mut b = Balcao::com(
        Pasta::nova("parecidos-nao"),
        &c,
        &Config::padrao(),
        &regioes,
    );
    nega(
        &mut b,
        "em \"luva\": igual a \"resto\"",
        "diferentes demais",
    );
}

#[test]
fn aumentar_em_porcentagem_e_em_mm() {
    let mut b = bola("parecidos-aumentar");
    let l = faz(&mut b, "em \"nuca\": aumentar 0.5mm");
    consta(&l, "0.5 mm para fora");
    let alto = longe(&b, "nuca");
    assert!((alto - 15.5).abs() < 0.05, "{alto}");
    let l = faz(&mut b, "em \"olho direito\": aumentar 10%");
    consta(&l, "10%");
    faz(&mut b, "em \"nuca\": aumentar -0.5 mm");
    assert!(longe(&b, "nuca") < 15.1);
    nega(&mut b, "em \"nuca\": aumentar 0%", "diga quanto");
}

/// Quem mexe num ponto fica sabendo de que parte ele é.
#[test]
fn mexer_num_ponto_diz_que_parte_muda() {
    let mut b = Balcao::do_boneco("parecidos-parte");
    let [x, y, z] = b.s.cena().objetos[0].malha.posicoes[0];
    let r = b.seguir(&format!(
        "em ponto {x},{y},{z}: mover z=0.05 aceitando parede \"teste\""
    ));
    let r = r.unwrap();
    assert_eq!(r.recusa, None);
    consta(&r.notas, "; muda a parte ");
    let r = b.seguir("em ponto 0,0,90: mover z=0.2").unwrap();
    assert!(r.recusa.unwrap().motivo.contains("não há nada nesse ponto"));
}

#[test]
fn um_vertice_ou_o_meio_vai_para_o_ponto() {
    let mut b = bola("parecidos-ponto");
    let i = 7;
    let era = b.s.cena().objetos[0].malha.posicoes[i].map(f64::from);
    let v = b.s.trabalho.estado.atual.clone();
    let [x, y, z] = [era[0] * 1.01, era[1] * 1.01, era[2] + 0.1].map(|v| (v * 1e4).round() / 1e4);
    let l = faz(
        &mut b,
        &format!("em vértice {i} de {v}: ir para {x},{y},{z}"),
    );
    consta(&l, "estava em");
    let agora = b.s.cena().objetos[0].malha.posicoes[i].map(f64::from);
    for (a, b) in agora.iter().zip([x, y, z]) {
        assert!((a - b).abs() < 1e-3, "{agora:?}");
    }
    faz(&mut b, "em \"nuca\": ir para 0,14.5,20");
    assert!(longe(&b, "nuca") > 15.2);
    let fora = b.seguir("em bola 90,0,0 raio 1: ir para 0,0,0").unwrap();
    assert!(fora.recusa.is_some());
}

#[test]
fn so_a_area_volta_para_como_era() {
    let mut b = bola("parecidos-como");
    let velha = b.s.trabalho.estado.atual.clone();
    faz(
        &mut b,
        "em \"nuca\": inflar mm=1; em \"olho direito\": inflar mm=1",
    );
    b.s.gravar(None).unwrap();
    let olho = longe(&b, "olho direito");
    let l = faz(&mut b, &format!("em \"nuca\": como em {velha}"));
    consta(&l, &format!("como na {velha}"));
    assert!((longe(&b, "nuca") - 15.0).abs() < 0.05);
    assert!((longe(&b, "olho direito") - olho).abs() < 1e-6);
    nega(
        &mut b,
        &format!("em \"nuca\": como em {velha}"),
        "já está como na",
    );
    nega(&mut b, "em \"nuca\": como em v99", "não existe");
}

#[test]
fn consertar_por_condicao_mostra_a_lista_antes() {
    let mut b = Balcao::novo("parecidos-onde", &Cena::de("Figura", estragada()));
    let l = nega(
        &mut b,
        "consertar problemas onde peca = \"Figura\"",
        "É isso mesmo?",
    );
    assert!(l[0].starts_with("quais=P"), "{l:?}");
    nega(
        &mut b,
        "consertar problemas onde peca = \"Outra\"",
        "nenhum problema passa",
    );
    recusou(b.seguir("consertar problemas onde"), "");
    // Ensaiando, não há o que perguntar.
    let r = b
        .seguir("simular consertar problemas onde peca = \"Figura\"")
        .unwrap();
    let motivo = r.recusa.map(|r| r.motivo).unwrap_or_default();
    assert!(!motivo.contains("É isso mesmo?"), "{motivo}");
}
