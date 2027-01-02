//! Item 9B.10: o objeto real em que a peça encaixa, no mesmo trabalho e com as medidas dela.

use super::volume;
use crate::{
    comum::{Pasta, consta},
    pedir::Balcao,
};
use motor::{
    Cena, Malha, arquivos,
    camadas::Config,
    contrato::Uso,
    formas,
    formula::{Formula, Real},
    plugin::Autorizacao,
    projeto::{Conferido, Malhas, Projeto, conferir_projeto},
};
use serde_json::{Value, json};

const ANEL: &str = "construir peca=anel forma=cilindro x=100 altura=8 \
                    diametro=\"aro + 2 * folga(deslizante) + 6\" medidas={\"aro\":30}";
const BOCA: &str = "construir peca=anel parte=boca forma=furo x=100 \
                    diametro=\"aro + 2 * folga(deslizante)\"";
const LENTE: &str = "construir peca=lente contraparte_de=anel forma=cilindro x=100 \
                     diametro=aro altura=8";

fn com_anel(nome: &str) -> Balcao {
    let mut b = Balcao::novo(nome, &Cena::de("Figura", formas::caixa(20.0, 20.0, 30.0)));
    for l in [ANEL, BOCA] {
        faz(&mut b, l);
    }
    b
}

fn com_lente(nome: &str) -> Balcao {
    let mut b = com_anel(nome);
    faz(&mut b, LENTE);
    b
}

#[track_caller]
fn faz(b: &mut Balcao, l: &str) -> Vec<String> {
    let r = b.seguir(l).unwrap();
    assert_eq!(r.recusa, None, "{l}");
    let l = r.passos.iter().flat_map(|a| &a.passos);
    l.flat_map(|p| p.avisos.clone()).collect()
}

#[track_caller]
fn nega(b: &mut Balcao, l: &str, diz: &str) -> Vec<String> {
    let antes = b.s.cena().clone();
    let r = b.seguir(l).unwrap().recusa.expect(l);
    assert!(r.motivo.contains(diz), "{l}: {r:?}");
    assert!(*b.s.cena() == antes);
    r.saidas
}

fn malha(b: &Balcao, peca: &str) -> Malha {
    let c = b.s.cena();
    c.malha_no_lugar(c.peca(peca).unwrap())
}

fn largura(m: &Malha) -> f64 {
    let d = m.medir();
    d.maximo[0] - d.minimo[0]
}

#[test]
fn usa_a_medida_da_peca_e_as_duas_mudam_juntas() {
    let mut b = com_lente("real-muda");
    volume(&malha(&b, "lente"));
    assert!((largura(&malha(&b, "lente")) - 30.0).abs() < 0.02);
    let f = b.s.cena().objetos[2].formula.clone().unwrap();
    // Só o que ela usa vem da peça, e o que é dela leva o nome dela.
    let certo = Real {
        de: "anel".into(),
        herda: vec!["aro".into()],
    };
    assert_eq!(f.real, Some(certo));
    let nomes: Vec<&String> = f.medidas.keys().collect();
    assert_eq!(nomes, ["aro", "lente_altura", "lente_diametro", "lente_x"]);

    let l = faz(&mut b, "trocar peca=anel medida=aro valor=31");
    consta(&l, "anel: aro: de 30 para 31 mm");
    consta(&l, "lente: aro: de 30 para 31 mm");
    assert_eq!(b.s.passos().len(), 4);
    assert!((largura(&malha(&b, "lente")) - 31.0).abs() < 0.02);
    // Sem dizer a peça não há dúvida: a medida é de uma só.
    faz(&mut b, "trocar medida=aro valor=32");
    assert!((largura(&malha(&b, "lente")) - 32.0).abs() < 0.02);
    faz(&mut b, "trocar peca=lente medida=lente_altura valor=5");
    assert_eq!(malha(&b, "lente").medir().maximo[2], 5.0);
    // Uma parte nova usa outra medida da peça.
    faz(
        &mut b,
        "construir peca=lente parte=aba forma=cilindro x=100 diametro=diametro altura=1",
    );
    let f = b.s.cena().objetos[2].formula.clone().unwrap();
    assert_eq!(f.real.unwrap().herda, ["aro", "diametro"]);
}

