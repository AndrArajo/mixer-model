//! Etapas 7.2, 7.4 a 7.8, 7.18 e 7.19 pela linha de comando.

use super::{boneco, boneco_de, comum::Pasta, crescer, curta, diz, gravar, mover, recusa};
use crate::{
    config::separar,
    pecas::{campo, conferir_pecas, cupom, imprimir, livre, logo, montagem, primeira},
    trabalho::corrigir,
};
use motor::{
    Cena, Malha, Objeto, arquivos, formas,
    obra::Obra,
    prontas,
    solidos::{Conta, combinar},
};
use serde_json::Value;
use std::fs;

fn cilindro(raio: f64, de: f32, ate: f32) -> Malha {
    mover(
        prontas::cone(raio, raio, f64::from(ate - de), 96),
        [0.0, 0.0, de],
    )
}

/// Um bloco com um furo e o pino dele.
fn encaixe(folga: f64) -> Cena {
    let bloco = Obra::de(&formas::caixa(20.0, 20.0, 10.0));
    let furo = Obra::de(&cilindro(3.0 + folga, 4.0, 11.0));
    let mut o = combinar(&bloco, &furo, Conta::Subtrair).unwrap().obra;
    o.compactar();
    let mut c = Cena::de("Figura.base", o.malha());
    c.objetos
        .push(Objeto::novo("Figura.pino", cilindro(3.0, 4.5, 18.0)));
    c
}

#[test]
fn conferir_diz_a_folga_e_recusa_o_apertado() {
    separar(&[]).unwrap();
    let p = Pasta::nova("pecas-conferir");
    let (bom, ruim) = (
        gravar(&p, "bom.mixer", &encaixe(0.3)),
        gravar(&p, "ruim.mixer", &encaixe(0.05)),
    );
    let t = conferir_pecas(&[&bom]).unwrap();
    curta(&t);
    diz(
        &t,
        &[
            "Figura.base × Figura.pino",
            "típica 0.30 mm",
            "serve (pino)",
        ],
    );
    let json = p.em("r.json");
    recusa(
        conferir_pecas(&[&ruim, "base", "pino", "--json", &json]),
        "RECUSADO: apertado",
    );
    let v: Value = serde_json::from_slice(&fs::read(&json).unwrap()).unwrap();
    assert!(v[0]["folga_menor_mm"].as_f64().unwrap() < 0.06);
    assert!(conferir_pecas(&[&ruim, "--tipo", "atrito"]).is_ok());
    // O número vem de fora: o mesmo encaixe passa a servir.
    separar(&["x", "--ajustar", "encaixes.tipos.pino.aceita_mm=[0.0,0.5]"]).unwrap();
    assert!(conferir_pecas(&[&ruim]).is_ok());
    separar(&[]).unwrap();
    recusa(conferir_pecas(&[&bom, "--tipo", "cola"]), "cola");
    // Um lugar vago serve até com a outra peça longe dele.
    let vago = r#"encaixes.tipos.vago={"folga_mm": 0, "aceita_mm": [0, 1], "mede": "volume"}"#;
    separar(&["x", "--ajustar", vago]).unwrap();
    let mut longe = encaixe(0.3);
    longe.objetos[1].malha = mover(longe.objetos[1].malha.clone(), [0.0, 0.0, 90.0]);
    let longe = gravar(&p, "longe.mixer", &longe);
    assert!(conferir_pecas(&[&longe, "--tipo", "vago"]).is_ok());
    recusa(conferir_pecas(&[&longe]), "não há duas peças perto");
    recusa(conferir_pecas(&[&bom, "base"]), "uso: mixer pecas-conferir");
    recusa(conferir_pecas(&[&bom, "base", "asa"]), "não há");
    recusa(conferir_pecas(&["nada"]), "uso: mixer pecas-conferir");
}

/// Dois STL de um projeto de peças: cada arquivo é uma peça com o nome dele.
#[test]
fn conferir_dois_arquivos() {
    separar(&[]).unwrap();
    let p = Pasta::nova("pecas-dois");
    let c = encaixe(0.3);
    let um = |i: usize, nome: &str| gravar(&p, nome, &Cena::de("x", c.objetos[i].malha.clone()));
    let (a, b) = (um(0, "caixa.stl"), um(1, "tampa.stl"));
    diz(
        &conferir_pecas(&[&a, &b]).unwrap(),
        &["caixa × tampa", "serve (pino)"],
    );
    diz(&montagem(&[&a, &b]).unwrap(), &["tampa entra e sai por"]);
    recusa(conferir_pecas(&[&a]), "não há duas peças perto");
    recusa(montagem(&[&a]), "são precisas duas peças");
}

