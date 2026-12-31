//! Etapa 7.28: nenhum número de impressão fica preso no código. Cada campo da configuração
//! de fábrica muda por fora, um de cada vez, e a resposta do motor muda junto.

use crate::{
    comum::Pasta,
    entre::{cilindro, em, encaixe, sem},
    logo::imagem,
    oficina::fazer,
};
use glam::DVec3;
use motor::{
    Cena, Malha, Objeto, Vizinhanca,
    analise::analisar_com,
    camada::{alturas_que_fecham, escadas},
    camadas::Config,
    caminho::sair,
    contrato::{Registro, Uso},
    cuidados::cuidados,
    cupom::{De, em_pe, montar},
    encaixe::Proprio,
    entre::{Espera, Pronta, conferir, conferir_prontas},
    exportar::exportar,
    fisica::fisica,
    formas,
    guia::Guia,
    perfil::LugarDoBrim,
    primeira::desenhar,
    prontas,
    trabalho::Trabalho,
};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

fn uso(c: &Config) -> Uso {
    Uso::novo(c, "fdm").unwrap()
}

fn medidas(m: &Malha) -> String {
    let d = m.medir();
    format!("{:?} {:?} {:.4}", d.minimo, d.maximo, d.volume)
}

/// O que a operação faz na cena, em números, ou por que ela recusou.
fn operar(c: &Config, cena: &Cena, op: &str, p: &Value) -> String {
    let mut d = cena.clone();
    let todas: Vec<usize> = (0..d.objetos.len()).collect();
    let r = Registro::default()
        .chamar_com(op, p, &uso(c))
        .and_then(|o| o.aplicar(&mut d, &todas));
    match r {
        Ok(()) => d.malhas().map(medidas).collect::<Vec<_>>().join("\n"),
        Err(e) => e,
    }
}

/// Um bloco com um rebaixo por baixo, um degrau perto da mesa, uma chapa de 1,4 mm, um fio de
/// 2,2 mm, uma aba a 51 graus e um farelo solto.
fn dificil() -> Cena {
    let base = sem(
        &formas::caixa(30.0, 30.0, 10.0),
        &em(formas::caixa(40.0, 40.0, 0.5), [25.0, 0.0, 0.0]),
    );
    let partes = [
        base,
        em(formas::caixa(20.0, 1.4, 11.0), [0.0, 10.0, 9.0]),
        cilindro(1.1, 9.0, 25.0),
        em(prontas::cone(2.0, 10.0, 10.0, 48), [-8.0, -8.0, 9.5]),
        em(formas::cubo(0.2), [0.0, 0.0, 40.0]),
    ];
    let mut junta = formas::juntar(&partes[..1]);
    for p in &partes[1..4] {
        junta = crate::entre::com(&junta, p);
    }
    Cena::de("Figura", formas::juntar(&[junta, partes[4].clone()]))
}

/// A análise inteira, sem a cópia das regras que vai junto.
fn analise(c: &Config, cena: &Cena) -> String {
    let (r, _) = analisar_com(cena, "fdm", c, &Guia::default()).unwrap();
    format!("{}\n{:?}\n{:?}", json!(r.pecas), r.impede, r.avisos)
}

/// Um bloco de 30 com um canal de 3 mm e um furo de 4 mm na face da mesa.
fn marcado() -> Malha {
    let canal = em(formas::caixa(20.0, 3.0, 2.0), [0.0, 5.0, -1.0]);
    let bloco = sem(&formas::caixa(30.0, 30.0, 8.0), &canal);
    sem(&bloco, &em(cilindro(2.0, -1.0, 9.0), [0.0, -7.0, 0.0]))
}

fn primeira(c: &Config, lugar: Option<LugarDoBrim>) -> String {
    let mut p = uso(c).perfil;
    p.brim.lugar = lugar.unwrap_or(p.brim.lugar);
    let d = desenhar(&marcado(), &p).unwrap();
    format!("{} {} {:?}", d.largura, d.lado_mm, d.pontos)
}

fn brim(c: &Config) -> String {
    primeira(c, Some(LugarDoBrim::ForaEDentro))
}

