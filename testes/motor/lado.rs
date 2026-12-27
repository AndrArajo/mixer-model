//! Passo 4.3: o lado é sempre o da figura, e se diz onde ele cai na imagem.

use crate::comum::recusou;
use glam::DVec3;
use motor::{Camera, VISTAS, lado::Lado};

#[test]
fn o_lado_e_da_figura_e_nao_da_imagem() {
    assert_eq!(Lado::Direita.nome(), "direita da figura");
    assert_eq!(
        Lado::Direita.por_extenso(),
        "direita da figura, à esquerda na vista de frente"
    );
    assert_eq!(
        Lado::Esquerda.por_extenso(),
        "esquerda da figura, à direita na vista de frente"
    );
    assert_eq!(Lado::Meio.por_extenso(), "no meio da figura");
    let onde = |l: Lado, v| l.na_vista(v).unwrap();
    assert_eq!(onde(Lado::Direita, "costas"), "à direita");
    assert_eq!(onde(Lado::Esquerda, "costas"), "à esquerda");
    assert_eq!(onde(Lado::Direita, "direita"), "de frente para quem olha");
    assert_eq!(onde(Lado::Esquerda, "direita"), "atrás, escondido");
    assert_eq!(onde(Lado::Meio, "topo"), "no meio");
    recusou(Lado::Direita.na_vista("torta"), "torta");
}

#[test]
fn o_que_se_diz_da_imagem_bate_com_a_camera() {
    // A direita da figura é o -X. Onde a câmera põe um ponto de lá?
    for (v, ..) in VISTAS {
        let mut c = Camera::da_vista(v, DVec3::ZERO).unwrap();
        c.largura = 100;
        c.altura = 100;
        let x = |p: DVec3| c.projetar(p).map_or(0.0, |q| q.x);
        let anda = x(DVec3::NEG_X) - x(DVec3::ZERO);
        match Lado::Direita.na_vista(v).unwrap() {
            "à direita" => assert!(anda > 0.0, "{v}"),
            "à esquerda" => assert!(anda < 0.0, "{v}"),
            _ => assert!(c.direita[0].abs() <= 0.5, "{v}"),
        }
    }
}

#[test]
fn quase_tudo_de_um_lado_e_daquele_lado() {
    let l = Lado::da_divisao;
    assert_eq!(l([90.0, 10.0]), Lado::Direita);
    assert_eq!(l([10.0, 90.0]), Lado::Esquerda);
    assert_eq!(l([80.0, 20.0]), Lado::Meio);
    assert_eq!(l([0.0, 0.0]), Lado::Meio);
    assert_eq!(Lado::Direita.oposto(), Lado::Esquerda);
    assert_eq!(Lado::Esquerda.oposto(), Lado::Direita);
    assert_eq!(Lado::Meio.oposto(), Lado::Meio);
}
