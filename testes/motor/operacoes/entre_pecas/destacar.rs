//! Passos 8.10 a 8.12: o corte que acha a emenda, a peça que sai com tampa dos dois lados, o
//! lugar dos pinos, a proposta de cortes e a conferência da montagem.

use crate::{
    comum::{AZUL, BEGE, VERMELHO, blocos, consta, pintar, recusou},
    entre::{cilindro, com, em},
    oficina::{abertos, faces, fazer_em, ruins},
};
use glam::DVec3;
use motor::{
    Arvore, Cena, Malha, Objeto,
    conjunto::conferir,
    contrato::Uso,
    corte::{Corte, Face, achar, no_escrito},
    entre::face_plana,
    formas,
    mapa::Mapa,
    propor::propor,
    terreno::Terreno,
    verbos::Par,
};
use serde_json::json;

/// Um corpo com pescoço, cabeça e um braço que passa da altura do pescoço.
pub fn pescocudo() -> Malha {
    let dentro =
        |c: [i32; 3], a: [i32; 3], b: [i32; 3]| (0..3).all(|i| (a[i]..b[i]).contains(&c[i]));
    blocos([-15, -15, 0], [15, 15, 36], &|c| {
        dentro(c, [-15, -15, 0], [15, 15, 12])
            || dentro(c, [-7, -7, 12], [7, 7, 20])
            || dentro(c, [-10, -10, 20], [10, 10, 36])
            || dentro(c, [12, -15, 12], [14, -11, 30])
    })
}

/// A cabeça e a metade de cima do pescoço.
pub fn da_cabeca(p: DVec3) -> bool {
    p.z > 16.0 && p.x < 11.0
}

fn quais(m: &Malha, vale: impl Fn(DVec3) -> bool) -> Vec<bool> {
    let meio = |f: usize| m.cantos(f).map(DVec3::from).iter().sum::<DVec3>() / 3.0;
    (0..m.triangulos.len()).map(|f| vale(meio(f))).collect()
}

fn volume(c: &Cena, nome: &str) -> f64 {
    c.objetos[c.peca(nome).unwrap()].malha.medir().volume
}

#[track_caller]
fn saos(c: &Cena) {
    for o in &c.objetos {
        assert_eq!((abertos(&o.malha), ruins(&o.malha)), (0, 0), "{}", o.nome);
    }
}

#[test]
fn acha_o_plano_da_emenda() {
    let m = pescocudo();
    let c = achar(&m, &quais(&m, da_cabeca)).unwrap();
    assert!(
        (c.ponto[2] - 16.0).abs() < 1e-6 && c.normal[2] > 0.999,
        "{c:?}"
    );
    assert!(c.desvio_mm < 1e-6 && (7.0..10.0).contains(&c.raio_mm));
    assert_eq!(c.emendas, 1);
    // O pescoço está à vista: de frente se vê a emenda.
    assert!(c.aparece > 0.4, "{}", c.aparece);

    recusou(achar(&m, &vec![false; m.triangulos.len()]), "está vazia");
    recusou(achar(&m, &vec![true; m.triangulos.len()]), "pedaço solto");
    // Uma fatia do meio se prende em cima e embaixo.
    let fatia = quais(&m, |p| (13.0..18.0).contains(&p.z) && p.x < 11.0);
    recusou(achar(&m, &fatia), "se prende no resto dos dois lados");
    // Uma borda que sobe de um lado e desce do outro não tem plano.
    let coluna = blocos([-7, -7, 0], [7, 7, 40], &|_| true);
    let sela = |p: DVec3| p.z > if p.x * p.y > 0.0 { 32.0 } else { 8.0 };
    recusou(achar(&coluna, &quais(&coluna, sela)), "não é plana");
}

