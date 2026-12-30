//! Prova da etapa 1 com as figuras reais. São modelos de cliente e ficam só na
//! máquina do André: sem eles, os testes daqui passam sem conferir nada.

use motor::{Cena, Malha, arquivos};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

/// Tempo do Python para ler um STL com solda, medido antes do motor existir.
const LIMITE_STL: f64 = 2.6;

fn caminho(nome: &str) -> Option<PathBuf> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../casos")
        .join(nome);
    p.exists().then_some(p)
}

fn ler(p: &Path) -> Cena {
    let l = arquivos::ler(p, None).unwrap();
    assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    l.cena
}

/// Mesmos triângulos, na mesma ordem e na mesma posição, sem folga nenhuma.
fn mesma_forma(a: &Malha, b: &Malha) {
    assert_eq!(a.triangulos.len(), b.triangulos.len());
    let diferente = (0..a.triangulos.len()).find(|&t| a.cantos(t) != b.cantos(t));
    assert_eq!(diferente, None, "triângulo diferente");
}

/// Os três primeiros números entre aspas da linha.
fn aspas<T: std::str::FromStr<Err: std::fmt::Debug>>(linha: &str) -> [T; 3] {
    let mut p = linha
        .split('"')
        .skip(1)
        .step_by(2)
        .map(|n| n.parse().unwrap());
    std::array::from_fn(|_| p.next().unwrap())
}

fn ida_e_volta(nome: &str) {
    let Some(pasta) = caminho(&format!("versoes/{nome}")) else {
        return;
    };
    let cena = ler(&pasta);
    let temp = std::env::temp_dir().join(format!("mixer-{}-{nome}", std::process::id()));
    fs::create_dir_all(&temp).unwrap();
    // Grava, lê e apaga, para não juntar arquivos grandes.
    let volta = |tipo: &str| {
        let a = temp.join(format!("x.{tipo}"));
        let t = Instant::now();
        arquivos::gravar(&cena, &a).unwrap();
        let (gravar, t) = (t.elapsed().as_secs_f64(), Instant::now());
        let lida = ler(&a);
        let leitura = t.elapsed().as_secs_f64();
        let mb = fs::metadata(&a).unwrap().len() / 1_000_000;
        println!("{nome} {tipo}: {mb} MB, grava {gravar:.2} s, lê {leitura:.2} s");
        fs::remove_file(a).unwrap();
        (lida, leitura)
    };

    assert!(volta("mixer").0 == cena, ".mixer voltou diferente");

    // STL e PLY juntam as peças; a ordem dos triângulos é a das peças.
    let (stl, tempo) = volta("stl");
    let ply = volta("ply").0;
    let mut inicio = 0;
    for o in &cena.objetos {
        for lida in [&stl, &ply] {
            let m = &lida.objetos[0].malha;
            let igual =
                (0..o.malha.triangulos.len()).all(|t| m.cantos(inicio + t) == o.malha.cantos(t));
            assert!(igual, "{}: STL ou PLY voltou diferente", o.nome);
        }
        inicio += o.malha.triangulos.len();
    }
    assert_eq!((stl.triangulos(), ply.triangulos()), (inicio, inicio));
    assert!(tempo < LIMITE_STL, "leitura com solda levou {tempo:.2} s");

    for tipo in ["glb", "obj"] {
        let lida = volta(tipo).0;
        assert_eq!(lida.objetos.len(), cena.objetos.len());
        for (l, o) in lida.objetos.iter().zip(&cena.objetos) {
            assert_eq!(l.nome, o.nome);
            assert!(l.malha.posicoes == o.malha.posicoes, "{tipo}: vértices");
            assert!(
                l.malha.triangulos == o.malha.triangulos,
                "{tipo}: triângulos"
            );
            assert_eq!(l.malha.uv.len(), o.malha.uv.len());
            // GLB conta V de cima para baixo: a troca pode mexer na última casa.
            let folga = if tipo == "glb" { 1e-7 } else { 0.0 };
            let uv = |m: &Malha| m.uv.as_flattened().as_flattened().to_vec();
            let perto = uv(&l.malha)
                .iter()
                .zip(uv(&o.malha))
                .all(|(a, b)| (a - b).abs() <= folga);
            assert!(perto, "{tipo}: UV");
            let imagem = |c: &Cena, m: &Malha| {
                let i = c.materiais.get(usize::from(*m.material.first()?))?.imagem?;
                Some(c.imagens[i].dados.clone())
            };
            assert!(
                imagem(&lida, &l.malha) == imagem(&cena, &o.malha),
                "{tipo}: imagem"
            );
        }
    }

    let a = temp.join("x.3mf");
    arquivos::gravar(&cena, &a).unwrap();
    // A `lib3mf` recusa a sololeving v215, que tem arestas com 4 faces. Por isso
    // aqui o texto é lido direto; o outro teste usa a biblioteca.
    let mut zip = zip::ZipArchive::new(fs::File::open(&a).unwrap()).unwrap();
    let xml = std::io::read_to_string(zip.by_name("3D/3dmodel.model").unwrap()).unwrap();
    let pecas: Vec<&str> = xml.split("<object ").skip(1).collect();
    assert_eq!(pecas.len(), cena.objetos.len());
    for (peca, o) in pecas.iter().zip(&cena.objetos) {
        assert!(peca.contains(&format!("name=\"{}\"", o.nome)));
        let v = peca.lines().filter(|l| l.starts_with("<vertex "));
        assert!(
            v.map(aspas::<f32>).eq(o.malha.posicoes.iter().copied()),
            "3MF: vértices"
        );
        let t = peca.lines().filter(|l| l.starts_with("<triangle "));
        assert!(
            t.map(aspas::<u32>).eq(o.malha.triangulos.iter().copied()),
            "3MF: triângulos"
        );
    }
    fs::remove_dir_all(temp).unwrap();
}