fn rampa(c: &Config) -> String {
    let mut m = formas::caixa(30.0, 30.0, 8.0);
    for p in &mut m.posicoes {
        if p[2] > 4.0 {
            p[2] += p[0] * 0.008;
        }
    }
    let p = uso(c).perfil;
    let l = escadas(&m, &Vizinhanca::nova(&m), &p);
    format!("{} {:?}", l.len(), alturas_que_fecham(8.0, &p))
}

fn pinos(c: &Config) -> String {
    let mut par = Cena::de("base", formas::caixa(30.0, 30.0, 10.0));
    let alto = em(formas::caixa(30.0, 30.0, 20.0), [0.0, 0.0, 10.0]);
    par.objetos.push(Objeto::novo("corpo", alto));
    let l = json!([{"centro": [-8, 0, 10]}, {"centro": [11.2, 0, 10]}]);
    let p = json!({"objeto_pino": "base", "objeto_furo": "corpo", "lista": l});
    operar(c, &par, "pinos", &p)
}

fn dividir(c: &Config, z: f64) -> String {
    let bloco = Cena::de("a", formas::caixa(30.0, 30.0, 40.0));
    let p = json!({"ponto": [0, 0, z], "normal": [0, 0, 1], "pino": {}});
    operar(c, &bloco, "dividir", &p)
}

/// Aberto em 0,3 de cada lado, com o topo do furo a 0,5 da ponta do pino.
fn par(c: &Config, folga: f64, tipo: &str) -> String {
    let u = uso(c);
    let espera = Espera {
        tipo: tipo.into(),
        eixo: Some(DVec3::Z),
    };
    let r = conferir(&encaixe(folga), [0, 1], &espera, &u.encaixes, &u.perfil).unwrap();
    format!("{} {}", r.em_texto(), json!(r))
}

/// Uma casquinha solta 1 mm acima do pino.
fn casca(c: &Config) -> String {
    let u = uso(c);
    let mut cena = encaixe(0.3);
    let solta = em(formas::cubo(0.2), [0.0, 0.0, 19.0]);
    cena.objetos[0].malha = formas::juntar(&[cena.objetos[0].malha.clone(), solta]);
    let espera = Espera {
        tipo: "pino".into(),
        eixo: None,
    };
    let r = conferir(&cena, [0, 1], &espera, &u.encaixes, &u.perfil).unwrap();
    r.cascas.to_string()
}

/// Um calço de 60 mm² com o lado da mesa escolhido.
fn calco(c: &Config) -> String {
    let calco = Cena::de("a", formas::caixa(6.0, 10.0, 3.0));
    analise(
        c,
        &fazer(&calco, "mesa", &json!({"lado": [0, 0, -1]})).unwrap(),
    )
}

fn montagem(c: &Config) -> String {
    let lado = [DVec3::X * 40.0];
    let rigor = uso(c).encaixes.conferir;
    let s = sair(&encaixe(0.3), 1, &[0], DVec3::Z, Some(&lado), &rigor).unwrap();
    format!("{s:?}")
}

fn cupom(c: &Config) -> String {
    let u = uso(c);
    let l = [montar(&De::Pino, None, &u).unwrap(), em_pe(&u).unwrap()];
    let l = l.iter().flat_map(|c| c.cena.malhas()).map(medidas);
    l.collect::<Vec<_>>().join("\n")
}

fn fresta(c: &Config) -> String {
    let cena = crate::vao::duas(0.5);
    let no_vao = |p: DVec3| p.x.abs() < 3.0 && p.y.abs() < 3.0 && (4.4..4.6).contains(&p.z);
    let onde = crate::oficina::faces(&cena, no_vao);
    let mut d = cena.clone();
    Registro::default()
        .chamar_com("fresta", &json!({}), &uso(c))
        .and_then(|o| o.aplicar_em(&mut d, &[0], &onde))
        .unwrap();
    medidas(&d.objetos[0].malha)
}

fn chapa(c: &Config) -> String {
    let chapa = Cena::de("a", formas::caixa(20.0, 20.0, 1.4));
    let muitos = fazer(&chapa, "subdividir", &json!({"vezes": 3})).unwrap();
    analise(c, &muitos)
}

