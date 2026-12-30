//! Passos 4.1, 4.2 e 4.11: as partes, os nomes em árvore e o que acontece com eles
//! quando a figura muda.

use crate::{
    boneco::{Boneco, boneco, cena, na_camisa, sem_nomes},
    comum::{Pasta, blocos, recusou},
    oficina::fazer,
};
use motor::{
    Cena, Objeto,
    busca::Busca,
    formas,
    lado::Lado,
    mapa::{Mapa, NOVA, arrumar},
    regiao::Regioes,
    terreno::{Area, Terreno},
    trabalho::gravar_json,
};
use serde_json::json;
use std::collections::BTreeSet;

fn nomes(m: &Mapa) -> Vec<&str> {
    m.nomes.keys().map(String::as_str).collect()
}

#[test]
fn cada_parte_tem_codigo_tamanho_posicao_cor_e_vizinhas() {
    let b = sem_nomes();
    let m = &b.mapa;
    let codigos: Vec<u32> = m.partes.keys().copied().collect();
    let todos: Vec<u32> = (1..=codigos.len() as u32).collect();
    assert_eq!(codigos, todos);
    let area = |c: &u32| m.partes[c].area_mm2;
    assert!(
        codigos
            .windows(2)
            .all(|p| area(&p[0]) >= area(&p[1]) - 1e-9)
    );
    let soma: f64 = codigos.iter().map(area).sum();
    let total = 558.0 + 316.0 + 204.0 + 2.0 * (271.0 + 96.0);
    assert!((soma - total).abs() < 1e-6, "{soma} e {total}");
    for (c, p) in &m.partes {
        assert_eq!(p.peca, "Figura");
        assert!(p.cor.is_some() && p.parede_mm > 0.0);
        assert!((0..3).all(|i| p.minimo[i] <= p.centro[i] && p.centro[i] <= p.maximo[i]));
        for (v, mm) in &p.vizinhas {
            let volta = m.partes[v].vizinhas[c];
            assert!((volta - mm).abs() < 1e-9, "{c} e {v} não concordam");
        }
    }
    // A troca de cor sempre separa: nenhuma parte tem face das duas.
    for (r, f) in b.achadas.rotulos[0].iter().zip(0..) {
        let vermelho = m.partes[r].cor.unwrap()[1] < 100 && m.partes[r].cor.unwrap()[2] < 100;
        assert_eq!(vermelho, na_camisa(b.t.peles[0].centro(f)));
    }
}

#[test]
fn a_divisao_nao_depende_dos_nucleos() {
    let com = |n: usize| {
        let p = rayon::ThreadPoolBuilder::new().num_threads(n).build();
        p.unwrap()
            .install(|| Mapa::novo(&Terreno::novo(cena())).unwrap())
    };
    assert_eq!(com(1), com(4));
}

#[test]
fn lascas_soltas_viram_uma_parte_so() {
    let mut l = vec![formas::esfera([0.0, 0.0, 10.0], 10.0, 4)];
    for i in 0..5 {
        l.push(formas::esfera([20.0 + f64::from(i), 0.0, 5.0], 0.05, 1));
    }
    let c = Cena::de("Figura", formas::juntar(&l));
    let m = Mapa::novo(&Terreno::novo(&c)).unwrap();
    assert_eq!(m.partes.len(), 2, "a bola e as cinco lascas");
    let vazia = Cena::default();
    recusou(Mapa::novo(&Terreno::novo(&vazia)), "a figura está vazia");
}

#[test]
fn nome_em_arvore() {
    let b = boneco();
    let m = &b.mapa;
    assert_eq!(
        nomes(m),
        [
            "braço direito",
            "braço esquerdo",
            "cabeça",
            "cabeça > cabelo",
            "calça",
            "camisa",
            "camisa > gola",
            "mão direita",
            "mão esquerda"
        ]
    );
    let (tudo, gola) = (m.do_nome("camisa"), m.do_nome("camisa > gola"));
    assert!(gola.is_subset(&tudo) && gola.len() < tudo.len());
    let uma = *gola.first().unwrap();
    assert_eq!(
        m.nome_de(uma),
        Some("camisa > gola"),
        "o nome mais de dentro"
    );
    assert_eq!(m.chamar(uma), "camisa > gola");
    assert_eq!(m.lado_do_nome("mão direita"), Lado::Direita);
    assert_eq!(m.lado_do_nome("braço esquerdo"), Lado::Esquerda);
    assert_eq!(m.lado_do_nome("camisa"), Lado::Meio);
    assert!(sem_nomes().mapa.chamar(3) == "parte 3");
}

