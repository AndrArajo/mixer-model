//! Passos 3.10 e 3.11: a exportação e o que a bloqueia.

use crate::{
    comum::{Pasta, recusou},
    versoes::{bola, ficha},
};
use motor::{
    Cena, Mesa, Objeto, arquivos,
    camadas::Config,
    exportar::{Entrega, entregar, exportar},
    formas,
    medida::{Fonte, Medida},
    plano::Plano,
    plugin::Autorizacao,
    sessao::Sessao,
    trabalho::{Evento, Trabalho},
};
use serde_json::{Value, json};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

fn medida(confirmada: bool, encaixe: bool) -> Medida {
    Medida {
        valor_mm: 6.0,
        fonte: Fonte::Foto,
        confirmada,
        encaixe,
        nota: String::new(),
        em: String::new(),
    }
}

#[test]
fn fio_completo_de_um_stl_a_outro() {
    let p = Pasta::nova("fio");
    let (entrada, pasta) = (p.0.join("entrada.stl"), p.0.join("t"));
    arquivos::gravar(&bola(), &entrada).unwrap();
    let cena = arquivos::ler(&entrada, None).unwrap().cena;
    let mut s = Sessao::abrir(Trabalho::criar(&pasta, ficha(), &cena).unwrap()).unwrap();
    let plano = json!({"zona": "tudo", "operacoes": [{"op": "escalar", "fator": 1.5}]});
    assert!(
        s.corrigir(&Plano::ler(&plano).unwrap())
            .unwrap()
            .motivos
            .is_empty()
    );
    let v = s.gravar(None).unwrap();
    let mut t = s.trabalho;
    let feitos = exportar(&mut t, &v, &["stl", "obj", "3mf"], &[], None).unwrap();
    assert_eq!(feitos.len(), 3);
    assert!(feitos[0].ends_with("saida/boneco_v01_30mm.stl"));
    let m = arquivos::ler(&feitos[0], None).unwrap().cena.objetos[0]
        .malha
        .medir();
    assert!((m.maximo[2] - 30.0).abs() < 1e-4 && m.minimo[2].abs() < 1e-4);
    let ultimo = &t.historico.last().unwrap().evento;
    assert!(
        matches!(ultimo, Evento::Exportacao { forcada: None, arquivos, .. } if arquivos.len() == 3)
    );
}

#[test]
fn medida_de_encaixe_sem_confirmar_bloqueia_sempre() {
    let p = Pasta::nova("encaixe");
    let mut t = Trabalho::criar(&p.0.join("t"), ficha(), &bola()).unwrap();
    t.anotar_medida("altura do olho", medida(false, false))
        .unwrap();
    assert!(
        exportar(&mut t, "v00", &["stl"], &[], None).is_ok(),
        "sem encaixe não bloqueia"
    );
    t.anotar_medida("pino", medida(false, true)).unwrap();
    let r = exportar(&mut t, "v00", &["obj"], &[], Some("tenho pressa"));
    recusou(
        r,
        "medida de encaixe sem confirmação: pino = 6 mm (tirada de foto)",
    );
    assert!(!t.pasta.join("saida/boneco_v00_20mm.obj").exists());
    t.anotar_medida("pino", medida(true, true)).unwrap();
    assert!(exportar(&mut t, "v00", &["obj"], &[], None).is_ok());
}

#[test]
fn impedimento_so_sai_com_motivo() {
    let p = Pasta::nova("impede");
    let mut t = Trabalho::criar(&p.0.join("t"), ficha(), &bola()).unwrap();
    let impede = ["2 furos".to_owned()];
    recusou(
        exportar(&mut t, "v00", &["stl"], &impede, None),
        "não exportei: 2 furos",
    );
    recusou(
        exportar(&mut t, "v00", &["stl"], &impede, Some(" ")),
        "--forcar",
    );
    let muitos: Vec<String> = (1..=9).map(|i| format!("defeito {i}")).collect();
    recusou(
        exportar(&mut t, "v00", &["stl"], &muitos, None),
        "defeito 4; e mais 5. Para",
    );
    exportar(&mut t, "v00", &["stl"], &impede, Some("só para ver")).unwrap();
    let ultimo = &t.historico.last().unwrap().evento;
    assert!(matches!(ultimo, Evento::Exportacao { forcada: Some(m), .. } if m == "só para ver"));
}

