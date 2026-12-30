//! Abrir a figura de um arquivo ou de uma pasta de versão, só com o que está visível, e guardar a
//! análise dela até a figura mudar.

use crate::{
    figura::{Figura, analise_de, arquivo_de_regioes, nao_existe, pasta_da_analise},
    testes::{
        bola,
        comum::{Pasta, gravar_versao},
        gravar, recusa, tres_pecas,
    },
};
use motor::{
    Cena, formas,
    regiao::{Forma, Regiao, Regioes, gravar_regioes},
};
use std::{fs, path::Path};

#[test]
fn abre_so_o_que_esta_visivel_e_no_lugar() {
    let p = Pasta::nova("figura-abrir");
    let a = gravar(&p, "f.mixer", &tres_pecas());
    let nomes = |pecas: Option<&str>| -> Vec<String> {
        let f = Figura::abrir(&a, pecas).unwrap();
        f.cena.objetos.iter().map(|o| o.nome.clone()).collect()
    };
    assert_eq!(nomes(None), ["Figura.corpo", "Figura.braco"]);
    assert_eq!(nomes(Some("braco")), ["Figura.braco"]);
    assert_eq!(
        nomes(Some("Figura.braco, corpo")),
        ["Figura.corpo", "Figura.braco"]
    );
    let f = Figura::abrir(&a, Some("braco")).unwrap();
    let m = f.cena.objetos[0].malha.medir();
    assert!(
        (m.minimo[0] - 25.0).abs() < 0.1,
        "a peça já vem no lugar: {m:?}"
    );

    recusa(
        Figura::abrir(&a, Some("perna")),
        "Existem: Figura.corpo, Figura.braco",
    );
    recusa(Figura::abrir(&a, Some("raco")), "não há peça raco");
    recusa(Figura::abrir(&a, Some("guia")), "não há peça guia");
    recusa(Figura::abrir(&p.em("nada.mixer"), None), "nada.mixer");
    let mut c = Cena::de("x", formas::cubo(1.0));
    c.objetos[0].visivel = false;
    recusa(
        Figura::abrir(&gravar(&p, "e.mixer", &c), None),
        "nenhuma peça visível",
    );
    // Aviso do leitor não impede de abrir.
    let obj = p.com(
        "q.obj",
        "mtllib sumiu.mtl\nv 0 0 0\nv 1 0 0\nv 1 2 0\nf 1 2 3\n",
    );
    assert!(Figura::abrir(obj.to_str().unwrap(), None).is_ok());
}

#[test]
fn arquivos_ao_lado_da_figura() {
    assert_eq!(
        arquivo_de_regioes("a/b/f.mixer", None),
        Path::new("a/b/regioes.json")
    );
    assert_eq!(
        arquivo_de_regioes("a/b/f.mixer", Some("r.json")),
        Path::new("r.json")
    );
    assert_eq!(
        arquivo_de_regioes("f.mixer", None),
        Path::new("regioes.json")
    );
    assert_eq!(pasta_da_analise("a/f.mixer"), Path::new("a/analise/f"));
    assert_eq!(pasta_da_analise("a/f_v01"), Path::new("a/analise/f_v01"));
}

#[test]
fn regiao_pelo_nome() {
    let p = Pasta::nova("figura-regiao");
    let f = Figura::abrir(&gravar(&p, "f.mixer", &bola(10.0)), None).unwrap();
    recusa(f.regiao("topo", None), "Existem: nenhuma");
    let mut todas = Regioes::new();
    let esfera = |z, raio| {
        Regiao::nova(Forma::Esfera {
            centro: [0.0, 0.0, z],
            raio,
        })
    };
    let mut topo = esfera(20.0, 4.0);
    // Criada com outro tamanho: acha do mesmo jeito, e avisa.
    let mut t = topo.achar(&f.cena).unwrap().tamanho;
    t.area_mm2 *= 3.0;
    topo.criada_com = Some(t);
    todas.insert("topo".into(), topo);
    todas.insert("longe".into(), esfera(90.0, 1.0));
    let onde = p.0.join("regioes.json");
    gravar_regioes(&onde, &todas).unwrap();
    let (_, s) = f.regiao("topo", None).unwrap();
    assert!(s.aviso.is_some() && s.tamanho.vertices > 10);
    recusa(f.regiao("longe", None), "região longe: a área não pegou");
    recusa(
        f.regiao("base", Some(onde.to_str().unwrap())),
        "Existem: longe, topo",
    );
    assert!(nao_existe("x", &Regioes::new(), &onde).ends_with("Existem: nenhuma"));
}

#[test]
fn analise_guardada_vale_ate_a_figura_mudar() {
    let p = Pasta::nova("figura-analise");
    let a = gravar(&p, "f.mixer", &bola(10.0));
    let primeira = analise_de(&a, "fdm").unwrap();
    assert!(primeira.nova.is_some());
    assert_eq!(primeira.guardada_em, p.0.join("analise/f/analise_fdm.json"));
    let segunda = analise_de(&a, "fdm").unwrap();
    assert!(segunda.nova.is_none(), "não fez a conta de novo");
    assert_eq!(primeira.relatorio, segunda.relatorio);
    // Cada perfil tem a sua.
    assert!(analise_de(&a, "fdm_bico02_petg").unwrap().nova.is_some());
    recusa(analise_de(&a, "resina"), "não conheço o perfil");

    // Outra figura com o mesmo nome, e análise estragada: faz de novo.
    fs::remove_file(&a).unwrap();
    gravar(&p, "f.mixer", &bola(9.0));
    assert!(analise_de(&a, "fdm").unwrap().nova.is_some());
    fs::write(&primeira.guardada_em, "{").unwrap();
    assert!(analise_de(&a, "fdm").unwrap().nova.is_some());
    recusa(analise_de(&p.em("nada.mixer"), "fdm"), "nada.mixer");
}

#[test]
fn pasta_de_versao_tambem_guarda_analise() {
    let p = Pasta::nova("figura-versao");
    let v = gravar_versao(&p.0, "a_v01", &bola(10.0));
    let v = v.to_str().unwrap();
    assert!(analise_de(v, "fdm").unwrap().nova.is_some());
    assert!(analise_de(v, "fdm").unwrap().nova.is_none());
    gravar_versao(&p.0, "a_v01", &bola(9.9));
    assert!(analise_de(v, "fdm").unwrap().nova.is_some());
}

#[test]
fn sem_lugar_para_guardar_e_erro() {
    let p = Pasta::nova("figura-sem-lugar");
    let a = gravar(&p, "f.mixer", &Cena::de("x", formas::cubo(20.0)));
    // Um arquivo ocupa o nome da pasta.
    p.com("analise", "");
    recusa(analise_de(&a, "fdm"), "analise_fdm.json");
}
