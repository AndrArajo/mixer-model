//! Item 9B.7: o trabalho que começa sem arquivo, e o que a figura vazia responde.

use crate::{
    comum::{Pasta, recusou},
    versoes::ficha,
};
use motor::{
    Cena,
    arquivos::{self, SEM_PECA},
    camadas::Config,
    plano::Plano,
    sessao::Sessao,
    trabalho::{Ficha, MAPA, Trabalho},
};
use serde_json::{Value, json};

fn vazio(p: &Pasta) -> Trabalho {
    let f = Ficha {
        entrada: String::new(),
        ..ficha()
    };
    Trabalho::criar_vazio(&p.0.join("t"), f, &Config::padrao()).unwrap()
}

fn plano(op: Value) -> Plano {
    Plano::ler(&json!({"operacoes": [op]})).unwrap()
}

#[test]
fn a_v00_nasce_sem_peca_e_diz_o_que_fazer() {
    let p = Pasta::nova("zero-v00");
    let t = vazio(&p);
    assert_eq!(t.estado.atual, "v00");
    assert!(!t.pasta.join(MAPA).exists() && t.avisos.is_empty());
    recusou(t.cena("v00"), SEM_PECA);
    assert!(t.cena_ou_vazia("v00").unwrap().objetos.is_empty());
    let a = t.arquivo("v00").unwrap();
    recusou(arquivos::ler(&a, None).map(|_| ()), SEM_PECA);
    recusou(Cena::default().peca("x"), SEM_PECA);
    // Arquivo de fora sem triângulo não é trabalho começado do zero.
    let ob = p.em("nada.stl");
    std::fs::write(&ob, [0_u8; 84]).unwrap();
    let e = arquivos::ler(ob.as_ref(), None).map(|_| ()).unwrap_err();
    assert!(!e.contains(SEM_PECA), "{e}");
}

#[test]
fn so_uma_peca_nova_comeca_e_o_resto_e_recusado() {
    let p = Pasta::nova("zero-comeca");
    let mut s = Sessao::abrir(vazio(&p)).unwrap();
    for op in [
        json!({"op": "suavizar"}),
        json!({"op": "escalar", "fator": 2}),
        json!({"op": "apagar_peca", "objeto": "x"}),
    ] {
        recusou(s.corrigir(&plano(op)).map(|_| ()), SEM_PECA);
    }
    let r = s.corrigir(&plano(json!({"op": "peca_formula", "nome": "base",
        "passos": [{"forma": {"tipo": "cilindro", "diametro": 60, "altura": 4}}]})));
    let r = r.unwrap();
    assert!(r.motivos.is_empty(), "{:?}", r.motivos);
    let m = &r.medidas[0].1.mudanca;
    assert_eq!(
        (m.maior_mm, m.tamanho_mm),
        (0.0, [[0.0; 3], [60.0, 60.0, 4.0]])
    );
    let v = s.gravar(None).unwrap();
    assert_eq!(v, "v01");
    // A única peça não se apaga, e desfazer volta ao vazio.
    let r = s
        .corrigir(&plano(json!({"op": "apagar_peca", "objeto": "base"})))
        .unwrap();
    assert!(r.motivos[0].contains("única peça"), "{:?}", r.motivos);
    let mut t = s.trabalho;
    t.desfazer().unwrap();
    assert!(Sessao::abrir(t).unwrap().cena().objetos.is_empty());
}
