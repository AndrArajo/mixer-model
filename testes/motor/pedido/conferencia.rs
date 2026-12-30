//! Passo 3.5 e 3.6: o que a conferência aceita, o que recusa e por quê.

use crate::{
    comum::{consta, recusou},
    oficina::fazer,
};
use motor::{
    Cena, Imagem, Malha, Material, Objeto,
    analise::Relatorio,
    conferencia::{Conferencia, Origem, Regras, Trava, conferir},
    contrato::Dado,
    formas,
    regiao::{Forma, Regiao},
    revisao::{Criterio, Modo},
    tela::Tela,
    zona::Alcance,
};
use serde_json::json;
use std::collections::BTreeMap;

const TUDO: [Dado; 4] = [Dado::Forma, Dado::Triangulos, Dado::Cor, Dado::Pecas];

struct Mesa {
    zona: Alcance,
    travas: BTreeMap<String, Trava>,
    altera: Vec<Dado>,
    max: f64,
    parede: Option<f64>,
}

fn mesa() -> Mesa {
    Mesa {
        zona: Alcance::tudo(),
        travas: BTreeMap::new(),
        altera: TUDO.into(),
        max: 100.0,
        parede: Some(0.8),
    }
}

impl Mesa {
    fn ver(&self, antes: &Cena, depois: &Cena) -> Conferencia {
        let regras = Regras {
            zona: &self.zona,
            travas: &self.travas,
            altera: &self.altera,
            mudanca_max_mm: self.max,
            parede_min_mm: self.parede,
        };
        conferir(&antes.toda_no_lugar(), &depois.toda_no_lugar(), &regras)
    }
}

fn bola() -> Cena {
    Cena::de("Bola", formas::esfera([0.0, 0.0, 10.0], 10.0, 4))
}

/// Empurra para fora o que estiver a até `raio` de `centro`.
fn inchar(c: &mut Cena, centro: [f32; 3], raio: f32, mm: f32) {
    for p in &mut c.objetos[0].malha.posicoes {
        let d = (0..3)
            .map(|i| (p[i] - centro[i]).powi(2))
            .sum::<f32>()
            .sqrt();
        if d < raio {
            let n = [p[0] / 10.0, p[1] / 10.0, (p[2] - 10.0) / 10.0];
            (0..3).for_each(|i| p[i] += n[i] * mm);
        }
    }
}

const TOPO: [f32; 3] = [0.0, 0.0, 20.0];

fn area(centro: [f64; 3], raio: f64) -> Regiao {
    Regiao::nova(Forma::Esfera { centro, raio })
}

fn trava(area: Regiao, por: Origem) -> BTreeMap<String, Trava> {
    let t = Trava {
        area,
        por,
        motivo: "ficou bom".into(),
        versao: "v01".into(),
        em: String::new(),
    };
    [("rosto".to_owned(), t)].into()
}

#[test]
fn igual_nao_e_mudanca() {
    let c = mesa().ver(&bola(), &bola());
    assert!(c.passou() && c.mudanca.nenhuma());
    // Conta arredondada também não.
    let mut b = bola();
    b.objetos[0].malha.posicoes[0][0] += 0.0005;
    assert!(mesa().ver(&bola(), &b).mudanca.nenhuma());
}

#[test]
fn mudanca_boa_passa_e_diz_quanto_e_onde() {
    let mut b = bola();
    inchar(&mut b, TOPO, 4.0, 0.5);
    let c = mesa().ver(&bola(), &b);
    assert!(c.passou(), "{:?}", c.motivos);
    let m = &c.mudanca;
    assert_eq!(m.pecas, ["Bola"]);
    assert!((m.maior_mm - 0.5).abs() < 1e-3 && m.vertices > 5);
    assert!(m.onde[2] > 18.0 && m.lugar.contains("altura"));
    assert!(m.volume_mm3[1] > m.volume_mm3[0]);
    assert!((m.tamanho_mm[1][2] - 20.5).abs() < 0.01);
}