#[test]
fn nome_que_nao_serve() {
    assert_eq!(arrumar(" Cabeça  >  Cabelo ").unwrap(), "cabeça > cabelo");
    recusou(arrumar("cabeça > "), "nome vazio");
    recusou(arrumar("gola!"), "só pode ter letras");
    recusou(arrumar("camisa costas"), "já quer dizer outra coisa");
    recusou(arrumar("direita"), "já quer dizer outra coisa");
    recusou(arrumar("12"), "já quer dizer outra coisa");
    assert!(arrumar("mecha 3").is_ok() && arrumar("mão direita").is_ok());
}

fn dar(b: &mut Boneco, nome: &str, quer: &str, trocar: bool) -> Result<(), String> {
    let a = b.pega(quer).0;
    (b.mapa).nomear(&b.t, &mut b.achadas, nome, &a, "teste", trocar)
}

#[test]
fn o_nome_nao_rouba_parte_de_outro() {
    let mut b = boneco();
    recusou(dar(&mut b, "camisa", "calça", false), "já existe camisa");
    recusou(dar(&mut b, "blusa", "camisa", false), "já é de");
    assert_eq!(b.mapa, boneco().mapa, "recusou sem mexer em nada");
    dar(&mut b, "blusa", "camisa", true).unwrap();
    assert!(!nomes(&b.mapa).contains(&"camisa"), "ficou vazio e sumiu");
    assert!((b.quanto("blusa") - 558.0).abs() < 1e-6);
    let nada = b.t.nada();
    let r = (b.mapa).nomear(&b.t, &mut b.achadas, "asa", &nada, "teste", false);
    recusou(r, "vazia");
    b.mapa.esquecer("cabeça").unwrap();
    assert!(!nomes(&b.mapa).iter().any(|n| n.starts_with("cabeça")));
    recusou(
        b.mapa.esquecer("cabeça"),
        "não conheço \"cabeça\". Existem: ",
    );
    recusou(
        sem_nomes().mapa.esquecer("pé"),
        "nenhuma parte tem nome ainda",
    );
}

#[test]
fn nome_de_um_pedaco_corta_a_parte() {
    let mut b = boneco();
    let antes = b.mapa.do_nome("camisa");
    // Um bolso no meio do peito, sem borda natural nenhuma.
    b.nomear("camisa > bolso", |p| {
        p.y == -4.0 && (1.0..4.0).contains(&p.x) && (13.0..16.0).contains(&p.z)
    });
    assert!((b.quanto("bolso") - 9.0).abs() < 1e-6);
    assert!(
        (b.quanto("camisa") - 558.0).abs() < 1e-6,
        "a camisa não perde nada"
    );
    let velha = antes
        .iter()
        .find(|c| !b.mapa.partes.contains_key(c))
        .unwrap();
    recusou(b.mapa.existe(*velha), "não existe mais: virou ");
    recusou(b.mapa.existe(9999), "não há parte 9999: elas vão de 1 a ");
    // O nome do nível de cima nasce mesmo sem parte própria.
    b.nomear("cabeça > olhos > olho esquerdo", |p| {
        p.y == -3.0 && p.z > 24.0 && p.x > 1.0
    });
    assert!(nomes(&b.mapa).contains(&"cabeça > olhos"));
    assert!((b.quanto("olhos") - 6.0).abs() < 1e-6);
    assert!((b.quanto("cabeça") - 204.0).abs() < 1e-6);
}

