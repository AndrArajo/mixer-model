//! Ida e volta em cada formato, e recusa de arquivo estragado.

use crate::comum::Pasta;
use motor::{
    Cena, Imagem, Malha, Material, Objeto, SEM_REGIAO,
    arquivos::{self, Cima},
    formas,
};
use std::{fs, path::Path};

fn ler(p: &Path) -> Cena {
    arquivos::ler(p, None).unwrap().cena
}

/// Duas peças com tudo que uma cena pode ter.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
fn completa() -> Cena {
    let mut m = formas::duas_esferas();
    let (nv, nt) = (m.posicoes.len(), m.triangulos.len());
    m.uv = (0..nt)
        .map(|t| [0, 1, 2].map(|k| [(t % 97) as f32 / 97.0, (t * 3 + k) as f32 / 9999.0]))
        .collect();
    m.material = (0..nt).map(|t| u16::from(t >= nt / 2)).collect();
    m.cor = (0..nv)
        .map(|v| [v as u8, (v / 7) as u8, 200, 255 - v as u8])
        .collect();
    m.mascara = (0..nv).map(|v| v as f32 / nv as f32).collect();
    m.regiao = (0..nt).map(|t| [0, 1, SEM_REGIAO][t * 3 / nt]).collect();
    m.regioes = vec!["cabeça".into(), "mão <esq> & \"dir\"".into()];
    let mut cena = Cena::de("corpo", m);
    cena.objetos[0].posicao = [12.5, -3.0, 0.75];
    cena.objetos[0].rotacao = [0.5, -0.5, 0.5, 0.5];
    cena.objetos[0].escala = [2.0, 1.0, 0.5];
    let mut braco = Objeto::novo("braço <2> & \"cia\"", formas::casca_solta());
    braco.posicao = [1.0, 2.0, 3.0];
    braco.escala = [-1.0, 1.0, 1.0];
    braco.pai = Some(0);
    braco.grupo = Some("membros".into());
    (braco.visivel, braco.travado) = (false, true);
    cena.objetos.push(braco);
    let png = b"\x89PNG\r\n\x1a\n so para o teste".to_vec();
    cena.imagens = vec![
        Imagem {
            nome: "pele".into(),
            dados: b"\xff\xd8\xff mentira".to_vec(),
        },
        Imagem {
            nome: "roupa".into(),
            dados: png,
        },
    ];
    cena.materiais = vec![
        Material {
            nome: "pele clara".into(),
            cor: [0.8, 0.5, 0.25, 1.0],
            imagem: Some(0),
        },
        Material {
            nome: "roupa".into(),
            cor: [0.0, 0.1, 1.0, 0.5],
            imagem: Some(1),
        },
    ];
    cena
}

fn perto(a: &[f64], b: &[f64], folga: f64) {
    assert!(
        a.iter().zip(b).all(|(a, b)| (a - b).abs() <= folga),
        "{a:?} {b:?}"
    );
}

#[test]
fn mixer_guarda_tudo() {
    let (p, cena) = (Pasta::nova("mixer"), completa());
    let (a, b) = (p.0.join("a.mixer"), p.0.join("b.mixer"));
    assert!(arquivos::gravar(&cena, &a).unwrap().is_empty());
    assert_eq!(ler(&a), cena);
    arquivos::gravar(&cena, &b).unwrap();
    assert!(
        fs::read(a).unwrap() == fs::read(b).unwrap(),
        "mesma cena, arquivos diferentes"
    );
}

#[test]
fn mixer_estragado_e_recusado() {
    let p = Pasta::nova("estragado");
    let bom = p.0.join("bom.mixer");
    let cena = Cena::de("cubo", formas::cubo(1.0));
    arquivos::gravar(&cena, &bom).unwrap();
    let bytes = fs::read(bom).unwrap();
    for i in 0..bytes.len() {
        let mut b = bytes.clone();
        b[i] ^= 0x10;
        let virado = p.com("ruim.mixer", &b);
        // Um bit do zstd não serve para nada: trocar esse não muda o conteúdo.
        if let Ok(l) = arquivos::ler(&virado, None) {
            assert!(l.cena == cena, "byte {i} trocado foi lido errado");
        }
        let cortado = p.com("ruim.mixer", &bytes[..i]);
        assert!(
            arquivos::ler(&cortado, None).is_err(),
            "cortado em {i} passou"
        );
    }
    let sobra = p.com("ruim.mixer", [&bytes[..], b"x"].concat());
    assert!(arquivos::ler(&sobra, None).is_err());
}

