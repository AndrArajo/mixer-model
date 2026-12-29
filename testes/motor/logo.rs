//! Etapa 7.18: a imagem vira um logo com o traço de uma largura só, que o bico consegue.

use crate::{
    comum::{Pasta, consta, recusou},
    entre::cilindro,
    oficina::{abertos, fazer, recusas, ruins},
};
use glam::DVec3;
use image::{Rgba, RgbaImage};
use motor::{
    Arvore, Cena,
    contrato::Uso,
    formas,
    logo::{Logo, Medidas, largura_que_serve, refazer},
};
use serde_json::json;
use std::path::PathBuf;

/// Uma imagem pintada por uma conta, com branco no fundo.
pub fn imagem(
    p: &Pasta,
    nome: &str,
    [w, h]: [u32; 2],
    e_tinta: impl Fn(f64, f64) -> bool,
) -> PathBuf {
    let i = RgbaImage::from_fn(w, h, |x, y| {
        let t = e_tinta(f64::from(x) + 0.5, f64::from(y) + 0.5);
        Rgba(if t { [20, 20, 20, 255] } else { [255; 4] })
    });
    let a = p.0.join(nome);
    i.save(&a).unwrap();
    a
}

fn medidas(largura_mm: f64) -> Medidas {
    Medidas {
        largura_mm,
        traco_mm: 1.2,
        vao_mm: 0.8,
        inverter: false,
    }
}

/// Um anel fino, um risco que varia de grossura e um pingo pequeno.
fn desenho(x: f64, y: f64) -> bool {
    let r = (x - 60.0).hypot(y - 60.0);
    let risco = (150.0..260.0).contains(&x) && (y - 60.0).abs() < 1.0 + (x - 150.0) / 30.0;
    (r - 45.0).abs() < 1.5 || risco || (x - 205.0).hypot(y - 25.0) < 3.0
}

/// A largura do traço na altura `y`, em mm, a partir da coluna `x`.
fn traco(l: &Logo, x: f64, y: f64) -> f64 {
    let t = &l.tinta;
    let c = |v: f64, n: usize| (v / t.lado_mm + n as f64 / 2.0) as usize;
    let (x, y) = (c(x, t.largura), c(y, t.altura));
    let cheio = |y: usize| t.cheio[y * t.largura + x];
    assert!(cheio(y), "o ponto não está no traço");
    let sobe = (y..t.altura).take_while(|&y| cheio(y)).count();
    let desce = (0..y).rev().take_while(|&y| cheio(y)).count();
    (sobe + desce) as f64 * t.lado_mm
}

#[test]
fn o_traco_fica_com_uma_largura_so() {
    let p = Pasta::nova("logo-traco");
    let a = imagem(&p, "a.png", [280, 120], desenho);
    let m = medidas(60.0);
    let l = refazer(&a, &m).unwrap();
    assert_eq!(l.pedacos, [3, 3]);
    assert!(l.vao_ruim_pct < 3.0, "{}", l.vao_ruim_pct);
    assert_eq!(l.problemas(&m), Vec::<String>::new());
    // 246 pontos de imagem em 60 mm: o risco vai de 150 a 260, no meio da altura.
    let mm = 60.0 / 246.5;
    let em = |x: f64| (x - 136.8) * mm;
    for x in [160.0, 200.0, 245.0] {
        let t = traco(&l, em(x), 0.0);
        assert!((t - 1.2).abs() < 0.25, "traço de {t} em {x}");
    }
    // Um contorno por pedaço, e mais o furo do anel.
    assert_eq!(l.contornos.len(), 4);
    let s = l.solido(0.0, 0.6).unwrap();
    assert_eq!((abertos(&s), ruins(&s)), (0, 0));
    let area = s.medir().volume / 0.6;
    // Anel de Ø22, risco de 26 mm e o pingo.
    assert!((85.0..135.0).contains(&area), "{area}");
}

/// Um pingo redondo encolhe por igual e o meio dele sumia: era o pingo do "i" do logo real.
#[test]
fn pingo_redondo_nao_some() {
    let p = Pasta::nova("logo-pingo");
    for lado in [20.0, 22.0, 23.0, 24.5, 47.0] {
        let a = imagem(&p, &format!("{lado}.png"), [1000, 200], |x, y| {
            let risco = (20.0..980.0).contains(&x) && (y - 150.0).abs() < 15.0;
            risco || (x - 300.0).hypot(y - 60.0) < lado || (x - 640.5).hypot(y - 60.5) < lado
        });
        let l = refazer(&a, &medidas(35.0)).unwrap();
        assert_eq!(l.pedacos, [3, 3], "pingo de raio {lado}");
    }
}