#[test]
fn juntar_e_dividir() {
    let mut b = boneco();
    let gola = *b.mapa.do_nome("camisa > gola").first().unwrap();
    let mao: Vec<u32> = b.mapa.do_nome("mão direita").into_iter().take(2).collect();
    let total = b.mapa.partes[&mao[0]].area_mm2 + b.mapa.partes[&mao[1]].area_mm2;
    let nova = (b.mapa)
        .juntar(&b.t, &mut b.achadas, &mao.iter().copied().collect())
        .unwrap();
    assert!((b.mapa.partes[&nova].area_mm2 - total).abs() < 1e-6);
    assert!(b.mapa.do_nome("mão direita").contains(&nova));
    recusou(b.mapa.existe(mao[0]), &format!("virou {nova}"));

    let mut juntar = |l: &[u32]| {
        let l: BTreeSet<u32> = l.iter().copied().collect();
        b.mapa.juntar(&b.t, &mut b.achadas, &l)
    };
    recusou(juntar(&[nova]), "diga duas partes ou mais");
    recusou(juntar(&[nova, 9999]), "não há parte 9999");
    recusou(juntar(&[nova, gola]), "nomes diferentes");

    let metade = b.area(|p| p.y < 0.0);
    let l = (b.mapa).dividir_em(&b.t, &mut b.achadas, nova, &metade);
    assert_eq!(l.unwrap().len(), 2);
    let r = (b.mapa).dividir_em(&b.t, &mut b.achadas, gola, &b.t.nada());
    recusou(r, "não corta a parte");
}

#[test]
fn dividir_acha_a_borda_natural() {
    let mut b = sem_nomes();
    let tudo: BTreeSet<u32> = b.mapa.partes.keys().copied().collect();
    let uma = b.mapa.juntar(&b.t, &mut b.achadas, &tudo).unwrap();
    let l = b.mapa.dividir(&b.t, &mut b.achadas, uma).unwrap();
    assert!(l.len() > 3, "{l:?}");
    assert_eq!(b.mapa.partes.len(), l.len());
    // Uma chapa lisa não tem por onde dividir.
    let c = Cena::de("Figura", formas::esfera([0.0, 0.0, 5.0], 5.0, 4));
    let t = Terreno::novo(&c);
    let mut m = Mapa::novo(&t).unwrap();
    assert_eq!(m.partes.len(), 1);
    let mut a = m.achar(&t);
    recusou(m.dividir(&t, &mut a, 1), "não achei borda natural");
    recusou(m.dividir(&t, &mut a, 7), "não há parte 7");
}

/// O boneco com a mão esquerda `mm` mais para cima.
fn com_a_mao_mexida(mm: f32) -> Cena {
    let mut c = cena().clone();
    for p in &mut c.objetos[0].malha.posicoes {
        if p[0] >= 14.0 {
            p[2] += mm;
        }
    }
    c
}

#[test]
fn o_nome_vale_para_as_outras_versoes_e_avisa_o_que_mudou() {
    let b = boneco();
    let outra = com_a_mao_mexida(3.0);
    let t = Terreno::novo(&outra);
    let mut a = b.mapa.achar(&t);
    let area = |a: &motor::amostras::Achadas, nome: &str| {
        let quais = b.mapa.do_nome(nome);
        t.onde(|i, f| quais.contains(&a.rotulos[i][f as usize]))
    };
    assert_eq!(b.mapa.mudou(&t, &a, &area(&a, "camisa")), None);
    let mudou = b.mapa.mudou(&t, &a, &area(&a, "mão esquerda")).unwrap();
    assert!(mudou.contains("mudou demais") && mudou.contains("saiu do lugar"));
    // Depois de conferir, a figura de agora passa a ser a certa.
    let mut m = b.mapa.clone();
    m.confirmar(&t, &mut a).unwrap();
    assert_eq!(m.mudou(&t, &a, &area(&a, "mão esquerda")), None);
    assert_eq!(nomes(&m), nomes(&b.mapa));

    // Metade da calça sumiu: o que sobrou está no lugar, mas o tamanho não bate.
    let mut menor = cena().clone();
    let malha = &mut menor.objetos[0].malha;
    let baixo = |t: &[u32; 3]| t.iter().all(|&v| malha.posicoes[v as usize][2] <= 5.0);
    let fica: Vec<bool> = malha.triangulos.iter().map(|t| !baixo(t)).collect();
    let mut l = fica.iter();
    malha.material.retain(|_| *l.next().unwrap());
    let mut l = fica.iter();
    malha.triangulos.retain(|_| *l.next().unwrap());
    let t = Terreno::novo(&menor);
    let a = b.mapa.achar(&t);
    let quais = b.mapa.do_nome("calça");
    let calca = t.onde(|i, f| quais.contains(&a.rotulos[i][f as usize]));
    let mudou = b.mapa.mudou(&t, &a, &calca).unwrap();
    assert!(mudou.contains("e agora tem"), "{mudou}");
}

