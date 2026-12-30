//! Itens 8.29, 8.73 a 8.75, 8.77, 8.80, 8.82, 8.86 e 8.87: as ordens da linha, na figura aberta.

use crate::{
    config::separar,
    linha::linha,
    sessao::sessao,
    terminal::{abrir, pedido},
    testes::{bola, boneco, boneco_de, comum::Pasta, crescer, diz, mover, recusa},
    trabalho::olhar,
};
use motor::{Cena, Objeto, formas};
use std::path::Path;

fn ordem(t: &str, l: &str) -> String {
    linha(&[t, l]).unwrap_or_else(|e| panic!("{l}: {e}"))
}

fn digita(t: &str, linhas: &str) -> String {
    let mut s = Vec::new();
    abrir(&pedido(&[t]).unwrap(), linhas.as_bytes(), &mut s).unwrap();
    String::from_utf8(s).unwrap()
}

/// Uma caixa que encaixa num furo de outra, com folga de 0,3 mm.
fn encaixe() -> Cena {
    let mut c = Cena::de(
        "base",
        mover(formas::caixa(20.0, 20.0, 4.0), [0.0, 0.0, 0.0]),
    );
    let tampa = mover(formas::caixa(20.0, 20.0, 4.0), [0.0, 0.0, 4.3]);
    c.objetos.push(Objeto::novo("tampa", tampa));
    c
}

#[test]
fn versoes_se_comparam_e_se_escolhem() {
    let p = Pasta::nova("ordens-versoes");
    let t = boneco(&p);
    crescer(&t, 1.1);
    crescer(&t, 1.1);
    diz(
        &ordem(&t, "comparar v01 com v02 com imagem"),
        &["comparar_v01_v02.png"],
    );
    assert!(Path::new(&t).join("comparar_v01_v02.png").exists());
    ordem(&t, "comparar v01");
    diz(&ordem(&t, "ir para v01"), &["agora na v01"]);
    assert_eq!(olhar(&t).unwrap().1, "v01");
    diz(&ordem(&t, "desfazer"), &["voltou para a v00"]);
    diz(&ordem(&t, "refazer"), &["foi para a v01"]);
    recusa(linha(&[&t, "comparar v09 com v01"]), "v09");
    recusa(linha(&[&t, "ir para v09"]), "v09");
    recusa(
        linha(&[&t, "simular em tudo: mover z=1; ir para v00"]),
        "simular não muda",
    );
    // Depois da linha, a ordem vê a versão que ela criou.
    diz(
        &ordem(&t, "em tudo: mover z=1; comparar v03"),
        &["v01 → v03"],
    );
    // A ordem que falha conta que a linha já foi feita.
    let e = linha(&[&t, "em tudo: mover z=1; ir para v77"]).unwrap_err();
    diz(&e, &["v03 → v04", "v77"]);
}

#[test]
fn a_area_ganha_nome_trava_e_vira_zona_livre() {
    let p = Pasta::nova("ordens-areas");
    let t = boneco(&p);
    diz(
        &ordem(
            &t,
            "zona livre \"tampa\" em caixa -20,-20,21 até 20,20,40 distancia=0.5",
        ),
        &["é zona livre"],
    );
    diz(&ordem(&t, "tirar zona livre \"tampa\""), &["não é mais"]);
    recusa(linha(&[&t, "tirar zona livre \"tampa\""]), "tampa");
    diz(
        &ordem(
            &t,
            "travar bola 0,0,20 raio 5 nome=\"rosto\" porque \"aprovado\"",
        ),
        &["\"rosto\" travada"],
    );
    recusa(
        linha(&[&t, "travar bola 0,0,20 raio 5 porque \"x\""]),
        "dê um nome",
    );
    recusa(
        linha(&[&t, "em bola 0,0,20 raio 4: mover z=0.5"]),
        "destravar \"rosto\" porque",
    );
    recusa(
        linha(&[&t, "em bola 0,0,20 raio 4: puxar vetor=0,0,0.5"]),
        "destravar",
    );
    diz(
        &ordem(&t, "destravar \"rosto\" porque \"vou refazer\""),
        &["destravada"],
    );
    ordem(&t, "em bola 0,0,20 raio 4: mover z=0.5");
    recusa(linha(&[&t, "chamar \"x\" = tudo"]), "área em palavras");
    recusa(linha(&[&t, "esquecer \"x\""]), "busca com nome");
    diz(
        &ordem(&t, "chamar \"pontas\" = partes onde parede < 0.8"),
        &["\"pontas\" guardada"],
    );
    diz(&ordem(&t, "esquecer \"pontas\""), &["esquecida"]);
}

