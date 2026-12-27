//! Passo 4.6: a vista com etiquetas, e o clique, a caixa e o traço que levam à mesma
//! área que se pediria em palavras.

use crate::boneco::{Boneco, boneco, cena, sem_nomes};
use glam::DVec3;
use motor::{
    Camera, Cena, Corte,
    etiquetas::{Gesto, Olho, destacar, etiquetar},
    formas,
    frase::Parada,
    tela::Tela,
};

fn camera(vista: &str) -> Camera {
    let mut c = Camera::da_vista(vista, DVec3::ZERO).unwrap();
    c.enquadrar(cena(), 600, 600, None);
    c
}

fn faz(b: &Boneco, c: &Camera, g: &Gesto) -> Result<String, Parada> {
    let olho = Olho {
        camera: c,
        corte: None,
        pecas: &[],
    };
    g.pedido(&b.busca(), &olho)
}

fn em(c: &Camera, p: [f64; 3]) -> [f64; 2] {
    let q = c.projetar(p.into()).unwrap();
    [q.x, q.y]
}

fn cores(t: &Tela) -> usize {
    let mut l = t.pontos.clone();
    l.sort_unstable();
    l.dedup();
    l.len()
}

#[test]
fn cada_parte_ganha_cor_e_etiqueta() {
    let b = boneco();
    let l = [camera("frente"), camera("costas")];
    let t = etiquetar(cena(), &b.mapa, &b.achadas.rotulos, &l, "boneco.mixer").unwrap();
    assert_eq!(t.len(), 2);
    assert!(
        t[0].largura > 600 && t[0].altura > 600,
        "sobra lugar para as etiquetas"
    );
    assert!(cores(&t[0]) > 7);
    let outra = etiquetar(cena(), &b.mapa, &b.achadas.rotulos, &l, "boneco.mixer").unwrap();
    assert_eq!(t[0].pontos, outra[0].pontos, "mesma entrada, mesma imagem");
    // A janela da vista continua na imagem: é ela que faz o clique funcionar.
    let j = &t[0].janelas[0];
    assert_eq!(j.camera.vista, "frente");
    let [x, y] = em(&l[0], [0.5, -4.0, 14.0]);
    let (achada, u, v) = t[0].janela_em(x + j.x, y + j.y).unwrap();
    assert!((u - x).abs() < 1e-6 && (v - y).abs() < 1e-6);
    assert_eq!(
        faz(&b, &achada.camera, &Gesto::Clique([u, v])).unwrap(),
        "camisa"
    );
}

#[test]
fn etiqueta_demais_nao_encavala() {
    // Vista baixa: só cabem as maiores.
    let b = sem_nomes();
    let mut c = Camera::da_vista("frente", DVec3::ZERO).unwrap();
    c.enquadrar(cena(), 400, 90, None);
    let t = etiquetar(cena(), &b.mapa, &b.achadas.rotulos, &[c], "x").unwrap();
    assert!(t[0].altura < 90 + 40);
}