#[test]
fn stl_solda_e_volta_igual() {
    let p = Pasta::nova("stl");
    for (i, m) in [
        formas::malha_irregular(),
        formas::casca_solta(),
        formas::malha_furada(),
    ]
    .into_iter()
    .enumerate()
    {
        let a = p.0.join(format!("{i}.stl"));
        arquivos::gravar(&Cena::de("x", m.clone()), &a).unwrap();
        let lida = ler(&a).objetos.remove(0).malha;
        assert_eq!(lida.posicoes.len(), m.posicoes.len());
        for t in 0..m.triangulos.len() {
            assert_eq!(lida.cantos(t), m.cantos(t));
        }
    }
}

#[test]
fn stl_em_texto_e_enganador() {
    let p = Pasta::nova("stl-texto");
    let texto = "solid x\nfacet normal 0 0 1\n outer loop\n  vertex 0 0 0\n  vertex 1.5 0 -0.0\n  \
                 vertex 0 2e0 0\n endloop\nendfacet\nendsolid x\n";
    let m = ler(&p.com("t.stl", texto)).objetos.remove(0).malha;
    assert_eq!(m.posicoes, [[0.0; 3], [1.5, 0.0, 0.0], [0.0, 2.0, 0.0]]);
    assert!(arquivos::ler(&p.com("c.stl", &texto[..70]), None).is_err());

    // Binário cujo cabeçalho começa com "solid", como alguns programas gravam.
    let a = p.0.join("b.stl");
    arquivos::gravar(&Cena::de("x", formas::cubo(1.0)), &a).unwrap();
    let mut bytes = fs::read(a).unwrap();
    bytes[..6].copy_from_slice(b"solid ");
    assert_eq!(ler(&p.com("s.stl", &bytes)).triangulos(), 12);
    bytes.pop();
    assert!(arquivos::ler(&p.com("s.stl", &bytes), None).is_err());
}

#[test]
fn glb_volta_igual() {
    let (p, cena) = (Pasta::nova("glb"), completa());
    let a = p.0.join("a.glb");
    let perdas = arquivos::gravar(&cena, &a).unwrap();
    assert_eq!(perdas, ["máscara", "regiões", "grupo, visível e travado"]);
    let lida = ler(&a);
    assert_eq!(
        (&lida.materiais, &lida.imagens),
        (&cena.materiais, &cena.imagens)
    );
    assert_eq!(lida.objetos.len(), 2);
    for (l, o) in lida.objetos.iter().zip(&cena.objetos) {
        assert_eq!((&l.nome, l.pai), (&o.nome, o.pai));
        assert!(l.malha.posicoes == o.malha.posicoes, "posicoes");
        assert!(l.malha.triangulos == o.malha.triangulos, "triangulos");
        assert!(l.malha.cor == o.malha.cor, "cor");
        let uv = |m: &Malha| -> Vec<f64> {
            m.uv.iter()
                .flatten()
                .flatten()
                .map(|&c| f64::from(c))
                .collect()
        };
        assert_eq!(l.malha.uv.len(), o.malha.uv.len());
        perto(&uv(&l.malha), &uv(&o.malha), 1e-7);
        perto(&l.posicao, &o.posicao, 1e-5);
        perto(&l.rotacao, &o.rotacao, 1e-6);
        perto(&l.escala, &o.escala, 1e-6);
    }
    assert_eq!(
        lida.objetos[0].malha.material,
        cena.objetos[0].malha.material
    );
}