#[test]
fn a_figura_maior_continua_com_os_nomes() {
    let mut b = boneco();
    let mut maior = cena().clone();
    let l = maior.objetos[0].malha.posicoes.iter_mut().flatten();
    l.for_each(|c| *c *= 2.0);
    let t = Terreno::novo(&maior);
    let mut a = b.mapa.achar(&t);
    let quais = b.mapa.do_nome("camisa");
    let camisa = t.onde(|i, f| quais.contains(&a.rotulos[i][f as usize]));
    assert!((t.medir(&camisa).unwrap().area_mm2 - 4.0 * 558.0).abs() < 1e-6);
    assert_eq!(b.mapa.mudou(&t, &a, &camisa), None);
    // Dar um nome aqui mede tudo de novo, para não misturar com o tamanho antigo.
    let manga = t.onde(|i, f| {
        let c = t.peles[i].centro(f);
        c.y == -8.0 && c.x.abs() < 4.0 && (20.0..28.0).contains(&c.z)
    });
    (b.mapa)
        .nomear(&t, &mut a, "camisa > bolso", &manga, "teste", false)
        .unwrap();
    assert_eq!(a.escala, None);
    let mm2: f64 = b
        .mapa
        .do_nome("camisa")
        .iter()
        .map(|c| b.mapa.partes[c].area_mm2)
        .sum();
    assert!((mm2 - 4.0 * 558.0).abs() < 1e-3, "{mm2}");
}

#[test]
fn vai_para_o_arquivo_e_volta() {
    let p = Pasta::nova("mapa");
    let b = boneco();
    let a = p.0.join("mapa.json");
    assert_eq!(Mapa::ler(&a).unwrap(), None);
    gravar_json(&a, &b.mapa).unwrap();
    let m = Mapa::ler(&a).unwrap().unwrap();
    assert_eq!(m.achar(&b.t).rotulos, b.achadas.rotulos);
    assert_eq!(nomes(&m), nomes(&b.mapa));
    // Peça nova, que não estava quando o mapa foi feito.
    let mut c = cena().clone();
    let chapeu = formas::esfera([0.0, 0.0, 40.0], 3.0, 2);
    c.objetos.push(Objeto::novo("Figura.chapeu", chapeu));
    let t = Terreno::novo(&c);
    let a = m.achar(&t);
    let so_ele = t.onde(|i, _| i == 1);
    assert!(m.mudou(&t, &a, &so_ele).unwrap().contains("100%"));
}

/// O que o nome pega numa figura mudada, quantos mm² são, e o aviso do mapa.
fn nesta(m: &Mapa, c: &Cena, nome: &str) -> (f64, Option<String>) {
    let t = Terreno::novo(c);
    let a = m.achar(&t);
    let quais = m.do_nome(nome);
    let area = t.onde(|i, f| quais.contains(&a.rotulos[i][f as usize]));
    let mm2 = t.medir(&area).map_or(0.0, |t| t.area_mm2);
    (mm2, m.mudou(&t, &a, &area))
}