#[test]
fn fora_da_zona_volta() {
    let (a, mut b) = (bola(), bola());
    inchar(&mut b, TOPO, 4.0, 0.5);
    let mut m = mesa();
    m.zona = Alcance::novo(&area([0.0, 0.0, 20.0], 5.0), &a.toda_no_lugar(), 1.0).unwrap();
    assert!(m.ver(&a, &b).passou());
    inchar(&mut b, [0.0, 0.0, 0.0], 3.0, 0.5);
    consta(&m.ver(&a, &b).motivos, "Bola: mudou fora da zona em");
}

#[test]
fn mudanca_longe_dos_vertices_tambem_conta() {
    // O cubo só tem vértice nos cantos: mexer num canto muda o meio da face.
    let a = Cena::de("Cubo", formas::cubo(20.0));
    let mut b = a.clone();
    let canto = b.objetos[0].malha.posicoes[0];
    b.objetos[0].malha.posicoes[0][0] -= 2.0;
    let mut m = mesa();
    let z = area(canto.map(f64::from), 1.0);
    m.zona = Alcance::novo(&z, &a.toda_no_lugar(), 1.5).unwrap();
    consta(&m.ver(&a, &b).motivos, "mudou fora da zona");
}

#[test]
fn area_travada_nao_muda() {
    let (a, mut b) = (bola(), bola());
    inchar(&mut b, TOPO, 4.0, 0.5);
    let mut m = mesa();
    m.travas = trava(area([0.0, 0.0, 20.0], 3.0), Origem::Aprovada);
    let c = m.ver(&a, &b);
    consta(
        &c.motivos,
        "mudou a forma da área travada rosto (aprovada: ficou bom)",
    );
    consta(&c.motivos, "aceitar-zona");
    m.travas = trava(area([0.0, 0.0, 20.0], 3.0), Origem::Mao);
    consta(&m.ver(&a, &b).motivos, "editada à mão");
    // Longe da trava pode.
    m.travas = trava(area([0.0, 0.0, 0.0], 3.0), Origem::Mao);
    assert!(m.ver(&a, &b).passou());
    // Trava que não se acha mais: na dúvida, recusa.
    m.travas = trava(area([99.0; 3], 1.0), Origem::Mao);
    consta(
        &m.ver(&a, &b).motivos,
        "não sei mais onde fica a área travada rosto",
    );
}

#[test]
fn peca_travada_nao_muda() {
    let mut a = bola();
    a.objetos[0].travado = true;
    let mut b = a.clone();
    inchar(&mut b, TOPO, 4.0, 0.5);
    consta(&mesa().ver(&a, &b).motivos, "a peça Bola está travada");
}

#[test]
fn so_muda_o_que_foi_declarado() {
    let (a, mut b) = (bola(), bola());
    inchar(&mut b, TOPO, 4.0, 0.5);
    let mut m = mesa();
    m.altera = vec![Dado::Cor];
    consta(
        &m.ver(&a, &b).motivos,
        "a forma mudou, sem isso estar declarado",
    );
    m.altera = vec![Dado::Forma];
    m.max = 0.3;
    consta(&m.ver(&a, &b).motivos, "andou 0.50 mm e o limite é 0.3 mm");
    let fina = Cena::de("Bola", formas::esfera([0.0, 0.0, 10.0], 10.0, 5));
    consta(&m.ver(&a, &fina).motivos, "os triângulos mudaram, sem isso");
    let mut sem = a.clone();
    sem.objetos[0].nome = "Outra".into();
    let c = m.ver(&a, &sem);
    consta(&c.motivos, "sumiu a peça Bola");
    consta(&c.motivos, "surgiu a peça Outra");
    m.altera = TUDO.into();
    m.max = f64::INFINITY;
    assert!(m.ver(&a, &sem).passou());
}

