//! Passo 5.12: os modificadores de forma. As contas batem com o Blender em `blender.rs`;
//! aqui, a área, a pintura e as recusas.

use crate::{
    comum::{Pasta, recusou},
    oficina::{abertos, caixa, faces, fazer, fazer_em, na_peca, perto, recusas, ruins},
};
use motor::{Cena, Imagem, Malha, Objeto, formas, prontas};
use serde_json::{Value, json};

fn cubo() -> Cena {
    Cena::de("Cubo", formas::cubo(10.0))
}

fn chapa(n: u32) -> Cena {
    Cena::de("Chapa", prontas::grade(10.0, 10.0, [n, n]))
}

/// Coluna de 4 × 4 × 20 mm, cortada em muitos andares.
fn coluna() -> Cena {
    let c = Cena::de("Coluna", formas::caixa(4.0, 4.0, 20.0));
    fazer(&c, "subdividir", &json!({"vezes": 4})).unwrap()
}

fn volume(c: &Cena) -> f64 {
    c.objetos[0].malha.medir().volume
}

#[test]
fn espelho_cola_no_plano_e_deixa_o_resto() {
    // Meio cubo aberto no plano vira o cubo inteiro, fechado.
    let p = json!({"plano": {"ponto": [0, 0, 0], "normal": [1, 0, 0]}, "tirar": "cima", "tampar": false});
    let meio = fazer(&cubo(), "cortar_plano", &p).unwrap();
    let d = fazer(&meio, "espelho", &json!({"plano_x": 0})).unwrap();
    let m = &d.objetos[0].malha;
    assert_eq!((abertos(m), ruins(m)), (0, 0));
    assert!((volume(&d) - 1000.0).abs() < 1e-3);
    let em_y = json!({"plano": {"ponto": [0, 10, 0], "normal": [0, 1, 0]}});
    let d = fazer(&cubo(), "espelho", &em_y).unwrap();
    perto(caixa(&d, 0)[1], [5.0, 25.0, 10.0]);
    recusas(
        &cubo(),
        &[("espelho", json!({}), "plano_x ou plano, um só")],
    );
    recusou(
        fazer_em(
            &cubo(),
            "espelho",
            &json!({"plano_x": 0}),
            &faces(&cubo(), |p| p.z > 9.9),
        ),
        "isto vale para a peça inteira",
    );
}

#[test]
fn repetir_em_linha_e_em_roda() {
    let d = fazer(
        &cubo(),
        "repetir",
        &json!({"vezes": 3, "passo": [12, 0, 0]}),
    )
    .unwrap();
    assert!((volume(&d) - 3000.0).abs() < 0.01);
    perto(caixa(&d, 0)[1], [29.0, 5.0, 10.0]);
    let mut c = cubo();
    c.objetos[0].posicao = [20.0, 0.0, 0.0];
    let d = fazer(
        &c,
        "repetir",
        &json!({"vezes": 4, "graus": 90, "eixo": "z"}),
    )
    .unwrap();
    perto(caixa(&d, 0)[0], [-25.0, -25.0, 0.0]);
    perto(caixa(&d, 0)[1], [25.0, 25.0, 10.0]);
    recusas(
        &cubo(),
        &[
            ("repetir", json!({"vezes": 3}), "diga passo ou graus"),
            (
                "repetir",
                json!({"vezes": 0, "passo": [1, 0, 0]}),
                "fora do limite",
            ),
        ],
    );
}

