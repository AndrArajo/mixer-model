//! Passo 3.12: o pacote de uma área e a volta do resultado ao lugar.

use crate::comum::{Pasta, recusou};
use motor::{
    Cena, Imagem, Malha, Material, Objeto, arquivos, formas,
    insumos::{Encaixe, Escolha, Insumo, TODOS, empacotar, recortar},
    regiao::{Forma, Regiao, Regioes},
    tela::Tela,
    zona::Zona,
};
use std::{fs, path::Path};

fn topo(raio: f64) -> Zona {
    Zona::Forma(Forma::Esfera {
        centro: [0.0, 0.0, 20.0],
        raio,
    })
}

/// Uma bola torta no lugar dela, com cor nos vértices.
fn figura() -> Cena {
    let mut c = Cena::de("Figura.bola", formas::esfera([0.0; 3], 10.0, 4));
    c.objetos[0].posicao = [0.0, 0.0, 10.0];
    let n = c.objetos[0].malha.posicoes.len();
    c.objetos[0].malha.cor = (0..n).map(|i| [i as u8, 100, 50, 255]).collect();
    c.objetos[0].malha.mascara = vec![0.5; n];
    c
}

fn escolha<'a>(z: &'a Zona, r: &'a Regioes, partes: &'a [Insumo]) -> Escolha<'a> {
    Escolha {
        versao: "v03",
        zona: z,
        regioes: r,
        partes,
        vistas: &[],
        lado: 96,
    }
}

fn recorte(c: &Cena) -> (Malha, Encaixe) {
    let s = topo(6.0)
        .marcar(&c.toda_no_lugar(), &Regioes::new())
        .unwrap();
    recortar(c, 0, &s.vertices[0], "v03").unwrap()
}