#[test]
fn a_eudes47_vai_a_cada_formato_e_volta_igual() {
    ida_e_volta("eudes47_v06");
}

#[test]
fn a_sololeving_vai_a_cada_formato_e_volta_igual() {
    ida_e_volta("sololeving_v215");
}

/// STL gravado pelo projeto antigo, com a mesma versão que saiu do `.blend`.
#[test]
fn o_stl_do_projeto_antigo_abre_igual() {
    let (Some(a), Some(b)) = (
        caminho("arquivos/eudes47_v06_121mm.stl"),
        caminho("versoes/eudes47_v06"),
    ) else {
        return;
    };
    mesma_forma(&ler(&a).objetos[0].malha, &ler(&b).objetos[0].malha);
}

/// GLB gravado pelo Blender, com textura.
#[test]
fn o_glb_do_projeto_antigo_abre_igual() {
    let (Some(a), Some(b)) = (
        caminho("arquivos/sololeving_v174_120mm.glb"),
        caminho("versoes/sololeving_v174"),
    ) else {
        return;
    };
    let (a, b) = (ler(&a), ler(&b));
    mesma_forma(&a.objetos[0].malha, &b.objetos[0].malha);
    assert_eq!(
        (a.objetos[0].posicao, a.objetos[0].escala),
        ([0.0; 3], [1.0; 3])
    );
    assert_eq!(a.objetos[0].malha.uv.len(), b.objetos[0].malha.uv.len());
    assert!(!a.imagens.is_empty());
}

/// OBJ com material e JPEG, como veio do Hitem3D.
#[test]
fn o_obj_de_fora_abre_e_avisa_o_que_nao_entra() {
    let Some(a) = caminho("arquivos/model.obj") else {
        return;
    };
    let l = arquivos::ler(&a, None).unwrap();
    // O mapa de metal e o de aspereza não entram, e isso é avisado.
    assert_eq!(l.avisos.len(), 2, "{:?}", l.avisos);
    let m = &l.cena.objetos[0].malha;
    assert_eq!((l.cena.triangulos(), m.uv.len()), (1_989_006, 1_989_006));
    assert_eq!(l.cena.materiais[0].imagem, Some(0));
    let d = m.medir();
    let [x, y, z] = [0, 1, 2].map(|i| d.maximo[i] - d.minimo[i]);
    assert!(z > x && z > y, "a figura não ficou em pé: {x} {y} {z}");
}
