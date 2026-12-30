use super::{com, entre, uma, volume};
use crate::comum::{Pasta, recusou};
use motor::formula::letras::ler;
use serde_json::json;

#[test]
fn a_letra_do_motor_vira_solido() {
    let m = uma(json!({"tipo": "texto", "texto": "A8", "altura": 8, "espessura": 1}))
        .unwrap()
        .malha;
    volume(&m);
    let c = m.medir();
    entre(c.maximo[0] + c.minimo[0], 0.0, 0.0);
    entre(c.maximo[2], 1.0, 1.0);
    recusou(
        uma(json!({"tipo": "texto", "texto": "漢", "altura": 8, "espessura": 1})),
        "passo 1",
    );
}

fn be(l: &[i32]) -> Vec<u8> {
    l.iter().flat_map(|v| (*v as i16).to_be_bytes()).collect()
}

/// Uma fonte mínima, com um quadrado em `A`, montada byte a byte.
fn fonte() -> Vec<u8> {
    // Um quadrado de 100 a 500, com um lado em curva para fora.
    let mut glyf = be(&[1, 100, 0, 600, 500, 4, 0]);
    glyf.extend([1u8, 1, 0, 1, 1]);
    glyf.extend(be(&[100, 400, 200, -200, -400, 0, 0, 250, 250, 0]));
    glyf.push(0);
    let loca = be(&[0, 0, glyf.len() as i32 / 2]);
    montar(vec![(b"glyf", glyf), (b"loca", loca)])
}

/// O mesmo quadrado como as fontes `.otf` guardam: a barriga é uma curva de quatro pontos.
fn fonte_otf() -> Vec<u8> {
    let numeros = |l: &[i32], ordem: u8| {
        let mut b: Vec<u8> = l
            .iter()
            .flat_map(|v| [vec![28], be(&[*v])].concat())
            .collect();
        b.push(ordem);
        b
    };
    let letra = [
        numeros(&[100, 0], 21),
        numeros(&[400, 0], 5),
        numeros(&[100, 100, 0, 300, -100, 100], 8),
        numeros(&[-400, 0], 5),
        vec![14],
    ]
    .concat();
    let mut cff = vec![1u8, 0, 4, 1];
    cff.extend([0, 1, 1, 1, 2, b'f']);
    // Os desenhos começam no byte 25.
    cff.extend([0, 1, 1, 1, 7, 29, 0, 0, 0, 25, 17]);
    cff.extend([0, 0, 0, 0]);
    cff.extend([0, 2, 1, 1, 2, 2 + letra.len() as u8, 14]);
    cff.extend(letra);
    montar(vec![(b"CFF ", cff)])
}

fn montar(desenho: Vec<(&[u8; 4], Vec<u8>)>) -> Vec<u8> {
    let mut head = vec![0u8; 54];
    head[0..4].copy_from_slice(&[0, 1, 0, 0]);
    head[12..16].copy_from_slice(&[0x5f, 0x0f, 0x3c, 0xf5]);
    head[18..20].copy_from_slice(&1000u16.to_be_bytes());
    let mut hhea = vec![0u8; 36];
    hhea[0..4].copy_from_slice(&[0, 1, 0, 0]);
    hhea[34..36].copy_from_slice(&2u16.to_be_bytes());
    let mut maxp = vec![0, 1, 0, 0, 0, 2];
    maxp.resize(32, 0);
    let hmtx = be(&[500, 0, 600, 0]);
    // cmap formato 4: só o `A` (65), que é o desenho 1.
    let mut cmap = be(&[
        0, 1, 3, 1, 0, 12, 4, 32, 0, 4, 4, 1, 0, 65, -1, 0, 65, -1, -64, 1, 0, 0,
    ]);
    cmap.resize(44, 0);
    let mut l: Vec<(&[u8; 4], Vec<u8>)> = vec![
        (b"cmap", cmap),
        (b"head", head),
        (b"hhea", hhea),
        (b"hmtx", hmtx),
        (b"maxp", maxp),
    ];
    l.extend(desenho);
    l.sort_by_key(|t| *t.0);
    let mut f = vec![0, 1, 0, 0, 0, l.len() as u8, 0, 0, 0, 0, 0, 0];
    let mut onde = 12 + 16 * l.len();
    for (n, d) in &l {
        f.extend(*n);
        f.extend([0; 4]);
        f.extend((onde as u32).to_be_bytes());
        f.extend((d.len() as u32).to_be_bytes());
        onde += d.len().next_multiple_of(4);
    }
    for (_, mut d) in l {
        d.resize(d.len().next_multiple_of(4), 0);
        f.extend(d);
    }
    f
}

#[test]
fn a_letra_da_fonte_fica_guardada_na_formula() {
    let l = ler(&fonte(), "A").unwrap();
    let a = &l[&'A'];
    assert_eq!(a.anda, 0.6);
    // Quatro cantos e a barriga: o meio da curva fica a 0,6 do corpo.
    let maior = a.lacos[0].iter().map(|p| p[0]).fold(0.0, f64::max);
    entre(maior, 0.5999, 0.6);
    recusou(ler(&fonte(), "B"), "a fonte não tem 'B'");
    recusou(ler(b"nada", "A"), "não é uma fonte");

    let p = Pasta::nova("formula-fonte");
    p.com("f.ttf", fonte());
    let texto = json!({"tipo": "texto", "texto": "AA", "altura": 10, "espessura": 1, "fonte": p.em("f.ttf")});
    let mut f = com(
        json!({}),
        json!([{"forma": {"tipo": "conjunto", "passos": [{"forma": texto}]}}]),
    );
    recusou(f.gerar(), "falta ler a letra 'A'");
    f.ler_letras().unwrap();
    let antes = f.gerar().unwrap().malha;
    volume(&antes);
    entre(antes.medir().maximo[0], 5.499, 5.5);
    // Sem o arquivo, a peça sai igual.
    std::fs::remove_file(p.em("f.ttf")).unwrap();
    f.ler_letras().unwrap();
    assert!(f.gerar().unwrap().malha == antes);
    f.letras.clear();
    recusou(f.ler_letras(), "fonte ");
}

#[test]
fn a_curva_da_fonte_otf_tambem_se_le() {
    let l = ler(&fonte_otf(), "A").unwrap();
    let laco = &l[&'A'].lacos[0];
    assert!(laco.len() > 8, "a curva virou uma reta só: {laco:?}");
    // O meio desta curva fica a 3/4 do caminho até os pontos que a puxam.
    let maior = laco.iter().map(|p| p[0]).fold(0.0, f64::max);
    entre(maior, 0.5749, 0.575);
    let com_nada = com(
        json!({}),
        json!([{"forma": {"tipo": "texto", "texto": " ", "altura": 8,
        "espessura": 1}}]),
    );
    assert!(com_nada.gerar().is_err());
}