#[test]
fn versao_descartada_ou_vazia_nao_sai() {
    let p = Pasta::nova("nao-sai");
    let mut t = Trabalho::criar(&p.0.join("t"), ficha(), &bola()).unwrap();
    let mut maior = bola();
    maior.objetos[0].malha.posicoes[0][0] += 1.0;
    t.gravar(&maior, Some("v00"), "x", "", vec![]).unwrap();
    t.descartar("v01", "torta").unwrap();
    recusou(
        exportar(&mut t, "v01", &["stl"], &[], None),
        "foi descartada (torta)",
    );
    let mut escondida: Cena = bola();
    escondida.objetos[0].visivel = false;
    let v = t.gravar(&escondida, Some("v00"), "x", "", vec![]).unwrap();
    recusou(
        exportar(&mut t, &v, &["stl"], &[], None),
        "nenhuma peça visível",
    );
    recusou(exportar(&mut t, "v00", &["abc"], &[], None), "abc");
}

/// Entrega a `v00` com a configuração mudada por fora.
fn com(
    t: &mut Trabalho,
    formatos: &[&str],
    muda: Value,
    separadas: bool,
) -> Result<Vec<PathBuf>, String> {
    let config = Config::padrao()
        .com("projeto", &json!({"perfis": {"fdm": muda}}))
        .unwrap();
    let e = Entrega {
        versao: "v00",
        formatos,
        impede: &[],
        forcar: None,
        config: &config,
        escritores: &[],
        autorizado: Autorizacao::default(),
        cuidados: &["Sem brim por dentro.".into(), "Bico 0,4 & camada".into()],
        separadas,
        ate: None,
    };
    entregar(t, &e)
}

fn nome(a: &Path) -> &str {
    a.file_name().unwrap().to_str().unwrap()
}

#[test]
fn cada_peca_sai_deitada_no_lado_dela() {
    let p = Pasta::nova("deitadas");
    let mut c = Cena::de("Figura.placa 1/2", formas::caixa(20.0, 30.0, 40.0));
    c.objetos[0].mesa = Some(Mesa {
        normal: [1.0, 0.0, 0.0],
    });
    let mut outra = Objeto::novo("pé", formas::cubo(10.0));
    outra.posicao = [5.0, 5.0, 90.0];
    c.objetos.push(outra);
    let mut t = Trabalho::criar(&p.0.join("t"), ficha(), &c).unwrap();
    let feitos = com(
        &mut t,
        &["stl", "mixer"],
        json!({"entre_pecas_mm": 7}),
        false,
    )
    .unwrap();
    let nomes: Vec<&str> = feitos.iter().map(|a| nome(a)).collect();
    assert_eq!(
        nomes,
        [
            "boneco_v00_100mm_placa_1_2.stl",
            "boneco_v00_100mm_pé.stl",
            "boneco_v00_100mm.mixer",
            "boneco_v00_100mm_cuidados.txt"
        ]
    );
    let lida = |i: usize| arquivos::ler(&feitos[i], None).unwrap().cena;
    for (i, altura) in [(0, 20.0), (1, 10.0)] {
        let m = lida(i).objetos[0].malha.medir();
        assert!(m.minimo[2].abs() < 1e-4, "{i}: {:?}", m.minimo);
        assert!((m.maximo[2] - altura).abs() < 1e-4, "{i}: {:?}", m.maximo);
    }
    // No arquivo de todas, uma ao lado da outra, com o espaço que a configuração manda.
    let m: Vec<_> = lida(2).malhas().map(|m| m.medir()).collect();
    assert_eq!(m.len(), 2);
    assert!((m[1].minimo[0] - m[0].maximo[0] - 7.0).abs() < 1e-4);
    assert!(m.iter().all(|m| m.minimo[2].abs() < 1e-4));

    // Uma bola não tem lado plano: o lado guardado não serve de apoio.
    let mut c = bola();
    c.objetos[0].mesa = Some(Mesa {
        normal: [1.0, 0.0, 0.0],
    });
    let mut t = Trabalho::criar(&p.0.join("b"), ficha(), &c).unwrap();
    recusou(
        com(&mut t, &["stl"], json!({}), false),
        "Escolha o lado de novo com a operação mesa",
    );
}

