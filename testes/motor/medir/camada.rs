//! Etapas 7.15, 7.16, 7.17 e 7.21: o lado da mesa, a escada na face quase deitada, o pino em
//! pé e a altura que fecha com a camada.

use crate::{
    comum::{blocos, consta, torneada},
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

/// Um pé cilíndrico de `area` mm² com um cilindro de raio 8 em cima, como sai do CAD.
fn com_pe(area: f64) -> (Cena, f64) {
    const LADOS: usize = 128;
    let raio = (area / std::f64::consts::PI).sqrt();
    let m = torneada(&[[raio, 0.0], [raio, 4.9], [8.0, 4.9], [8.0, 14.9]], LADOS);
    let mut c = Cena::de("figura", m);
    c.objetos[0].mesa = Some(Mesa {
        normal: [0.0, 0.0, -1.0],
    });
    let volta = std::f64::consts::TAU / LADOS as f64;
    (c, LADOS as f64 / 2.0 * raio * raio * volta.sin())
}

/// Item 8.66: com o lado guardado, o apoio é o plano mais baixo, por menor que seja.
#[test]
fn contato_pequeno_continua_sendo_o_apoio() {
    for area in [2.0, 5.0, 8.0] {
        let (c, certa) = com_pe(area);
        let r = analisar(&c, "fdm").unwrap().0;
        let a = &r.pecas[0].apoio;
        assert!((a.area_mm2 - certa).abs() < 0.01, "{area}: {a:?}");
        assert_eq!((a.z_mm, a.ponta_abaixo_mm2), (0.0, 0.0), "{area}");
        assert!(a.estavel, "{area}: {a:?}");
        let nao = |t: &String| t.contains("ponta de") || t.contains("tomba");
        assert!(!r.impede.iter().any(nao), "{area}: {:?}", r.impede);
        consta(&r.avisos, "encostam na mesa: use brim");
        // Sem ninguém dizer o lado, a ponta embaixo ainda pode ser um respingo.
        let mut solta = c.clone();
        solta.objetos[0].mesa = None;
        let a = analisar(&solta, "fdm").unwrap().0.pecas.remove(0).apoio;
        assert_eq!(a.ponta_abaixo_mm2 > 0.0, area < 8.0, "{area}: {a:?}");
    }
    // O que não chega a deitar não vira apoio, nem com o lado guardado.
    let (c, _) = com_pe(0.5);
    let a = analisar(&c, "fdm").unwrap().0.pecas.remove(0).apoio;
    assert!(a.ponta_abaixo_mm2 > 10.0, "{a:?}");
}

/// Item 8.67: a bola não assenta, e o resto da análise sai assim mesmo.
#[test]
fn lado_que_nao_assenta_ainda_da_a_analise_inteira() {
    let mut c = Cena::de("bola", formas::esfera([0.0; 3], 10.0, 3));
    c.objetos[0].mesa = Some(Mesa {
        normal: [0.0, 0.0, -1.0],
    });
    let r = analisar(&c, "fdm").unwrap().0;
    assert_eq!(r.impede.len(), 1, "{:?}", r.impede);
    consta(&r.impede, "só 3.7 mm² planos encostam na mesa guardada");
    let p = &r.pecas[0];
    assert!((p.apoio.volume_mm3 - 4189.0).abs() < 84.0, "{:?}", p.apoio);
    assert!(p.parede.minima_mm.unwrap() > 15.0, "{:?}", p.parede);
    assert!(p.balanco.area_mm2 > 100.0 && p.apoio.massa_g > 1.0);
    let l: Vec<_> = r.problemas.iter().filter(|a| a.impede).collect();
    assert_eq!((l.len(), l[0].regra.as_str()), (1, "mesa_errada"));
}

/// Item 8.51: 20 mm de cubo em PLA são 9,92 g maciços, e 4,52 g com o miolo a 15%.
#[test]
fn massa_macica_e_massa_impressa() {
    let massas = |m: Malha| {
        let a = analisar(&Cena::de("cubo", m), "fdm").unwrap().0.pecas;
        let a = &a[0].apoio;
        assert_eq!(a.massa_g, a.massa_impressa_g);
        (a.massa_macica_g, a.massa_impressa_g)
    };
    let (macica, impressa) = massas(formas::cubo(20.0));
    assert!((macica - 9.92).abs() < 1e-6 && (impressa - 4.5235).abs() < 1e-3);
    // Peça fina é parede inteira.
    let (macica, impressa) = massas(formas::caixa(20.0, 20.0, 2.0));
    assert!((macica - impressa).abs() < 1e-9);
}