/// A cabeça inclinada para trás desce atrás do pescoço. O corte gira até ela sair inteira, e não
/// deixa uma aba no corpo.
#[test]
fn o_corte_gira_para_nao_deixar_aba() {
    let cabeca = |[_, y, z]: [i32; 3]| f64::from(z) >= 20.0 - f64::from((y - 7).max(0)) * 0.8;
    let m = blocos([-15, -10, 0], [15, 22, 36], &|c| {
        let [x, y, z] = c;
        (y < 8 && z < 10) || (x.abs() < 7 && y.abs() < 7 && z < 22) || (x.abs() < 10 && cabeca(c))
    });
    let dela = |p: DVec3| p.z > 16.0 || p.y > 8.1;
    let c = Cena::de("Figura", m.clone());
    let corte = achar(&m, &quais(&m, dela)).unwrap();
    assert!((0.25..0.6).contains(&corte.normal[1]), "{corte:?}");
    let onde = faces(&c, dela);
    let s = fazer_em(&c, "destacar", &json!({"nome": "Figura.cabeca"}), &onde).unwrap();
    saos(&s);
    let corpo = s.objetos[s.peca("Figura").unwrap()].malha.medir();
    assert!(corpo.maximo[1] < 8.1, "{:?}", corpo.maximo);
}

/// Um remendo que ficou fora da área faz outra volta na borda, e não estraga o plano.
#[test]
fn um_remendo_de_fora_nao_estraga_o_corte() {
    let m = pescocudo();
    let com_remendo =
        |p: DVec3| da_cabeca(p) && !(p.z > 35.5 && p.x.abs() < 1.5 && p.y.abs() < 1.5);
    let c = achar(&m, &quais(&m, com_remendo)).unwrap();
    assert!(
        (c.ponto[2] - 16.0).abs() < 1e-6 && c.normal[2] > 0.999,
        "{c:?}"
    );
    // Escrito, o plano é o que se disse, e a normal aponta para a área.
    let area = quais(&m, da_cabeca);
    let c = no_escrito(&m, &area, None, Some(DVec3::new(0.0, 0.2, -1.0))).unwrap();
    assert!(c.normal[2] > 0.97 && c.normal[1] < -0.1, "{c:?}");
    let c = no_escrito(&m, &area, Some(DVec3::new(0.0, 0.0, 17.0)), None).unwrap();
    assert!(
        (c.ponto[2] - 17.0).abs() < 1e-6 && c.normal[2] > 0.999,
        "{c:?}"
    );
    recusou(
        no_escrito(&m, &area, Some(DVec3::new(0.0, 0.0, 80.0)), None),
        "o corte não passa por ela",
    );
}

/// Duas pernas num corpo só: um corte solta as duas.
#[test]
fn duas_pernas_saem_no_mesmo_corte() {
    let m = blocos([-15, -6, 0], [15, 6, 30], &|[x, y, z]| {
        z >= 18 || y.abs() < 5 && (4..14).contains(&x.abs())
    });
    let c = Cena::de("Figura", m.clone());
    let e = achar(&m, &quais(&m, |p| p.z < 10.0)).unwrap();
    assert_eq!(e.emendas, 2);
    let onde = faces(&c, |p| p.z < 10.0);
    let s = fazer_em(&c, "destacar", &json!({"nome": "Figura.pernas"}), &onde).unwrap();
    saos(&s);
    let p = volume(&s, "Figura.pernas");
    assert!((p + volume(&s, "Figura") - volume(&c, "Figura")).abs() < 1e-3 && p > 1500.0);
    // Com uma perna cortada mais embaixo, já não é um plano só.
    let torta = quais(&m, |p| p.z < if p.x < 0.0 { 4.0 } else { 14.0 });
    recusou(achar(&m, &torta), "não ficam no mesmo plano");
}

