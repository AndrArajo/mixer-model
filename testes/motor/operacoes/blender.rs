//! O motor contra o Blender, nas formas de teste. O arquivo `blender.json` sai de
//! `./dev referencia`; aqui só se confere que o motor chega ao mesmo lugar.

use crate::comum::Pasta;
use glam::{DAffine3, DMat4, DVec3};
use motor::{
    Arvore, Cena, Malha, Objeto, Vizinhanca, arquivos,
    contrato::Registro,
    onde::Onde,
    regiao::Forma,
    selecao::{Fora, Grupo, Mesa, Modo},
    sombra::normais_dos_cantos,
    zona::Zona,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::{collections::BTreeMap, fs, io::Write, path::Path, sync::LazyLock};

type P = [f64; 3];

#[derive(Deserialize)]
struct Peca {
    nome: String,
    p: Vec<P>,
    #[serde(default)]
    t: Vec<[u32; 3]>,
    #[serde(default)]
    uv: Vec<[[f32; 2]; 3]>,
    #[serde(default)]
    area: f64,
    #[serde(default)]
    volume: f64,
    matriz: Option<[[f64; 4]; 4]>,
    origem: Option<P>,
}

#[derive(Deserialize)]
struct Escolha {
    modo: Modo,
    pontos: Vec<Vec<P>>,
}

#[derive(Deserialize)]
struct Caso {
    nome: String,
    op: String,
    #[serde(default)]
    parametros: Map<String, Value>,
    antes: Vec<Peca>,
    #[serde(default)]
    depois: Vec<Peca>,
    tolerancia: f64,
    escolha: Option<Escolha>,
    objeto: Option<String>,
    /// Superfície curva cortada em outras diagonais: só os pontos são comparáveis.
    #[serde(default)]
    so_pontos: bool,
    /// A mesma forma em outros triângulos: compara a superfície, e não os pontos.
    #[serde(default)]
    forma: bool,
    /// Vértices no mesmo lugar contam uma vez dos dois lados.
    #[serde(default)]
    solda: bool,
    #[serde(default)]
    tabelas: BTreeMap<String, Value>,
    escultura: Option<Vec<P>>,
    imagem: Option<Vec<Vec<u8>>>,
    normais: Option<Vec<[P; 2]>>,
    // Só na seleção.
    modo: Option<Modo>,
    #[serde(default)]
    passos: Vec<String>,
    #[serde(default)]
    escolhidos: Vec<P>,
}

static CASOS: LazyLock<Vec<Caso>> =
    LazyLock::new(|| serde_json::from_str(include_str!("blender.json")).unwrap());

fn f32s(p: &[P]) -> Vec<[f32; 3]> {
    p.iter().map(|p| p.map(|c| c as f32)).collect()
}

fn montar(pecas: &[Peca]) -> Cena {
    let mut c = Cena::default();
    for x in pecas {
        c.objetos.push(Objeto::novo(
            &x.nome,
            Malha {
                posicoes: f32s(&x.p),
                triangulos: x.t.clone(),
                uv: x.uv.clone(),
                ..Malha::default()
            },
        ));
        if let Some(m) = x.matriz {
            let m = DMat4::from_cols_array_2d(&m).transpose();
            let i = c.objetos.len() - 1;
            c.por_na_cena(i, DAffine3::from_mat4(m)).unwrap();
        }
    }
    c
}

/// Cabeçalho de um `.npy` de números `f8`.
pub fn npy(v: &Value) -> Vec<u8> {
    let linhas = v.as_array().unwrap();
    let colunas = linhas.first().and_then(Value::as_array).map(Vec::len);
    let forma = match colunas {
        Some(n) => format!("({}, {n})", linhas.len()),
        None => format!("({},)", linhas.len()),
    };
    let mut topo = format!("{{'descr': '<f8', 'fortran_order': False, 'shape': {forma}, }}");
    while !(topo.len() + 11).is_multiple_of(64) {
        topo.push(' ');
    }
    topo.push('\n');
    let mut b = b"\x93NUMPY\x01\x00".to_vec();
    b.extend((topo.len() as u16).to_le_bytes());
    b.extend(topo.as_bytes());
    let numeros = linhas.iter().flat_map(|l| match l {
        Value::Array(l) => l.clone(),
        n => vec![n.clone()],
    });
    b.extend(numeros.flat_map(|n| n.as_f64().unwrap().to_le_bytes()));
    b
}

pub fn npz(arquivo: &Path, tabelas: &BTreeMap<String, Value>) {
    let mut z = zip::ZipWriter::new(fs::File::create(arquivo).unwrap());
    for (nome, v) in tabelas {
        let o = zip::write::SimpleFileOptions::default();
        z.start_file(format!("{nome}.npy"), o).unwrap();
        z.write_all(&npy(v)).unwrap();
    }
    z.finish().unwrap();
}

/// Roda a operação como a sessão roda: com a área escolhida, se houver.
fn fazer(c: &Caso, pasta: &Pasta) -> Result<Cena, String> {
    let mut cena = montar(&c.antes);
    let mut p = c.parametros.clone();
    if !c.tabelas.is_empty() {
        let a = pasta.0.join("t.npz");
        npz(&a, &c.tabelas);
        let campo = if c.op == "separar_pecas" {
            "cortadores_npz"
        } else {
            "arquivo"
        };
        p.insert(campo.into(), json!(a));
    }
    if let Some(v) = &c.escultura {
        let mut outra = cena.clone();
        outra.objetos[0].malha.posicoes = f32s(v);
        let a = pasta.0.join("escultura.mixer");
        arquivos::gravar(&outra, &a)?;
        p.insert("arquivo".into(), json!(a));
    }
    if let Some(l) = &c.imagem {
        let a = pasta.0.join("tons.png");
        let cor = |x: u32, y: u32| image::Luma([l[y as usize][x as usize]]);
        let i = image::GrayImage::from_fn(l[0].len() as u32, l.len() as u32, cor);
        i.save(&a).unwrap();
        p.insert("imagem".into(), json!(a));
    }
    let alvo: Vec<usize> = match &c.objeto {
        Some(n) => vec![cena.peca(n)?],
        // Com "Alvo" na cena, só a outra se mexe.
        None => (0..cena.objetos.len())
            .filter(|&i| cena.objetos[i].nome != "Alvo")
            .collect(),
    };
    let onde = match &c.escolha {
        None => Onde::tudo(),
        Some(e) => {
            let pontos = e
                .pontos
                .iter()
                .flatten()
                .map(|p| (p.map(|c| c as f32), 1.0));
            let grupo = Grupo {
                pontos: pontos.collect(),
            };
            let z = Zona::Forma(Forma::Grupo {
                modo: e.modo,
                grupo,
            });
            z.achar(&cena, &BTreeMap::new(), 1.0)?.onde(true)
        }
    };
    let r = Registro::default();
    r.chamar(&c.op, &Value::Object(p))?
        .aplicar_em(&mut cena, &alvo, &onde)?;
    cena.verificar()?;
    Ok(cena)
}

/// Pontos iguais contam uma vez quando `solda`.
fn pontos(l: impl Iterator<Item = DVec3>, solda: bool) -> Vec<DVec3> {
    let mut saida: Vec<DVec3> = Vec::new();
    for p in l {
        if !solda || !saida.iter().any(|q| q.distance(p) < 2e-4) {
            saida.push(p);
        }
    }
    saida
}

/// Quanto o pior ponto de `a` está longe do mais perto de `b`, cada um usado uma vez.
fn longe(a: &[DVec3], b: &[DVec3]) -> f64 {
    let mut livre = vec![true; b.len()];
    let mut pior = 0.0_f64;
    for p in a {
        let l = (0..b.len())
            .filter(|&i| livre[i])
            .map(|i| (b[i].distance(*p), i));
        let Some((d, i)) = l.min_by(|x, y| x.0.total_cmp(&y.0)) else {
            return f64::INFINITY;
        };
        livre[i] = false;
        pior = pior.max(d);
    }
    pior
}

/// Quanto a superfície de um está longe da do outro, nos cantos e no meio de cada face.
fn entre_formas(meu: &Malha, dele: &Peca) -> f64 {
    let dele = Malha {
        posicoes: f32s(&dele.p),
        triangulos: dele.t.clone(),
        ..Malha::default()
    };
    let ida = |a: &Malha, b: &Malha| {
        let b = Arvore::nova(b);
        let meios = (0..a.triangulos.len()).map(|f| {
            let c = a.cantos(f).map(DVec3::from);
            (c[0] + c[1] + c[2]) / 3.0
        });
        let cantos = a.triangulos.iter().flatten();
        let cantos = cantos.map(|&v| DVec3::from(a.posicoes[v as usize].map(f64::from)));
        let l = cantos.chain(meios).collect::<Vec<_>>();
        let l = l
            .iter()
            .map(|p| b.mais_perto(*p, 10.0).map_or(10.0, |x| x.distancia));
        l.fold(0.0, f64::max)
    };
    ida(meu, &dele).max(ida(&dele, meu))
}

fn comparar(c: &Caso, cena: &Cena) -> Vec<String> {
    let mut l = Vec::new();
    if cena.objetos.len() != c.depois.len() {
        return vec![format!(
            "{} peças, e no Blender {}",
            cena.objetos.len(),
            c.depois.len()
        )];
    }
    for x in &c.depois {
        let Some(i) = cena.objetos.iter().position(|o| o.nome == x.nome) else {
            let nomes: Vec<_> = cena.objetos.iter().map(|o| &o.nome).collect();
            l.push(format!("falta a peça {}: {nomes:?}", x.nome));
            continue;
        };
        let m = cena.malha_no_lugar(i);
        let meus = pontos(
            m.posicoes.iter().map(|p| DVec3::from(p.map(f64::from))),
            c.solda,
        );
        let dele = pontos(x.p.iter().map(|p| DVec3::from(*p)), c.solda);
        if c.forma {
            let v = Vizinhanca::nova(&m);
            if v.arestas().iter().any(|a| a.e_borda() || a.e_ramificada()) {
                l.push(format!("{}: a malha ficou aberta", x.nome));
            }
        } else if meus.len() != dele.len() {
            l.push(format!(
                "{}: {} pontos, e no Blender {}",
                x.nome,
                meus.len(),
                dele.len()
            ));
        }
        let d = if c.forma {
            entre_formas(&m, x)
        } else {
            longe(&dele, &meus).max(if meus.len() == dele.len() { 0.0 } else { 1.0 })
        };
        if d > c.tolerancia {
            l.push(format!("{}: até {d:.5} mm de diferença", x.nome));
        }
        if !c.so_pontos {
            let d = m.medir();
            for (que, a, b) in [("área", d.area, x.area), ("volume", d.volume, x.volume)] {
                // Um milésimo de mm em toda a superfície muda o volume em área × 0,001.
                if (a - b).abs() > c.tolerancia * x.area.max(1.0) {
                    l.push(format!("{}: {que} {a:.4}, e no Blender {b:.4}", x.nome));
                }
            }
        }
        if let Some(o) = x.origem {
            let d = cena.matriz(i).translation.distance(DVec3::from(o));
            if d > c.tolerancia {
                l.push(format!("{}: a origem está a {d:.4} mm", x.nome));
            }
        }
    }
    l
}

/// A normal de cada canto é a que o Blender usa para desenhar.
fn comparar_normais(cena: &Cena, dele: &[[P; 2]]) -> Vec<String> {
    let o = &cena.objetos[0];
    let meus = normais_dos_cantos(&o.malha, o.sombra.unwrap(), &o.arestas_vivas);
    let cantos = (0..meus.len()).flat_map(|f| (0..3).map(move |k| (f, k)));
    let mut meus: Vec<(DVec3, DVec3)> = cantos
        .map(|(f, k)| (DVec3::from(o.malha.cantos(f)[k]), meus[f][k]))
        .collect();
    let mut pior = 0.0_f64;
    for [p, n] in dele {
        let (p, n) = (DVec3::from(*p), DVec3::from(*n));
        let l = meus
            .iter()
            .enumerate()
            .filter(|(_, m)| m.0.distance(p) < 1e-3);
        let l = l.map(|(i, m)| (m.1.distance(n), i));
        let (d, i) = l.min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        pior = pior.max(d);
        meus.remove(i);
    }
    if pior > 0.001 {
        return vec![format!("há normal com {pior:.4} de diferença")];
    }
    vec![]
}

fn selecionar(c: &Caso) -> Vec<String> {
    let cena = montar(&c.antes);
    let mesa = Mesa::nova(&cena, c.modo.unwrap());
    let fora = Fora {
        tela: None,
        atravessar: false,
        regioes: &BTreeMap::new(),
        area: &|_| Err("sem mapa".into()),
    };
    let mut e = mesa.nada();
    for p in &c.passos {
        match mesa.passo(&e, p, &fora) {
            Ok(n) => e = n,
            Err(m) => return vec![m],
        }
    }
    let meus = mesa.meios(&e);
    let dele: Vec<DVec3> = c.escolhidos.iter().map(|p| DVec3::from(*p)).collect();
    if meus.len() != dele.len() || longe(&dele, &meus) > c.tolerancia {
        return vec![format!(
            "{} escolhidos, e no Blender {}",
            meus.len(),
            dele.len()
        )];
    }
    vec![]
}

fn provar(grupo: &str) {
    let mut ruins = Vec::new();
    let mut n = 0;
    for (k, c) in CASOS
        .iter()
        .enumerate()
        .filter(|c| c.1.nome.starts_with(grupo))
    {
        n += 1;
        let pasta = Pasta::nova(&format!("blender-{k}"));
        let l = if c.op == "selecionar" {
            selecionar(c)
        } else {
            match (fazer(c, &pasta), &c.normais) {
                (Ok(cena), Some(n)) => comparar_normais(&cena, n),
                (Ok(cena), None) => comparar(c, &cena),
                (Err(e), _) => vec![format!("erro: {e}")],
            }
        };
        if !l.is_empty() {
            ruins.push(format!(
                "{} {}: {}",
                c.nome,
                json!(c.parametros),
                l.join("; ")
            ));
        }
    }
    assert!(n > 0, "não há casos de {grupo}");
    assert!(
        ruins.is_empty(),
        "{} de {n} diferentes:\n{}",
        ruins.len(),
        ruins.join("\n")
    );
}

macro_rules! grupos {
    ($($nome:ident: $grupo:literal;)*) => {
        $(#[test]
        fn $nome() {
            provar($grupo);
        })*
    };
}

grupos! {
    formas_prontas_como_no_blender: "criar";
    mover_como_no_blender: "mover";
    volume_como_no_blender: "volume";
    cortar_como_no_blender: "cortar";
    arrumar_como_no_blender: "arrumar";
    superficie_como_no_blender: "superficie";
    modificadores_como_no_blender: "modificadores";
    entrada_como_no_blender: "entrada";
    objetos_como_no_blender: "objetos";
    selecao_como_no_blender: "selecao";
    solidos_como_no_blender: "solidos";
    pecas_como_no_blender: "pecas";
}

/// Quem não tem par no Blender precisa dizer por quê aqui.
#[test]
fn toda_operacao_tem_par_no_blender() {
    const SEM_PAR: &[(&str, &str)] = &[
        ("apagar_peca", "só tira a peça da lista"),
        ("renomear", "só troca o nome"),
        ("agrupar", "só guarda o grupo"),
        ("esconder", "só guarda se aparece"),
        ("travar_peca", "só guarda a trava"),
        (
            "aresta_viva",
            "só guarda a marca; o desenho é conferido em sombrear",
        ),
        ("modificar", "a pilha roda as operações já comparadas"),
        (
            "espelhar_regiao",
            "o Blender não tem: conferida pela conta do reflexo",
        ),
        ("trazer", "só copia de outro arquivo"),
        (
            "copiar_superficie",
            "o Blender não tem: conferida pela forma do outro arquivo",
        ),
        (
            "copiar_cor",
            "o Blender não tem: o teste lê a cor da imagem ponto a ponto",
        ),
        (
            "engrossar",
            "o Blender engrossa tudo ou nada, e não só onde falta: a parede é medida depois",
        ),
        (
            "refinar_tampa",
            "o Blender não curva a tampa: comparada com a esfera de onde ela saiu",
        ),
        (
            "remendar_local",
            "apaga, tapa e curva de uma vez: comparada com a esfera de antes do estrago",
        ),
        (
            "limpar_intersecoes",
            "o Blender não desfaz dobra: o teste conta as faces que se cruzam",
        ),
        (
            "fairing_local",
            "só existe na escultura, que não roda sem janela: comparada com esfera e plano",
        ),
        (
            "emenda_tubo_smin",
            "o Blender não tem: comparada com a conta da união suave",
        ),
        (
            "fechar_sdf",
            "o Blender não fecha só o vão: o teste mede o que encheu e o que ficou igual",
        ),
        ("fresta", "o Blender não tem: o teste mede a largura do vão"),
        ("mesa", "só guarda o lado que fica na mesa"),
        (
            "pinos",
            "o teste mede o diâmetro, a fundura e a folga de cada furo",
        ),
        (
            "desencostar",
            "o Blender não separa o que só se toca: o teste solda os pontos e conta as faces",
        ),
        (
            "gravar_logo",
            "o Blender não lê imagem: o teste mede a fundura e o lado de cada traço",
        ),
        (
            "refazer_face_npz",
            "conferida pela folga medida contra a outra peça",
        ),
        (
            "assentar_superficie_npz",
            "conferida pela distância até a outra peça",
        ),
        (
            "trocar_base_npz",
            "corta, como separar_acima_de_z, e põe a peça do arquivo",
        ),
        (
            "trocar_tampa_npz",
            "só troca os triângulos de cima pelos do arquivo",
        ),
        ("trocar_peca_npz", "só põe a malha do arquivo no lugar"),
        (
            "destacar",
            "corta só na emenda de uma área: conferida pelo volume das duas peças",
        ),
        (
            "peca_formula",
            "o Blender não guarda fórmula: cada forma é comparada com a conta dela, em mm",
        ),
        (
            "juntar_formula",
            "mesma conta de unir_forma e subtrair_forma, já comparadas; o contorno é medido até a pele",
        ),
        (
            "trocar_medida",
            "refaz pela fórmula: comparada com a peça feita direto com a medida nova",
        ),
        (
            "esculpir_casca",
            "só diz o que fica exato: o encaixe é medido depois da escultura",
        ),
        ("virar_malha", "só larga a fórmula"),
        (
            "traco",
            "a escultura não roda sem janela: a altura em cada ponto é comparada com a equação da queda",
        ),
    ];
    let r = Registro::default();
    let faltam: Vec<&str> = r
        .contratos()
        .map(|c| c.nome.as_str())
        .filter(|n| !CASOS.iter().any(|c| c.op == *n) && !SEM_PAR.iter().any(|s| s.0 == *n))
        .collect();
    assert_eq!(faltam, [""; 0]);
}