/// O boneco em pé numa base larga com uma pedra num canto, em duas peças, com nomes.
fn na_base() -> (Cena, Mapa) {
    let pedra = |[x, y, z]: [i32; 3]| z < 3 || (x < -20 && y < -6);
    let mut c = cena().clone();
    let l = c.objetos[0].malha.posicoes.iter_mut();
    l.for_each(|p| p[2] += 3.0);
    c.objetos[0].nome = "Figura.personagem".into();
    let base = blocos([-26, -12, 0], [26, 12, 6], &pedra);
    c.objetos.push(Objeto::novo("Figura.base", base));
    let t = Terreno::novo(&c);
    let mut m = Mapa::novo(&t).unwrap();
    let mut a = m.achar(&t);
    let mut dar = |nome: &str, vale: &(dyn Fn(usize, glam::DVec3) -> bool + Sync)| {
        let area = t.onde(|i, f| vale(i, t.peles[i].centro(f)));
        m.nomear(&t, &mut a, nome, &area, "teste", false).unwrap();
    };
    dar("pedra", &|i, p| i == 1 && p.z > 3.0);
    dar("piso", &|i, p| i == 1 && p.z <= 3.0);
    dar("camisa", &|i, p| {
        i == 0 && na_camisa(p - glam::DVec3::Z * 3.0)
    });
    dar("resto", &|i, p| {
        i == 0 && !na_camisa(p - glam::DVec3::Z * 3.0)
    });
    drop(t);
    (c, m)
}

#[test]
fn tirar_uma_peca_nao_estica_os_nomes_das_outras() {
    let (c, m) = na_base();
    let inteira = ["pedra", "piso", "camisa"].map(|n| nesta(&m, &c, n).0);
    for (fica, some) in [(1, 0), (0, 1)] {
        let mut so = c.clone();
        so.objetos.remove(some);
        assert_eq!(m.achar(&Terreno::novo(&so)).escala, None);
        let nomes = ["pedra", "piso", "camisa"];
        for (n, inteira) in nomes.iter().zip(inteira) {
            let (mm2, mudou) = nesta(&m, &so, n);
            let devia = if (*n == "camisa") == (fica == 0) {
                inteira
            } else {
                0.0
            };
            assert!((mm2 - devia).abs() < 1e-6, "{n}: {mm2} e {devia}");
            assert_eq!(mudou, None, "{n}");
        }
    }
    // A figura inteira, com todas as peças, em outro lugar e tamanho, leva os nomes junto.
    let mut outra = c.clone();
    let l = outra.objetos.iter_mut().flat_map(|o| &mut o.malha.posicoes);
    l.for_each(|p| *p = [p[0] * 1.5 + 9.0, p[1] * 1.5, p[2] * 1.5]);
    assert!(m.achar(&Terreno::novo(&outra)).escala.is_some());
    let (mm2, mudou) = nesta(&m, &outra, "pedra");
    assert!((mm2 - inteira[0] * 2.25).abs() < 1e-3, "{mm2}");
    assert_eq!(mudou, None);
}

/// O boneco cortado em dois no meio da camisa, cada metade com a tampa dela.
fn cortado() -> Cena {
    let p = json!({"para": "Figura.cima", "z_corte": 12.0});
    fazer(cena(), "separar_acima_de_z", &p).unwrap()
}

fn na_tampa(t: &Terreno) -> Area {
    t.onde(|i, f| {
        (t.peles[i].centro(f).z - 12.0).abs() < 1e-6 && t.peles[i].normal(f).z.abs() > 0.9
    })
}

#[test]
fn a_face_nova_do_corte_nao_entra_no_nome() {
    let mut m = boneco().mapa;
    let c = cortado();
    let (mm2, mudou) = nesta(&m, &c, "camisa");
    assert!((mm2 - 558.0).abs() < 1e-3, "{mm2}");
    assert_eq!(mudou, None);
    // Só uma das metades: o nome não pega a tampa, e avisa que a camisa encolheu.
    for some in [0, 1] {
        let mut so = c.clone();
        so.objetos.remove(some);
        let antes = {
            let t = Terreno::novo(&so);
            let tampa = t.medir(&na_tampa(&t)).unwrap().area_mm2;
            assert!((tampa - 96.0).abs() < 1e-3, "{tampa}");
            let meia = t.onde(|i, f| na_camisa(t.peles[i].centro(f)));
            t.medir(&meia).unwrap().area_mm2 - tampa
        };
        let (mm2, mudou) = nesta(&m, &so, "camisa");
        assert!((mm2 - antes).abs() < 1e-3, "{mm2} e {antes}");
        assert!(mudou.unwrap().contains("e agora tem"));
        let resto = ["calça", "cabeça"][some ^ 1];
        assert_eq!(nesta(&m, &so, resto).1, None, "{resto}");
    }
    // Um nome dado nesta versão não leva a tampa para dentro do vizinho dele.
    let t = Terreno::novo(&c);
    let mut a = m.achar(&t);
    let bolso = t.onde(|i, f| {
        let p = t.peles[i].centro(f);
        p.y == -4.0 && (1.0..4.0).contains(&p.x) && p.z < 12.0 && p.z > 9.0
    });
    m.nomear(&t, &mut a, "camisa > bolso", &bolso, "teste", false)
        .unwrap();
    assert!(!m.partes.contains_key(&NOVA));
    let (mm2, mudou) = nesta(&m, &c, "camisa");
    assert!((mm2 - 558.0).abs() < 1e-3, "{mm2}");
    assert_eq!(mudou, None);
    assert!((nesta(&m, cena(), "camisa").0 - 558.0).abs() < 1e-3);
}