#[test]
fn destaca_com_tampa_dos_dois_lados() {
    let c = Cena::de("Figura", pescocudo());
    let onde = faces(&c, da_cabeca);
    let total = volume(&c, "Figura");
    let s = fazer_em(&c, "destacar", &json!({"nome": "Figura.cabeca"}), &onde).unwrap();
    saos(&s);
    assert_eq!(s.objetos.len(), 2);
    let cabeca = 20.0 * 20.0 * 16.0 + 14.0 * 14.0 * 4.0;
    assert!((volume(&s, "Figura.cabeca") - cabeca).abs() < 1e-3);
    // O braço, que cruza o mesmo plano, ficou inteiro no corpo.
    assert!((volume(&s, "Figura") - (total - cabeca)).abs() < 1e-3);
    let corpo = s.objetos[s.peca("Figura").unwrap()].malha.medir();
    assert!((corpo.maximo[2] - 30.0).abs() < 1e-6);

    // Com folga, cada lado recua a metade dela.
    let p = json!({"nome": "Figura.cabeca", "folga_mm": 0.4});
    let s = fazer_em(&c, "destacar", &p, &onde).unwrap();
    saos(&s);
    let falta = total - volume(&s, "Figura") - volume(&s, "Figura.cabeca");
    assert!((falta - 14.0 * 14.0 * 0.4).abs() < 1e-2, "{falta}");
}

#[test]
fn figura_oca_ganha_um_anel() {
    // Um tubo fechado em cima e embaixo, com parede de 2 mm.
    let oco = blocos([-8, -8, 0], [8, 8, 30], &|[x, y, z]| {
        !((-6..6).contains(&x) && (-6..6).contains(&y) && (2..28).contains(&z))
    });
    let c = Cena::de("Figura", oco);
    let onde = faces(&c, |p| p.z > 15.0);
    let s = fazer_em(&c, "destacar", &json!({"nome": "Figura.tampa"}), &onde).unwrap();
    saos(&s);
    let anel = (16.0 * 16.0 - 12.0 * 12.0) * 13.0 + 16.0 * 16.0 * 2.0;
    assert!((volume(&s, "Figura.tampa") - anel).abs() < 1e-3);
}

#[test]
fn corte_curvo_segue_a_borda() {
    let c = Cena::de("Figura", formas::esfera([0.0, 0.0, 6.0], 6.0, 4));
    // Uma borda que sobe e desce: nenhum plano serve bem.
    let onde = faces(&c, |p| p.z > 6.5 + 1.5 * (p.x / 3.0).sin());
    let p = json!({"nome": "Figura.boina", "folga_mm": 0.3, "corte": "curvo"});
    let s = fazer_em(&c, "destacar", &p, &onde).unwrap();
    saos(&s);
    let (a, b) = (volume(&s, "Figura"), volume(&s, "Figura.boina"));
    let total = volume(&c, "Figura");
    let falta = total - a - b;
    assert!(a > total * 0.3 && b > total * 0.3, "{a} {b}");
    // O vão tem perto de 0,3 mm numa área de uns 115 mm².
    assert!((20.0..60.0).contains(&falta), "{falta}");
}

#[test]
fn a_cor_vai_com_cada_peca() {
    let mut c = Cena::de("Figura", pescocudo());
    pintar(&mut c, &[AZUL, VERMELHO], &|p| {
        u16::from(da_cabeca(p) && p.z > 20.0)
    });
    let onde = faces(&c, da_cabeca);
    let s = fazer_em(&c, "destacar", &json!({"nome": "Figura.cabeca"}), &onde).unwrap();
    let cores = |n: &str| {
        let m = &s.objetos[s.peca(n).unwrap()].malha;
        m.material
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
    };
    assert_eq!(cores("Figura").len(), 1);
    assert_eq!(cores("Figura.cabeca").len(), 2);
}

#[test]
fn recusa_o_que_nao_da_para_destacar() {
    let c = Cena::de("Figura", pescocudo());
    let onde = faces(&c, da_cabeca);
    let com = |p| fazer_em(&c, "destacar", &p, &onde);
    recusou(com(json!({"nome": "Figura"})), "Figura");
    recusou(com(json!({"nome": "a", "raio_mm": 2})), "o corte vai até");
    let tudo = faces(&c, |_| true);
    let p = json!({"nome": "a"});
    recusou(fazer_em(&c, "destacar", &p, &tudo), "peça Figura inteira");
}