#[test]
fn area_cheia_continua_cheia() {
    let p = Pasta::nova("logo-cheio");
    let a = imagem(&p, "a.png", [200, 100], |x, y| {
        (x - 50.0).hypot(y - 50.0) < 40.0 || ((120.0..190.0).contains(&x) && (y - 50.0).abs() < 2.0)
    });
    let m = medidas(45.0);
    let l = refazer(&a, &m).unwrap();
    let s = l.solido(0.0, 1.0).unwrap();
    // O disco tem Ø20 mm nessa escala: 45 mm são 180 pontos.
    let disco = std::f64::consts::PI * 100.0;
    let v = s.medir().volume;
    assert!((v - disco - 17.5 * 1.2).abs() < 20.0, "{v}");
}

#[test]
fn claro_no_escuro_e_fundo_transparente() {
    let p = Pasta::nova("logo-inverso");
    let a = imagem(&p, "a.png", [280, 120], desenho);
    let b = imagem(&p, "b.png", [280, 120], |x, y| !desenho(x, y));
    let certo = refazer(&a, &medidas(60.0)).unwrap();
    let m = Medidas {
        inverter: true,
        ..medidas(60.0)
    };
    let inverso = refazer(&b, &m).unwrap();
    assert_eq!(certo.pedacos, inverso.pedacos);
    let v = |l: &Logo| l.solido(0.0, 1.0).unwrap().medir().volume;
    assert!((v(&certo) - v(&inverso)).abs() < 3.0);
    let i = RgbaImage::from_fn(280, 120, |x, y| {
        let t = desenho(f64::from(x) + 0.5, f64::from(y) + 0.5);
        Rgba([0, 0, 0, if t { 255 } else { 0 }])
    });
    let c = p.0.join("c.png");
    i.save(&c).unwrap();
    assert_eq!(refazer(&c, &medidas(60.0)).unwrap().pedacos, [3, 3]);
}

/// Pequeno demais, os traços grudam: ele diz isso e a largura em que serve.
#[test]
fn logo_pequeno_demais_e_recusado_com_a_largura_que_serve() {
    let p = Pasta::nova("logo-pequeno");
    let grade = |x: f64, y: f64| (x % 20.0) < 6.0 && (10.0..150.0).contains(&y) && x < 200.0;
    let a = imagem(&p, "a.png", [200, 160], grade);
    let m = medidas(14.0);
    let l = refazer(&a, &m).unwrap();
    let todos = l.problemas(&m).join("; ");
    assert!(!todos.is_empty(), "{l:?}");
    let w = largura_que_serve(&a, &m, 60.0).unwrap();
    assert!((18.0..=30.0).contains(&w), "{w}");
    assert_eq!(largura_que_serve(&a, &m, 16.0), None);
}

#[test]
fn imagem_que_nao_serve_e_recusada() {
    let p = Pasta::nova("logo-ruim");
    let lisa = imagem(&p, "lisa.png", [50, 50], |_, _| false);
    recusou(refazer(&lisa, &medidas(20.0)), "de uma cor só");
    recusou(refazer(&p.0.join("nada.png"), &medidas(20.0)), "nada.png");
    let faixa = imagem(&p, "alta.png", [20, 6000], |x, _| x < 10.0);
    recusou(refazer(&faixa, &medidas(20.0)), "comprido demais");
}

#[test]
fn traco_e_vao_vem_do_perfil() {
    let mut u = Uso::padrao().unwrap();
    let m = Medidas::do_perfil(&u.perfil, 70.0, true);
    let linha = u.perfil.linha_mm;
    assert!((m.traco_mm - 3.0 * linha).abs() < 1e-9 && (m.vao_mm - 2.0 * linha).abs() < 1e-9);
    assert!(m.inverter);
    u.perfil.linha_mm = 0.6;
    assert!((Medidas::do_perfil(&u.perfil, 70.0, false).traco_mm - 1.8).abs() < 1e-9);
    let p = Pasta::nova("logo-gruda");
    // Dois riscos quase encostados, com um fio de vão: grudam num só, e ele avisa.
    let a = imagem(&p, "a.png", [100, 60], |x, y| {
        x < 90.0 && ((y - 28.0).abs() < 1.5 || (y - 33.0).abs() < 1.5)
    });
    let m = medidas(20.0);
    let l = refazer(&a, &m).unwrap();
    assert_eq!(l.pedacos, [2, 1]);
    consta(&l.problemas(&m), "de 2 pedaços sobraram 1");
}

