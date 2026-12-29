//! Passos 5.13 a 5.15: malha calculada fora, escultura, peça de outro arquivo e a
//! biblioteca.

use crate::{
    blender::{npy, npz},
    comum::{Pasta, VERMELHO, pintar, recusou},
    oficina::{abertos, caixa, faces, fazer, fazer_em, perto, recusas, ruins},
};
use motor::{
    Cena, Malha, Objeto,
    arquivos::{self, npz::Tabela},
    biblioteca, formas,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn cubo() -> Cena {
    Cena::de("Cubo", formas::cubo(10.0))
}

/// Grava as tabelas e devolve o caminho.
fn tabelas(p: &Pasta, nome: &str, v: Value) -> String {
    let l: BTreeMap<String, Value> = serde_json::from_value(v).unwrap();
    npz(&p.0.join(nome), &l);
    p.em(nome)
}

fn pontos(c: &Cena) -> Value {
    json!(c.objetos[0].malha.posicoes)
}

#[test]
fn posicoes_entram_ate_com_os_vertices_trocados() {
    let p = Pasta::nova("posicoes");
    let c = cubo();
    let v0 = pontos(&c);
    let v: Vec<[f32; 3]> = c.objetos[0]
        .malha
        .posicoes
        .iter()
        .map(|p| [p[0], p[1], p[2] * 1.1])
        .collect();
    let idx: Vec<u32> = (0..8).collect();
    let bom = tabelas(&p, "a.npz", json!({"idx": idx, "v": v, "v0": v0}));
    let d = fazer(&c, "aplicar_posicoes", &json!({"arquivo": bom})).unwrap();
    perto(caixa(&d, 0)[1], [5.0, 5.0, 11.0]);
    // A mesma malha com os vértices em outra ordem: vale o lugar.
    let mut outra = c.clone();
    let m = &mut outra.objetos[0].malha;
    m.posicoes.reverse();
    m.triangulos.iter_mut().flatten().for_each(|v| *v = 7 - *v);
    let d = fazer(&outra, "aplicar_posicoes", &json!({"arquivo": bom})).unwrap();
    perto(caixa(&d, 0)[1], [5.0, 5.0, 11.0]);
    assert!((d.objetos[0].malha.medir().volume - 1100.0).abs() < 1e-3);

    let co = tabelas(
        &p,
        "co.npz",
        json!({"idx": [0, 1], "co": [[-6, -5, 0], [6, -5, 0]], "nverts": [8]}),
    );
    let d = fazer(&c, "mover_vertices_npz", &json!({"arquivo": co})).unwrap();
    assert_eq!(d.objetos[0].malha.posicoes[0], [-6.0, -5.0, 0.0]);

    let longe = json!([[90, 0, 0], [91, 0, 0]]);
    let de_outra = tabelas(&p, "b.npz", json!({"idx": [0, 1], "v": longe, "v0": longe}));
    let curto = tabelas(&p, "c.npz", json!({"idx": [0, 1], "v": [[1, 2, 3]]}));
    let sem = tabelas(&p, "d.npz", json!({"nada": [1]}));
    let fora = tabelas(&p, "e.npz", json!({"idx": [99], "v": [[1, 2, 3]]}));
    let outro_n = tabelas(
        &p,
        "f.npz",
        json!({"idx": [0], "co": [[1, 2, 3]], "nverts": [9]}),
    );
    let falso = p.com("g.npz", b"nada disso").to_str().unwrap().to_owned();
    let a = |a: &str| json!({"arquivo": a});
    recusas(
        &c,
        &[
            ("aplicar_posicoes", a(&de_outra), "ele é de outra versão"),
            ("aplicar_posicoes", a(&curto), "2 vértices e 1 posições"),
            ("aplicar_posicoes", a(&sem), "falta a tabela"),
            ("aplicar_posicoes", a(&fora), "99"),
            ("aplicar_posicoes", a(&falso), "g.npz"),
            ("aplicar_posicoes", a(&p.em("nao_ha.npz")), "nao_ha.npz"),
            (
                "mover_vertices_npz",
                a(&outro_n),
                "malha com 9 vértices, e esta tem 8",
            ),
        ],
    );
    let mut dois = cubo();
    dois.objetos.push(Objeto::novo("Outro", formas::cubo(2.0)));
    recusou(
        fazer(&dois, "aplicar_posicoes", &a(&bom)),
        "isto vale para uma peça só",
    );
}

#[test]
fn a_mudanca_passa_para_a_peca_em_outro_tamanho() {
    let p = Pasta::nova("escala");
    let c = cubo();
    let mut v: Vec<[f32; 3]> = c.objetos[0].malha.posicoes.clone();
    v[0][0] -= 1.0;
    let idx: Vec<u32> = (0..8).collect();
    let a = tabelas(&p, "a.npz", json!({"idx": idx, "v": v, "v0": pontos(&c)}));
    let grande = fazer(&c, "escalar", &json!({"fator": 2, "centro": "origem"})).unwrap();
    let pede = json!({"arquivo": a, "pivo": [0, 0, 0]});
    let d = fazer(&grande, "transferir_posicoes_escala", &pede).unwrap();
    assert!(
        (d.objetos[0].malha.posicoes[0][0] - grande.objetos[0].malha.posicoes[0][0] + 2.0).abs()
            < 1e-4
    );
    let torta = fazer(
        &c,
        "escalar",
        &json!({"fator": [2, 1, 1], "centro": "origem"}),
    )
    .unwrap();
    recusou(
        fazer(&torta, "transferir_posicoes_escala", &pede),
        "a peça não é a mesma em outro tamanho",
    );
    let b = tabelas(&p, "b.npz", json!({"idx": [0], "v": v, "v0": pontos(&c)}));
    recusou(
        fazer(
            &c,
            "transferir_posicoes_escala",
            &json!({"arquivo": b, "pivo": [0, 0, 0]}),
        ),
        "mesmo tamanho",
    );
}

#[test]
fn malha_nova_ganha_a_pintura_da_velha() {
    let p = Pasta::nova("malha-nova");
    let mut c = cubo();
    pintar(&mut c, &[VERMELHO, [1.0; 4]], &|p| u16::from(p.z > 9.9));
    let m = &mut c.objetos[0].malha;
    m.uv = vec![[[0.25, 0.5]; 3]; 12];
    m.cor = m
        .posicoes
        .iter()
        .map(|p| [if p[2] > 5.0 { 200 } else { 0 }, 0, 0, 255])
        .collect();
    m.mascara = m.posicoes.iter().map(|p| p[2] / 10.0).collect();
    let nova = fazer(&cubo(), "subdividir", &json!({"vezes": 2})).unwrap();
    let nova = &nova.objetos[0].malha;
    let a = tabelas(
        &p,
        "a.npz",
        json!({"V": nova.posicoes, "F": nova.triangulos}),
    );
    let d = fazer(&c, "substituir_malha_npz", &json!({"arquivo": a})).unwrap();
    let m = &d.objetos[0].malha;
    assert_eq!(
        (m.triangulos.len(), m.uv.len(), m.uv[7][1]),
        (192, 192, [0.25, 0.5])
    );
    let topo = (0..192).filter(|&f| m.cantos(f).iter().all(|p| p[2] == 10.0));
    assert_eq!(topo.map(|f| m.material[f]).collect::<Vec<_>>(), vec![1; 32]);
    let meio = m.posicoes.iter().position(|p| p[2] == 5.0).unwrap();
    assert!((95..=105).contains(&m.cor[meio][0]) && (m.mascara[meio] - 0.5).abs() < 1e-5);

    // Uma casca entra, e as faces dos pontos saem antes.
    let bola = formas::esfera([0.0, 0.0, 14.0], 3.0, 1);
    let v = json!({"v": bola.posicoes, "f": bola.triangulos, "sai": [[1, 1, 10], [-1, -1, 10]]});
    let a = tabelas(&p, "b.npz", v);
    let d = fazer(&c, "inserir_casca_npz", &json!({"arquivo": a})).unwrap();
    assert_eq!(d.objetos[0].malha.triangulos.len(), 12 + 80);
    let d = fazer(
        &c,
        "inserir_casca_npz",
        &json!({"arquivo": a, "apagar_pontos": "sai"}),
    )
    .unwrap();
    assert!(d.objetos[0].malha.triangulos.len() < 12 + 80);

    let quadrada = tabelas(
        &p,
        "c.npz",
        json!({"v": bola.posicoes, "f": [[0, 1], [1, 2]]}),
    );
    let vazia = tabelas(&p, "d.npz", json!({"V": [[0, 0, 0]], "F": [[0, 0, 9]]}));
    let longe = tabelas(
        &p,
        "e.npz",
        json!({"v": bola.posicoes, "f": bola.triangulos, "sai": [[90, 0, 0]]}),
    );
    recusas(
        &c,
        &[
            (
                "inserir_casca_npz",
                json!({"arquivo": quadrada}),
                "três por linha",
            ),
            ("substituir_malha_npz", json!({"arquivo": vazia}), "9"),
            (
                "inserir_casca_npz",
                json!({"arquivo": longe, "apagar_pontos": "sai"}),
                "nenhuma face a até",
            ),
        ],
    );
}

#[test]
fn apagar_a_face_dos_pontos_e_tampar() {
    let p = Pasta::nova("pontos");
    let c = cubo();
    let a = p.0.join("p.npy");
    std::fs::write(&a, npy(&json!([[1, 2, 10], [-1, -2, 10]]))).unwrap();
    let d = fazer(&c, "apagar_faces_pontos", &json!({"arquivo": a})).unwrap();
    assert_eq!(abertos(&d.objetos[0].malha), 4);
    let d = fazer(
        &c,
        "apagar_faces_pontos",
        &json!({"arquivo": a, "preencher_max_mm": 50}),
    )
    .unwrap();
    let m = &d.objetos[0].malha;
    assert_eq!((abertos(m), ruins(m)), (0, 0));
    std::fs::write(p.0.join("longe.npy"), npy(&json!([[90, 0, 0]]))).unwrap();
    recusou(
        fazer(
            &c,
            "apagar_faces_pontos",
            &json!({"arquivo": p.em("longe.npy")}),
        ),
        "nenhuma face a até 0.02 mm",
    );
}

#[test]
fn a_escultura_volta_so_onde_mexeu() {
    let p = Pasta::nova("escultura");
    let c = Cena::de("Bola", formas::esfera([0.0; 3], 10.0, 3));
    let grava = |c: &Cena, nome: &str| {
        arquivos::gravar(c, &p.0.join(nome)).unwrap();
        json!({"arquivo": p.em(nome)})
    };
    // Esculpida no topo e com a peça em outro lugar.
    let mut e = c.clone();
    for q in &mut e.objetos[0].malha.posicoes {
        if q[2] > 8.0 {
            q[2] += 1.0;
        }
        q[0] += 30.0;
    }
    let d = fazer(&c, "aplicar_escultura", &grava(&e, "e.mixer")).unwrap();
    let (a, b) = (&c.objetos[0].malha.posicoes, &d.objetos[0].malha.posicoes);
    for (p, q) in a.iter().zip(b) {
        if p[2] > 8.0 {
            assert!((q[2] - p[2] - 1.0).abs() < 1e-4 && (q[0] - p[0]).abs() < 1e-4);
        } else {
            assert_eq!(p, q);
        }
    }
    let mut outra = c.clone();
    outra.objetos[0].malha = formas::esfera([0.0; 3], 10.0, 2);
    recusou(
        fazer(&c, "aplicar_escultura", &grava(&outra, "o.mixer")),
        "a malha não é a mesma",
    );
    let mut trocada = c.clone();
    let m = &mut trocada.objetos[0].malha;
    m.triangulos
        .iter_mut()
        .flatten()
        .for_each(|v| *v = (*v + 1) % 642);
    m.posicoes.rotate_right(1);
    recusou(
        fazer(&c, "aplicar_escultura", &grava(&trocada, "t.mixer")),
        "os vértices foram renumerados",
    );
    let maior = fazer(&c, "escalar", &json!({"fator": 1.3})).unwrap();
    recusou(
        fazer(&c, "aplicar_escultura", &grava(&maior, "m.mixer")),
        "a figura inteira mudou",
    );
    let mut pede = grava(&e, "e2.mixer");
    pede["peca_do_arquivo"] = json!("Nariz");
    recusou(fazer(&c, "aplicar_escultura", &pede), "Nariz");
}

#[test]
fn trazer_de_outro_arquivo_e_da_biblioteca() {
    let p = Pasta::nova("trazer");
    let mut fonte = crate::comum::boneco_pintado();
    let mut pino = Objeto::novo("Pino", formas::cubo(4.0));
    pino.posicao = [50.0, 0.0, 3.0];
    pino.malha.material = vec![1; 12];
    fonte.objetos.push(pino);
    arquivos::gravar(&fonte, &p.0.join("f.mixer")).unwrap();
    let mut c = cubo();
    pintar(&mut c, &[[0.5; 4]], &|_| 0);
    let so = json!({"arquivo": p.em("f.mixer"), "peca_do_arquivo": "Pino",
                    "posicao": [0, 0, 10], "escala": 0.5, "nome": "Cubo"});
    let d = fazer(&c, "trazer", &so).unwrap();
    assert_eq!(
        (d.objetos.len(), d.objetos[1].nome.as_str()),
        (2, "Cubo.001")
    );
    perto(caixa(&d, 1)[0], [-1.0, -1.0, 10.0]);
    perto(caixa(&d, 1)[1], [1.0, 1.0, 12.0]);
    let m = d.objetos[1].malha.material[0] as usize;
    assert_eq!(d.materiais[m].cor, crate::comum::VERMELHO);
    let todas = fazer(&c, "trazer", &json!({"arquivo": p.em("f.mixer")})).unwrap();
    assert_eq!(todas.objetos.len(), 3);
    perto(caixa(&todas, 2)[0], [48.0, -2.0, 3.0]);
    recusas(
        &c,
        &[
            ("trazer", json!({}), "arquivo ou pronta, um só"),
            ("trazer", json!({"arquivo": p.em("x.mixer")}), "x.mixer"),
            (
                "trazer",
                json!({"arquivo": p.em("f.mixer"), "peca_do_arquivo": "Pé"}),
                "Pé",
            ),
            (
                "trazer",
                json!({"arquivo": p.em("f.mixer"), "escala": 0}),
                "fora do limite",
            ),
            ("trazer", json!({"pronta": "../x"}), "não serve de nome"),
        ],
    );

    let b = p.0.join("biblioteca");
    assert!(biblioteca::listar(&b).unwrap().is_empty());
    recusou(biblioteca::arquivo_em(&b, "pino"), "ela está vazia");
    let a = biblioteca::guardar(&b, &fonte, "Pino", "pino").unwrap();
    let guardada = arquivos::ler(&a, None).unwrap().cena;
    perto(caixa(&guardada, 0)[0], [-2.0, -2.0, 0.0]);
    assert_eq!(guardada.materiais.len(), 1, "só o material que ela usa");
    assert_eq!(
        biblioteca::listar(&b).unwrap(),
        [("pino".to_owned(), [4.0; 3])]
    );
    recusou(
        biblioteca::guardar(&b, &fonte, "Pino", "pino"),
        "já há pino",
    );
    recusou(biblioteca::guardar(&b, &fonte, "Pé", "x"), "Pé");
    recusou(biblioteca::arquivo_em(&b, "base"), "há: pino");
    fonte.objetos[1].malha = Malha::default();
    recusou(
        biblioteca::guardar(&b, &fonte, "Pino", "oco"),
        "não tem triângulos",
    );
    recusou(
        biblioteca::arquivo("coisa que não existe"),
        "não há coisa que não existe",
    );
}

#[test]
fn a_tabela_do_numpy_em_cada_tipo() {
    let arquivo = |descr: &str, forma: &str, dados: &[u8]| {
        let topo = format!("{{'descr': '{descr}', 'fortran_order': False, 'shape': {forma}, }}\n");
        let mut b = b"\x93NUMPY\x01\x00".to_vec();
        b.extend((topo.len() as u16).to_le_bytes());
        b.extend(topo.as_bytes());
        b.extend(dados);
        b
    };
    let le = |d: &str, f: &str, x: &[u8]| Tabela::ler(&arquivo(d, f, x));
    let f4: Vec<u8> = [1.5_f32, 2.0, 3.0]
        .iter()
        .flat_map(|x| x.to_le_bytes())
        .collect();
    assert_eq!(
        le("<f4", "(1, 3)", &f4).unwrap().pontos().unwrap()[0].x,
        1.5
    );
    for (d, x) in [
        ("<i8", 7_i64.to_le_bytes().to_vec()),
        ("<i4", 7_i32.to_le_bytes().to_vec()),
        ("<u4", 7_u32.to_le_bytes().to_vec()),
        ("|b1", vec![1]),
    ] {
        let t = le(d, "(1,)", &x).unwrap();
        assert_eq!(t.indices(8).unwrap().len(), 1, "{d}");
        assert!(t.pontos().is_err());
    }
    assert!(
        le("<i4", "(1,)", &(-1_i32).to_le_bytes())
            .unwrap()
            .indices(8)
            .is_err()
    );
    recusou(le("<c16", "(1,)", &[0; 16]).map(drop), "c16");
    recusou(le("<f4", "(9, 3)", &f4).map(drop), "");
    recusou(Tabela::ler(b"nada").map(drop), "");
    let c = cubo();
    assert!(
        fazer_em(
            &c,
            "aplicar_posicoes",
            &json!({"arquivo": 1}),
            &faces(&c, |_| true)
        )
        .is_err()
    );
}

#[test]
fn a_tabela_vem_em_colunas_curta_ou_estragada() {
    let monta = |versao: u8, topo: &str, dados: &[u8]| {
        let mut b = vec![0x93];
        b.extend(b"NUMPY");
        b.extend([versao, 0]);
        if versao >= 2 {
            b.extend((topo.len() as u32).to_le_bytes());
        } else {
            b.extend((topo.len() as u16).to_le_bytes());
        }
        b.extend(topo.as_bytes());
        b.extend(dados);
        b
    };
    let topo = |tipo: &str, colunas: &str, forma: &str| {
        format!("{{'descr': '{tipo}', 'fortran_order': {colunas}, 'shape': {forma}, }}")
    };
    // Dois pontos guardados coluna a coluna, na versão 2 do formato.
    let b: Vec<u8> = [1_i16, 4, 2, 5, 3, 6]
        .iter()
        .flat_map(|x| x.to_le_bytes())
        .collect();
    let t = Tabela::ler(&monta(2, &topo("<i2", "True", "(2, 3)"), &b)).unwrap();
    assert_eq!(t.numeros, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
    assert_eq!(t.pontos().unwrap()[1], glam::DVec3::new(4.0, 5.0, 6.0));
    for (tipo, dados) in [
        ("<u8", 9_u64.to_le_bytes().to_vec()),
        ("<u2", 9_u16.to_le_bytes().to_vec()),
        ("|i1", vec![9]),
        ("|u1", vec![9]),
    ] {
        let t = Tabela::ler(&monta(1, &topo(tipo, "False", "(1,)"), &dados)).unwrap();
        assert_eq!(t.numeros, [9.0], "{tipo}");
    }
    let nan: Vec<u8> = [0.0, f64::NAN, 0.0]
        .iter()
        .flat_map(|x| x.to_le_bytes())
        .collect();
    let t = Tabela::ler(&monta(1, &topo("<f8", "False", "(1, 3)"), &nan)).unwrap();
    recusou(t.pontos().map(drop), "há ponto que não é número");
    recusou(t.indices(5).map(drop), "não existe");
    for (b, diz) in [
        (monta(1, "{'nada': 1}", &[]), "não entendi o cabeçalho"),
        (
            monta(1, &topo("<f8", "False", "(a, 3)"), &[]),
            "não entendi o cabeçalho",
        ),
        (b"\x93NUMPY".to_vec(), "cortada"),
        (b"\x93NUMPY\x02\x00\x01".to_vec(), "cortada"),
        (b"\x93NUMPY\x01\x00\xff\x00".to_vec(), "cortada"),
        (monta(1, &topo("<f8", "False", "(2, 3)"), &nan), "cortada"),
    ] {
        recusou(Tabela::ler(&b).map(drop), diz);
    }
}

#[test]
fn arquivo_que_nao_combina_e_recusado() {
    let p = Pasta::nova("nao-combina");
    let c = cubo();
    let um = json!([[0, 0, 0]]);
    let v = tabelas(&p, "v.npz", json!({"idx": [0, 1], "v": um, "v0": um}));
    let co = tabelas(
        &p,
        "co.npz",
        json!({"idx": [0, 1], "co": um, "nverts": [8]}),
    );
    let sem_face = tabelas(&p, "f.npz", json!({"V": um, "F": []}));
    let nan = p.0.join("nan.npz");
    npz(&nan, &BTreeMap::from([("v".to_owned(), json!([[0, 0]]))]));
    let meios: Vec<[f64; 3]> = (0..12)
        .map(|f| {
            let l = c.objetos[0].malha.cantos(f).map(glam::DVec3::from);
            ((l[0] + l[1] + l[2]) / 3.0).to_array()
        })
        .collect();
    std::fs::write(p.0.join("todos.npy"), npy(&json!(meios))).unwrap();
    let mut oca = cubo();
    oca.objetos.push(Objeto::novo("Oca", Malha::default()));
    arquivos::gravar(&oca, &p.0.join("oca.mixer")).unwrap();
    let diferente = "2 vértices e 1 posições";
    recusas(
        &c,
        &[
            ("aplicar_posicoes", json!({"arquivo": v}), diferente),
            ("mover_vertices_npz", json!({"arquivo": co}), diferente),
            (
                "substituir_malha_npz",
                json!({"arquivo": sem_face}),
                "precisa ter triângulos",
            ),
            (
                "inserir_casca_npz",
                json!({"arquivo": nan}),
                "linhas de três números",
            ),
            (
                "apagar_faces_pontos",
                json!({"arquivo": p.em("todos.npy")}),
                "apagaria a peça inteira",
            ),
            (
                "trazer",
                json!({"arquivo": p.em("oca.mixer"), "peca_do_arquivo": "Oca"}),
                "não há peça com triângulos",
            ),
        ],
    );
}

/// A peça trazida leva a textura dela, uma vez só, e não muda a cor de quem já estava.
#[test]
fn trazer_leva_a_textura_e_nao_pinta_os_outros() {
    let p = Pasta::nova("trazer-textura");
    let mut fonte = cubo();
    pintar(&mut fonte, &[VERMELHO], &|_| 0);
    fonte.objetos[0].malha.material.clear();
    fonte.objetos[0].malha.uv = vec![[[0.0; 2]; 3]; 12];
    fonte.imagens.push(motor::Imagem {
        nome: "pele.png".into(),
        dados: vec![1, 2, 3],
    });
    fonte.materiais[0].imagem = Some(0);
    let mut outra = fonte.objetos[0].clone();
    outra.nome = "Dois".into();
    outra.malha.material = vec![0; 12];
    fonte.objetos.push(outra);
    arquivos::gravar(&fonte, &p.0.join("f.mixer")).unwrap();
    let pede = json!({"arquivo": p.em("f.mixer")});
    let d = fazer(&cubo(), "trazer", &pede).unwrap();
    assert_eq!((d.objetos.len(), d.imagens.len()), (3, 1));
    assert_eq!(d.imagens[0].dados, [1, 2, 3]);
    let com = |i: usize| {
        let m = &d.objetos[i].malha.material;
        &d.materiais[usize::from(m.first().copied().unwrap_or(0))]
    };
    assert_eq!((com(1).cor, com(1).imagem), (VERMELHO, Some(0)));
    assert_eq!((com(0).imagem, com(2).imagem), (None, Some(0)));
    let de_novo = fazer(&d, "trazer", &pede).unwrap();
    assert_eq!((de_novo.objetos.len(), de_novo.imagens.len()), (5, 1));
    assert_eq!(de_novo.materiais.len(), d.materiais.len());

    // Quem vem sem pintura não pega a cor da primeira da lista.
    let mut branca = cubo();
    branca.objetos[0].nome = "Branca".into();
    arquivos::gravar(&branca, &p.0.join("b.mixer")).unwrap();
    let mut pintada = cubo();
    pintar(&mut pintada, &[VERMELHO], &|_| 0);
    let d = fazer(&pintada, "trazer", &json!({"arquivo": p.em("b.mixer")})).unwrap();
    let m = d.objetos[1].malha.material[0];
    assert_ne!(d.materiais[usize::from(m)].cor, VERMELHO);
}