#[test]
fn o_aceite_vale_ate_piorar() {
    let p = Pasta::nova("ordens-aceite");
    // Uma lâmina fina demais.
    let t = boneco_de(&p, &Cena::de("x", formas::caixa(20.0, 0.3, 20.0)));
    let e = linha(&[&t, "conferir tudo"]).unwrap_err();
    diz(&e, &["impressão: "]);
    recusa(linha(&[&t, "aceitar P99 porque \"x\""]), "P99");
    recusa(
        linha(&[&t, "aceitar problemas onde tipo = \"nada\" porque \"x\""]),
        "nenhum problema",
    );
    recusa(linha(&[&t, "aceitar P1"]), "porque");
    diz(
        &ordem(
            &t,
            "aceitar problemas onde impede = \"sim\" porque \"é só um teste\"",
        ),
        &["aceito: ", "piorar"],
    );
    // O que foi aceito não trava a entrega, e ela diz isso.
    diz(
        &ordem(&t, "exportar stl"),
        &["exportada e conferida", "aceito antes: P1", "é só um teste"],
    );
    diz(&ordem(&t, "onde nasceu P1"), &["P1 já estava na v00"]);
    diz(&ordem(&t, "deixar de aceitar P1"), &["volta a contar"]);
    recusa(linha(&[&t, "onde nasceu P1, P2"]), "onde nasceu P7");
}

#[test]
fn confere_encaixe_e_montagem() {
    let p = Pasta::nova("ordens-encaixe");
    let t = boneco_de(&p, &encaixe());
    let r = linha(&[&t, "conferir encaixe de \"tampa\" com \"base\""]);
    let r = r.unwrap_or_else(|e| e.to_string());
    diz(&r, &["tampa"]);
    let r = linha(&[&t, "conferir montagem"]);
    assert!(!r.unwrap_or_else(|e| e.to_string()).is_empty());
    let r = linha(&[&t, "conferir tudo"]);
    diz(
        &r.unwrap_or_else(|e| e.to_string()),
        &["impressão: ", "encaixe: ", "montagem: "],
    );
}

#[test]
fn ver_e_exportar() {
    let p = Pasta::nova("ordens-ver");
    let t = boneco(&p);
    diz(&ordem(&t, "ver tudo"), &["ver.png"]);
    let a = p.em("f.png");
    ordem(
        &t,
        &format!("ver bola 0,0,20 raio 5 de cima sem sombra saida=\"{a}\""),
    );
    assert!(Path::new(&a).exists());
    recusa(linha(&[&t, "ver \"nariz\""]), "nariz");
    let r = ordem(&t, "exportar stl ate=4000 triângulos forcar=\"teste\"");
    diz(&r, &[".stl"]);
    // No terminal, o que não virou versão não se exporta.
    let r = digita(&t, "em tudo: mover z=1; exportar stl\n");
    diz(&r, &["há passos sem gravar"]);
}