#[test]
fn o_pacote_da_area_leva_tudo_o_que_se_pediu() {
    let p = Pasta::nova("pacote");
    let (z, r) = (topo(6.0), Regioes::new());
    let pasta = p.0.join("p");
    let feito = empacotar(&figura(), &escolha(&z, &r, &TODOS), &pasta).unwrap();
    let resumo = &feito.resumo;
    assert_eq!(
        (resumo["versao"].as_str(), resumo["peca"].as_str()),
        (Some("v03"), Some("Figura.bola"))
    );
    let nomes: Vec<&str> = resumo["arquivos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a.as_str().unwrap())
        .collect();
    for n in &nomes {
        assert!(pasta.join(n).is_file(), "{n}");
    }
    assert!(nomes.contains(&"recorte.ply") && nomes.contains(&"encaixe.json"));
    assert!(nomes.contains(&"topo.png"), "a área é o topo: {nomes:?}");
    assert!(
        nomes.iter().any(|n| n.contains("profundidade")),
        "{nomes:?}"
    );
    assert_eq!(resumo["cameras"].as_array().unwrap().len(), 2);
    let parede = resumo["medidas"]["parede_minima_mm"].as_f64().unwrap();
    assert!(
        (18.0..=20.1).contains(&parede),
        "a bola é maciça, de 20 mm: {parede}"
    );
    let lido = fs::read(pasta.join("encaixe.json")).unwrap();
    assert_eq!(
        serde_json::from_slice::<Encaixe>(&lido).unwrap(),
        feito.encaixe
    );
    recusou(
        empacotar(&figura(), &escolha(&z, &r, &TODOS), &pasta).map(|_| ()),
        "a pasta não está vazia",
    );
}

#[test]
fn so_as_partes_pedidas() {
    let p = Pasta::nova("partes");
    let (z, r) = (topo(6.0), Regioes::new());
    let mut e = escolha(&z, &r, &[Insumo::Recorte]);
    let pasta = p.0.join("a");
    empacotar(&figura(), &e, &pasta).unwrap();
    assert_eq!(
        fs::read_dir(&pasta).unwrap().count(),
        3,
        "recorte, encaixe e resumo"
    );
    e.partes = &[Insumo::Vistas];
    e.vistas = &["frente"];
    empacotar(&figura(), &e, &p.0.join("b")).unwrap();
    assert!(p.0.join("b/frente.png").exists() && !p.0.join("b/topo.png").exists());
    e.vistas = &["lua"];
    recusou(empacotar(&figura(), &e, &p.0.join("c")).map(|_| ()), "lua");
}

#[test]
fn area_em_duas_pecas_e_pergunta() {
    let p = Pasta::nova("duas-pecas");
    let mut c = figura();
    let mut outra = Objeto::novo("Figura.chapeu", formas::cubo(4.0));
    outra.posicao = [0.0, 0.0, 19.0];
    c.objetos.push(outra);
    let r = Regioes::new();
    let feito = empacotar(&c, &escolha(&topo(6.0), &r, &TODOS), &p.0.join("a"));
    recusou(
        feito.map(|_| ()),
        "a área pega 2 peças (Figura.bola, Figura.chapeu)",
    );
    // Uma região com o nome da peça resolve.
    let mut so = Regiao::nova(Forma::Esfera {
        centro: [0.0, 0.0, 20.0],
        raio: 6.0,
    });
    so.peca = Some("Figura.chapeu".into());
    let r: Regioes = [("chapeu".to_owned(), so)].into();
    let z = Zona::Nome("chapeu".into());
    let feito = empacotar(&c, &escolha(&z, &r, &[]), &p.0.join("b")).unwrap();
    assert_eq!(feito.encaixe.peca, "Figura.chapeu");
    assert!(feito.encaixe.borda.is_empty(), "peça inteira não tem borda");
}

#[test]
fn a_volta_cai_no_lugar_exato() {
    let c = figura();
    let (m, e) = recorte(&c);
    assert!(!e.borda.is_empty() && e.borda.len() < e.vertices.len());
    // Sem mudar nada, volta byte a byte.
    assert_eq!(e.aplicar(&c, &m).unwrap(), c);
    let mut novo = m.clone();
    let livre = (0..m.posicoes.len())
        .find(|v| !e.borda.contains(&(*v as u32)))
        .unwrap();
    novo.posicoes[livre][2] += 0.5;
    novo.cor[livre] = [1, 2, 3, 255];
    let volta = e.aplicar(&c, &novo).unwrap();
    let v = e.vertices[livre] as usize;
    let (a, b) = (&c.objetos[0].malha, &volta.objetos[0].malha);
    // A peça está 10 mm acima da origem dela, e a volta desconta isso.
    assert!((b.posicoes[v][2] - a.posicoes[v][2] - 0.5).abs() < 1e-5);
    assert_eq!(b.cor[v], [1, 2, 3, 255]);
    assert_eq!(
        (0..a.posicoes.len())
            .filter(|&i| a.posicoes[i] != b.posicoes[i])
            .count(),
        1
    );
}

#[test]
fn volta_errada_e_recusada() {
    let c = figura();
    let (m, e) = recorte(&c);
    let mut novo = m.clone();
    novo.posicoes[e.borda[0] as usize][0] += 0.5;
    recusou(e.aplicar(&c, &novo), "a borda do recorte se mexeu");
    let mut novo = m.clone();
    novo.posicoes[0] = [f32::NAN; 3];
    assert!(e.aplicar(&c, &novo).is_err());
    let mut outra = c.clone();
    outra.objetos[0].malha.posicoes[0][0] += 1.0;
    recusou(
        e.aplicar(&outra, &m),
        "a peça Figura.bola mudou depois do recorte",
    );
    let ninguem = vec![false; c.objetos[0].malha.posicoes.len()];
    recusou(
        recortar(&c, 0, &ninguem, "v03"),
        "não pegou nenhum triângulo",
    );
}

/// Parte cada triângulo em três pelo meio: mais malha, mesma borda.
fn partir(m: &Malha) -> Malha {
    let mut n = Malha {
        cor: m.cor.clone(),
        posicoes: m.posicoes.clone(),
        ..Malha::default()
    };
    for (f, &[a, b, c]) in m.triangulos.iter().enumerate() {
        let meio = m
            .cantos(f)
            .iter()
            .fold([0.0; 3], |s, p| [0, 1, 2].map(|i| s[i] + p[i] / 3.0));
        let v = n.posicoes.len() as u32;
        n.posicoes.push(meio.map(|c| c as f32));
        if !m.cor.is_empty() {
            n.cor.push([9, 9, 9, 255]);
        }
        n.triangulos.extend([[a, b, v], [b, c, v], [c, a, v]]);
        if let Some(uv) = m.uv.get(f) {
            n.uv.extend([*uv; 3]);
        }
    }
    n
}

#[test]
fn volta_com_outros_triangulos_e_costurada() {
    let mut c = figura();
    let n = c.objetos[0].malha.triangulos.len();
    for nome in ["a", "b"] {
        c.materiais.push(Material {
            nome: nome.into(),
            cor: [1.0; 4],
            imagem: None,
        });
    }
    c.objetos[0].malha.material = vec![0; n];
    c.objetos[0].malha.regioes = vec!["corpo".into()];
    c.objetos[0].malha.regiao = vec![0; n];
    let (m, e) = recorte(&c);
    let volta = e.aplicar(&c, &partir(&m)).unwrap();
    let nova = &volta.objetos[0].malha;
    let k = m.triangulos.len();
    assert_eq!(nova.triangulos.len(), n + 2 * k);
    assert_eq!(
        (nova.material.len(), nova.regiao.len()),
        (n + 2 * k, n + 2 * k)
    );
    assert_eq!(nova.cor.len(), nova.posicoes.len());
    assert_eq!(
        nova.posicoes.len(),
        c.objetos[0].malha.posicoes.len() + k,
        "sem vértice solto"
    );
    let v = motor::Vizinhanca::nova(nova);
    assert!(
        v.arestas()
            .iter()
            .all(|a| !a.e_borda() && !a.e_ramificada()),
        "continua fechada"
    );
    volta.verificar().unwrap();

    let mut sem = partir(&m);
    sem.cor.clear();
    recusou(e.aplicar(&c, &sem), "a peça tem cor, e a volta não trouxe");
    let mut torta = partir(&m);
    torta.posicoes[e.borda[0] as usize][0] += 0.5;
    recusou(e.aplicar(&c, &torta), "a borda do recorte se mexeu");
    c.objetos[0].malha.material[e.triangulos[0] as usize] = 1;
    recusou(e.aplicar(&c, &partir(&m)), "mais de um material");
}

/// A bola com textura: a imagem vai no pacote.
fn com_textura(p: &Path) -> Cena {
    let mut c = figura();
    let m = &mut c.objetos[0].malha;
    m.cor.clear();
    m.uv = vec![[[0.1, 0.1], [0.9, 0.1], [0.5, 0.9]]; m.triangulos.len()];
    let a = p.join("t.png");
    Tela::nova(4, 4, [200, 100, 50]).gravar(&a).unwrap();
    c.imagens.push(Imagem {
        nome: "cor".into(),
        dados: fs::read(a).unwrap(),
    });
    c.materiais.push(Material {
        nome: "m".into(),
        cor: [1.0; 4],
        imagem: Some(0),
    });
    c
}

#[test]
fn textura_vai_junto_e_cor_nao_volta_no_vertice() {
    let p = Pasta::nova("textura");
    let c = com_textura(&p.0);
    let (z, r) = (topo(6.0), Regioes::new());
    let pasta = p.0.join("p");
    let feito = empacotar(
        &c,
        &escolha(&z, &r, &[Insumo::Textura, Insumo::Vistas]),
        &pasta,
    )
    .unwrap();
    assert_eq!(feito.imagem, Some(0));
    assert_eq!(
        fs::read(pasta.join("textura.png")).unwrap(),
        c.imagens[0].dados
    );
    let lido = arquivos::ler(&pasta.join("recorte.ply"), None)
        .unwrap()
        .cena;
    let mut m = lido.objetos[0].malha.clone();
    assert_eq!(m.uv.len(), feito.encaixe.triangulos.len());
    assert_eq!(feito.encaixe.aplicar(&c, &m).unwrap(), c);
    let mut sem = partir(&m);
    sem.uv.clear();
    recusou(feito.encaixe.aplicar(&c, &sem), "a peça tem UV");
    m.cor = vec![[0; 4]; m.posicoes.len()];
    recusou(
        feito.encaixe.aplicar(&c, &m),
        "a cor precisa voltar como imagem",
    );
}

#[test]
fn peca_sem_cor_ganha_cor_so_na_area() {
    let mut c = figura();
    c.objetos[0].malha.cor.clear();
    c.materiais.push(Material {
        nome: "m".into(),
        cor: [1.0, 0.0, 0.0, 1.0],
        imagem: None,
    });
    let (mut m, e) = recorte(&c);
    m.cor = vec![[0, 0, 255, 255]; m.posicoes.len()];
    let volta = e.aplicar(&c, &m).unwrap();
    let cor = &volta.objetos[0].malha.cor;
    for (v, c) in cor.iter().enumerate() {
        let na_area = e.vertices.contains(&(v as u32));
        assert_eq!(
            *c,
            if na_area {
                [0, 0, 255, 255]
            } else {
                [255, 0, 0, 255]
            }
        );
    }
}