#[test]
fn malha_quebrada_e_recusada() {
    let a = bola();
    // Triângulo que aponta para vértice que não existe.
    let mut b = a.clone();
    b.objetos[0].malha.triangulos[0] = [0, 1, 9999];
    let regras = Regras {
        zona: &Alcance::tudo(),
        travas: &BTreeMap::new(),
        altera: &TUDO,
        mudanca_max_mm: 9.0,
        parede_min_mm: None,
    };
    consta(&conferir(&a, &b, &regras).motivos, "quebrou a malha: ");
    // Um furo.
    let mut b = a.clone();
    b.objetos[0].malha.triangulos.pop();
    consta(&mesa().ver(&a, &b).motivos, "de 0 para 3 arestas de borda");
    // Uma face virada.
    let mut b = a.clone();
    b.objetos[0].malha.triangulos[0].swap(0, 1);
    consta(&mesa().ver(&a, &b).motivos, "arestas viradas ao contrário");
    // Uma face a mais numa aresta.
    let mut b = a.clone();
    let m = &mut b.objetos[0].malha;
    let [x, y, _] = m.triangulos[0];
    m.posicoes.push([50.0, 0.0, 10.0]);
    m.triangulos.push([x, y, (m.posicoes.len() - 1) as u32]);
    consta(&mesa().ver(&a, &b).motivos, "arestas com 3 ou mais faces");
    // Tudo do avesso, pela forma e não pela ligação.
    let mut b = a.clone();
    b.objetos[0]
        .malha
        .posicoes
        .iter_mut()
        .for_each(|p| p[0] = -p[0]);
    consta(&mesa().ver(&a, &b).motivos, "virada do avesso");
    // Esmagada num ponto.
    let mut b = a.clone();
    let m = &mut b.objetos[0].malha;
    m.posicoes
        .iter_mut()
        .filter(|p| p[2] > 15.0)
        .for_each(|p| *p = [0.0, 0.0, 20.0]);
    consta(&mesa().ver(&a, &b).motivos, "faces ficaram sem área");
}

#[test]
fn parede_afinada_e_recusada() {
    let placa = |mm: f64| Cena::de("Placa", formas::chapa_fina(mm));
    let afinar = |mm: f32| {
        let mut c = placa(2.0);
        let alto = c.objetos[0].malha.medir().maximo[2] as f32;
        let p = &mut c.objetos[0].malha.posicoes;
        p.iter_mut()
            .filter(|p| p[2] == alto)
            .for_each(|p| p[2] = alto - 2.0 + mm);
        c
    };
    let mut m = mesa();
    assert!(m.ver(&placa(2.0), &afinar(1.0)).passou());
    let c = m.ver(&placa(2.0), &afinar(0.4));
    consta(&c.motivos, "afinou a parede");
    consta(&c.motivos, "abaixo de 0.8 mm");
    // Aceita por escrito.
    m.parede = None;
    assert!(m.ver(&placa(2.0), &afinar(0.4)).passou());
    // Já era fina e não piorou.
    let mut mexida = placa(0.4);
    mexida.objetos[0]
        .malha
        .posicoes
        .iter_mut()
        .for_each(|p| p[0] *= 1.1);
    let c = mesa().ver(&placa(0.4), &mexida);
    assert!(c.passou(), "{:?}", c.motivos);
}

#[test]
fn parede_afinada_com_outros_triangulos() {
    // A mesma casca grossa, com o miolo refeito maior: outra ligação, parede fina.
    let oca = |dentro: f64, n: u32| {
        let mut miolo = formas::esfera([0.0, 0.0, 10.0], dentro, n);
        miolo.triangulos.iter_mut().for_each(|t| t.swap(1, 2));
        let fora = formas::esfera([0.0, 0.0, 10.0], 10.0, 5);
        Cena::de("Oca", formas::juntar(&[fora, miolo]))
    };
    let c = mesa().ver(&oca(7.0, 4), &oca(9.6, 5));
    consta(&c.motivos, "afinou a parede");
    assert!(mesa().ver(&oca(7.0, 4), &oca(7.0, 5)).passou());
}