#[test]
fn o_cupom_e_o_que_a_impressora_disse() {
    let p = Pasta::nova("ordens-cupom");
    p.com(
        "cfg/perfis.json",
        r#"{"formato": 1, "perfis": {"fdm": {}}}"#,
    );
    let cfg = p.em("cfg");
    separar(&["linha", "--config", &cfg]).unwrap();
    let t = boneco(&p);
    let r = ordem(&t, "cupom atrito folga={0.05 | 0.1}");
    diz(
        &r,
        &[
            "cupom_atrito.3mf",
            "1 = folga 0.05 mm · 2 = folga 0.1 mm",
            "serviu atrito FOLGA",
        ],
    );
    recusa(linha(&[&t, "cupom cola"]), "cola");
    diz(
        &ordem(
            &t,
            "não serviu atrito folga=0.05 porque \"travou\" usando perfil=fdm",
        ),
        &["0.05 mm por lado não serviu", "ainda é a que vale"],
    );
    ordem(
        &t,
        "não serviu atrito folga=0.05 porque \"de novo\" usando perfil=fdm",
    );
    diz(
        &ordem(&t, "cupom atrito folga=0.05, 0.1 usando perfil=fdm"),
        &["aviso: 0.05 já não serviu"],
    );
    diz(
        &ordem(&t, "serviu atrito folga=0.05 usando perfil=fdm"),
        &["passa a ter folga de 0.05 mm"],
    );
    let q = crate::config::ativa().unwrap().perfil("fdm").unwrap();
    assert!(q.nao_serviram["atrito"].is_empty());
    recusa(linha(&[&t, "serviu atrito"]), "diga a folga");
    // No treino, a configuração é a de verdade.
    let mut s = Vec::new();
    let r = abrir(
        &pedido(&["--treino", "--registro", &p.em("treino.txt")]).unwrap(),
        &b"serviu atrito folga=0.1\n"[..],
        &mut s,
    );
    r.unwrap();
    diz(&String::from_utf8(s).unwrap(), &["fora dele"]);
    separar(&[]).unwrap();
}

#[test]
fn as_ordens_no_terminal_e_na_sessao() {
    let p = Pasta::nova("ordens-terminal");
    let t = boneco(&p);
    let r = digita(
        &t,
        "ajuda ordens\nem tudo: mover z=1; comparar v00\ngravar\nir para v00\ndesfazer\n\
         chamar \"meio\" = \"tudo\"\nem tudo: mover z=1; ir para v01\nem tudo: voar; ir para v01\n",
    );
    diz(
        &r,
        &[
            "escolher 2",
            "gravei a v01",
            "agora na v00",
            "sem gravar sobre a v00",
            "erro: ",
        ],
    );
    let p = Pasta::nova("ordens-sessao");
    let t = boneco(&p);
    let mut s = Vec::new();
    let e = "linha em tudo: mover z=1; ver tudo\nlinha ir para v00\nlinha comparar v88\nsair\n";
    sessao(&[&t], e.as_bytes(), &mut s).unwrap();
    diz(
        &String::from_utf8(s).unwrap(),
        &["ver.png", "sem gravar sobre", "v88"],
    );
}

#[test]
fn refazer_passos_leva_a_mudanca_para_outra_base() {
    let p = Pasta::nova("ordens-refazer");
    let t = boneco_de(&p, &bola(10.0));
    crescer(&t, 1.1);
    crescer(&t, 1.2);
    diz(
        &ordem(&t, "refazer passos de v02 até v02 sobre v00"),
        &["1 passo(s) refeitos sobre a v00"],
    );
    recusa(
        linha(&[&t, "refazer passos de v02 até v09 sobre v00"]),
        "v09",
    );
}

#[test]
fn a_ordem_vira_json_e_volta() {
    let j = |l: &str| linha(&["--json", l]).unwrap();
    let e = |v: &str| linha(&["--escrita", v]).unwrap();
    for l in [
        "comparar v01 com v03",
        "em \"capa\": mover z=1; conferir montagem; ver \"capa\" de frente",
        "conferir montagem; exportar stl, 3mf",
        "mostrar parede de partes; ver tudo",
    ] {
        assert_eq!(j(&e(&j(l))), j(l), "{l}");
    }
    recusa(linha(&["--json", "{\"depois\": 3}"]), "lista de ordens");
    diz(
        &j("simular em \"capa\": engrossar ate={1.2 | 1.6}"),
        &["\"opcoes\":[", "\"ate\":1.6"],
    );
}