fn gravado(c: &Config) -> String {
    let p = Pasta::nova("presos-logo");
    let risco = |x: f64, y: f64| (20.0..180.0).contains(&x) && (y - 30.0).abs() < 8.0;
    let a = imagem(&p, "a.png", [200, 60], risco);
    let chapa = Cena::de("a", formas::caixa(40.0, 20.0, 2.5));
    let q = json!({"imagem": a, "centro": [0, 0, 2.5], "normal": [0, 0, 1], "largura_mm": 25});
    operar(c, &chapa, "gravar_logo", &q)
}

fn traco(c: &Config) -> String {
    let m = motor::logo::Medidas::do_perfil(&uso(c).perfil, 30.0, false);
    format!("{m:?}")
}

fn corpo(c: &Config) -> String {
    let u = uso(c);
    let cena = Cena::de("a", formas::cubo(20.0));
    let p = Pasta::nova("presos-corpo");
    motor::esforco::empacotar_fisica(&cena, &u.perfil, &u.encaixes.conferir, None, &p.0).unwrap();
    assert!(fisica(&cena, &u.perfil, &u.encaixes.conferir).is_ok());
    std::fs::read_to_string(p.0.join("fisica.json")).unwrap()
}

fn lembretes(c: &Config) -> String {
    let cena = Cena::de("a", marcado());
    let (r, _) = analisar_com(&cena, "fdm", c, &Guia::default()).unwrap();
    cuidados(&r, &uso(c).perfil, false).join("\n")
}

fn sai(c: &Config) -> String {
    let p = Pasta::nova("presos-sai");
    let cena = Cena::de("a", formas::cubo(20.0));
    let mut t = Trabalho::criar(&p.0.join("t"), crate::versoes::ficha(), &cena).unwrap();
    t.config = c.clone();
    let r = exportar(&mut t, "v00", &["stl"], &[], None);
    r.map_or_else(|e| e, |_| "saiu".into())
}

/// Bloco pequeno que quase tomba.
fn em_pe_por_pouco() -> Cena {
    Cena::de("a", formas::caixa(9.0, 9.0, 20.0))
}

type Olhar = Box<dyn Fn(&Config) -> String>;

/// O campo, um valor diferente do de fábrica e a conta que precisa mudar com ele.
fn do_perfil() -> Vec<(&'static str, Value, Olhar)> {
    let dura = || Box::new(|c: &Config| analise(c, &dificil())) as Olhar;
    let magra = || Box::new(|c: &Config| analise(c, &em_pe_por_pouco())) as Olhar;
    vec![
        ("bico_mm", json!(0.6), Box::new(lembretes)),
        ("camada_mm", json!(0.3), Box::new(rampa)),
        ("linha_mm", json!(0.6), Box::new(traco)),
        ("parede_min_mm", json!(1.5), dura()),
        ("parede_recomendada_mm", json!(1.3), Box::new(chapa)),
        ("vao_min_mm", json!(0.6), Box::new(fresta)),
        ("saliencia_min_diametro_mm", json!(2.6), dura()),
        ("overhang_graus", json!(60), dura()),
        ("base_tolerancia_mm", json!(0.6), dura()),
        ("area_contato_min_mm2", json!(100), magra()),
        ("assenta_min_mm2", json!(70), Box::new(calco)),
        ("tombo_margem_mm", json!(5), magra()),
        ("farelo_mm3", json!(0.001), dura()),
        ("triangulos_max", json!(10), Box::new(sai)),
        ("entre_pecas_mm", json!(20), Box::new(pinos)),
        ("densidade_g_cm3", json!(2), magra()),
        ("parede_fatiador_mm", json!(2), magra()),
        ("infill", json!(0.5), magra()),
        ("primeira_camada.altura_mm", json!(0.3), Box::new(rampa)),
        ("primeira_camada.linha_mm", json!(0.8), Box::new(brim)),
        ("compensacao.contorno_mm", json!(0.4), Box::new(brim)),
        (
            "compensacao.furo_mm",
            json!(-0.4),
            Box::new(|c| primeira(c, None)),
        ),
        ("compensacao.primeira_camada_mm", json!(0.4), Box::new(brim)),
        (
            "brim.lugar",
            json!("dentro"),
            Box::new(|c| primeira(c, None)),
        ),
        ("brim.largura_mm", json!(1), Box::new(brim)),
        ("brim.distancia_mm", json!(0.6), Box::new(brim)),
        ("degrau.inclinacao_min_graus", json!(1), Box::new(rampa)),
        ("degrau.inclinacao_max_graus", json!(0.3), Box::new(rampa)),
        ("degrau.area_min_mm2", json!(2000), Box::new(rampa)),
        ("degrau.camadas_min", json!(4), Box::new(rampa)),
        ("logo.traco_linhas", json!(4), Box::new(gravado)),
        ("logo.vao_linhas", json!(4), Box::new(traco)),
        ("logo.profundidade_mm", json!(0.5), Box::new(gravado)),
        ("logo.sobra_min_mm", json!(2), Box::new(gravado)),
        ("material.nome", json!("ASA"), Box::new(corpo)),
        ("material.resistencia_mpa", json!(40), Box::new(corpo)),
        (
            "material.resistencia_entre_camadas_mpa",
            json!(11),
            Box::new(corpo),
        ),
        ("material.rigidez_mpa", json!(1800), Box::new(corpo)),
        (
            "material.fontes",
            json!({"rigidez_mpa": "ficha"}),
            Box::new(corpo),
        ),
        ("folgas", json!({"pino": 0.1}), Box::new(pinos)),
    ]
}

