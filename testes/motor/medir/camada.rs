//! Etapas 7.15, 7.16, 7.17 e 7.21: o lado da mesa, a escada na face quase deitada, o pino em
//! pé e a altura que fecha com a camada.

use crate::{
    comum::{blocos, consta},
    entre::{cilindro, em},
    oficina::perto,
};
use glam::DAffine3;
use motor::{
    Arvore, Cena, Malha, Mesa, Vizinhanca,
    analise::analisar,
    camada::{
        alturas_que_fecham, apoio_errado, deitar, escadas, fora_da_camada, para_a_mesa, pinos_em_pe,
    },
    contrato::Uso,
    formas,
    perfil::Perfil,
};
use serde_json::json;

fn perfil() -> Perfil {
    Uso::padrao().unwrap().perfil
}

/// Um disco de `lado` mm com o topo inclinado.
fn base(lado: f64, graus: f64) -> Malha {
    let mut m = formas::caixa(lado, lado, 8.0);
    for p in &mut m.posicoes {
        if p[2] > 4.0 {
            p[2] += (f64::from(p[0]) * graus.to_radians().tan()) as f32;
        }
    }
    m
}

fn escada(m: &Malha, p: &Perfil) -> Vec<motor::camada::Escada> {
    escadas(m, &Vizinhanca::nova(m), p)
}

/// O caso medido na impressão: 0,44° em 105 mm dá 0,8 mm, 5 degraus, um a cada 21 mm.
#[test]
fn face_quase_deitada_sai_em_degraus() {
    let l = escada(&base(105.0, 0.44), &perfil());
    let e = &l[0];
    assert_eq!(l.len(), 1);
    assert!((e.inclinacao_graus - 0.44).abs() < 0.01);
    assert!((e.desnivel_mm - 0.806).abs() < 0.01 && e.linhas == 5.0);
    assert!((e.cada_mm - 20.8).abs() < 0.2, "{e:?}");
    let t = e.em_texto();
    assert!(t.contains("5 degrau(s) de 0.16 mm, um a cada 21 mm"), "{t}");
    // Reta não tem degrau; muito inclinada é rampa de propósito; pequena não aparece.
    assert!(escada(&base(105.0, 0.0), &perfil()).is_empty());
    assert!(escada(&base(105.0, 8.0), &perfil()).is_empty());
    assert!(escada(&base(10.0, 1.0), &perfil()).is_empty());
    // A camada vem do perfil: com 0,08 são o dobro.
    let mut p = perfil();
    p.camada_mm = 0.08;
    assert_eq!(escada(&base(105.0, 0.44), &p)[0].linhas, 10.0);
    p.degrau.camadas_min = 20.0;
    assert!(escada(&base(105.0, 0.44), &p).is_empty());
}

#[test]
fn superficie_curva_nao_e_escada() {
    let mut m = formas::esfera([0.0; 3], 300.0, 5);
    m.posicoes.iter_mut().for_each(|p| p[2] += 300.0);
    assert!(escada(&m, &perfil()).is_empty());
}

#[test]
fn pino_em_pe_fino_e_apontado() {
    let com = |raio: f64, alto: f64| {
        let pino = em(cilindro(raio, 7.9, 8.0 + alto), [10.0, 5.0, 0.0]);
        let m = formas::juntar(&[formas::caixa(60.0, 60.0, 8.0), pino]);
        pinos_em_pe(&Arvore::nova(&m), &Vizinhanca::nova(&m), 8.0)
    };
    let l = com(2.5, 3.0);
    assert_eq!(l.len(), 1);
    assert!((l[0].diametro_mm - 5.0).abs() < 0.05, "{l:?}");
    perto(l[0].ponta, [10.0, 5.0, 11.0]);
    assert!(l[0].em_texto().contains("Ø5.0 × 3."), "{}", l[0].em_texto());
    // Grosso aguenta, e um disco baixo não é pino.
    assert!(com(4.5, 5.0).is_empty());
    assert!(com(2.5, 0.6).is_empty());
}