/// O corte da cabeça, a face dele e a figura.
fn face(m: &Malha) -> (Corte, Face) {
    let c = achar(m, &quais(m, da_cabeca)).unwrap();
    let canto = |x: f64, y: f64| DVec3::new(x, y, 16.0);
    let [a, b, d, e] = [
        canto(-7.0, -7.0),
        canto(7.0, -7.0),
        canto(7.0, 7.0),
        canto(-7.0, 7.0),
    ];
    let f = Face::nova(&Arvore::nova(m), &[[a, b, d], [a, d, e]], DVec3::Z);
    (c, f)
}

#[test]
fn os_pinos_vao_onde_ha_parede() {
    let m = pescocudo();
    let a = Arvore::nova(&m);
    let (_, f) = face(&m);
    assert!((f.area_mm2 - 196.0).abs() < 1e-6);
    assert!(
        (f.espessura_mm() - 14.0).abs() < 0.6,
        "{}",
        f.espessura_mm()
    );
    let pinos = Uso::padrao().unwrap().encaixes.pino;
    let l = f.lugares(&a, &pinos, (3.0, 3.0, 0.2), 2);
    assert_eq!(l.len(), 2);
    assert!(l[0].distance(l[1]) > 6.0, "{l:?}");
    for p in &l {
        assert!(p.x.abs().max(p.y.abs()) < 7.0 - 1.5 - 0.2 - pinos.parede_mm + 1e-6);
    }
    // Um só vai no meio.
    let um = f.lugares(&a, &pinos, (3.0, 3.0, 0.2), 1);
    assert!(um[0].truncate().length() < 1.0, "{um:?}");
    // Grosso demais não cabe, e a saída é o maior que cabe.
    assert!(f.lugares(&a, &pinos, (14.0, 3.0, 0.2), 1).is_empty());
    let menor = f.maior_pino(&a, &pinos, 14.0, (3.0, 0.2)).unwrap();
    assert!((8.0..13.0).contains(&menor), "{menor}");
    assert_eq!(f.maior_pino(&a, &pinos, 0.5, (3.0, 0.2)), None);
}

fn par(vao_mm: f64, tirado_mm3: f64) -> Par {
    Par {
        pecas: ["a".into(), "b".into()],
        eixo: DVec3::Z,
        tipo: "colado".into(),
        vao_mm,
        tirado_mm3,
        cortado: true,
    }
}

/// Uma coluna cortada ao meio, com `vao` entre as metades.
fn metades(vao: f64) -> (Cena, Cena) {
    let antes = Cena::de("a", cilindro(8.0, 0.0, 20.0));
    let mut depois = Cena::de("a", cilindro(8.0, 0.0, 10.0));
    let cima = cilindro(8.0, 10.0 + vao, 20.0);
    depois.objetos.push(Objeto::novo("b", cima));
    (antes, depois)
}

#[test]
fn a_montagem_certa_passa_e_a_errada_diz_por_que() {
    let uso = Uso::padrao().unwrap();
    let (antes, depois) = metades(0.2);
    let c = conferir(&antes, &depois, &par(0.2, 0.0), &uso).unwrap();
    assert_eq!(c.motivos, Vec::<String>::new());
    assert!((c.vao_mm.unwrap() - 0.2).abs() < 0.01, "{c:?}");
    assert!((c.contato_mm2 - 200.0).abs() < 10.0 && c.sai_por.is_some());
    let t = c.em_texto();
    assert!(t.contains("2 peças fechadas") && t.contains("vão 0.20 mm") && t.contains("b sai por"));

    // O vão que ficou não é o que se pediu.
    let (antes, depois) = metades(0.7);
    let c = conferir(&antes, &depois, &par(0.0, 0.0), &uso).unwrap();
    consta(&c.motivos, "o vão entre as faces ficou com 0.70 mm");
    consta(&c.motivos, "o volume somado mudou");
    let (antes, depois) = metades(6.0);
    let c = conferir(&antes, &depois, &par(0.0, 0.0), &uso).unwrap();
    consta(&c.motivos, "não achei as faces do corte");

    // Uma dentro da outra.
    let (antes, mut depois) = metades(0.0);
    depois.objetos[1].malha = em(depois.objetos[1].malha.clone(), [0.0, 0.0, -2.0]);
    let c = conferir(&antes, &depois, &par(0.0, 0.0), &uso).unwrap();
    consta(&c.motivos, "as duas dividem");

    // Presa: a de dentro não tem por onde sair.
    let oca = blocos([-6, -6, 0], [6, 6, 12], &|[x, y, z]| {
        !((-3..3).contains(&x) && (-3..3).contains(&y) && (3..9).contains(&z))
    });
    let mut presa = Cena::de("a", oca);
    let miolo = blocos([-2, -2, 4], [2, 2, 8], &|_| true);
    presa.objetos.push(Objeto::novo("b", miolo));
    let c = conferir(&presa, &presa, &par(0.0, 0.0), &uso).unwrap();
    assert_eq!(c.vao_mm, None);
    consta(&c.motivos, "b NÃO dá para instalar");

    // Aberta de um lado.
    let (antes, mut depois) = metades(0.0);
    depois.objetos[1].malha.triangulos.pop();
    let c = conferir(&antes, &depois, &par(0.0, 0.0), &uso).unwrap();
    consta(&c.motivos, "b ficou aberta");
}

