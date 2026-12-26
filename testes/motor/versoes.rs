//! Passo 3.4, 3.6 e 3.13: versões, desfazer, recuperação, travas e histórico.

use crate::comum::{Pasta, consta, recusou};
use motor::{
    Cena, Imagem, Material, Objeto, arquivos,
    conferencia::{Origem, Trava},
    formas,
    medida::{Fonte, Medida},
    regiao::{Forma, Regiao},
    trabalho::{Evento, Ficha, Trabalho, ler_json},
};
use std::{fs, io::Write, path::Path};

pub fn ficha() -> Ficha {
    Ficha {
        nome: "boneco".into(),
        entrada: "boneco.stl".into(),
        perfil: "fdm".into(),
        estilo: String::new(),
        criterio: Default::default(),
        criado_em: String::new(),
    }
}

pub fn bola() -> Cena {
    Cena::de("Figura", formas::esfera([0.0, 0.0, 10.0], 10.0, 4))
}

/// A bola com a altura do topo mudada: pouca coisa diferente.
fn topo(mm: f32) -> Cena {
    let mut c = bola();
    let p = &mut c.objetos[0].malha.posicoes;
    p.iter_mut()
        .filter(|p| p[2] > 18.0)
        .for_each(|p| p[2] += mm);
    c
}

fn novo(p: &Pasta) -> Trabalho {
    Trabalho::criar(&p.0.join("t"), ficha(), &bola()).unwrap()
}

fn gravar(t: &mut Trabalho, cena: &Cena, rotulo: &str) -> String {
    let base = t.estado.atual.clone();
    t.gravar(cena, Some(&base), rotulo, "", vec![]).unwrap()
}

fn trava(centro: [f64; 3], raio: f64, versao: &str) -> Trava {
    Trava {
        area: Regiao::nova(Forma::Esfera { centro, raio }),
        por: Origem::Aprovada,
        motivo: "bom".into(),
        versao: versao.into(),
        em: String::new(),
    }
}

#[test]
fn versoes_em_ordem_que_nunca_se_sobrescrevem() {
    let p = Pasta::nova("versoes");
    let mut t = novo(&p);
    assert_eq!(t.estado.atual, "v00");
    let antes = fs::read(t.arquivo("v00").unwrap()).unwrap();
    assert_eq!(gravar(&mut t, &topo(1.0), "um"), "v01");
    assert_eq!(gravar(&mut t, &topo(2.0), "dois"), "v02");
    // Volta e grava outro ramo: o número segue adiante.
    t.ir("v00").unwrap();
    assert_eq!(gravar(&mut t, &topo(3.0), "outro"), "v03");
    assert_eq!(t.versao("v03").unwrap().base.as_deref(), Some("v00"));
    for (v, c) in [
        ("v00", bola()),
        ("v01", topo(1.0)),
        ("v02", topo(2.0)),
        ("v03", topo(3.0)),
    ] {
        assert_eq!(t.cena(v).unwrap(), c, "{v}");
        let a = t.arquivo(v).unwrap();
        assert!(fs::metadata(&a).unwrap().permissions().readonly());
    }
    assert_eq!(fs::read(t.arquivo("v00").unwrap()).unwrap(), antes);
    // Um arquivo que ninguém anotou também não é pisado.
    fs::write(t.pasta.join("v09.mixer"), b"meu").unwrap();
    assert_eq!(gravar(&mut t, &topo(4.0), "x"), "v10");
    assert_eq!(fs::read(t.pasta.join("v09.mixer")).unwrap(), b"meu");
    drop(t);
    recusou(
        Trabalho::criar(&p.0.join("t"), ficha(), &bola()),
        "já existe um trabalho aqui",
    );
    let mut f = ficha();
    f.perfil = "papel".into();
    recusou(Trabalho::criar(&p.0.join("u"), f, &bola()), "papel");
}