#[test]
fn montagem_mostra_a_ordem_e_recusa_a_presa() {
    separar(&[]).unwrap();
    let p = Pasta::nova("pecas-montagem");
    let mut c = encaixe(0.3);
    let tampa = mover(formas::caixa(20.0, 20.0, 5.0), [0.0, 0.0, 18.2]);
    c.objetos.push(Objeto::novo("Figura.tampa", tampa));
    let a = gravar(&p, "a.mixer", &c);
    let t = montagem(&[&a]).unwrap();
    curta(&t);
    let onde = |n: &str| t.find(n).unwrap();
    assert!(onde("Figura.pino") < onde("Figura.tampa"), "{t}");
    recusa(
        montagem(&[&a, "--ordem", "base,tampa,pino"]),
        "Figura.pino NÃO dá para instalar",
    );
    assert!(montagem(&[&a, "--ordem", "base,pino,tampa"]).is_ok());
    recusa(
        montagem(&[&a, "--peca", "pino", "--caminho", "30,0,0"]),
        "batendo em Figura.base",
    );
    let t = montagem(&[&a, "--peca", "tampa", "--caminho", "0,0,5;50,0,0"]).unwrap();
    diz(&t, &["Figura.tampa entra e sai por", " e "]);
    // Uma bola dentro de uma caixa fechada.
    let oca = motor::formas::juntar(&[
        formas::cubo(20.0),
        super::virar(mover(formas::cubo(16.0), [0.0, 0.0, 2.0])),
    ]);
    let mut c = Cena::de("caixa", oca);
    c.objetos.push(Objeto::novo(
        "bola",
        formas::esfera([0.0, 0.0, 10.0], 5.0, 3),
    ));
    recusa(
        montagem(&[&gravar(&p, "b.mixer", &c)]),
        "NÃO dá para instalar",
    );
    recusa(montagem(&[&a, "--peca", "pino"]), "uso: mixer montagem");
}

