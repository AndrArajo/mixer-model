//! A pintura das faces novas: a que ficou igual a uma que saiu continua com a dela.

use glam::DVec3;
use motor::{formas, obra::Obra, pintura::devolver};

/// Um cubo em que cada face tem textura, material e parte próprios.
fn pintado() -> Obra {
    let mut m = formas::cubo(10.0);
    let n = m.triangulos.len();
    m.uv = (0..n)
        .map(|f| [0, 1, 2].map(|k| [f as f32 / 100.0, k as f32 / 10.0]))
        .collect();
    m.material = (0..n as u16).collect();
    m.regiao = (0..n as u16).map(|r| r + 50).collect();
    Obra::de(&m)
}

#[test]
fn a_face_refeita_no_mesmo_lugar_volta_com_a_pintura() {
    let antes = pintado();
    let mut o = antes.clone();
    // Refeita a partir de outro canto, e com a pintura da vizinha.
    let [a, b, c] = o.t[3];
    o.matar(3);
    let igual = o.por([b, c, a], Some(7)) as usize;
    // Uma que não existia fica com a que recebeu.
    let topo = o.p.len() as u32;
    o.p.push(DVec3::new(0.0, 0.0, 30.0));
    let outra = o.por([a, b, topo], Some(7)) as usize;
    assert_eq!(o.material[igual], 7);
    devolver(&mut o, &antes);
    // Volta também a começar pelo canto de antes.
    assert_eq!((o.t[igual], o.uv[igual]), (antes.t[3], antes.uv[3]));
    assert_eq!((o.material[igual], o.regiao[igual]), (3, 53));
    assert_eq!((o.material[outra], o.regiao[outra]), (7, 57));
}

/// Uma face desvirada não tem como começar igual, mas cada canto continua com a textura dele.
#[test]
fn a_face_desvirada_leva_a_textura_de_cada_canto() {
    let antes = pintado();
    let mut o = antes.clone();
    let [a, b, c] = o.t[4];
    o.matar(4);
    let f = o.por([a, c, b], Some(7)) as usize;
    devolver(&mut o, &antes);
    let uv = antes.uv[4];
    assert_eq!((o.t[f], o.uv[f]), ([a, c, b], [uv[0], uv[2], uv[1]]));
    assert_eq!(o.material[f], 4);
}

/// Numa face sem área os três cantos têm o mesmo lugar, e cada um guarda a sua textura.
#[test]
fn a_face_sem_area_nao_troca_de_textura() {
    let mut antes = pintado();
    let p = antes.p[antes.t[5][0] as usize];
    for v in antes.t[5] {
        antes.p[v as usize] = p;
    }
    let mut o = antes.clone();
    let t = o.t[5];
    o.matar(5);
    let f = o.por(t, Some(0)) as usize;
    devolver(&mut o, &antes);
    assert_eq!(o.uv[f], antes.uv[5]);
    // Uma nova em cima dela, que não saiu, também fica com a pintura que já havia ali.
    let mut o = antes.clone();
    let f = o.por(t, Some(0)) as usize;
    devolver(&mut o, &antes);
    assert_eq!((o.uv[f], o.material[f]), (antes.uv[5], 5));
}