#[test]
fn a_peca_deita_no_lado_guardado() {
    // Uma caixa de 10 × 20 × 30 deitada de lado.
    let m = em(formas::caixa(10.0, 20.0, 30.0), [50.0, 7.0, 3.0]);
    let mesa = Mesa {
        normal: [1.0, 0.0, 0.0],
    };
    let d = deitar(&m, Some(&mesa)).medir();
    assert!(d.minimo[2].abs() < 1e-4 && (d.maximo[2] - 10.0).abs() < 1e-4);
    assert_eq!(
        apoio_errado(&deitar(&m, Some(&mesa)), &perfil(), false),
        None
    );
    // Sem lado guardado, só desce até a mesa.
    let d = deitar(&m, None).medir();
    assert!(d.minimo[2].abs() < 1e-5 && (d.maximo[2] - 30.0).abs() < 1e-4);
    // Malha vazia não tem para onde ir.
    assert_eq!(para_a_mesa(&Malha::default(), None), DAffine3::IDENTITY);
    // O lado acompanha o giro da peça.
    let gira = DAffine3::from_rotation_z(std::f64::consts::FRAC_PI_2);
    perto(mesa.levada(&gira).normal, [0.0, 1.0, 0.0]);
}

#[test]
fn lado_que_nao_e_o_apoio_e_recusado() {
    let torta = {
        let mut m = base(40.0, 0.0);
        for p in &mut m.posicoes {
            if p[2] < 4.0 {
                p[2] += p[0] * 0.005;
            }
        }
        deitar(&m, None)
    };
    let diz = apoio_errado(&torta, &perfil(), false).unwrap();
    assert!(diz.contains("torto em relação à mesa"), "{diz}");
    let bola = deitar(&formas::esfera([0.0; 3], 10.0, 4), None);
    let diz = apoio_errado(&bola, &perfil(), false).unwrap();
    assert!(diz.contains("encostam na mesa guardada"), "{diz}");
    let pequena = formas::caixa(5.0, 5.0, 5.0);
    // Pequena, mas inteira na mesa: é caso de brim (item 8.43).
    assert_eq!(apoio_errado(&pequena, &perfil(), false), None);
    assert_eq!(apoio_errado(&pequena, &perfil(), true), None, "peça avulsa");
}

/// A base de 7,88 fecha com 0,08, 0,12 e 0,16 e a primeira de 0,2.
#[test]
fn altura_que_fecha_com_a_camada() {
    let mut p = perfil();
    for c in [0.08, 0.12, 0.16] {
        p.camada_mm = c;
        assert_eq!(alturas_que_fecham(7.88, &p), [7.88; 2]);
    }
    p.camada_mm = 0.2;
    assert_eq!(alturas_que_fecham(7.88, &p), [7.8, 8.0]);
    assert_eq!(alturas_que_fecham(0.05, &p), [0.2, 0.2]);
    let p = perfil();
    let l = fora_da_camada(&formas::caixa(40.0, 40.0, 8.0), &p);
    assert_eq!(l[0].fecham_mm, [7.88, 8.04]);
    assert!((l[0].area_mm2 - 1600.0).abs() < 0.1);
    assert!(l[0].em_texto().contains("use 7.88 ou 8.04"));
    assert!(fora_da_camada(&formas::caixa(40.0, 40.0, 7.88), &p).is_empty());
    assert!(
        fora_da_camada(&formas::caixa(10.0, 10.0, 8.0), &p).is_empty(),
        "pequena"
    );
    // Cada altura conta por si, da maior área para a menor.
    let m = blocos([-20, -20, 0], [20, 20, 10], &|[x, _, z]| z < 4 || x < -5);
    let l = fora_da_camada(&m, &p);
    let z: Vec<f64> = l.iter().map(|f| f.altura_mm.round()).collect();
    assert_eq!(z, [4.0, 10.0]);
}

/// Item 8.43: um calço de 60,6 mm² assenta inteiro na mesa. Contato pequeno pede brim.
#[test]
fn peca_pequena_assenta() {
    let calco = formas::caixa(6.06, 10.0, 1.4);
    assert_eq!(apoio_errado(&calco, &perfil(), false), None);
    let c = Cena::de("calco", calco);
    let c = crate::oficina::fazer(&c, "mesa", &json!({"lado": [0, 0, -1]})).unwrap();
    let (r, _) = analisar(&c, "fdm").unwrap();
    assert!(
        !r.impede.iter().any(|t| t.contains("mesa")),
        "{:?}",
        r.impede
    );
    consta(&r.avisos, "só 60.6 mm² encostam na mesa: use brim");
}