#[test]
fn cada_versao_guarda_so_o_que_mudou() {
    let p = Pasta::nova("so-o-que-mudou");
    let grande = |mm: f32| {
        let mut c = Cena::de("Figura", formas::esfera([0.0, 0.0, 10.0], 10.0, 6));
        let l = &mut c.objetos[0].malha.posicoes;
        l.iter_mut()
            .filter(|p| p[2] > 19.0)
            .for_each(|p| p[2] += mm);
        c.imagens.push(Imagem {
            nome: "cor".into(),
            dados: vec![7; 5000],
        });
        c.materiais.push(Material {
            nome: "m".into(),
            cor: [1.0; 4],
            imagem: Some(0),
        });
        c
    };
    let mut t = Trabalho::criar(&p.0.join("t"), ficha(), &grande(0.0)).unwrap();
    let peso = |t: &Trabalho, v: &str| fs::metadata(t.arquivo(v).unwrap()).unwrap().len();
    let mut fila = vec![];
    for i in 1..=9 {
        let v = gravar(&mut t, &grande(i as f32 / 10.0), "x");
        let base = arquivos::base_de(&t.arquivo(&v).unwrap()).unwrap();
        fila.push(base.map_or(0, |b| b.1));
        assert_eq!(t.cena(&v).unwrap(), grande(i as f32 / 10.0));
    }
    assert!(
        peso(&t, "v01") * 10 < peso(&t, "v00"),
        "{} {}",
        peso(&t, "v01"),
        peso(&t, "v00")
    );
    // A cada tanto uma sai inteira, para nenhuma depender de uma fila longa.
    assert_eq!(fila, [1, 2, 3, 4, 5, 6, 7, 0, 1]);
    // Peça nova, peça a menos e imagem trocada também voltam iguais.
    let mut c = grande(0.5);
    c.objetos.insert(0, Objeto::novo("Base", formas::cubo(5.0)));
    c.imagens[0].dados = vec![8; 100];
    let v = gravar(&mut t, &c, "x");
    assert_eq!(t.cena(&v).unwrap(), c);
}

#[test]
fn base_trocada_ou_sumida_e_recusada() {
    let p = Pasta::nova("base");
    let (a, b) = (p.0.join("a.mixer"), p.0.join("b.mixer"));
    arquivos::gravar(&bola(), &a).unwrap();
    arquivos::gravar_sobre(&topo(1.0), &b, &a, &bola()).unwrap();
    assert_eq!(arquivos::base_de(&a), Ok(None));
    assert_eq!(arquivos::base_de(&b), Ok(Some(("a.mixer".into(), 1))));
    assert_eq!(arquivos::ler(&b, None).unwrap().cena, topo(1.0));
    let longe = p.0.join("outra/b.mixer");
    recusou(
        arquivos::gravar_sobre(&bola(), &longe, &a, &bola()),
        "ficar na pasta da base",
    );
    recusou(
        arquivos::gravar_sobre(&bola(), &p.0.join("b.stl"), &a, &bola()),
        "ser .mixer",
    );
    let sem = p.0.join("sem.mixer");
    recusou(
        arquivos::gravar_sobre(&bola(), &b, &sem, &bola()),
        "sem.mixer: ",
    );
    recusou(arquivos::base_de(&sem), "sem.mixer: ");
    recusou(
        arquivos::base_de(&p.com("lixo.mixer", b"x")),
        "não é um arquivo .mixer",
    );
    // Cada byte virado do arquivo com base é notado.
    let bom = fs::read(&b).unwrap();
    for i in (0..bom.len()).step_by(bom.len() / 40 + 1) {
        let mut ruim = bom.clone();
        ruim[i] ^= 0x55;
        let ruim = p.com("ruim.mixer", ruim);
        let lida = arquivos::ler(&ruim, None).map(|l| l.cena);
        assert!(
            lida.is_err() || lida == Ok(topo(1.0)),
            "byte {i} passou errado"
        );
    }
    fs::remove_file(&a).unwrap();
    arquivos::gravar(&topo(5.0), &a).unwrap();
    recusou(arquivos::ler(&b, None), "não é mais a mesma");
    fs::remove_file(&a).unwrap();
    recusou(arquivos::ler(&b, None), "a base a.mixer");
}