#[test]
fn subdividir_liso_arredonda_e_leva_a_textura() {
    let mut c = crate::comum::boneco_pintado();
    let m = &mut c.objetos[0].malha;
    m.uv = vec![[[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]; m.triangulos.len()];
    let d = fazer(&c, "subdividir_liso", &json!({"niveis": 1})).unwrap();
    let (a, b) = (&c.objetos[0].malha, &d.objetos[0].malha);
    assert_eq!(b.uv.len(), b.triangulos.len());
    assert_eq!(b.material.len(), b.triangulos.len());
    assert_eq!((abertos(b), ruins(b)), (0, 0));
    assert!(b.medir().volume < a.medir().volume && b.medir().volume > a.medir().volume * 0.9);
    recusas(
        &c,
        &[("subdividir_liso", json!({"niveis": 9}), "fora do limite")],
    );
    let grande = Cena::de("Bola", formas::esfera([0.0; 3], 10.0, 6));
    recusou(
        fazer(&grande, "subdividir_liso", &json!({"niveis": 4})),
        "o limite é",
    );
}

#[test]
fn deslocar_por_imagem_do_modelo_e_do_arquivo() {
    // Metade preta, metade branca.
    let p = Pasta::nova("tons");
    let i = image::GrayImage::from_fn(8, 8, |x, _| image::Luma([if x < 4 { 0 } else { 255 }]));
    let a = p.0.join("tons.png");
    i.save(&a).unwrap();
    let c = chapa(8);
    let alto = |d: &Cena, x: f32| -> f32 {
        let l = &d.objetos[0].malha.posicoes;
        l.iter()
            .find(|p| (p[0] - x).abs() < 1e-3 && p[1].abs() < 1e-3)
            .unwrap()[2]
    };
    let pede = |por: &str| json!({"imagem": a, "mm": 2, "por": por});
    let d = fazer(&c, "deslocar_por_imagem", &pede("z")).unwrap();
    assert!(alto(&d, -2.5).abs() < 1e-4 && (alto(&d, 2.5) - 2.0).abs() < 1e-4);
    let mut com = c.clone();
    com.imagens.push(Imagem {
        nome: "relevo".into(),
        dados: std::fs::read(&a).unwrap(),
    });
    let nome = json!({"imagem": "relevo", "mm": 2, "por": "z", "tom_parado": 1});
    let d = fazer(&com, "deslocar_por_imagem", &nome).unwrap();
    assert!((alto(&d, -2.5) + 2.0).abs() < 1e-4 && alto(&d, 2.5).abs() < 1e-4);
    for por in ["x", "y"] {
        assert!(fazer(&cubo(), "deslocar_por_imagem", &pede(por)).is_ok());
    }
    recusas(
        &com,
        &[
            ("deslocar_por_imagem", pede("uv"), "Chapa não tem UV"),
            (
                "deslocar_por_imagem",
                json!({"imagem": "nada", "mm": 1}),
                "Imagens do modelo: relevo",
            ),
            (
                "deslocar_por_imagem",
                json!({"imagem": "relevo", "mm": 90}),
                "fora do limite",
            ),
        ],
    );
    let falsa = p.com("falsa.png", b"isto nao e imagem");
    recusou(
        fazer(
            &c,
            "deslocar_por_imagem",
            &json!({"imagem": falsa, "mm": 1}),
        ),
        "falsa.png",
    );
}

#[test]
fn projetar_encosta_na_outra_peca() {
    let mut c = chapa(6);
    c.objetos[0].posicao = [0.0, 0.0, 14.0];
    c.objetos
        .push(Objeto::novo("Bola", formas::esfera([0.0; 3], 10.0, 4)));
    let cai = |p: Value| na_peca(&c, "Chapa", "projetar", &p);
    for p in [
        json!({"em": "Bola", "folga_mm": 0.2, "max_mm": 20}),
        json!({"em": "Bola", "folga_mm": 0.2, "max_mm": 20, "direcao": [0, 0, -1]}),
    ] {
        let d = cai(p).unwrap();
        for p in &d.malha_no_lugar(0).posicoes {
            let r = glam::DVec3::from(p.map(f64::from)).length();
            assert!((r - 10.2).abs() < 0.1, "{r}");
        }
    }
    recusou(
        cai(json!({"em": "Chapa"})),
        "não pode ser projetada nela mesma",
    );
    recusou(
        cai(json!({"em": "Bola", "max_mm": 1})),
        "está a mais de 1 mm",
    );
    recusou(cai(json!({"em": "Pé"})), "Pé");
}

#[test]
fn gaiola_torcer_afunilar_e_dobrar_numa_area() {
    let c = coluna();
    let regiao = json!({"tipo": "caixa", "min": [-5, -5, 12], "max": [5, 5, 21], "borda": 2});
    let pe = |d: &Cena| {
        let l = c.objetos[0]
            .malha
            .posicoes
            .iter()
            .zip(&d.objetos[0].malha.posicoes);
        assert!(
            l.filter(|x| x.0[2] < 9.9).all(|(a, b)| a == b),
            "o pé não se mexe"
        );
        assert_ne!(c, *d);
    };
    let mover = json!([{"qual": [0, 0, 1], "mm": [-1, 0, 0]}]);
    for (op, p) in [
        ("gaiola", json!({"mover": mover, "regiao": regiao})),
        ("torcer", json!({"graus": 40, "regiao": regiao})),
        ("afunilar", json!({"fator": 0.5, "regiao": regiao})),
        (
            "dobrar",
            json!({"graus": 20, "eixo": "z", "para": "x", "regiao": regiao}),
        ),
    ] {
        pe(&fazer(&c, op, &p).unwrap());
    }
    // Torcer não muda o volume; afunilar pela metade tira 5/12 dele.
    let v = volume(&fazer(&c, "torcer", &json!({"graus": 30, "centro": "meio"})).unwrap());
    assert!((v - 320.0).abs() < 2.0, "{v}");
    let v = volume(&fazer(&c, "afunilar", &json!({"fator": 0.5})).unwrap());
    assert!((v - 320.0 * 7.0 / 12.0).abs() < 0.5, "{v}");
    let v = volume(
        &fazer(
            &c,
            "dobrar",
            &json!({"graus": 90, "eixo": "z", "para": "x"}),
        )
        .unwrap(),
    );
    assert!((v - 320.0).abs() < 3.0, "{v}");
    recusas(
        &c,
        &[
            (
                "gaiola",
                json!({"mover": [{"qual": [0, 0, 2], "mm": [1, 0, 0]}]}),
                "a gaiola tem 2×2×2 pontos",
            ),
            (
                "gaiola",
                json!({"mover": []}),
                "precisa ter de 1 a 4096 itens",
            ),
            ("torcer", json!({"graus": 9999}), "fora do limite"),
            ("afunilar", json!({"fator": -1}), "fora do limite"),
            (
                "dobrar",
                json!({"graus": 0, "para": "x"}),
                "graus precisa ser diferente de zero",
            ),
            (
                "dobrar",
                json!({"graus": 10, "eixo": "z", "para": "z"}),
                "para precisa ser de lado",
            ),
            (
                "dobrar",
                json!({"graus": 359, "eixo": "x", "para": "z"}),
                "a peça é grossa demais",
            ),
        ],
    );
    recusou(
        fazer(&chapa(2), "torcer", &json!({"graus": 10})),
        "a peça não tem comprimento nesse eixo",
    );
}

#[test]
fn seguir_curva_leva_a_peca_pelo_caminho() {
    let c = coluna();
    let reta = json!({"curva": [[0, 0, 0], [30, 0, 0]], "eixo": "z"});
    let d = fazer(&c, "seguir_curva", &reta).unwrap();
    let [a, b] = caixa(&d, 0);
    assert!((b[0] - a[0] - 20.0).abs() < 1e-3 && (volume(&d) - 320.0).abs() < 0.01);
    let estica = json!({"curva": [[0, 0, 0], [30, 0, 0]], "eixo": "z", "esticar": true});
    let [a, b] = caixa(&fazer(&c, "seguir_curva", &estica).unwrap(), 0);
    assert!((b[0] - a[0] - 30.0).abs() < 1e-3);
    recusas(
        &c,
        &[
            (
                "seguir_curva",
                json!({"curva": [[0, 0, 0], [0, 0, 0]]}),
                "dois pontos diferentes",
            ),
            (
                "seguir_curva",
                json!({"curva": [[0, 0, 0], [30, 0, 0], [0, 0, 0]], "eixo": "z"}),
                "a curva volta sobre si mesma",
            ),
            (
                "seguir_curva",
                json!({"curva": [[0, 0, 0], [5, 0, 0]], "eixo": "z"}),
                "aumente a curva ou use esticar",
            ),
        ],
    );
    assert_ne!(Malha::default(), d.objetos[0].malha);
}
