//! O comando `fechar-local`: fecha perto de um ponto, mede e pergunta quando falta dado.

use crate::{
    fechar::fechar_local,
    testes::{comum::Pasta, curta, diz, gravar, mover, recusa},
    trabalho::{novo, olhar},
};
use motor::{
    Arvore, Cena, Malha, Objeto, Vizinhanca, arquivos, contrato::Registro, defeitos::cruzamentos,
    formas,
};
use serde_json::json;

/// Duas placas de 10 x 10 x 4 com um vão de 0,4 mm entre elas.
fn placas() -> Malha {
    let cima = mover(formas::caixa(10.0, 10.0, 4.0), [0.0, 0.0, 4.4]);
    formas::juntar(&[formas::caixa(10.0, 10.0, 4.0), cima])
}

fn trabalho(p: &Pasta, cena: &Cena) -> String {
    let mut cena = cena.clone();
    let cortar = Registro::default();
    let cortar = cortar.chamar("subdividir", &json!({"vezes": 4})).unwrap();
    cortar.aplicar(&mut cena, &[0]).unwrap();
    let cena = &cena;
    let a = gravar(p, "a.mixer", cena);
    let t = p.em("vao");
    novo(&[&a, "--nome", &t], None).unwrap();
    t
}

#[test]
fn fecha_so_perto_do_ponto_e_grava_a_versao() {
    let p = Pasta::nova("fechar");
    let t = trabalho(&p, &Cena::de("Placas", placas()));
    let onde = ["--centro", "0,0,4.2", "--raio", "2"];
    // Sem --g, diz quanto mede e não mexe em nada.
    let mut args = vec![t.as_str()];
    args.extend(onde);
    recusa(fechar_local(&args), "o vão aí vai de 0.40 a 0.40 mm");
    assert_eq!(olhar(&t).unwrap().1, "v00");

    args.extend(["--g", "0.25", "--rotulo", "fechado"]);
    let r = fechar_local(&args).unwrap();
    curta(&r);
    diz(&r, &["fechar_sdf", "veredito: aceita", "v00 → v01"]);
    let (t, v) = olhar(&t).unwrap();
    assert_eq!(t.versao("v01").unwrap().rotulo, "fechado");
    let c = arquivos::ler(&t.arquivo(&v).unwrap(), None).unwrap().cena;
    let m = &c.objetos[0].malha;
    let a = Arvore::nova(m);
    assert!(a.dentro([0.0, 0.0, 4.2].into()) && !a.dentro([4.0, 4.0, 4.2].into()));
    assert!(Vizinhanca::nova(m).arestas().iter().all(|a| !a.e_borda()));
    assert!(cruzamentos(&a).is_empty());
}

#[test]
fn pergunta_ou_recusa_quando_nao_sabe() {
    let p = Pasta::nova("fechar-recusa");
    let mut c = Cena::de("Placas", placas());
    let bola = formas::esfera([0.0, 0.0, 4.2], 1.5, 2);
    c.objetos.push(Objeto::novo("Bola", bola));
    let t = trabalho(&p, &c);
    let faz = |mais: &[&str]| {
        let mut l = vec![t.as_str()];
        l.extend(mais);
        fechar_local(&l)
    };
    recusa(faz(&[]), "uso: mixer fechar-local");
    recusa(
        faz(&["--centro", "0,0,4.2", "--raio", "0"]),
        "entre 0,1 e 100",
    );
    recusa(
        faz(&["--centro", "0,0,4.2", "--raio", "2"]),
        "mais de uma peça passa por aí: diga --peca. São: Placas, Bola",
    );
    recusa(
        faz(&["--centro", "0,0,90", "--raio", "2"]),
        "nenhuma peça passa",
    );
    let na = |x: &'static str, mais: &[&'static str]| {
        let mut l = vec!["--centro", x, "--raio", "2"];
        l.extend(mais);
        faz(&l)
    };
    recusa(na("0,0,4.2", &["--peca", "Asa"]), "não há a peça Asa");
    // No meio da placa não há vão nenhum.
    recusa(na("0,0,-1", &[]), "não vi vão aí");
    // O vão de 0,4 não fecha com 0,1: nada muda e nada é gravado.
    let r = na("0,0,4.2", &["--peca", "Placas", "--g", "0.1"]);
    recusa(r, "nenhum vão de até 0.2 mm");
    assert_eq!(olhar(&t).unwrap().1, "v00");
}