#[test]
fn glb_estragado_nao_derruba() {
    let p = Pasta::nova("glb-ruim");
    let a = p.0.join("a.glb");
    let mut m = formas::cubo(1.0);
    m.uv = vec![[[0.25; 2]; 3]; 12];
    arquivos::gravar(&Cena::de("x", m), &a).unwrap();
    let bytes = fs::read(a).unwrap();
    for i in 0..bytes.len() {
        assert!(
            arquivos::ler(&p.com("c.glb", &bytes[..i]), None).is_err(),
            "cortado em {i}"
        );
        // GLB não tem soma de conferência: byte trocado pode passar, mas não pode travar.
        for troca in [0x01, 0x10] {
            let mut b = bytes.clone();
            b[i] ^= troca;
            let _ = arquivos::ler(&p.com("c.glb", &b), None);
        }
    }
}

#[test]
fn obj_volta_igual_no_lugar() {
    let (p, cena) = (Pasta::nova("obj"), completa());
    let a = p.0.join("a.obj");
    arquivos::gravar(&cena, &a).unwrap();
    let lida = arquivos::ler(&a, None).unwrap();
    assert!(lida.avisos.is_empty(), "{:?}", lida.avisos);
    let lida = lida.cena;
    let dados = |c: &Cena| {
        c.imagens
            .iter()
            .map(|i| i.dados.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(dados(&lida), dados(&cena));
    for (l, o) in lida.materiais.iter().zip(&cena.materiais) {
        assert_eq!((l.cor, l.imagem), (o.cor, o.imagem));
    }
    for (i, l) in lida.objetos.iter().enumerate() {
        let o = cena.malha_no_lugar(i);
        assert_eq!(l.nome, cena.objetos[i].nome);
        assert!(l.malha.posicoes == o.posicoes, "posicoes");
        assert!(l.malha.triangulos == o.triangulos, "triangulos");
        assert_eq!(l.malha.uv, o.uv);
        assert_eq!((&l.malha.regiao, &l.malha.regioes), (&o.regiao, &o.regioes));
    }
    assert_eq!(
        lida.objetos[0].malha.material,
        cena.objetos[0].malha.material
    );
}

#[test]
fn obj_de_fora() {
    let p = Pasta::nova("obj-fora");
    // Quadrado com contagem negativa, sem UV num canto, e material que não existe.
    let texto = "mtllib sumiu.mtl\nv 0 0 0\nv 1 0 0\nv 1 2 0\nv 0 2 0 0.5 0.5 0.5\nvt 0.5\n\
                 usemtl azul\nf -4/1 -3/1/1 -2//1 -1\n";
    let lida = arquivos::ler(&p.com("q.obj", texto), None).unwrap();
    assert_eq!(lida.avisos.len(), 1);
    let m = &lida.cena.objetos[0].malha;
    assert_eq!(m.triangulos, [[0, 1, 2], [0, 2, 3]]);
    // Y do arquivo vira Z aqui; com --cima z fica como está.
    assert_eq!(m.posicoes[2], [1.0, 0.0, 2.0]);
    let z = arquivos::ler(&p.0.join("q.obj"), Some(Cima::Z)).unwrap();
    assert_eq!(z.cena.objetos[0].malha.posicoes[2], [1.0, 2.0, 0.0]);
    for ruim in [
        "v 0 0\n",
        "v 0 0 0\nf 1 1 2\n",
        "v 0 0 0\nf 0 1 1\n",
        "v 0 0 0\nf 1 1\n",
        "v nan 0 0\nf 1 1 1\n",
    ] {
        assert!(
            arquivos::ler(&p.com("r.obj", ruim), None).is_err(),
            "{ruim}"
        );
    }
}

#[test]
fn ply_volta_igual_no_lugar() {
    let (p, cena) = (Pasta::nova("ply"), completa());
    let a = p.0.join("a.ply");
    arquivos::gravar(&cena, &a).unwrap();
    let lida = ler(&a).objetos.remove(0).malha;
    let (o, b) = (cena.malha_no_lugar(0), cena.malha_no_lugar(1));
    let (nv, nt) = (o.posicoes.len(), o.triangulos.len());
    assert_eq!(
        (&lida.posicoes[..nv], &lida.posicoes[nv..]),
        (&o.posicoes[..], &b.posicoes[..])
    );
    assert_eq!(lida.triangulos[..nt], o.triangulos);
    assert_eq!(lida.triangulos.len(), nt + b.triangulos.len());
    assert_eq!((&lida.uv[..nt], &lida.cor[..nv]), (&o.uv[..], &o.cor[..]));
    assert_eq!(lida.mascara[..nv], o.mascara);
    let bytes = fs::read(&a).unwrap();
    assert!(arquivos::ler(&p.com("c.ply", &bytes[..bytes.len() - 1]), None).is_err());
}

#[test]
fn ply_em_texto_e_invertido() {
    let p = Pasta::nova("ply-texto");
    let cabecalho = |f: &str| {
        format!(
            "ply\r\nformat {f} 1.0\r\ncomment oi\r\nelement vertex 4\r\nproperty float x\r\n\
             property double y\r\nproperty float z\r\nproperty float red\r\nelement face 1\r\n\
             property list uchar int vertex_index\r\nend_header\r\n"
        )
    };
    let texto = cabecalho("ascii") + "0 0 0 1\n0.1 0 0 0\n1 1 0 0\n0 1 0 0.5\n4 0 1 2 3\n";
    let a = ler(&p.com("t.ply", texto)).objetos.remove(0).malha;
    assert_eq!(a.triangulos, [[0, 1, 2], [0, 2, 3]]);
    assert_eq!(
        (a.posicoes[1], a.cor[0], a.cor[3][0]),
        ([0.1, 0.0, 0.0], [255; 4], 128)
    );

    let mut b = cabecalho("binary_big_endian").into_bytes();
    for (x, y, r) in [
        (0.0_f32, 0.0_f64, 1.0_f32),
        (0.1, 0.0, 0.0),
        (1.0, 1.0, 0.0),
        (0.0, 1.0, 0.5),
    ] {
        b.extend(x.to_be_bytes());
        b.extend(y.to_be_bytes());
        b.extend(0.0_f32.to_be_bytes());
        b.extend(r.to_be_bytes());
    }
    b.push(4);
    (0..4_i32).for_each(|i| b.extend(i.to_be_bytes()));
    assert_eq!(ler(&p.com("t.ply", b)).objetos.remove(0).malha, a);
}

#[test]
fn tmf_abre_em_outra_biblioteca() {
    let (p, cena) = (Pasta::nova("3mf"), completa());
    let a = p.0.join("a.3mf");
    arquivos::gravar(&cena, &a).unwrap();
    let modelo = lib3mf::Model::from_reader(fs::File::open(a).unwrap()).unwrap();
    assert_eq!(
        (modelo.resources.objects.len(), modelo.build.items.len()),
        (2, 2)
    );
    let cores: Vec<_> = modelo.resources.base_material_groups[0]
        .materials
        .iter()
        .map(|m| m.displaycolor)
        .collect();
    assert_eq!(cores, [(231, 188, 137, 255), (0, 89, 255, 128)]);
    for (i, o) in modelo.resources.objects.iter().enumerate() {
        let (m, certa) = (o.mesh.as_ref().unwrap(), cena.malha_no_lugar(i));
        // Esta biblioteca devolve o nome ainda com os códigos do XML.
        let nome = o
            .name
            .as_ref()
            .unwrap()
            .replace("&lt;", "<")
            .replace("&gt;", ">");
        let nome = nome.replace("&quot;", "\"").replace("&amp;", "&");
        assert_eq!(nome, cena.objetos[i].nome);
        assert_eq!(m.vertices.len(), certa.posicoes.len());
        for (v, p) in m.vertices.iter().zip(&certa.posicoes) {
            #[allow(clippy::cast_possible_truncation)]
            let v = [v.x, v.y, v.z].map(|c| c as f32);
            assert_eq!(v, *p);
        }
        for (f, (t, c)) in m.triangles.iter().zip(&certa.triangulos).enumerate() {
            assert_eq!([t.v1, t.v2, t.v3], c.map(|v| v as usize));
            let cor = t.p1.or(o.pindex).unwrap();
            assert_eq!(cor, certa.material.get(f).map_or(0, |&m| usize::from(m)));
        }
    }
}

#[test]
fn nunca_grava_por_cima() {
    let p = Pasta::nova("cima");
    let cena = completa();
    for nome in ["a.mixer", "a.stl", "a.obj", "a.glb", "a.ply", "a.3mf"] {
        let a = p.com(nome, "meu");
        assert!(arquivos::gravar(&cena, &a).is_err());
        assert_eq!(fs::read(a).unwrap(), b"meu", "{nome}");
    }
    // Também não pisa no .mtl que já estava lá, nem deixa sobra.
    let mtl = p.com("b.mtl", "meu");
    assert!(arquivos::gravar(&cena, &p.0.join("b.obj")).is_err());
    assert_eq!(fs::read(mtl).unwrap(), b"meu");
    assert_eq!(fs::read_dir(&p.0).unwrap().count(), 7);
}

#[test]
fn ply_com_todo_tipo_de_numero() {
    let p = Pasta::nova("ply-tipos");
    // Um elemento de fora, com um campo de cada tipo, vem antes e é pulado.
    let tipos = [
        "char", "uint8", "short", "ushort", "int32", "uint", "float32", "double",
    ];
    let extra: String = (0..8)
        .map(|i| format!("property {} e{i}\n", tipos[i]))
        .collect();
    let cabecalho = |f: &str| {
        format!(
            "ply\nformat {f} 1.0\nelement camera 1\n{extra}element vertex 3\nproperty short x\n\
             property short y\nproperty short z\nproperty list uchar uchar lixo\nproperty uchar green\n\
             property ushort nada\nelement face 1\nproperty uchar grupo\n\
             property list uchar ushort vertex_indices\nend_header\n"
        )
    };
    let mut b = cabecalho("binary_little_endian").into_bytes();
    b.push(1);
    b.push(2);
    b.extend(3_i16.to_le_bytes());
    b.extend(4_u16.to_le_bytes());
    b.extend(5_i32.to_le_bytes());
    b.extend(6_u32.to_le_bytes());
    b.extend(7_f32.to_le_bytes());
    b.extend(8_f64.to_le_bytes());
    for v in [[0_i16, 0, 0], [-5, 0, 0], [0, 300, 0]] {
        v.iter().for_each(|c| b.extend(c.to_le_bytes()));
        b.extend([2, 9, 9, 51, 0, 0]);
    }
    b.extend([7, 3, 0, 0, 1, 0, 2, 0]);
    let m = ler(&p.com("t.ply", &b)).objetos.remove(0).malha;
    assert_eq!(m.posicoes, [[0.0; 3], [-5.0, 0.0, 0.0], [0.0, 300.0, 0.0]]);
    assert_eq!(
        (m.triangulos, m.cor[0]),
        (vec![[0, 1, 2]], [255, 51, 255, 255])
    );

    let texto = cabecalho("ascii")
        + "1 2 3 4 5 6 7 8\n0 0 0 2 9 9 51 0\n-5 0 0 0 51 0\n0 300 0 1 9 51 0\n7 3 0 1 2\n";
    let t = ler(&p.com("a.ply", texto)).objetos.remove(0).malha;
    assert_eq!(t.posicoes, m.posicoes);
}

#[test]
fn ply_estragado_e_recusado() {
    let p = Pasta::nova("ply-ruim");
    let bom = "ply\nformat ascii 1.0\nelement vertex 3\nproperty float x\nproperty float y\n\
               property float z\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n\
               0 0 0\n1 0 0\n0 1 0\n3 0 1 2\n";
    assert!(arquivos::ler(&p.com("bom.ply", bom), None).is_ok());
    for (de, para, diz) in [
        ("ply", "plx", "não é um arquivo PLY"),
        ("end_header", "fim", "cabeçalho sem fim"),
        (
            "format ascii",
            "format morse",
            "formato \"morse\" desconhecido",
        ),
        (
            "property float x",
            "property texto x",
            "tipo texto desconhecido",
        ),
        (
            "property float x",
            "property float",
            "não entendi: property float",
        ),
        (
            "element vertex 3",
            "element vertex tres",
            "quantidade inválida",
        ),
        ("element vertex 3\n", "", "propriedade sem elemento"),
        (
            "0 1 0\n",
            "0 um 0\n",
            "vertex 2: arquivo cortado ou número inválido",
        ),
        ("3 0 1 2", "3 0 1", "face 0: arquivo cortado"),
        (
            "3 0 1 2",
            "3 0 1 -2",
            "face 0: arquivo cortado ou número inválido",
        ),
        (
            "3 0 1 2",
            "3 0 1 1.5",
            "face 0: arquivo cortado ou número inválido",
        ),
        ("3 0 1 2", "0", "face 0: arquivo cortado"),
        ("3 0 1 2", "3 0 1 9", "usa vértice que não existe"),
        ("3 0 1 2", "2 0 1", "não tem nenhum triângulo"),
    ] {
        let ruim = p.com("r.ply", bom.replacen(de, para, 1));
        let e = arquivos::ler(&ruim, None).unwrap_err();
        assert!(e.contains(diz), "{para}: {e}");
    }
    let mut b = bom.as_bytes().to_vec();
    b.push(0xff);
    let e = arquivos::ler(&p.com("r.ply", b), None).unwrap_err();
    assert!(e.contains("texto inválido"), "{e}");
}

#[test]
fn formato_que_nao_existe_e_eixo_que_nao_cabe() {
    let p = Pasta::nova("formato");
    let cena = Cena::de("x", formas::cubo(1.0));
    let e = arquivos::gravar(&cena, &p.0.join("x.fbx")).unwrap_err();
    assert!(e.contains("só gravo"), "{e}");
    assert!(
        arquivos::ler(&p.com("x.fbx", ""), None)
            .unwrap_err()
            .contains("só leio")
    );
    assert!(
        arquivos::ler(&p.0.join("sem_nada"), None)
            .unwrap_err()
            .contains("só leio")
    );
    let a = p.0.join("x.mixer");
    arquivos::gravar(&cena, &a).unwrap();
    let e = arquivos::ler(&a, Some(Cima::Y)).unwrap_err();
    assert!(e.contains("já diz qual eixo"), "{e}");
    // Pasta que não existe: não sobra arquivo pela metade.
    assert!(arquivos::gravar(&cena, &p.0.join("falta/x.stl")).is_err());
    assert!(!p.0.join("falta").exists());
}

#[test]
fn obj_com_nomes_e_material_dificeis() {
    let p = Pasta::nova("obj-nomes");
    let mut cena = completa();
    // Dois materiais com o mesmo nome, um sem nome e as duas peças com a mesma imagem.
    for (m, nome) in cena.materiais.iter_mut().zip(["tinta  azul", "tinta azul"]) {
        m.nome = nome.into();
        m.imagem = Some(0);
    }
    cena.materiais.push(Material::novo(" "));
    let a = p.0.join("com espaço.obj");
    arquivos::gravar(&cena, &a).unwrap();
    let nomes: Vec<String> = ler(&a).materiais.into_iter().map(|m| m.nome).collect();
    assert_eq!(nomes, ["tinta_azul", "tinta_azul_1", "_2"]);
    assert!(p.0.join("com_espaço.mtl").exists());

    p.com(
        "t.mtl",
        "Kd 1 1 1\nnewmtl a\nKd 2 0.5 x\nKd 2 0.5 0\nd 0.5\nmap_Kd falta.png\nbump b.png\nNs 3\n",
    );
    let texto =
        "mtllib t.mtl\nv 0 0 0\nv 1 0 0\nv 1 2 0\nusemtl a\nf 1 2 3\nusemtl nova\nf 3 2 1\n";
    let l = arquivos::ler(&p.com("t.obj", texto), None).unwrap();
    assert_eq!(l.cena.materiais[0].cor, [1.0, 0.5, 0.0, 0.5]);
    assert_eq!(
        (l.cena.materiais.len(), l.avisos.len()),
        (2, 2),
        "{:?}",
        l.avisos
    );
    // Imagem que não é PNG nem JPEG não tem extensão para usar.
    cena.imagens[0].dados = b"GIF89a".to_vec();
    for nome in ["x.obj", "x.glb"] {
        assert!(arquivos::gravar(&cena, &p.0.join(nome)).is_err(), "{nome}");
        assert!(!p.0.join(nome).exists());
    }
}