#[test]
fn desfazer_e_refazer() {
    let p = Pasta::nova("desfazer");
    let mut t = novo(&p);
    recusou(t.desfazer(), "a v00 é a primeira");
    recusou(t.refazer(), "não há o que refazer");
    gravar(&mut t, &topo(1.0), "um");
    gravar(&mut t, &topo(2.0), "dois");
    assert_eq!(t.desfazer(), Ok("v01".into()));
    assert_eq!(t.desfazer(), Ok("v00".into()));
    // Continua valendo depois de fechar e abrir.
    drop(t);
    let mut t = Trabalho::abrir(&p.0.join("t")).unwrap();
    assert_eq!(t.refazer(), Ok("v01".into()));
    assert_eq!(t.refazer(), Ok("v02".into()));
    t.desfazer().unwrap();
    gravar(&mut t, &topo(3.0), "outro caminho");
    recusou(t.refazer(), "não há o que refazer");
    t.ir("v02").unwrap();
    assert_eq!(t.estado.atual, "v02");
    recusou(t.ir("v77"), "não há v77 em boneco: são 4, até a v03");
    // Ir sem gravar nada não muda o que está no disco.
    drop(t);
    let t = Trabalho::abrir(&p.0.join("t")).unwrap();
    assert_eq!(t.estado.atual, "v03");
}

#[test]
fn descartar_nao_apaga() {
    let p = Pasta::nova("descartar");
    let mut t = novo(&p);
    gravar(&mut t, &topo(1.0), "um");
    gravar(&mut t, &topo(2.0), "dois");
    t.desfazer().unwrap();
    t.descartar("v02", "feio").unwrap();
    recusou(t.refazer(), "não há o que refazer");
    t.descartar("v01", "torto").unwrap();
    assert_eq!(t.estado.atual, "v00");
    assert_eq!(t.descarte("v01"), Some("torto"));
    assert_eq!(t.descarte("v00"), None);
    assert_eq!(t.cena("v01").unwrap(), topo(1.0));
    recusou(t.descartar("v01", "de novo"), "já foi descartada");
    recusou(t.descartar("v00", "x"), "a primeira versão não se descarta");
}

#[test]
fn luz_que_cai_no_meio_nao_perde_nada() {
    let p = Pasta::nova("queda");
    let pasta = p.0.join("t");
    let mut t = novo(&p);
    gravar(&mut t, &topo(1.0), "um");
    gravar(&mut t, &topo(2.0), "dois");
    drop(t);
    // A v02 saiu, mas a linha dela não; ficou um arquivo pela metade; estado estragado.
    let h = fs::read_to_string(pasta.join("historico.jsonl")).unwrap();
    let linhas: Vec<&str> = h.lines().collect();
    let cortado = format!("{}\n{}\n{{\"em\":\"20", linhas[0], linhas[1]);
    fs::write(pasta.join("historico.jsonl"), cortado).unwrap();
    fs::write(pasta.join("v03.mixer.parcial"), b"meio").unwrap();
    fs::write(pasta.join("estado.json"), b"{").unwrap();

    let t = Trabalho::olhar(&pasta).unwrap();
    assert_eq!(t.estado.atual, "v01");
    consta(&t.avisos, "1 linha(s) estragada(s)");
    consta(&t.avisos, "estado.json perdido: voltei para a v01");
    assert!(
        pasta.join("v03.mixer.parcial").exists(),
        "olhar não conserta nada"
    );

    let mut t = Trabalho::abrir(&pasta).unwrap();
    consta(&t.avisos, "recuperei a v02");
    assert!(!pasta.join("v03.mixer.parcial").exists());
    assert_eq!(t.versao("v02").unwrap().base.as_deref(), Some("v01"));
    assert_eq!(t.cena("v02").unwrap(), topo(2.0));
    assert_eq!(gravar(&mut t, &topo(3.0), "segue"), "v03");
    drop(t);
    let t = Trabalho::olhar(&pasta).unwrap();
    assert_eq!(t.versoes().count(), 4, "a linha nova não grudou na cortada");
}

#[test]
fn trabalho_que_nao_abre() {
    let p = Pasta::nova("nao-abre");
    recusou(Trabalho::olhar(&p.0.join("nada")), "não há trabalho aqui");
    p.com("ruim/trabalho.json", b"{");
    recusou(Trabalho::olhar(&p.0.join("ruim")), "trabalho.json");
    let f = serde_json::to_vec(&ficha()).unwrap();
    p.com("vazio/trabalho.json", f);
    recusou(
        Trabalho::olhar(&p.0.join("vazio")),
        "não tem nenhuma versão",
    );
    recusou(ler_json::<Vec<u8>>(&p.0), "Is a directory");
    let t = novo(&p);
    recusou(t.arquivo("abc"), "abc não é uma versão, como v03");
    recusou(t.arquivo("v5"), "não é uma versão");
    recusou(t.arquivo("v55"), "não existe");
}

