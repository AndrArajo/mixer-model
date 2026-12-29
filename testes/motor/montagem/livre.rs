//! Etapa 7.5: a zona livre vale para toda operação, e quem já estava nela não é culpado.

use crate::{
    comum::{Pasta, consta, recusou},
    entre::em,
    versoes::ficha,
};
use motor::{Cena, Objeto, formas, livre::Livre, plano::Plano, sessao::Sessao, trabalho::Trabalho};
use serde_json::{Value, json};

/// Um bloco, e outro a 2 mm dele.
fn sessao(p: &Pasta, livre: Value) -> Sessao {
    let mut c = Cena::de("oculos", formas::cubo(10.0));
    let cabelo = em(formas::cubo(10.0), [12.0, 0.0, 0.0]);
    c.objetos.push(Objeto::novo("cabelo", cabelo));
    let t = Trabalho::criar(&p.0.join("t"), ficha(), &c).unwrap();
    let l: Livre = serde_json::from_value(livre).unwrap();
    t.deixar_livre("vao", Some(l)).unwrap();
    assert!(t.livres().unwrap().contains_key("vao"));
    Sessao::abrir(t).unwrap()
}

/// O que recusou o `cabelo` andar `x` mm na direção do `oculos`.
fn andar(s: &mut Sessao, x: f64) -> Vec<String> {
    let plano = json!({"operacoes": [{"op": "transformar", "objeto": "cabelo",
        "mover": [x, 0, 0], "zona": "tudo"}]});
    let r = s.corrigir(&Plano::ler(&plano).unwrap()).unwrap();
    r.motivos
}

#[test]
fn forma_no_espaco_recusa_o_que_entra_nela() {
    let p = Pasta::nova("livre-forma");
    let zona = json!({"caixa": [[5.0, -10, -1], [6.5, 10, 20]]});
    let mut s = sessao(&p, json!({"de": zona, "motivo": "vão do óculos"}));
    consta(
        &andar(&mut s, -1.0),
        "invadiu a zona livre vao (vão do óculos)",
    );
    let l = andar(&mut s, -0.4);
    assert!(!l.iter().any(|m| m.contains("zona livre")), "{l:?}");
}

#[test]
fn medida_em_volta_de_uma_area() {
    let p = Pasta::nova("livre-area");
    let area = json!({"caixa": [[-6, -6, -1], [5.5, 6, 11]]});
    let l = json!({"de": {"tipo": "pontos", "pontos": [[5, 0, 5]], "tolerancia": 7.1},
        "distancia_mm": 1.5, "pecas": ["cabelo"]});
    let mut s = sessao(&p, l);
    consta(&andar(&mut s, -1.0), "invadiu a zona livre vao");
    let l = andar(&mut s, -0.3);
    assert!(!l.iter().any(|m| m.contains("zona livre")), "{l:?}");
    // Uma forma com distância cresce esse tanto para fora.
    let p = Pasta::nova("livre-dist");
    let mut s = sessao(&p, json!({"de": area, "distancia_mm": 1.0}));
    consta(&andar(&mut s, -0.8), "mm a mais do que pode");
}

#[test]
fn so_vale_para_as_pecas_ditas_e_da_para_tirar() {
    let p = Pasta::nova("livre-pecas");
    let zona = json!({"centro": [6, 0, 5], "raio": 0.8});
    let mut s = sessao(&p, json!({"de": zona, "pecas": ["oculos"]}));
    let l = andar(&mut s, -1.0);
    assert!(!l.iter().any(|m| m.contains("zona livre")), "{l:?}");
    s.trabalho.deixar_livre("vao", None).unwrap();
    assert!(s.trabalho.livres().unwrap().is_empty());
    recusou(s.trabalho.deixar_livre("vao", None), "vao");
}

#[test]
fn livre_sem_medida_so_serve_em_forma_cheia() {
    let ler = |v: Value| serde_json::from_value::<Livre>(v).unwrap();
    recusou(ler(json!({"de": "rosto"})).verificar(), "diga distancia_mm");
    recusou(
        ler(json!({"de": "rosto", "distancia_mm": 200})).verificar(),
        "de 0 a 100",
    );
    assert!(
        ler(json!({"de": {"centro": [0, 0, 0], "raio": 2}}))
            .verificar()
            .is_ok()
    );
    let l = ler(json!({"de": {"area": "cabelo - gola"}, "distancia_mm": 0.5}));
    let volta: Livre = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
    assert_eq!(l, volta);
    assert!(serde_json::from_value::<Livre>(json!({"de": 5})).is_err());
}