#[test]
fn campo_faz_os_cortadores_da_area() {
    separar(&[]).unwrap();
    let p = Pasta::nova("pecas-campo");
    let m = super::comum::blocos([-10, -10, 0], [10, 10, 20], &|[x, y, z]| {
        z < 6 || (x.abs() < 6 && y.abs() < 6)
    });
    let a = gravar(&p, "a.mixer", &Cena::de("Figura", m));
    let npz = p.em("c.npz");
    let baixo = r#"{"caixa": [[-11, -11, -1], [11, 11, 6.1]]}"#;
    let t = campo(&[&a, &npz, "--base", baixo, "--folga", "0.2", "--passo", "1"]).unwrap();
    diz(&t, &["A_base (", "A_resto (", "folga_mm 0.2"]);
    let nome = boneco_de(&p, &arquivos::ler(a.as_ref(), None).unwrap().cena);
    let op = format!(r#"{{"op": "separar_pecas", "cortadores_npz": "{npz}", "folga_mm": 0.2}}"#);
    diz(
        &corrigir(&[&nome, "--op", &op, "--zona", "tudo"]).unwrap(),
        &["v01"],
    );
    recusa(campo(&[&a, &npz]), "diga a área da base");
    recusa(campo(&[&a, &npz, "--base", "asa"]), "--base");
    recusa(
        campo(&[&a, &npz, "--base", baixo, "--folga", "9"]),
        "--folga vai de 0 a 1,5",
    );
    recusa(campo(&[&a]), "uso: mixer pecas-campo");
    recusa(
        campo(&[&gravar(&p, "d.mixer", &encaixe(0.3)), &npz, "--base", baixo]),
        "diga qual em --peca",
    );
}

#[test]
fn perto_sem_encaixe_nao_e_recusa_nem_serve() {
    let p = Pasta::nova("pecas-perto");
    let mut c = encaixe(0.3);
    // Uma tampa a 0,8 mm da ponta do pino, que não encaixa em nada.
    let tampa = mover(formas::caixa(6.0, 6.0, 2.0), [0.0, 0.0, 18.8]);
    c.objetos.push(Objeto::novo("Figura.tampa", tampa));
    let t = conferir_pecas(&[&gravar(&p, "tres.mixer", &c)]).unwrap();
    diz(
        &t,
        &[
            "serve (pino)",
            "Figura.pino × Figura.tampa: só perto, a 0.80 mm",
        ],
    );
    let dita = conferir_pecas(&[&p.em("tres.mixer"), "pino", "tampa"]);
    recusa(dita, "não se encostam");
    c.objetos.remove(0);
    // O motivo de não haver encaixe nenhum vai também para o JSON.
    let j = p.em("so.json");
    let so = gravar(&p, "so.mixer", &c);
    recusa(conferir_pecas(&[&so, "--json", &j]), "só perto");
    let v: Value = serde_json::from_slice(&fs::read(&j).unwrap()).unwrap();
    diz(&v[0]["motivos"][0].to_string(), &["não se encostam"]);
    // Lugar que precisa ficar vago, com três peças longe umas das outras.
    p.com(
        "cfg/encaixes.json",
        r#"{"formato": 1, "pino": {"tipo": "vago"}, "tipos": {"vago":
            {"folga_mm": 0.2, "aceita_mm": [0.1, 0.3], "mede": "volume"}}}"#,
    );
    separar(&["cupom", "--config", &p.em("cfg")]).unwrap();
    let mut c = Cena::de("Figura.a", formas::cubo(4.0));
    for (n, x) in [("Figura.b", 40.0), ("Figura.c", 80.0)] {
        let m = mover(formas::cubo(4.0), [x, 0.0, 0.0]);
        c.objetos.push(Objeto::novo(n, m));
    }
    let a = gravar(&p, "longe.mixer", &c);
    let t = conferir_pecas(&[&a, "--tipo", "vago", "--json", &j]).unwrap();
    let v: Value = serde_json::from_slice(&fs::read(&j).unwrap()).unwrap();
    assert_eq!(v.as_array().unwrap().len(), 3);
    assert_eq!(v[0]["motivos"], serde_json::json!([]));
    diz(&t, &["o lugar está vago"]);
    // E o cupom diz o tipo do encaixe de quem configurou, e não sempre o do motor.
    diz(
        &cupom(&[&p.em("c.stl")]).unwrap(),
        &["cupom serviu vago FOLGA"],
    );
}

#[test]
fn cupom_sai_e_a_folga_que_serviu_fica_no_perfil() {
    let p = Pasta::nova("pecas-cupom");
    p.com(
        "cfg/perfis.json",
        r#"{"formato": 1, "perfis": {"fdm": {}}}"#,
    );
    let cfg = p.em("cfg");
    separar(&["cupom", "--config", &cfg]).unwrap();
    let a = p.em("cupom.stl");
    diz(
        &cupom(&[&a]).unwrap(),
        &["1 = folga 0.2 mm · 2 = folga 0.3 mm · 3 = folga 0.4 mm"],
    );
    assert!(fs::metadata(&a).unwrap().len() > 1000);
    diz(
        &cupom(&[&p.em("b.3mf"), "--folgas", "0.1, 0.2"]).unwrap(),
        &["2 = folga 0.2 mm\n"],
    );
    diz(
        &cupom(&[&p.em("c.stl"), "--em-pe"]).unwrap(),
        &["1 = Ø5 mm", "cupom aguenta"],
    );
    let f = gravar(&p, "f.mixer", &encaixe(0.3));
    let de = [
        "--de", &f, "--peca", "pino", "--eixo", "0,0,-1", "--lado", "12",
    ];
    let d = p.em("d.stl");
    let com = [&[d.as_str(), "--centro", "0,0,10"][..], &de].concat();
    assert!(cupom(&com).is_ok());
    recusa(cupom(&[&[d.as_str()][..], &de].concat()), "falta --centro");
    // Só uma fatia das peças como estão, ou de uma delas.
    let e = p.em("e.stl");
    diz(
        &cupom(&[&e, "--de", &f, "--z", "9,3"]).unwrap(),
        &["de 3.0 a 9.0 mm, 2 peça(s)"],
    );
    diz(
        &cupom(&[&p.em("so.stl"), "--de", &f, "--z", "3,9", "--peca", "pino"]).unwrap(),
        &["de 3.0 a 9.0 mm, 1 peça(s)"],
    );
    recusa(cupom(&[&e, "--z", "3,9"]), "falta --de");
    recusa(cupom(&[&e, "--de", &f, "--z", "90,99"]), "não há nada");
    diz(
        &cupom(&["serviu", "pino", "0,25"]).unwrap(),
        &["folga de 0.25 mm", "perfis.json"],
    );
    diz(
        &cupom(&["aguenta", "6"]).unwrap(),
        &["pino de 6 mm", "encaixes.json"],
    );
    let c = crate::config::ativa().unwrap();
    let (e, q) = (c.encaixes().unwrap(), c.perfil("fdm").unwrap());
    assert_eq!(
        (e.folga("pino", &q).unwrap(), e.pino.em_pe_diametro_min_mm),
        (0.25, 6.0)
    );
    recusa(cupom(&["serviu", "cola", "0.2"]), "cola");
    recusa(cupom(&["serviu", "pino", "x"]), "x não é um número");
    recusa(cupom(&[&a, "--folgas", "a"]), "--folgas é uma lista");
    recusa(cupom(&[]), "uso: mixer cupom");
}

