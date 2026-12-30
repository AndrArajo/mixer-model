//! Itens 8.60 a 8.62, 8.73, 8.77 e 8.80: o que o trabalho lembra de uma versão para a outra:
//! o problema aceito, a busca com nome, o código curto de uma área e os passos a refazer.

use crate::{
    boneco::{boneco, cena},
    comum::{consta, recusou},
    pedir::Balcao,
};
use glam::DVec3;
use motor::{
    Camera, Cena, Objeto,
    aceitos::repartir,
    buscas::{Busca, trocar},
    cumprir::travar,
    etiquetas::etiquetar,
    figura::Figura,
    formas,
    imprimir::Achado,
    problemas::Lista,
    refeitos::refazer_passos,
    zona::Zona,
};
use std::collections::BTreeMap;

fn achado(x: f64, valor: f64, pontos: usize) -> Achado {
    Achado {
        peca: "Figura".into(),
        regra: "parede".into(),
        centro: Some([x, 0.0, 0.0]),
        raio_mm: Some(1.0),
        valor: Some(valor),
        limite: Some(1.2),
        pontos: Some(pontos),
        ..Achado::default()
    }
}

fn lista(l: Vec<Achado>) -> Lista {
    Lista::default().seguinte("v00", "fdm", l)
}

#[track_caller]
fn nega(b: &mut Balcao, linha: &str, diz: &str) {
    let r = b.seguir(linha).unwrap_or_else(|e| panic!("{linha}: {e}"));
    let r = r.recusa.unwrap_or_else(|| panic!("devia recusar: {linha}"));
    let tudo = format!("{}\n{}", r.motivo, r.saidas.join("\n"));
    assert!(tudo.contains(diz), "falta \"{diz}\" em {tudo}");
}

#[test]
fn o_aceite_cai_quando_o_problema_piora_ou_muda_de_lugar() {
    let b = Balcao::do_boneco("lembrados-aceite");
    let t = &b.s.trabalho;
    let antes = lista(vec![achado(0.0, 1.0, 100), achado(50.0, 1.0, 100)]);
    let codigos: Vec<String> = antes.itens.iter().map(|p| p.codigo.clone()).collect();
    recusou(t.aceitar_problemas(&antes, &codigos, " "), "falta o motivo");
    recusou(t.deixar_de_aceitar(&codigos), "não há nenhum aceito");
    t.aceitar_problemas(&antes, &codigos, "vitrine").unwrap();
    let aceitos = t.aceitos().unwrap();
    let voltam = |l: &Lista| repartir(l, &aceitos).2;

    let (abertos, valem, voltaram) = repartir(&antes, &aceitos);
    assert_eq!((abertos.len(), valem.len(), voltaram.len()), (0, 2, 0));

    let mut depois = antes.clone();
    depois.itens[0].achado.valor = Some(0.2);
    consta(&voltam(&depois), "e piorou");
    depois = antes.clone();
    depois.itens[0].achado.pontos = Some(200);
    consta(&voltam(&depois), "(\"vitrine\"), e piorou");
    depois = antes.clone();
    depois.itens[0].achado.impede = true;
    consta(&voltam(&depois), "e piorou");
    depois = antes.clone();
    depois.itens[1].achado.centro = Some([90.0, 0.0, 0.0]);
    consta(&voltam(&depois), "e mudou de lugar");
    // O que nunca foi aceito fica aberto, sem dizer que voltou.
    let nova = antes.seguinte("v01", "fdm", vec![achado(-50.0, 1.0, 10)]);
    let (abertos, _, voltaram) = repartir(&nova, &aceitos);
    assert_eq!((abertos.len(), voltaram.len()), (1, 0));

    t.deixar_de_aceitar(&[codigos[0].to_lowercase()]).unwrap();
    recusou(
        t.deixar_de_aceitar(&codigos[..1]),
        &format!("Aceitos: {}", codigos[1]),
    );
}