#[test]
fn o_que_a_deixaria_sem_a_peca_e_recusado() {
    let mut b = com_lente("real-recusa");
    let l = nega(
        &mut b,
        "trocar peca=lente medida=aro valor=32",
        "aro é medida de anel, e lente só a usa",
    );
    assert_eq!(l, ["peca=anel"]);
    let x = "construir peca=x forma=cilindro altura=5 contraparte_de=";
    nega(
        &mut b,
        &format!("{x}lente diametro=5"),
        "também é um objeto real, de anel",
    );
    nega(&mut b, &format!("{x}x diametro=5"), "não há peça x");
    nega(
        &mut b,
        &format!("{x}Figura diametro=5"),
        "é malha, sem medidas com nome",
    );
    nega(
        &mut b,
        &format!("{x}anel diametro=aro medidas={{\"aro\":3}}"),
        "aro já é medida de anel",
    );
    nega(
        &mut b,
        "construir peca=lente parte=p contraparte_de=anel forma=cilindro diametro=5 altura=5",
        "contraparte_de só vale na peça nova",
    );
    nega(
        &mut b,
        "em \"anel\": apagar_peca",
        "lente é o objeto real de anel",
    );
    nega(&mut b, "em \"lente\": mover x=5", "lente é um objeto real");
    let recusa = |b: &mut Balcao, op: Value, diz: &str| {
        let p = motor::plano::Plano::ler(&json!({"operacoes": [op]})).unwrap();
        let antes = b.s.cena().clone();
        match b.s.corrigir(&p) {
            Err(e) => assert!(e.contains(diz), "{e}"),
            Ok(r) => consta(&r.motivos, diz),
        }
        assert!(*b.s.cena() == antes);
    };
    recusa(
        &mut b,
        json!({"op": "virar_malha", "peca": "anel"}),
        "apague lente antes",
    );
    recusa(
        &mut b,
        json!({"op": "virar_malha", "peca": "lente"}),
        "não mudaria junto",
    );
    recusa(
        &mut b,
        json!({"op": "esculpir_casca", "peca": "lente"}),
        "não se esculpe",
    );
    recusa(
        &mut b,
        json!({"op": "trocar_medida", "peca": "lente", "medidas": {"aro": 9}}),
        "aro é medida de anel",
    );
    recusa(
        &mut b,
        json!({"op": "parentear", "objeto": "anel", "pai": "lente"}),
        "presa a um objeto real",
    );
    recusa(
        &mut b,
        json!({"op": "peca_formula", "nome": "y", "contraparte_de": "anel", "posicao": [1, 0, 0],
               "passos": [{"forma": {"tipo": "cubo", "lado": 5}}]}),
        "",
    );
    // Quem escreve a fórmula à mão não põe a marca.
    let f = json!({"passos": [{"forma": {"tipo": "esfera", "raio": 5}}], "real": {"de": "anel"}});
    let e = Formula::com_ditos(&f.to_string()).map(|_| ()).unwrap_err();
    assert!(e.contains("contraparte_de") || e.contains("real"), "{e}");
}

#[test]
fn anda_e_troca_de_nome_com_a_peca() {
    let mut b = com_lente("real-anda");
    let l = faz(&mut b, "em \"anel\": mover x=5");
    consta(&l, "lente, o objeto real, foi junto com anel");
    let meio = |b: &Balcao, n: &str| {
        let d = malha(b, n).medir();
        (d.minimo[0] + d.maximo[0]) / 2.0
    };
    assert!((meio(&b, "lente") - 105.0).abs() < 1e-3);
    assert!((meio(&b, "anel") - 105.0).abs() < 1e-3);
    faz(&mut b, "em \"anel\": renomear nome=aba");
    let l = faz(&mut b, "trocar peca=aba medida=aro valor=33");
    consta(&l, "lente: aro: de 30 para 33 mm");
    assert!((meio(&b, "lente") - 105.0).abs() < 1e-3);
    // Sem o objeto real, a peça se apaga; ele sozinho não é uma figura.
    let op = json!({"op": "apagar_peca", "objeto": "Figura"});
    let r =
        b.s.corrigir(&motor::plano::Plano::ler(&json!({"operacoes": [op]})).unwrap());
    assert_eq!(r.unwrap().motivos, Vec::<String>::new());
    nega(&mut b, "em \"aba\": apagar_peca", "aba é a única peça dela");
    faz(&mut b, "em \"lente\": apagar_peca");
    assert!(!b.s.cena().tem_real());
}