#[test]
fn acha_a_face_em_que_duas_pecas_se_encostam() {
    let c = Uso::padrao().unwrap().encaixes.conferir;
    let (_, depois) = metades(0.0);
    let (l, n) = face_plana(&depois, [0, 1], &c).unwrap();
    assert!(n.z > 0.99, "{n}");
    let area: f64 = l.iter().map(|p| p.1).sum();
    assert!((area - 200.0).abs() < 12.0, "{area}");
    let figura = com(&depois.objetos[0].malha, &depois.objetos[1].malha);
    let f = Face::de_pontos(&Arvore::nova(&figura), &l, n);
    assert!(
        (f.espessura_mm() - 16.0).abs() < 1.0,
        "{}",
        f.espessura_mm()
    );
    let (_, longe) = metades(3.0);
    assert!(face_plana(&longe, [0, 1], &c).is_none());
}

#[test]
fn propoe_os_cortes_com_motivo() {
    let mut c = Cena::de("Figura", pescocudo());
    pintar(&mut c, &[AZUL, BEGE], &|p| u16::from(da_cabeca(p)));
    let t = Terreno::novo(&c);
    let mut mapa = Mapa::novo(&t).unwrap();
    let mut achadas = mapa.achar(&t);
    let cabeca = t.onde(|i, f| da_cabeca(t.peles[i].centro(f)));
    mapa.nomear(&t, &mut achadas, "cabeça", &cabeca, "teste", false)
        .unwrap();
    let mut perfil = Uso::padrao().unwrap().perfil;
    let l = propor(&c, &mapa, &perfil, 6).unwrap();
    let p = l.iter().find(|p| p.area == "cabeça").unwrap();
    assert_eq!(p.peca, "Figura");
    assert!((p.contato_mm2 - 196.0).abs() < 1.0 && (p.espessura_mm - 14.0).abs() < 0.6);
    consta(&p.motivos, "cor própria");
    consta(&p.motivos, "material próprio (1)");
    let texto = p.em_texto();
    assert!(
        texto.contains("contato 196 mm²") && texto.contains("à vista"),
        "{texto}"
    );

    // A mesa pequena é mais um motivo, e vem do perfil de quem imprime.
    perfil.mesa_mm = Some([40.0, 40.0, 30.0]);
    let l = propor(&c, &mapa, &perfil, 1).unwrap();
    assert_eq!(l.len(), 1);
    consta(&l[0].motivos, "não cabe na mesa de 40 × 40 × 30");

    // Sem nada que diferencie as partes, nada é proposto.
    let lisa = Cena::de("Figura", formas::cubo(20.0));
    let t = Terreno::novo(&lisa);
    let l = propor(
        &lisa,
        &Mapa::novo(&t).unwrap(),
        &Uso::padrao().unwrap().perfil,
        6,
    );
    assert!(l.unwrap().is_empty());
}