#[test]
fn a_busca_com_nome_nao_se_confunde_com_area_nem_com_ela_mesma() {
    let b = Balcao::do_boneco("lembrados-busca");
    let t = &b.s.trabalho;
    let area = |a: &str| Busca::Area(a.into());
    for (nome, diz) in [
        ("", "não serve de nome"),
        ("gola, calça", "não serve de nome"),
        ("gola", "já é o nome de uma área"),
        ("Calça", "já é o nome de uma área"),
        ("partes", "já quer dizer outra coisa"),
        ("parte 3", "já quer dizer outra coisa"),
    ] {
        recusou(t.chamar(nome, area("camisa")), diz);
    }
    t.chamar("roupa", area("camisa + calça")).unwrap();
    t.chamar("vestido", area("roupa - gola")).unwrap();
    recusou(t.chamar("roupa", area("vestido")), "depende dela mesma");
    recusou(t.esquecer_busca("roupa"), "esqueça ela antes");
    recusou(t.esquecer_busca("chapéu"), "chapéu");
    t.esquecer_busca("vestido").unwrap();
    t.esquecer_busca("Roupa").unwrap();
    assert!(t.buscas().unwrap().is_empty());
}

#[test]
fn a_busca_vale_na_linha_e_e_refeita_em_cada_figura() {
    let valem = BTreeMap::from([("roupa".to_owned(), "camisa + calça".to_owned())]);
    assert_eq!(
        trocar("Roupa - gola", &valem).unwrap(),
        "(camisa + calça) - gola"
    );
    assert_eq!(trocar("camisa", &valem), None);

    let mut b = Balcao::do_boneco("lembrados-linha");
    let t = &b.s.trabalho;
    t.chamar("altas", Busca::Partes("altura > 6".into()))
        .unwrap();
    t.chamar("nada", Busca::Partes("altura > 900".into()))
        .unwrap();
    t.chamar("altas sem gola", Busca::Area("altas - gola".into()))
        .unwrap();
    let r = b.seguir("em \"altas sem gola\": mover z=0.05 aceitando parede \"teste\"");
    let r = r.unwrap();
    assert_eq!(r.recusa, None);
    consta(&r.notas, "\"altas\" agora é");
    nega(&mut b, "em \"nada\": mover z=0.1", "a busca \"nada\"");
}

#[test]
fn o_codigo_curto_so_vale_enquanto_a_area_for_a_mesma() {
    let mut b = Balcao::do_boneco("lembrados-curta");
    nega(&mut b, "em A1: mover z=0.1", "nenhuma área tem código");
    let posta = b.s.cena().toda_no_lugar();
    let gola = Zona::Area("gola".into());
    let t = &b.s.trabalho;
    assert_eq!(t.encurtar(&gola, "v00", &posta).unwrap(), 1);
    assert_eq!(t.encurtar(&gola, "v00", &posta).unwrap(), 1);
    let calca = Zona::Area("calça".into());
    assert_eq!(t.encurtar(&calca, "v00", &posta).unwrap(), 2);
    nega(&mut b, "em A9: mover z=0.1", "não há A9. Existem: A1, A2");
    let r = b.seguir("em A2: escalar fator=1.3 aceitando parede \"teste\"");
    let r = r.unwrap();
    assert_eq!(r.recusa, None);
    consta(&r.notas, "A2 é a área conferida na v00");
    nega(&mut b, "em A2: mover z=0.1", "não vale mais");
}