/// Na quina a medida vai de través, e muda muito quando ela vira um pouco. A chapa que
/// engrossou não pode ser recusada por isso; a que afinou de verdade continua recusada.
#[test]
fn quina_que_vira_nao_e_parede_afinada() {
    let picada = |mm: f64, vezes: u32| {
        let c = Cena::de("Placa", formas::caixa(20.0, 20.0, mm));
        fazer(&c, "subdividir", &json!({"vezes": vezes})).unwrap()
    };
    let mut m = mesa();
    m.parede = Some(1.2);
    let fina = picada(0.6, 4);
    let grossa = fazer(&fina, "engrossar", &json!({"minimo_mm": 1.2})).unwrap();
    let c = m.ver(&fina, &grossa);
    assert!(c.passou(), "{:?}", c.motivos);
    consta(&m.ver(&grossa, &fina).motivos, "afinou a parede");
    consta(&m.ver(&picada(1.0, 4), &fina).motivos, "afinou a parede");
}

#[test]
fn trocar_triangulos_mede_pela_superficie() {
    // A bola mais fina é a mesma bola: a mudança é pequena.
    let fina = Cena::de("Bola", formas::esfera([0.0, 0.0, 10.0], 10.0, 5));
    let c = mesa().ver(&bola(), &fina);
    assert!(c.passou(), "{:?}", c.motivos);
    assert!(c.mudanca.maior_mm < 0.3 && c.mudanca.maior_mm > 0.0);
    let [a, b] = c.mudanca.triangulos;
    assert!(b > a);
    // Faces na outra ordem, começando por outro canto: nada mudou de verdade.
    let mut b = bola();
    let m = &mut b.objetos[0].malha;
    m.triangulos.reverse();
    m.triangulos.iter_mut().for_each(|t| t.rotate_left(1));
    let c = mesa().ver(&bola(), &b);
    assert!(c.passou() && c.mudanca.vertices == 0 && c.mudanca.faces_com_outra_cor == 0);
}

#[test]
fn avisa_quando_sai_do_chao() {
    let mut b = bola();
    b.objetos[0]
        .malha
        .posicoes
        .iter_mut()
        .for_each(|p| p[2] += 2.0);
    let c = mesa().ver(&bola(), &b);
    assert!(c.passou());
    consta(
        &c.avisos,
        "a figura saiu do chão: o ponto mais baixo ficou em Z = 2.00 mm",
    );
}

/// Placa em pé com uma imagem de 8 × 8, de uma cor em cada quarto.
fn pintada(cores: [[u8; 3]; 4]) -> Cena {
    let mut t = Tela::nova(8, 8, [0; 3]);
    for (i, p) in t.pontos.iter_mut().enumerate() {
        *p = cores[i % 8 / 4 + i / 32 * 2];
    }
    // Dois testes pintam com as mesmas cores ao mesmo tempo: cada um tem o seu arquivo.
    static VEZ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let vez = VEZ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let a = std::env::temp_dir().join(format!("cor-{}-{vez}.png", std::process::id()));
    t.gravar(&a).unwrap();
    let dados = std::fs::read(&a).unwrap();
    std::fs::remove_file(&a).unwrap();
    let malha = Malha {
        posicoes: vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 0.0, 10.0],
            [0.0, 0.0, 10.0],
        ],
        triangulos: vec![[0, 1, 2], [0, 2, 3]],
        uv: vec![
            [[0.6, 0.1], [0.9, 0.1], [0.9, 0.4]],
            [[0.1, 0.6], [0.4, 0.9], [0.1, 0.9]],
        ],
        ..Malha::default()
    };
    let mut c = Cena::de("Placa", malha);
    c.imagens.push(Imagem {
        nome: "cor".into(),
        dados,
    });
    c.materiais.push(Material {
        nome: "tinta".into(),
        cor: [1.0; 4],
        imagem: Some(0),
    });
    c
}

const CINZA: [u8; 3] = [100; 3];

