//! Passo 5.7: criar volume. O acerto em mm está em `blender.rs`; aqui, a área, as
//! recusas e o que o Blender não faz igual.

use crate::{
    comum::recusou,
    oficina::{abertos, arestas, caixa, faces, fazer, fazer_em, na_peca, perto, recusas, ruins},
};
use motor::{Cena, Objeto, formas, prontas};
use serde_json::json;

fn cubo() -> Cena {
    Cena::de("Cubo", formas::cubo(10.0))
}

fn chapa() -> Cena {
    Cena::de("Chapa", prontas::grade(10.0, 10.0, [2, 2]))
}

#[test]
fn extrudar_a_chapa_da_uma_caixa_fechada() {
    for (p, volume) in [
        (json!({"mm": 3}), 300.0),
        (json!({"mm": 3, "direcao": "z"}), 300.0),
        (json!({"mm": 3, "direcao": [1, 0, 1]}), 212.13),
        (json!({"mm": 3, "modo": "normal"}), 300.0),
        (json!({"mm": 3, "modo": "cada_face"}), 300.0),
    ] {
        let c = chapa();
        let d = fazer_em(&c, "extrudar", &p, &faces(&c, |_| true)).unwrap();
        let m = &d.objetos[0].malha;
        assert_eq!((abertos(m), ruins(m)), (0, 0), "{p}");
        assert!(
            (m.medir().volume - volume).abs() < 0.01,
            "{p}: {}",
            m.medir().volume
        );
    }
    // Para dentro do cubo, o buraco tem paredes.
    let c = cubo();
    let topo = faces(&c, |p| p.z > 9.9);
    let d = fazer_em(&c, "extrudar", &json!({"mm": -4}), &topo).unwrap();
    assert!((d.objetos[0].malha.medir().volume - 600.0).abs() < 0.01);
    for (p, onde, diz) in [
        (json!({"mm": 0}), &topo, "mm precisa ser diferente de zero"),
        (
            json!({"mm": 1, "modo": "normal", "direcao": "z"}),
            &topo,
            "direcao só vale no modo junto",
        ),
        (
            json!({"mm": 1}),
            &faces(&c, |_| true),
            "a área é uma casca fechada inteira",
        ),
    ] {
        recusou(fazer_em(&c, "extrudar", &p, onde), diz);
    }
    recusas(
        &c,
        &[
            (
                "extrudar",
                json!({"mm": 1}),
                "a área é uma casca fechada inteira",
            ),
            ("extrudar", json!({"mm": 900}), "fora do limite"),
        ],
    );
}

#[test]
fn inserir_face_recua_a_borda() {
    let c = cubo();
    let topo = faces(&c, |p| p.z > 9.9);
    let d = fazer_em(&c, "inserir_face", &json!({"mm": 2}), &topo).unwrap();
    let m = &d.objetos[0].malha;
    assert_eq!((m.posicoes.len(), abertos(m), ruins(m)), (12, 0, 0));
    assert!((m.medir().area - 600.0).abs() < 1e-3);
    recusou(fazer_em(&c, "inserir_face", &json!({"mm": 6}), &topo), "mm");
    recusou(
        fazer_em(&c, "inserir_face", &json!({"mm": 1}), &faces(&c, |_| true)),
        "a área é uma casca fechada inteira",
    );
    recusas(
        &c,
        &[
            ("inserir_face", json!({"mm": 1}), "diga a área"),
            ("inserir_face", json!({"mm": 0}), "fora do limite"),
        ],
    );
}