#[test]
fn dois_comandos_ao_mesmo_tempo_nao() {
    let p = Pasta::nova("trancado");
    let t = novo(&p);
    recusou(Trabalho::abrir(&t.pasta), "outro comando está mexendo");
    assert!(Trabalho::olhar(&t.pasta).is_ok(), "olhar pode");
    let pasta = t.pasta.clone();
    drop(t);
    assert!(Trabalho::abrir(&pasta).is_ok());
}

#[test]
fn trava_e_libera() {
    let p = Pasta::nova("travas");
    let mut t = novo(&p);
    t.travar("rosto", trava([0.0, -10.0, 10.0], 4.0, "v00"))
        .unwrap();
    let l = t.travas().unwrap();
    assert!(
        l["rosto"].area.criada_com.is_some(),
        "guarda o tamanho para notar se mudar"
    );
    recusou(
        t.travar("rosto", trava([0.0; 3], 4.0, "v00")),
        "já há uma área travada",
    );
    recusou(
        t.travar("ar", trava([99.0; 3], 1.0, "v00")),
        "nenhum vértice",
    );
    recusou(
        t.aceitar_zona("pe", "x"),
        "não há área travada pe. Existem: rosto",
    );
    recusou(t.aceitar_zona("rosto", " "), "diga o motivo");
    assert_eq!(
        t.aceitar_zona("rosto", "vou refazer").unwrap().motivo,
        "bom"
    );
    assert!(t.travas().unwrap().is_empty());
    recusou(t.aceitar_zona("rosto", "x"), "Existem: nenhuma");
    let l: Vec<String> = t.historico.iter().map(|l| l.evento.resumo()).collect();
    consta(&l, "área rosto travada: bom");
    consta(&l, "área rosto liberada: vou refazer");
}

#[test]
fn medidas_e_ficha_ficam_guardadas() {
    let p = Pasta::nova("medidas");
    let mut t = novo(&p);
    let m = Medida {
        valor_mm: 6.2,
        fonte: Fonte::Medida,
        confirmada: true,
        encaixe: true,
        nota: "paquímetro".into(),
        em: String::new(),
    };
    t.anotar_medida("pino", m.clone()).unwrap();
    t.ficha.estilo = "anime".into();
    t.guardar_ficha().unwrap();
    let pasta = t.pasta.clone();
    drop(t);
    let t = Trabalho::abrir(&pasta).unwrap();
    assert_eq!(t.medidas().unwrap()["pino"], m);
    assert_eq!(t.ficha.estilo, "anime");
    assert!(t.regioes().unwrap().is_empty());
    assert!(!fs::read_dir(&pasta).unwrap().any(|a| {
        Path::new(&a.unwrap().file_name())
            .extension()
            .is_some_and(|e| e == "parcial")
    }));
}

#[test]
fn historico_diz_o_que_foi_decidido() {
    let p = Pasta::nova("julgamento");
    let mut t = novo(&p);
    let v = t
        .gravar(&topo(1.0), Some("v00"), "um", "", vec![1, 2])
        .unwrap();
    assert_eq!(t.julgamento(&v), None);
    t.julgar(&v, false, "torto").unwrap();
    t.julgar(&v, true, "agora sim").unwrap();
    assert_eq!(t.julgamento(&v), Some((true, "agora sim")), "vale o último");
    recusou(t.julgar("v44", true, ""), "não há v44");
    let nota =
        r#"{"em":"x","evento":"exportacao","versao":"v01","arquivos":["a.stl"],"forcada":null}"#;
    let mut h = fs::OpenOptions::new()
        .append(true)
        .open(t.pasta.join("historico.jsonl"))
        .unwrap();
    writeln!(h, "{nota}").unwrap();
    let t = Trabalho::olhar(&t.pasta).unwrap();
    let l: Vec<String> = t.historico.iter().map(|l| l.evento.resumo()).collect();
    for diz in [
        "v01 gravada: um",
        "v01 reprovada: torto",
        "v01 aprovada",
        "v01 exportada: a.stl",
    ] {
        consta(&l, diz);
    }
    assert!(matches!(t.historico[0].evento, Evento::Versao(_)));
}