#[test]
fn a_face_nova_pode_ganhar_nome_e_ser_aceita() {
    let c = cortado();
    let t = Terreno::novo(&c);
    let tampa = na_tampa(&t);
    let mut m = boneco().mapa;
    let mut a = m.achar(&t);
    let l = tampa.iter().flatten().zip(a.rotulos.iter().flatten());
    l.for_each(|(tampa, &r)| assert_eq!(*tampa, r == NOVA));
    assert_eq!(m.chamar(NOVA), "superfície nova");
    recusou(m.existe(NOVA), "ainda não é de parte nenhuma");
    let regioes = Regioes::new();
    let b = Busca {
        t: &t,
        mapa: Some((&m, &a)),
        regioes: &regioes,
    };
    recusou(
        b.uma_parte("em 0.2, 0.3, 12").map_err(String::from),
        "ainda não é de parte nenhuma",
    );
    // Aceitar a figura de agora dá um número à face nova, e o nome continua sem ela.
    let mut aceita = m.clone();
    let mut b = m.achar(&t);
    aceita.confirmar(&t, &mut b).unwrap();
    assert!(!aceita.partes.contains_key(&NOVA));
    assert!(!b.rotulos.iter().flatten().any(|r| *r == NOVA));
    assert!((nesta(&aceita, &c, "camisa").0 - 558.0).abs() < 1e-3);

    m.nomear(&t, &mut a, "encaixe", &tampa, "teste", false)
        .unwrap();
    assert!((nesta(&m, &c, "encaixe").0 - 192.0).abs() < 1e-3);
    assert!((nesta(&m, &c, "camisa").0 - 558.0).abs() < 1e-3);
    assert_eq!(m.achar(&t).rotulos, a.rotulos);
}

#[test]
fn no_corte_o_que_se_moveu_continua_avisando() {
    let m = boneco().mapa;
    // A mão esquerda, na metade de cima, sobe depois do corte.
    for (sobe, diz) in [(1.5, "saiu do lugar"), (3.0, "e agora tem"), (9.0, "")] {
        let mut c = cortado();
        for o in &mut c.objetos {
            for p in o.malha.posicoes.iter_mut().filter(|p| p[0] >= 14.0) {
                p[2] += sobe;
            }
        }
        let (mm2, mudou) = nesta(&m, &c, "mão esquerda");
        if diz.is_empty() {
            // Longe assim o nome não pega nada, e o pedido é recusado por isso.
            assert_eq!(mm2, 0.0);
        } else {
            assert!(mudou.is_some_and(|m| m.contains(diz)), "{sobe} mm");
        }
        assert_eq!(nesta(&m, &c, "mão direita").1, None);
    }
}

#[test]
fn peca_que_entra_nao_ganha_o_nome_de_ninguem() {
    let m = boneco().mapa;
    let mut c = cena().clone();
    let chapeu = formas::esfera([0.0, 0.0, 33.0], 4.0, 3);
    c.objetos.push(Objeto::novo("Figura.chapeu", chapeu));
    let (mm2, mudou) = nesta(&m, &c, "cabeça");
    assert!((mm2 - 204.0).abs() < 1e-3, "{mm2}");
    assert_eq!(mudou, None);
}