#[test]
fn nao_conta_como_peca_nem_vai_para_a_impressora() {
    let mut b = com_anel("real-fora");
    let sem = b.s.cena().clone();
    let antes = b.mostrar("mostrar pecas").unwrap();
    faz(&mut b, LENTE);
    let com = b.s.cena().clone();
    assert!(com.clone().no_lugar() == sem.clone().no_lugar());
    assert_eq!(com.toda_no_lugar().objetos.len(), 3);
    assert!(com.toda_no_lugar().objetos[2].e_real());
    let depois = b.mostrar("mostrar pecas").unwrap();
    assert_eq!(format!("{depois:?}"), format!("{antes:?}"));
    // Todo formato de imprimir ou mostrar sai igual; o do motor guarda tudo.
    let p = Pasta::nova("real-grava");
    for f in ["stl", "3mf", "obj", "ply", "glb"] {
        let l = [&sem, &com].map(|c| {
            let pasta = p.em(if c.tem_real() { "com" } else { "sem" });
            std::fs::create_dir_all(&pasta).unwrap();
            let a = std::path::Path::new(&pasta).join(format!("x.{f}"));
            arquivos::gravar(c, &a).unwrap();
            std::fs::read(a).unwrap()
        });
        assert!(l[0] == l[1], "{f}");
    }
    let a = p.em("tudo.mixer");
    arquivos::gravar(&com, a.as_ref()).unwrap();
    assert!(arquivos::ler(a.as_ref(), None).unwrap().cena == com);
    // Mexer em tudo não mexe nela sozinha, e a área de quem não a chama não a pega.
    faz(&mut b, "em tudo: mover z=2");
    assert_eq!(malha(&b, "lente").medir().minimo[2], 2.0);
}

/// Numa figura pintada, a peça nova traz um material neutro: o do objeto real fica só no trabalho.
#[test]
fn na_figura_pintada_nem_o_material_dela_sai() {
    let mut c = Cena::de("boneco", formas::caixa(20.0, 20.0, 30.0));
    c.materiais.push(motor::Material::novo("pele"));
    let mut b = Balcao::novo("real-pintada", &c);
    faz(
        &mut b,
        "construir peca=boneco parte=furo forma=furo diametro=\"pino + 2 * folga(pino)\" \
         altura=5 medidas={\"pino\":6}",
    );
    let sem = b.s.cena().clone();
    faz(
        &mut b,
        "construir peca=eixo contraparte_de=boneco forma=cilindro diametro=pino altura=4",
    );
    let com = b.s.cena().clone();
    assert_eq!(com.materiais.len(), sem.materiais.len() + 1);
    assert!(com.sem_reais() == sem);
    assert!(com.no_lugar() == sem.no_lugar());
}

#[test]
fn formula_sem_a_marca_se_escreve_como_antes() {
    let f = super::com(
        json!({"a": 5}),
        json!([{"forma": {"tipo": "esfera", "raio": "a"}}]),
    );
    assert!(!serde_json::to_string(&f).unwrap().contains("real"));
}

fn conferir(pasta: &Pasta, v: &Value) -> Result<Conferido, String> {
    let p = Projeto::ler(&v.to_string())?;
    let m = Malhas::abrir(&p, pasta.0.as_ref())?;
    let nada = Autorizacao::default();
    conferir_projeto(&p, &m, &Config::padrao(), pasta.em("fora").as_ref(), nada)
}