/// Os que não mudam conta nenhuma: o texto, o que é do projeto e o que vai inteiro para o 3MF.
const SO_GUARDA: [&str; 3] = ["descricao", "extra", "fatiador"];

/// Uma peça por fórmula com a casca liberada para esculpir.
fn esculpida(c: &Config) -> Cena {
    let mut cena = Cena::default();
    let r = Registro::default();
    let passos = json!([
        {"nome": "corpo", "forma": {"tipo": "caixa", "lados": [20, 20, 10]}},
        {"nome": "furo", "faz": "tirar", "forma": {"tipo": "furo", "diametro": 4, "altura": 10}}]);
    for (op, p) in [
        ("peca_formula", json!({"nome": "base", "passos": passos})),
        ("esculpir_casca", json!({"peca": "base", "exato": ["furo"]})),
    ] {
        let alvo: Vec<usize> = (0..cena.objetos.len()).collect();
        let feita = r.chamar_com(op, &p, &uso(c)).unwrap();
        feita.aplicar(&mut cena, &alvo).unwrap();
    }
    cena
}

fn dos_encaixes() -> Vec<(&'static str, Value, Olhar)> {
    let tipo = |f: f64, t: &'static str| Box::new(move |c: &Config| par(c, f, t)) as Olhar;
    let com_o_tipo = |t: &'static str| {
        Box::new(move |c: &Config| {
            let v = json!({"encaixes": {"pino": {"tipo": t}}});
            pinos(&c.clone().com("teste", &v).unwrap())
        }) as Olhar
    };
    vec![
        // Quem lê o tipo padrão é o comando `pecas-conferir`, com teste em `testes/cli`.
        (
            "padrao",
            json!("atrito"),
            Box::new(|c| uso(c).encaixes.padrao),
        ),
        ("tipos.pino.mede", json!("volume"), tipo(1.2, "pino")),
        ("tipos.pino.folga_mm", json!(0.2), com_o_tipo("pino")),
        (
            "tipos.pino.aceita_mm",
            json!([0.15, 0.35]),
            tipo(0.4, "pino"),
        ),
        ("tipos.atrito.mede", json!("volume"), tipo(1.2, "atrito")),
        ("tipos.atrito.folga_mm", json!(0.1), com_o_tipo("atrito")),
        (
            "tipos.atrito.aceita_mm",
            json!([0.0, 0.5]),
            tipo(0.3, "atrito"),
        ),
        (
            "tipos.deslizante.mede",
            json!("volume"),
            tipo(1.2, "deslizante"),
        ),
        (
            "tipos.deslizante.folga_mm",
            json!(0.3),
            com_o_tipo("deslizante"),
        ),
        (
            "tipos.deslizante.aceita_mm",
            json!([0.1, 0.2]),
            tipo(0.25, "deslizante"),
        ),
        ("tipos.livre.mede", json!("volume"), tipo(1.2, "livre")),
        ("tipos.livre.folga_mm", json!(0.5), com_o_tipo("livre")),
        (
            "tipos.livre.aceita_mm",
            json!([0.4, 1.0]),
            tipo(0.35, "livre"),
        ),
        // Longe demais e sem se tocar: num projeto, quem decide se isso impede é o tipo.
        (
            "tipos.livre.frouxo",
            json!("impede"),
            Box::new(|c| no_projeto(c, 1.3)),
        ),
        (
            "tipos.livre.sem_contato",
            json!("impede"),
            Box::new(|c| no_projeto(c, 4.0)),
        ),
        ("tipos.colado.mede", json!("volume"), tipo(1.2, "colado")),
        ("tipos.colado.folga_mm", json!(0.1), com_o_tipo("colado")),
        (
            "tipos.colado.aceita_mm",
            json!([0.0, 0.5]),
            tipo(0.3, "colado"),
        ),
        ("pino.tipo", json!("atrito"), Box::new(pinos)),
        ("pino.modo", json!("fixo"), Box::new(pinos)),
        ("pino.diametro_mm", json!(4), Box::new(pinos)),
        ("pino.entra_mm", json!(5), Box::new(pinos)),
        ("pino.fundo_mm", json!(1), Box::new(pinos)),
        ("pino.chanfro_mm", json!(0.2), Box::new(pinos)),
        ("pino.chato_mm", json!(1), Box::new(pinos)),
        ("pino.reservas", json!(3), Box::new(pinos)),
        ("pino.parede_mm", json!(3), Box::new(pinos)),
        ("pino.raiz_mm", json!(4), Box::new(|c| dividir(c, 3.5))),
        (
            "pino.fixo_diametro_mm",
            json!(5),
            Box::new(|c| dividir(c, 20.0)),
        ),
        (
            "pino.fixo_comprimento_mm",
            json!(5),
            Box::new(|c| dividir(c, 20.0)),
        ),
        ("pino.em_pe_diametro_min_mm", json!(3), Box::new(pinos)),
        (
            "conferir.cruza_max_mm3",
            json!(100),
            Box::new(|c| par(c, -0.2, "pino")),
        ),
        ("conferir.encosta_mm", json!(0.2), Box::new(montagem)),
        (
            "conferir.alem_mm",
            json!(0.05),
            Box::new(|c| par(c, 0.6, "pino")),
        ),
        ("conferir.casca_mm", json!(0.5), Box::new(casca)),
        ("conferir.caminho_passo_mm", json!(2), Box::new(montagem)),
        (
            "casca.margem_mm",
            json!(2.5),
            Box::new(|c| {
                let f = esculpida(c).objetos.remove(0).formula;
                format!("{:?}", f.unwrap().margem_mm)
            }),
        ),
        (
            "casca.aresta_mm",
            json!(3),
            Box::new(|c| esculpida(c).triangulos().to_string()),
        ),
        ("cupom.folgas_mm", json!([0.1, 0.2]), Box::new(cupom)),
        ("cupom.margem_mm", json!(6), Box::new(cupom)),
        ("cupom.altura_mm", json!(9), Box::new(cupom)),
        ("cupom.numero_mm", json!(7), Box::new(cupom)),
        ("cupom.relevo_mm", json!(1), Box::new(cupom)),
        ("cupom.em_pe_mm", json!([4, 7]), Box::new(cupom)),
    ]
}