#[test]
fn cor_mudada_na_imagem_so_conta_onde_aparece() {
    let a = pintada([CINZA; 4]);
    let mut m = mesa();
    m.parede = None;
    // Canto de cima à esquerda da imagem: é o segundo triângulo.
    let b = pintada([[200, 0, 0], CINZA, CINZA, CINZA]);
    let c = m.ver(&a, &b);
    assert!(c.passou());
    assert_eq!(c.mudanca.faces_com_outra_cor, 1);
    // Regravar com diferença que não se vê.
    let quase = pintada([[101, 99, 100]; 4]);
    assert_eq!(m.ver(&a, &quase).mudanca.faces_com_outra_cor, 0);
    m.altera = vec![Dado::Forma];
    consta(
        &m.ver(&a, &b).motivos,
        "a cor mudou, sem isso estar declarado",
    );
    m.altera = TUDO.into();
    let baixo = area([10.0, 0.0, 0.0], 3.0);
    m.zona = Alcance::novo(&baixo, &a.toda_no_lugar(), 0.0).unwrap();
    consta(
        &m.ver(&a, &b).motivos,
        "a cor mudou fora da zona em 1 faces",
    );
    m.zona = Alcance::tudo();
    m.travas = trava(area([0.0, 0.0, 10.0], 3.0), Origem::Mao);
    consta(&m.ver(&a, &b).motivos, "mudou a cor da área travada");
}

#[test]
fn cor_mudada_de_outros_jeitos() {
    let a = pintada([CINZA; 4]);
    let mut m = mesa();
    m.parede = None;
    let mut b = a.clone();
    b.objetos[0].malha.uv[0][0] = [0.5, 0.5];
    assert_eq!(m.ver(&a, &b).mudanca.faces_com_outra_cor, 1);
    // O arredondamento de uma conta não é mudança; o que já se mede na imagem é.
    for (anda, mudam) in [(3e-8, 0), (1e-4, 1)] {
        let mut b = a.clone();
        b.objetos[0].malha.uv[0][0][0] = a.objetos[0].malha.uv[0][0][0] * 0.5 + 0.25;
        let mut c = b.clone();
        c.objetos[0].malha.uv[0][0][0] += anda;
        assert_ne!(b.objetos[0].malha.uv, c.objetos[0].malha.uv);
        assert_eq!(m.ver(&b, &c).mudanca.faces_com_outra_cor, mudam, "{anda}");
    }
    // Sem imagem de um lado, tudo muda.
    let mut b = a.clone();
    b.materiais[0].imagem = None;
    assert_eq!(m.ver(&a, &b).mudanca.faces_com_outra_cor, 2);
    // Imagem de outro tamanho, também.
    let mut b = a.clone();
    let mut t = Tela::nova(3, 3, CINZA);
    let arq = std::env::temp_dir().join(format!("cor3-{}.png", std::process::id()));
    t.pontos[0] = CINZA;
    t.gravar(&arq).unwrap();
    b.imagens[0].dados = std::fs::read(&arq).unwrap();
    std::fs::remove_file(&arq).unwrap();
    assert_eq!(m.ver(&a, &b).mudanca.faces_com_outra_cor, 2);
    b.imagens[0].dados = b"nada".to_vec();
    consta(&m.ver(&a, &b).motivos, "Placa: ");
    // Cor no vértice e cor do material.
    let liso = |cor: Option<[u8; 4]>, tinta: f32| {
        let mut c = Cena::de("Cubo", formas::cubo(10.0));
        c.materiais.push(Material {
            nome: "m".into(),
            cor: [tinta; 4],
            imagem: None,
        });
        c.objetos[0].malha.cor = cor.map_or(vec![], |c| vec![c; 8]);
        c
    };
    let n = |a: &Cena, b: &Cena| m.ver(a, b).mudanca.faces_com_outra_cor;
    assert_eq!(n(&liso(None, 0.5), &liso(None, 0.9)), 12);
    assert_eq!(
        n(&liso(Some([9; 4]), 0.5), &liso(Some([9; 4]), 0.9)),
        0,
        "o vértice manda"
    );
    assert_eq!(n(&liso(Some([9; 4]), 0.5), &liso(Some([99; 4]), 0.5)), 12);
}