#[test]
fn chanfrar_tira_a_quina_e_conhece_o_tamanho() {
    let c = cubo();
    let d = fazer(&c, "chanfrar", &json!({"mm": 1})).unwrap();
    let m = &d.objetos[0].malha;
    assert_eq!((abertos(m), ruins(m)), (0, 0));
    perto(caixa(&d, 0)[1], [5.0, 5.0, 10.0]);
    // Doze prismas saem, e nos cantos eles se cruzam.
    let v = m.medir().volume;
    assert!((940.0..950.0).contains(&v), "{v}");
    let quina = arestas(&c, |p| p.z > 9.9 && p.x > 4.9);
    let d = fazer_em(&c, "chanfrar", &json!({"mm": 2}), &quina).unwrap();
    assert!((d.objetos[0].malha.medir().volume - 980.0).abs() < 0.01);
    recusou(
        fazer(&c, "chanfrar", &json!({"mm": 6})),
        "um chanfro de 6 mm não cabe nesta aresta",
    );
    recusou(fazer(&chapa(), "chanfrar", &json!({"mm": 1})), "não há");
    let c = chapa();
    recusou(
        fazer_em(
            &c,
            "chanfrar",
            &json!({"mm": 1}),
            &arestas(&c, |p| p.x < -4.9),
        ),
        "há aresta aberta",
    );
    let mut c = cubo();
    c.objetos[0].malha.triangulos[0].swap(0, 1);
    recusou(
        fazer_em(&c, "chanfrar", &json!({"mm": 1}), &arestas(&c, |_| true)),
        "normais antes de chanfrar",
    );
}

#[test]
fn espessura_fecha_a_chapa() {
    for para in ["dentro", "fora", "meio"] {
        let d = fazer(&chapa(), "dar_espessura", &json!({"mm": 2, "para": para})).unwrap();
        let m = &d.objetos[0].malha;
        assert_eq!((abertos(m), ruins(m)), (0, 0), "{para}");
        assert!((m.medir().volume - 200.0).abs() < 0.01, "{para}");
    }
    let c = chapa();
    recusou(
        fazer_em(
            &c,
            "dar_espessura",
            &json!({"mm": 1}),
            &faces(&c, |p| p.x > 0.0),
        ),
        "vale para a peça inteira",
    );
    recusas(&c, &[("dar_espessura", json!({"mm": 0}), "fora do limite")]);
}

#[test]
fn ligar_preencher_e_cobrir() {
    // Duas argolas de tamanhos e lados diferentes, uma em cima da outra.
    let mut alto = prontas::circulo(5.0, 16);
    alto.posicoes.iter_mut().for_each(|p| p[2] = 8.0);
    let mut baixo = prontas::circulo(3.0, 9);
    baixo.triangulos.iter_mut().for_each(|t| t.swap(0, 1));
    let duas = Cena::de("Argolas", formas::juntar(&[baixo, alto]));
    let d = fazer(&duas, "ligar_bordas", &json!({})).unwrap();
    let m = &d.objetos[0].malha;
    assert_eq!((abertos(m), ruins(m)), (0, 0));
    assert!(m.medir().volume > 300.0, "{}", m.medir().volume);
    recusou(fazer(&chapa(), "ligar_bordas", &json!({})), "borda");
    recusou(fazer(&cubo(), "ligar_bordas", &json!({})), "borda");

    let furada = Cena::de("Bola", formas::malha_furada());
    let d = fazer(&furada, "preencher", &json!({})).unwrap();
    assert_eq!(abertos(&d.objetos[0].malha), 0);
    recusou(
        fazer(&cubo(), "preencher", &json!({})),
        "não há borda aberta inteira dentro da área",
    );

    let mut c = cubo();
    let mut b = Objeto::novo("Outro", formas::cubo(4.0));
    b.posicao = [20.0, 0.0, 0.0];
    c.objetos.push(b);
    let d = fazer(&c, "envoltoria", &json!({"nome": "Casco"})).unwrap();
    assert_eq!((d.objetos.len(), d.objetos[2].nome.as_str()), (3, "Casco"));
    let v = d.objetos[2].malha.medir();
    assert!(v.volume > 1064.0 && abertos(&d.objetos[2].malha) == 0);
    let so = na_peca(&c, "Outro", "envoltoria", &json!({"no_lugar": true})).unwrap();
    assert!((so.objetos[1].malha.medir().volume - 64.0).abs() < 1e-3);
    recusou(
        fazer(&c, "envoltoria", &json!({"no_lugar": true})),
        "no_lugar troca uma peça inteira",
    );
    recusou(fazer(&chapa(), "envoltoria", &json!({})), "no mesmo plano");
}