#[test]
fn o_limite_de_triangulos_e_de_cada_peca() {
    let p = Pasta::nova("limite");
    let mut c = Cena::de("Figura.a", formas::cubo(10.0));
    c.objetos.push(Objeto::novo("Figura.b", formas::cubo(10.0)));
    let mut t = Trabalho::criar(&p.0.join("t"), ficha(), &c).unwrap();
    // As duas somam 24, e cada uma tem 12.
    assert!(com(&mut t, &["stl"], json!({"triangulos_max": 12}), true).is_ok());
    recusou(
        com(&mut t, &["stl"], json!({"triangulos_max": 11}), true),
        "Figura.a tem 12 triângulos, e o perfil aceita até 11",
    );
}

#[test]
fn a_configuracao_do_fatiador_vai_inteira_no_3mf() {
    let p = Pasta::nova("extras");
    let mut t = Trabalho::criar(&p.0.join("t"), ficha(), &bola()).unwrap();
    let texto = "; layer_height = 0.16\n; brim_type = outer_only\n";
    let muda = json!({
        "fatiador": {
            "Metadata/Slic3r_PE.config": texto,
            "Metadata/projeto.json": {"placa": 1},
            "Metadata/notas.xml": "<a/>",
        },
        "extra": {"gaveta": "azul"},
    });
    let feitos = com(&mut t, &["3mf"], muda, false).unwrap();
    let mut z = zip::ZipArchive::new(fs::File::open(&feitos[0]).unwrap()).unwrap();
    let mut le = |nome: &str| {
        let mut s = String::new();
        z.by_name(nome).unwrap().read_to_string(&mut s).unwrap();
        s
    };
    assert_eq!(le("Metadata/Slic3r_PE.config"), texto, "sem mudar nada");
    let json_de = |s: String| serde_json::from_str::<Value>(&s).unwrap();
    assert_eq!(json_de(le("Metadata/projeto.json")), json!({"placa": 1}));
    assert_eq!(
        json_de(le("Metadata/mixer_extra.json")),
        json!({"gaveta": "azul"})
    );
    let tipos = le("[Content_Types].xml");
    for e in ["config", "json", "xml"] {
        assert_eq!(
            tipos.matches(&format!("Extension=\"{e}\"")).count(),
            1,
            "{e}"
        );
    }
    assert!(le("3D/3dmodel.model").contains("Sem brim por dentro.\nBico 0,4 &amp; camada<"));
    let modelo = lib3mf::Model::from_reader(fs::File::open(&feitos[0]).unwrap()).unwrap();
    assert_eq!(
        modelo.build.items.len(),
        1,
        "outra biblioteca continua abrindo"
    );

    // Nome que não serve é recusado, e não sobra um arquivo pela metade.
    fs::remove_file(&feitos[0]).unwrap();
    for ruim in [
        "3D/3dmodel.model",
        "/a.config",
        "../a.config",
        "sem_ponto",
        "a\"b.config",
    ] {
        let muda = json!({"fatiador": {ruim: "x"}});
        recusou(
            com(&mut t, &["3mf"], muda, false),
            "não serve de nome dentro do 3MF",
        );
        assert!(!feitos[0].exists(), "{ruim}");
    }
}