#[test]
fn numero_de_vertice_pede_a_versao_certa_e_uma_peca_so() {
    let mut b = Balcao::do_boneco("lembrados-numero");
    let r = b.seguir("em vértice 0: mover z=0.05 aceitando parede \"teste\"");
    let r = r.unwrap();
    assert_eq!(r.recusa, None);
    consta(&r.notas, "o número 0 fica em");
    nega(
        &mut b,
        "em vértice 99999999: mover z=0.1",
        "não há o número",
    );

    let mut c = Cena::de("base", formas::caixa(20.0, 20.0, 4.0));
    let mut tampa = formas::caixa(20.0, 20.0, 4.0);
    tampa.posicoes.iter_mut().for_each(|p| p[2] += 10.0);
    c.objetos.push(Objeto::novo("tampa", tampa));
    let mut b = Balcao::novo("lembrados-duas", &c);
    nega(
        &mut b,
        "em vértice 1: mover z=0.1",
        "2 peças têm o número 1",
    );
    // O ponto diz de qual das duas ele é.
    let r = b.seguir("em ponto 10,10,14: mover z=0.05").unwrap();
    consta(&r.notas, "o ponto pegou o que fica em 10,10,14");
}

#[test]
fn o_clique_na_imagem_vira_a_parte_que_aparece_ali() {
    let mut b = Balcao::do_boneco("lembrados-clique");
    let k = boneco();
    let mut c = Camera::da_vista("frente", DVec3::ZERO).unwrap();
    c.enquadrar(cena(), 600, 600, None);
    let p = c.projetar(DVec3::new(0.5, -4.0, 14.0)).unwrap();
    let telas = etiquetar(cena(), &k.mapa, &k.achadas.rotulos, &[c], "boneco.mixer").unwrap();
    let j = &telas[0].janelas[0];
    let (x, y) = ((p.x + j.x).round(), (p.y + j.y).round());
    let arquivo = b.s.trabalho.pasta.join("frente.png");
    telas[0].gravar(&arquivo).unwrap();
    let em = |x: f64, y: f64| {
        let a = arquivo.display();
        format!("em clique {x},{y} de \"{a}\": inflar mm=0.05 aceitando parede \"teste\"")
    };
    let (certo, fora) = (em(x, y), em(-9.0, -9.0));
    let r = b.seguir(&certo).unwrap();
    assert_eq!(r.recusa, None);
    consta(&r.notas, "o clique pegou camisa");
    nega(&mut b, &fora, "não está em nenhuma vista");
}

#[test]
fn refazer_passos_para_no_que_nao_cabe_e_a_figura_nao_anda() {
    let mut b = Balcao::do_boneco("lembrados-refazer");
    let mut passo = |linha: &str| {
        let r = b.seguir(linha).unwrap();
        assert_eq!(r.recusa, None, "{linha}");
        b.s.gravar(None).unwrap()
    };
    let v1 = passo("em \"cabelo\": mover z=0.3 aceitando parede \"teste\"");
    let v2 = passo("em \"calça\": mover z=-0.05 aceitando parede \"teste\"");
    let feitos = refazer_passos(&mut b.s, [&v1, &v2, "v00"])
        .unwrap()
        .unwrap();
    assert_eq!(feitos.len(), 2, "{feitos:?}");
    b.s.gravar(None).unwrap();
    b.s.ir(&v2).unwrap();
    recusou(
        refazer_passos(&mut b.s, [&v2, &v1, "v00"]).map(|_| ()),
        "não veio da",
    );
    recusou(
        refazer_passos(&mut b.s, ["v00", &v1, "v00"]).map(|_| ()),
        "não veio de um pedido",
    );
    // Com a calça travada, o primeiro passo cabe e o segundo não.
    b.s.ir("v00").unwrap();
    let f = Figura::ler("regras:\n  não mexer em \"calça\"\n").unwrap();
    travar(&mut b.s.trabalho, &f).unwrap();
    let r = refazer_passos(&mut b.s, [&v1, &v2, "v00"])
        .unwrap()
        .unwrap_err();
    assert!(r.motivo.contains("couberam 1 de 2"), "{}", r.motivo);
    consta(&r.saidas, &format!("até {v1} sobre v00"));
    assert_eq!(b.s.trabalho.estado.atual, "v00");
}
