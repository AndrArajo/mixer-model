//! Passos 3.10 e 3.11: a exportação e o que a bloqueia.

use crate::{
    comum::{Pasta, recusou},
    versoes::{bola, ficha},
};
use motor::{
    Cena, arquivos,
    exportar::exportar,
    medida::{Fonte, Medida},
    plano::Plano,
    sessao::Sessao,
    trabalho::{Evento, Trabalho},
};
use serde_json::json;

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
