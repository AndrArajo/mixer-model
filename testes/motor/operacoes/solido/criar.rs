//! Passo 5.6: formas prontas.

use crate::{
    comum::recusou,
    oficina::{abertos, caixa, fazer, perto, recusas, ruins},
};
use motor::Cena;
use serde_json::{Value, json};
use std::f64::consts::PI;

fn criar(forma: Value) -> Result<Cena, String> {
    fazer(&Cena::default(), "criar", &json!({"forma": forma}))
}

/// As de volume fecham, olham para fora e têm o volume da conta.
#[test]
fn cada_forma_fecha_e_tem_a_medida() {
    for (forma, nome, volume, folga) in [
        (
            json!({"tipo": "cubo", "lados": [2, 3, 4]}),
            "Cubo",
            24.0,
            1e-4,
        ),
        (
            json!({"tipo": "esfera", "raio": 5, "lados": 96, "aneis": 64}),
            "Esfera",
            523.6,
            1.0,
        ),
        (
            json!({"tipo": "icosfera", "raio": 5, "divisoes": 5}),
            "Icosfera",
            523.6,
            2.0,
        ),
        (
            json!({"tipo": "cilindro", "raio": 2, "altura": 10, "lados": 200}),
            "Cilindro",
            125.66,
            0.1,
        ),
        (
            json!({"tipo": "cone", "raio": 3, "altura": 10, "lados": 200}),
            "Cone",
            94.25,
            0.1,
        ),
        (
            json!({"tipo": "cone", "raio": 0, "raio_topo": 3, "altura": 10, "lados": 200}),
            "Cone",
            94.25,
            0.1,
        ),
        (
            json!({"tipo": "anel", "raio": 10, "tubo": 2, "lados": 200, "lados_do_tubo": 100}),
            "Anel",
            80.0 * PI * PI,
            1.0,
        ),
    ] {
        let c = criar(forma.clone()).unwrap();
        let (o, m) = (&c.objetos[0], &c.objetos[0].malha);
        assert_eq!((o.nome.as_str(), abertos(m)), (nome, 0), "{forma}");
        assert!(
            (m.medir().volume - volume).abs() < folga,
            "{forma}: {}",
            m.medir().volume
        );
        assert!(m.medir().minimo[2].abs() < 1e-5, "{forma} fora do chão");
        assert_eq!(ruins(m), 0, "{forma}");
    }
    for (forma, triangulos) in [
        (json!({"tipo": "plano", "lado": 4}), 2),
        (
            json!({"tipo": "grade", "lados": [4, 6], "divisoes": [2, 3]}),
            12,
        ),
        (json!({"tipo": "circulo", "raio": 3, "lados": 10}), 10),
    ] {
        let m = &criar(forma.clone()).unwrap().objetos[0].malha;
        assert_eq!(m.triangulos.len(), triangulos, "{forma}");
        assert!(
            m.normais_das_faces().iter().all(|n| n[2] > 0.999),
            "{forma}"
        );
    }
}

#[test]
fn tubo_segue_a_linha_e_texto_tem_relevo() {
    let reto = json!({"tipo": "tubo", "pontos": [[0, 0, 0], [0, 0, 5], [0, 0, 10]], "raio": 1, "lados": 64});
    let v = criar(reto).unwrap().objetos[0].malha.medir().volume;
    assert!((v - 10.0 * PI).abs() < 0.1, "{v}");
    let volta = json!({"tipo": "tubo", "pontos": [[0, 0, 0], [20, 0, 0], [20, 20, 0], [0, 20, 0]],
                       "raio": 1, "volta": true});
    let c = criar(volta).unwrap();
    assert_eq!(abertos(&c.objetos[0].malha), 0);
    assert_eq!(ruins(&c.objetos[0].malha), 0);

    let c =
        criar(json!({"tipo": "texto", "texto": "Olá 8", "altura": 10, "espessura": 2})).unwrap();
    let m = &c.objetos[0].malha;
    assert_eq!((abertos(m), ruins(m)), (0, 0));
    let d = m.medir();
    assert!(d.volume > 0.0 && (d.maximo[2] - d.minimo[2] - 2.0).abs() < 1e-4);
}

#[test]
fn o_lugar_o_nome_e_a_pintura() {
    let mut c = crate::comum::boneco_pintado();
    let p = json!({"forma": {"tipo": "cubo", "lados": [2, 2, 2]}, "posicao": [30, 0, 5], "nome": "Figura"});
    let d = fazer(&c, "criar", &p).unwrap();
    assert_eq!(d.objetos[1].nome, "Figura.001");
    perto(caixa(&d, 1)[0], [29.0, -1.0, 5.0]);
    let m = d.objetos[1].malha.material[0] as usize;
    assert_eq!(d.materiais[m].nome, "neutro");
    c.materiais.clear();
    c.objetos[0].malha.material.clear();
    assert!(
        fazer(&c, "criar", &p).unwrap().objetos[1]
            .malha
            .material
            .is_empty()
    );
}

#[test]
fn recusa_a_forma_que_nao_existe() {
    let vazia = Cena::default();
    let f = |f: Value| json!({"forma": f});
    recusas(
        &vazia,
        &[
            (
                "criar",
                f(json!({"tipo": "cubo", "lados": [0, 1, 1]})),
                "fora do limite",
            ),
            ("criar", f(json!({"tipo": "pirâmide"})), "forma"),
            (
                "criar",
                f(json!({"tipo": "cone", "raio": 0, "altura": 3})),
                "o cone precisa de raio",
            ),
            (
                "criar",
                f(json!({"tipo": "anel", "raio": 2, "tubo": 3})),
                "não cabe num anel",
            ),
            (
                "criar",
                f(json!({"tipo": "tubo", "pontos": [[0, 0, 0], [0, 0, 0]], "raio": 1})),
                "ponto",
            ),
            (
                "criar",
                f(json!({"tipo": "texto", "texto": "  ", "altura": 5, "espessura": 1})),
                "texto",
            ),
            (
                "criar",
                f(json!({"tipo": "texto", "texto": "日", "altura": 5, "espessura": 1})),
                "日",
            ),
        ],
    );
    let volta = json!({"tipo": "tubo", "pontos": [[0, 0, 0], [9, 0, 0]], "raio": 1, "volta": true});
    recusou(criar(volta), "ponto");
}