/// No fundo da base ele se lê de baixo, sem espelhar: o que está à direita na imagem fica à
/// direita de quem olha de baixo, com as costas da figura para cima.
#[test]
fn gravado_no_fundo_se_le_de_baixo() {
    let p = Pasta::nova("logo-op");
    let a = imagem(&p, "a.png", [280, 120], desenho);
    let base = Cena::de("base", formas::caixa(80.0, 60.0, 7.88));
    let q = json!({"imagem": a, "largura_mm": 60, "centro": [0, 0, 0]});
    let d = fazer(&base, "gravar_logo", &q).unwrap();
    let m = &d.objetos[0].malha;
    assert_eq!((abertos(m), ruins(m)), (0, 0));
    let tirou = 80.0 * 60.0 * 7.88 - m.medir().volume;
    // 0,8 de fundura, a do perfil.
    assert!((85.0 * 0.8..135.0 * 0.8).contains(&tirou), "{tirou}");
    let arvore = Arvore::nova(m);
    let fundo = |x: f64, y: f64| {
        let b = arvore.raio(DVec3::new(x, y, -5.0), DVec3::Z, 20.0).unwrap();
        b.distancia - 5.0
    };
    // O risco está à direita na imagem. Visto de baixo, com +Y para cima, a direita é -X.
    let mm = 60.0 / 246.5;
    assert!((fundo(-(200.0 - 136.8) * mm, 0.0) - 0.8).abs() < 0.01);
    assert!(fundo((200.0 - 136.8) * mm, 0.0).abs() < 0.01);
    // O pingo está no alto da imagem.
    assert!((fundo(-(205.0 - 136.8) * mm, (60.0 - 25.0) * mm) - 0.8).abs() < 0.01);
    // Girado meia volta, ele troca de lado.
    let q = json!({"imagem": a, "largura_mm": 60, "centro": [0, 0, 0], "giro_graus": 180});
    let d = fazer(&base, "gravar_logo", &q).unwrap();
    let arvore = Arvore::nova(&d.objetos[0].malha);
    let o = DVec3::new((200.0 - 136.8) * mm, 0.0, -5.0);
    assert!((arvore.raio(o, DVec3::Z, 20.0).unwrap().distancia - 5.8).abs() < 0.01);
}

#[test]
fn relevo_em_outra_face_e_recusas() {
    let p = Pasta::nova("logo-op2");
    let a = imagem(&p, "a.png", [280, 120], desenho);
    let base = Cena::de("base", formas::caixa(80.0, 60.0, 7.88));
    let q = |muda: serde_json::Value| {
        let mut v = json!({"imagem": a, "largura_mm": 60, "centro": [0, 0, 0]});
        for (k, x) in muda.as_object().unwrap() {
            v[k] = x.clone();
        }
        v
    };
    let cima = q(
        json!({"centro": [0, 0, 7.88], "normal": [0, 0, 1], "relevo": true,
        "profundidade_mm": 0.4}),
    );
    let d = fazer(&base, "gravar_logo", &cima).unwrap();
    let m = d.objetos[0].malha.medir();
    assert!((m.maximo[2] - 8.28).abs() < 1e-3 && m.volume > 80.0 * 60.0 * 7.88 + 30.0);
    // Com um furo de pino vindo de cima, sobra menos de 1,2 mm atrás do logo.
    let x = -(200.0 - 136.8) * 60.0 / 246.5;
    let furo = crate::entre::em(cilindro(3.0, 2.5, 9.0), [x, 0.0, 0.0]);
    let furada = Cena::de("base", crate::entre::sem(&base.objetos[0].malha, &furo));
    recusas(
        &furada,
        &[(
            "gravar_logo",
            q(json!({"profundidade_mm": 1.5})),
            "sobrariam só 1.00 mm entre o logo e o que há atrás",
        )],
    );
    assert!(fazer(&furada, "gravar_logo", &q(json!({}))).is_ok());
    recusas(
        &base,
        &[
            (
                "gravar_logo",
                q(json!({"centro": [30, 0, 0]})),
                "sai da face plana",
            ),
            (
                "gravar_logo",
                q(json!({"normal": [0, 0, 0]})),
                "normal do logo é nula",
            ),
            (
                "gravar_logo",
                q(json!({"largura_mm": 5})),
                "o logo não sai com 5 mm",
            ),
        ],
    );
}

/// O traço engrossa para dentro também: o olho de um "e" pequeno enche, e um "C" quase fechado
/// vira "O". Os pedaços continuam os mesmos, e vão que sumiu não é vão apertado.
#[test]
fn olho_de_letra_que_fecha_e_dito() {
    let p = Pasta::nova("logo-olho");
    let letra = |nome: &str, raio: f64, boca: f64| {
        imagem(&p, nome, [600, 160], move |x, y| {
            let risco = (20.0..580.0).contains(&x) && (y - 130.0).abs() < 6.0;
            let anel = ((x - 300.0).hypot(y - 60.0) - raio).abs() < 3.0;
            risco || anel && !(x > 300.0 && (y - 60.0).abs() < boca)
        })
    };
    // 60 mm são 560 pontos: traço de 11 pontos, e vão de 7,5.
    let m = medidas(60.0);
    let ver = |a: PathBuf| refazer(&a, &m).unwrap().problemas(&m);
    assert_eq!(ver(letra("grande.png", 30.0, 0.0)), [""; 0]);
    assert_eq!(ver(letra("aberto.png", 30.0, 12.0)), [""; 0]);
    consta(
        &ver(letra("olho.png", 5.0, 0.0)),
        "vão(s) do desenho fecharam",
    );
    consta(
        &ver(letra("boca.png", 30.0, 2.0)),
        "vão(s) do desenho fecharam",
    );
}