/// Um pino `livre` com esta folga, conferido como num projeto: o que impede.
fn no_projeto(c: &Config, folga: f64) -> String {
    let (u, mut cena) = (uso(c), encaixe(folga));
    // Também longe do fundo do furo, na mesma medida.
    cena.objetos[1].malha = em(cena.objetos[1].malha.clone(), [0.0, 0.0, folga]);
    let r = u.encaixes.rigor("livre", &u.perfil, &Proprio::default());
    let l = [0, 1].map(|i| Pronta::nova(&cena.objetos[i].nome, &cena.objetos[i].malha));
    let c = &u.encaixes.conferir;
    format!(
        "{:?}",
        conferir_prontas(l.each_ref(), Some(DVec3::Z), &r.unwrap(), c)
            .unwrap()
            .motivos
    )
}

/// `"brim.lugar"` e o valor dentro de `raiz`, na forma do arquivo.
fn montado(raiz: &[&str], campo: &str, valor: &Value) -> Value {
    let l = raiz.iter().copied().chain(campo.split('.'));
    l.rev().fold(valor.clone(), |v, k| json!({k: v}))
}

/// Todo campo que um objeto tem, por dentro também. Lista e objeto vazio contam como um.
fn campos(v: &Map<String, Value>, antes: &str, l: &mut BTreeSet<String>) {
    for (k, x) in v {
        let nome = format!("{antes}{k}");
        match x.as_object().filter(|o| !o.is_empty()) {
            Some(o) => campos(o, &format!("{nome}."), l),
            None => {
                l.insert(nome);
            }
        }
    }
}