#[test]
fn zona_livre_vale_para_toda_operacao() {
    separar(&[]).unwrap();
    let p = Pasta::nova("pecas-livre");
    let t = boneco(&p);
    diz(&livre(&[&t]).unwrap(), &["nenhuma zona livre"]);
    let zona = r#"{"caixa": [[-20, -20, 20.5], [20, 20, 40]]}"#;
    let r = livre(&[&t, "chapeu", "--zona", zona, "--motivo", "vai o chapéu"]).unwrap();
    diz(&r, &["chapeu é zona livre"]);
    diz(&livre(&[&t]).unwrap(), &["chapeu: 0 mm de", "vai o chapéu"]);
    let op = r#"{"op": "escalar", "fator": 1.2}"#;
    recusa(
        corrigir(&[&t, "--op", op, "--zona", "tudo"]),
        "invadiu a zona livre chapeu",
    );
    livre(&[&t, "chapeu", "--tirar"]).unwrap();
    diz(&crescer(&t, 1.2), &["v01"]);
    recusa(livre(&[&t, "x"]), "diga o lugar");
    recusa(
        livre(&[&t, "x", "--regiao", "asa", "--distancia", "1"]),
        "asa",
    );
    recusa(livre(&[&t, "x", "--zona", "\"tudo\""]), "diga distancia_mm");
    recusa(livre(&[]), "uso: mixer livre");
}

#[test]
fn imprimir_diz_o_problema_e_grava_o_plano() {
    separar(&[]).unwrap();
    let p = Pasta::nova("pecas-imprimir");
    let mut c = super::bola(12.0);
    c.objetos[0].malha.triangulos.remove(300);
    let t = boneco_de(&p, &c);
    let plano = p.em("plano.json");
    let r = imprimir(&[&t, "--plano", &plano]).unwrap();
    curta(&r);
    diz(
        &r,
        &[
            "impedem a impressão",
            "furo de",
            "→ reparar_furos",
            "plano em",
        ],
    );
    assert!(corrigir(&[&t, &plano]).is_ok());
    let chapa = gravar(
        &p,
        "c.mixer",
        &Cena::de("a", formas::caixa(30.0, 30.0, 8.0)),
    );
    let r = imprimir(&[&chapa, "--plano", &plano]).unwrap();
    diz(
        &r,
        &[
            "pronta para imprimir com o perfil fdm",
            "sugestão: face de 900 mm²",
            "nenhum plano",
        ],
    );
    diz(
        &imprimir(&[&t, "--tudo"]).unwrap(),
        &["--plano ARQ.json grava"],
    );
    recusa(imprimir(&[]), "uso: mixer imprimir");
}