#[test]
fn peca_escondida_tambem_e_conferida() {
    let mut a = bola();
    let mut guia = Objeto::novo("Guia", formas::cubo(5.0));
    guia.visivel = false;
    a.objetos.push(guia);
    let mut b = a.clone();
    b.objetos[1].malha.triangulos.pop();
    consta(&mesa().ver(&a, &b).motivos, "Guia: quebrou a malha");
}

/// As regras que não passaram.
fn fora(c: &Criterio, v: &Relatorio, b: Option<&Relatorio>) -> Vec<String> {
    let l = c.revisar(v, b);
    assert_eq!(l.len(), 9);
    let ruins = l.into_iter().filter(|r| !r.certo);
    ruins.map(|r| r.nome).collect()
}

#[test]
fn criterio_basico_avancado_e_limite_proprio() {
    let analisar = |m: Malha| {
        motor::analise::analisar(&Cena::de("F", m), "fdm")
            .unwrap()
            .0
    };
    let (boa, furada) = (
        analisar(formas::cubo(20.0)),
        analisar(formas::malha_furada()),
    );
    let mut c = Criterio::default();
    assert!(
        fora(&c, &furada, None).is_empty(),
        "sem base não há como piorar"
    );
    assert!(fora(&c, &furada, Some(&furada)).is_empty());
    assert!(fora(&c, &furada, Some(&boa)).contains(&"furos".into()));
    c.modo = Modo::Avancado;
    assert!(fora(&c, &furada, Some(&furada)).contains(&"furos".into()));
    c.limitar("furos", 9.0).unwrap();
    assert!(!fora(&c, &furada, Some(&furada)).contains(&"furos".into()));
    // Conta que balança sozinha tem folga; zero continua zero.
    let com = |n: usize| {
        let mut r = boa.clone();
        r.pecas[0].faces_que_se_cruzam = n;
        r
    };
    let d = Criterio::default();
    assert!(fora(&d, &com(571), Some(&com(526))).is_empty());
    assert_eq!(
        fora(&d, &com(600), Some(&com(526))),
        ["faces_que_se_cruzam"]
    );
    assert_eq!(fora(&d, &com(1), Some(&com(0))), ["faces_que_se_cruzam"]);
    // Só mudar o tamanho não reprova o balanço.
    let bola = |r: f64| analisar(formas::esfera([0.0, 0.0, r], r, 4));
    assert!(fora(&Criterio::default(), &bola(12.0), Some(&bola(10.0))).is_empty());
    recusou(
        c.limitar("beleza", 1.0),
        "não conheço a regra beleza. Existem: furos",
    );
}

/// Faces iguais no mesmo lugar, cada uma com a sua textura, como nas chamas em dupla.
#[test]
fn faces_gemeas_nao_trocam_de_cor() {
    let mut c = bola();
    let m = &mut c.objetos[0].malha;
    m.uv = vec![[[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]; m.triangulos.len()];
    let (t, n) = (m.triangulos[7], m.triangulos.len());
    m.triangulos.push(t);
    m.uv.push([[0.5, 0.5], [0.9, 0.5], [0.5, 0.9]]);
    m.triangulos.push([t[0], t[2], t[1]]);
    m.uv.push([[0.2, 0.2], [0.3, 0.2], [0.2, 0.3]]);
    let mut regras = mesa();
    regras.altera = vec![Dado::Forma, Dado::Triangulos];
    // Tirar a primeira face muda todas de número, mas não a pintura de ninguém.
    let mut d = c.clone();
    d.objetos[0].malha.triangulos.remove(0);
    d.objetos[0].malha.uv.remove(0);
    let r = regras.ver(&c, &d);
    assert_eq!(r.mudanca.faces_com_outra_cor, 0, "{:?}", r.motivos);
    // Virar uma no lugar não a troca pela gêmea do avesso.
    let mut d = c.clone();
    d.objetos[0].malha.triangulos[n].swap(1, 2);
    d.objetos[0].malha.uv[n].swap(1, 2);
    let r = regras.ver(&c, &d);
    assert_eq!(r.mudanca.faces_com_outra_cor, 0, "{:?}", r.motivos);
}