fn de_fabrica(arquivo: &str) -> Value {
    let a = format!("{}/padroes/{arquivo}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_slice(&std::fs::read(a).unwrap()).unwrap()
}

fn conferir_todos(raiz: &[&str], de: &Value, l: Vec<(&'static str, Value, Olhar)>, fora: &[&str]) {
    let mut faltam = BTreeSet::new();
    campos(de.as_object().unwrap(), "", &mut faltam);
    faltam.retain(|c| !fora.contains(&c.as_str()) && c != "formato" && !c.ends_with(".descricao"));
    let padrao = Config::padrao();
    let mut presos = Vec::new();
    for (campo, valor, olhar) in l {
        assert!(faltam.remove(campo), "{campo} não existe na configuração");
        let c = padrao.clone().com("fora", &montado(raiz, campo, &valor));
        let c = c.unwrap_or_else(|e| panic!("{campo}: {e}"));
        if olhar(&padrao) == olhar(&c) {
            presos.push(campo);
        }
    }
    assert!(presos.is_empty(), "nada mudou com: {presos:?}");
    assert!(faltam.is_empty(), "campo novo sem prova: {faltam:?}");
}

#[test]
fn todo_numero_do_perfil_vem_de_fora() {
    let v = de_fabrica("perfis");
    let raiz = ["perfis", "perfis", "fdm"];
    conferir_todos(&raiz[1..], &v["perfis"]["fdm"], do_perfil(), &SO_GUARDA);
}

#[test]
fn todo_numero_de_encaixe_vem_de_fora() {
    conferir_todos(&["encaixes"], &de_fabrica("encaixes"), dos_encaixes(), &[]);
}

/// Cada regra de fábrica passa a impedir com um limite impossível, e some desligada.
#[test]
fn toda_regra_muda_de_limite_e_de_forca() {
    let cena = Cena::de("a", formas::cubo(20.0));
    let com = |nome: &str, v: Value| {
        let c = Config::padrao().com("fora", &json!({"regras": {nome: v}}));
        Ok::<_, String>(analisar_com(&cena, "fdm", &c?, &Guia::default())?.0)
    };
    let mut protegidas = Vec::new();
    for nome in de_fabrica("regras")["regras"].as_object().unwrap().keys() {
        let r = com(nome, json!({"limite": -1, "forca": "impede"})).unwrap();
        assert_eq!(r.impede.len(), 1, "{nome}: {:?}", r.impede);
        // O que protege a malha só fica mais duro.
        let solta = com(nome, json!({"limite": -1, "forca": "desligada"}));
        let Ok(r) = solta else {
            protegidas.push(nome.clone());
            continue;
        };
        assert_eq!((r.impede.len(), r.avisos.len()), (0, 0), "{nome}");
        let r = com(nome, json!({"limite": -1, "forca": "avisa"})).unwrap();
        assert_eq!((r.impede.len(), r.avisos.len()), (0, 1), "{nome}");
    }
    let malha = ["arestas_ruins", "faces_que_se_cruzam", "furos"];
    assert!(
        malha.iter().all(|m| protegidas.iter().any(|p| p == m)),
        "{protegidas:?}"
    );
}