#[test]
fn logo_mostra_se_serve_e_a_largura_que_serve() {
    separar(&[]).unwrap();
    let p = Pasta::nova("pecas-logo");
    let a = p.em("a.png");
    image::GrayImage::from_fn(200, 160, |x, y| {
        let t = x % 20 < 6 && (10..150).contains(&y);
        image::Luma([if t { 10 } else { 250 }])
    })
    .save(&a)
    .unwrap();
    let (png, npz) = (p.em("b.png"), p.em("b.npz"));
    let r = logo(&[&a, "--largura", "60", "--saida", &png]).unwrap();
    diz(&r, &["10 pedaço(s), traço de 1.26 mm", "b.png", "serve"]);
    assert!(image::open(&png).unwrap().width() > 100);
    logo(&[&a, "--largura", "60", "--saida", &npz]).unwrap();
    assert!(fs::metadata(&npz).unwrap().len() > 1000);
    let e = logo(&[&a, "--largura", "14"]).unwrap_err();
    assert!(matches!(e, crate::saida::Falha::Nao(_)));
    diz(&e, &["mm de largura ele sai"]);
    recusa(logo(&[&a]), "diga --largura");
    recusa(logo(&[&a, "--largura", "1"]), "vai de 2 a 1000");
    recusa(logo(&[]), "uso: mixer logo");
}

#[test]
fn primeira_camada_em_imagem() {
    separar(&["x", "--ajustar", "perfis.fdm.brim.lugar=fora_e_dentro"]).unwrap();
    let p = Pasta::nova("pecas-primeira");
    let bloco = Obra::de(&formas::caixa(30.0, 30.0, 5.0));
    let mut o = combinar(
        &bloco,
        &Obra::de(&cilindro(6.0, -1.0, 1.0)),
        Conta::Subtrair,
    )
    .unwrap()
    .obra;
    o.compactar();
    let a = gravar(&p, "a.mixer", &Cena::de("a", o.malha()));
    let png = p.em("p.png");
    let r = primeira(&[&a, &png]).unwrap();
    curta(&r);
    diz(
        &r,
        &[
            "mm² na mesa",
            "113 mm² de rebaixo",
            "vermelho o que o brim tapa",
        ],
    );
    let i = image::open(&png).unwrap().to_rgb8();
    for cor in [
        [70, 90, 120],
        [150, 215, 160],
        [215, 60, 50],
        [240, 190, 90],
    ] {
        assert!(i.pixels().any(|p| p.0 == cor), "falta {cor:?}");
    }
    let j = p.em("p.json");
    primeira(&[&a, &png, "--json", &j]).unwrap();
    let v: Value = serde_json::from_slice(&fs::read(&j).unwrap()).unwrap();
    let filas = v["pontos"].as_array().unwrap();
    let meio = filas[filas.len() / 2].as_str().unwrap();
    assert!(meio.starts_with("..") && ["b", "#", "x", "o"].iter().all(|c| meio.contains(c)));
    let duas = gravar(&p, "d.mixer", &encaixe(0.3));
    recusa(primeira(&[&duas, &png, "--json", &j]), "diga qual peça");
    recusa(primeira(&[&a]), "uso: mixer primeira");
}

/// Item 8.44: quem lê o JSON também fica sabendo que não havia peças perto.
#[test]
fn sem_pecas_perto_grava_o_motivo() {
    separar(&[]).unwrap();
    let p = Pasta::nova("pecas-longe");
    let mut c = encaixe(0.3);
    c.objetos[1].malha = mover(c.objetos[1].malha.clone(), [0.0, 0.0, 90.0]);
    let json = p.em("r.json");
    recusa(
        conferir_pecas(&[&gravar(&p, "longe.mixer", &c), "--json", &json]),
        "não há duas peças perto",
    );
    let v: Value = serde_json::from_slice(&fs::read(&json).unwrap()).unwrap();
    assert_eq!(
        v[0]["pecas"],
        serde_json::json!(["Figura.base", "Figura.pino"])
    );
    let motivo = v[0]["motivos"][0].as_str().unwrap();
    assert!(motivo.contains("não há duas peças perto"), "{motivo}");
    // Uma peça sozinha também não tem com quem encaixar.
    c.objetos.truncate(1);
    let e = conferir_pecas(&[&gravar(&p, "uma.mixer", &c), "--json", &json]).unwrap_err();
    assert!(matches!(e, crate::saida::Falha::Nao(_)));
    let v: Value = serde_json::from_slice(&fs::read(&json).unwrap()).unwrap();
    assert_eq!(v[0]["pecas"], serde_json::json!(["Figura.base", ""]));
}