#[test]
fn clique_caixa_e_traco_dao_o_pedido_em_palavras() {
    let b = boneco();
    let c = camera("frente");
    let clique = |p: [f64; 3]| faz(&b, &c, &Gesto::Clique(em(&c, p)));
    assert_eq!(clique([0.5, -4.0, 14.0]).unwrap(), "camisa");
    // Na vista de frente a direita da figura aparece à esquerda da imagem.
    let mao = em(&c, [-16.0, -3.0, 16.5]);
    assert!(mao[0] < 300.0);
    assert_eq!(clique([-16.0, -3.0, 16.5]).unwrap(), "mão direita");
    let fora = faz(&b, &c, &Gesto::Clique([2.0, 2.0])).unwrap_err();
    assert!(fora.to_string().contains("fundo da imagem"));
    let fora = faz(&b, &c, &Gesto::Clique([-50.0, 9999.0])).unwrap_err();
    assert!(fora.to_string().contains("fundo da imagem"));

    let caixa = |a: [f64; 3], z: [f64; 3]| faz(&b, &c, &Gesto::Caixa([em(&c, a), em(&c, z)]));
    // Em volta da mão toda, pegando uma beirada do braço.
    let m = caixa([-25.0, 0.0, 13.0], [-13.5, 0.0, 20.0]).unwrap();
    assert_eq!(m, "mão direita");
    let l = caixa([25.0, 0.0, 21.0], [6.5, 0.0, 13.0]).unwrap();
    assert_eq!(l, "mão esquerda + braço esquerdo");
    // Um pedaço no meio da camisa ainda é a camisa.
    assert_eq!(
        caixa([-2.0, 0.0, 12.0], [2.0, 0.0, 16.0]).unwrap(),
        "camisa"
    );
    // Metade de cada: não dá para saber.
    let Err(Parada::Pergunta(p)) = caixa([-2.0, 0.0, 5.0], [2.0, 0.0, 11.0]) else {
        panic!("devia perguntar");
    };
    assert_eq!(p.opcoes.len(), 2);
    assert!(p.opcoes[0].nota.contains("% da caixa"));

    let traco = |l: &[[f64; 3]]| {
        let l = l.iter().map(|p| em(&c, *p)).collect();
        faz(&b, &c, &Gesto::Traco(l))
    };
    let t = traco(&[[-4.0, 0.0, 12.0], [0.0, 0.0, 16.0], [4.0, 0.0, 12.0]]);
    assert_eq!(t.unwrap(), "camisa");
    let t = traco(&[[-13.0, 0.0, 16.5], [-22.0, 0.0, 16.5]]).unwrap();
    assert_eq!(t, "mão direita", "o esbarrão no braço não conta");
    let t = traco(&[[0.0, 0.0, 3.0], [0.0, 0.0, 14.0]]).unwrap();
    assert_eq!(t, "camisa + calça");

    // O gesto dá na mesma área que as palavras.
    assert_eq!(b.pega(&m).0, b.pega("mão direita").0);
}

#[test]
fn o_clique_respeita_o_corte_e_as_pecas_desenhadas() {
    let mut duas = Cena::de("Figura.corpo", formas::cubo(20.0));
    let capa = motor::Objeto {
        posicao: [0.0, -15.0, 0.0],
        ..motor::Objeto::novo("Figura.capa", formas::cubo(20.0))
    };
    duas.objetos.push(capa);
    let duas = duas.toda_no_lugar();
    let t = motor::terreno::Terreno::novo(&duas);
    let mapa = motor::mapa::Mapa::novo(&t).unwrap();
    let achadas = mapa.achar(&t);
    let regioes = motor::regiao::Regioes::new();
    let b = motor::busca::Busca {
        t: &t,
        mapa: Some((&mapa, &achadas)),
        regioes: &regioes,
    };
    let mut c = Camera::da_vista("frente", DVec3::ZERO).unwrap();
    c.enquadrar(&duas, 300, 300, None);
    let g = Gesto::Clique(em(&c, [0.5, 0.0, 10.0]));
    let peca = |pecas: &[String], corte: Option<&Corte>| {
        let olho = Olho {
            camera: &c,
            corte,
            pecas,
        };
        let pedido = g.pedido(&b, &olho).unwrap();
        let area = b.pedir(&pedido).unwrap().0;
        area.iter().position(|a| a.contains(&true)).unwrap()
    };
    assert_eq!(peca(&[], None), 1, "a capa está na frente");
    assert_eq!(peca(&["Figura.corpo".into()], None), 0);
    let sem = motor::busca::Busca {
        t: &t,
        mapa: None,
        regioes: &regioes,
    };
    let olho = Olho {
        camera: &c,
        corte: None,
        pecas: &[],
    };
    let e = g.pedido(&sem, &olho).unwrap_err().to_string();
    assert!(e.contains("ainda não foi dividida"));
}

#[test]
fn a_area_aparece_marcada() {
    let b = boneco();
    let c = camera("frente");
    let ver = |pedido: &str| {
        let t = destacar(cena(), &b.pega(pedido).0, std::slice::from_ref(&c), "x").unwrap();
        let laranja = |p: &&[u8; 3]| i32::from(p[0]) - i32::from(p[2]) > 60;
        t[0].pontos.iter().filter(laranja).count()
    };
    let (camisa, gola) = (ver("camisa"), ver("gola"));
    assert!(camisa > 5000, "{camisa}");
    assert!(
        gola < camisa / 20,
        "a gola quase não aparece de frente: {gola}"
    );
}