#[test]
fn o_projeto_le_do_trabalho_como_leria_do_stl() {
    let mut b = com_lente("real-projeto");
    let p = Pasta::nova("real-projeto-json");
    let v1 = b.s.gravar(None).unwrap();
    let mut so = b.s.cena().clone().no_lugar();
    so.objetos.remove(0);
    arquivos::gravar(&so, p.em("anel.stl").as_ref()).unwrap();
    let t = b.s.trabalho.pasta.to_string_lossy().into_owned();
    let lente = json!({"trabalho": t, "peca": "lente"});
    let com = |anel: Value| {
        json!({"formato": 1, "perfil": "fdm", "pecas": {"anel": anel},
            "contrapartes": {"lente": lente}, "zonas_livres": {},
            "encaixes": [{"peca": "anel", "contraparte": "lente", "tipo": "deslizante",
                          "eixo": [0, 0, 1]}]})
    };
    let mut a = conferir(&p, &com(json!({"stl": "anel.stl"}))).unwrap();
    let mut r = conferir(&p, &com(json!({"trabalho": t, "peca": "anel"}))).unwrap();
    assert!(r.passa, "{:?}", r.problemas);
    assert_eq!(r.lidas["anel"], format!("{t}/{v1}, peça anel"));
    a.lidas.clear();
    r.lidas.clear();
    let texto = |c: &Conferido| serde_json::to_value(c).unwrap();
    assert_eq!(texto(&a), texto(&r));
    assert!(texto(&a).get("lidas").is_none());

    // Trocou a medida: o projeto vale sem ninguém refazer nada, e a versão antiga ainda se lê.
    faz(&mut b, "trocar peca=anel medida=aro valor=31");
    let v2 = b.s.gravar(None).unwrap();
    let r = conferir(&p, &com(json!({"trabalho": t, "peca": "anel"}))).unwrap();
    assert!(r.passa && r.lidas["lente"].contains(&v2), "{:?}", r.lidas);
    let velha = json!({"trabalho": t, "peca": "anel", "versao": v1});
    let r = conferir(&p, &com(velha)).unwrap();
    assert!(!r.passa && r.lidas["anel"].contains(&v1));

    for (anel, diz) in [
        (
            json!({"stl": "a", "trabalho": "b", "peca": "c"}),
            "e não os dois",
        ),
        (json!({"stl": "a", "peca": "c"}), "são de quem diz trabalho"),
        (json!({"trabalho": "b"}), "falta peca"),
        (json!({}), "falta stl, ou trabalho e peca"),
        (json!({"trabalho": t, "peca": "nada"}), "não há peça nada"),
        (
            json!({"trabalho": t, "peca": "anel", "versao": "v99"}),
            "v99",
        ),
    ] {
        let e = conferir(&p, &com(anel)).map(|_| ()).unwrap_err();
        assert!(e.contains(diz) && e.contains("anel"), "{e}");
    }
    b.s.trabalho.descartar(&v1, "não serviu").unwrap();
    let e = conferir(
        &p,
        &com(json!({"trabalho": t, "peca": "anel", "versao": v1})),
    );
    assert!(e.map(|_| ()).unwrap_err().contains("descartada"));
}

#[test]
fn o_lado_da_mesa_guardado_vale_no_projeto() {
    let mut b = com_anel("real-lado");
    let op = json!({"op": "mesa", "objeto": "anel", "lado": [0, 0, 1]});
    b.s.corrigir(&motor::plano::Plano::ler(&json!({"operacoes": [op]})).unwrap())
        .unwrap();
    b.s.gravar(None).unwrap();
    let p = Pasta::nova("real-lado-json");
    let t = b.s.trabalho.pasta.to_string_lossy().into_owned();
    let com = |x: Value| json!({"formato": 1, "perfil": "fdm", "pecas": {"anel": x}});
    let r = conferir(&p, &com(json!({"trabalho": t, "peca": "anel"}))).unwrap();
    assert_eq!(r.pecas[0].lado, [0.0, 0.0, 1.0]);
    let r = conferir(
        &p,
        &com(json!({"trabalho": t, "peca": "anel", "lado": [0, 0, -1]})),
    );
    assert_eq!(r.unwrap().pecas[0].lado, [0.0, 0.0, -1.0]);
}

#[test]
fn a_folga_vem_do_perfil() {
    let b = com_anel("real-folga");
    let u = Uso::novo(&Config::padrao(), "fdm").unwrap();
    let folga = u.encaixes.folga("deslizante", &u.perfil).unwrap();
    let f = b.s.cena().objetos[1].formula.clone().unwrap();
    assert_eq!(f.folgas["deslizante"], folga);
}
