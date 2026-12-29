//! Passo 5.11: a pilha de modificadores.

use crate::{
    comum::{Pasta, recusou},
    oficina::{caixa, fazer, perto, recusas},
    versoes::ficha,
};
use motor::{
    Cena, Modificador, arquivos, formas, operacoes::com_modificadores, plano::Plano,
    sessao::Sessao, trabalho::Trabalho,
};
use serde_json::{Value, json};

fn cubo() -> Cena {
    Cena::de("Cubo", formas::cubo(10.0))
}

fn mexe(c: &Cena, p: Value) -> Cena {
    fazer(c, "modificar", &p).unwrap()
}

fn com(c: &Cena, op: &str, p: Value) -> Cena {
    mexe(
        c,
        json!({"acao": "adicionar", "modificador": op, "parametros": p}),
    )
}

/// A altura da peça com os modificadores feitos.
fn alto(c: &Cena) -> f64 {
    caixa(&com_modificadores(c).unwrap(), 0)[1][2]
}

#[test]
fn a_ordem_vale_e_a_malha_guardada_nao_muda() {
    let c = com(&cubo(), "escalar", json!({"fator": 2, "centro": "origem"}));
    let c = com(&c, "puxar", json!({"vetor": [0, 0, 5]}));
    assert_eq!(c.objetos[0].malha, cubo().objetos[0].malha);
    assert_eq!(alto(&c), 25.0);
    let trocada = mexe(&c, json!({"acao": "mover", "qual": 2, "para": 1}));
    assert_eq!(alto(&trocada), 30.0);
    let sem = mexe(&c, json!({"acao": "desligar", "qual": 1}));
    assert_eq!(alto(&sem), 15.0);
    assert_eq!(alto(&mexe(&sem, json!({"acao": "ligar", "qual": 1}))), 25.0);
    let dobro = mexe(&c, json!({"acao": "duplicar", "qual": 1}));
    assert_eq!(
        (dobro.objetos[0].modificadores.len(), alto(&dobro)),
        (3, 45.0)
    );
    let outra = json!({"acao": "trocar", "qual": 2, "parametros": {"vetor": [0, 0, 1]}});
    assert_eq!(alto(&mexe(&c, outra)), 21.0);
    assert_eq!(alto(&mexe(&c, json!({"acao": "tirar", "qual": 1}))), 15.0);

    // Aplicar passa para a malha: até um deles, ou todos. O desligado fica na pilha.
    let um = mexe(&c, json!({"acao": "aplicar", "qual": 1}));
    assert_eq!(
        (
            um.objetos[0].modificadores.len(),
            um.objetos[0].malha.medir().maximo[2]
        ),
        (1, 20.0)
    );
    assert_eq!(alto(&um), 25.0);
    let todos = mexe(&sem, json!({"acao": "aplicar"}));
    assert_eq!(todos.objetos[0].modificadores.len(), 1);
    assert_eq!(todos.objetos[0].malha.medir().maximo[2], 15.0);
}

#[test]
fn a_pilha_recusa_o_que_nao_cabe_nela() {
    let c = com(&cubo(), "puxar", json!({"vetor": [0, 0, 5]}));
    let soma =
        |op: &str, p: Value| json!({"acao": "adicionar", "modificador": op, "parametros": p});
    recusas(
        &c,
        &[
            (
                "modificar",
                json!({"acao": "adicionar"}),
                "falta modificador",
            ),
            (
                "modificar",
                soma("voar", json!({})),
                "não conheço a operação voar",
            ),
            ("modificar", soma("puxar", json!({})), "falta vetor"),
            (
                "modificar",
                soma("duplicar", json!({})),
                "duplicar não pode ser modificador",
            ),
            (
                "modificar",
                soma("modificar", json!({"acao": "ligar"})),
                "não pode ser modificador",
            ),
            (
                "modificar",
                soma("espelhar_regiao", json!({"plano_x": 0})),
                "não pode ser modificador",
            ),
            (
                "modificar",
                soma("dar_espessura", json!({"mm": 0})),
                "fora do limite",
            ),
            ("modificar", json!({"acao": "ligar"}), "falta qual"),
            (
                "modificar",
                json!({"acao": "ligar", "qual": 2}),
                "qual = 2, e a pilha vai de 1 a 1",
            ),
            (
                "modificar",
                json!({"acao": "mover", "qual": 1, "para": 3}),
                "para = 3",
            ),
            // A conta que não dá certo aparece na hora, com o número dela.
            (
                "modificar",
                soma("preencher", json!({})),
                "Cubo, modificador 2 (preencher): não há borda aberta",
            ),
        ],
    );
    recusas(
        &cubo(),
        &[
            (
                "modificar",
                json!({"acao": "tirar", "qual": 1}),
                "a peça não tem modificadores",
            ),
            (
                "modificar",
                json!({"acao": "aplicar"}),
                "não tem modificador ligado",
            ),
        ],
    );
    let mut ruim = cubo();
    ruim.objetos[0].modificadores.push(Modificador {
        op: "voar".into(),
        parametros: json!({}),
        ligado: true,
    });
    recusou(com_modificadores(&ruim).map(drop), "modificador 1 (voar)");
}

#[test]
fn a_pilha_vai_no_arquivo_e_os_outros_formatos_a_levam_feita() {
    let p = Pasta::nova("pilha");
    let c = com(&cubo(), "escalar", json!({"fator": 2, "centro": "origem"}));
    let (m, o) = (p.0.join("a.mixer"), p.0.join("a.obj"));
    arquivos::gravar(&c, &m).unwrap();
    assert_eq!(arquivos::ler(&m, None).unwrap().cena, c);
    arquivos::gravar(&c, &o).unwrap();
    let lida = arquivos::ler(&o, None).unwrap().cena;
    assert_eq!(
        (alto(&lida), lida.objetos[0].modificadores.len()),
        (20.0, 0)
    );
}

#[test]
fn a_sessao_guarda_a_pilha_e_protege_a_peca() {
    let p = Pasta::nova("pilha-sessao");
    let t = Trabalho::criar(&p.0.join("t"), ficha(), &cubo()).unwrap();
    let mut s = Sessao::abrir(t).unwrap();
    let mut pede = |op: Value| -> Result<(), String> {
        let v = json!({"zona": "tudo", "operacoes": [op]});
        let r = s.corrigir(&Plano::ler(&v).unwrap())?;
        if r.motivos.is_empty() {
            Ok(())
        } else {
            Err(r.motivos.join("; "))
        }
    };
    pede(
        json!({"op": "modificar", "acao": "adicionar", "modificador": "escalar",
        "parametros": {"fator": 1.2, "centro": "origem"}}),
    )
    .unwrap();
    recusou(
        pede(json!({"op": "puxar", "vetor": [1, 0, 0]})),
        "Cubo tem modificadores ligados",
    );
    pede(json!({"op": "renomear", "nome": "Caixa"})).unwrap();
    let c = s.cena();
    assert_eq!(c.objetos[0].malha, cubo().objetos[0].malha);
    perto(
        caixa(&com_modificadores(c).unwrap(), 0)[1],
        [6.0, 6.0, 12.0],
    );
}

/// O plano fica com estes nomes para ele: um parâmetro igual nunca chegaria na operação.
#[test]
fn nenhum_parametro_tem_nome_que_e_do_plano() {
    for c in motor::contrato::Registro::default().contratos() {
        for do_plano in ["op", "objeto", "zona", "espera"] {
            assert!(
                c.parametros["properties"].get(do_plano).is_none(),
                "{}.{do_plano}",
                c.nome
            );
        }
    }
}

/// Uma peça que já tem parede fina pode ser repetida e espelhada: a cópia é comparada com
/// o original, e não com o que havia perto. Afinar de verdade continua recusado.
#[test]
fn a_copia_de_parede_fina_nao_e_afinar() {
    let p = Pasta::nova("pilha-copia");
    let mut chapa = formas::cubo(20.0);
    chapa.posicoes.iter_mut().for_each(|p| p[0] *= 0.03);
    let mut grosso = formas::cubo(20.0);
    grosso.posicoes.iter_mut().for_each(|p| p[0] += 30.0);
    let c = Cena::de("Par", formas::juntar(&[chapa, grosso]));
    let t = Trabalho::criar(&p.0.join("t"), ficha(), &c).unwrap();
    let mut s = Sessao::abrir(t).unwrap();
    let mut pede = |op: Value| {
        let v = json!({"zona": "tudo", "operacoes": [op]});
        s.corrigir(&Plano::ler(&v).unwrap())
            .unwrap()
            .motivos
            .join("; ")
    };
    let repetir = json!({"vezes": 3, "passo": [30, 0, 40]});
    assert_eq!(
        pede(
            json!({"op": "modificar", "acao": "adicionar", "modificador": "repetir", "parametros": repetir})
        ),
        ""
    );
    let espelho = json!({"plano_x": 200});
    assert_eq!(
        pede(
            json!({"op": "modificar", "acao": "adicionar", "modificador": "espelho", "parametros": espelho})
        ),
        ""
    );
    assert_eq!(
        pede(json!({"op": "modificar", "acao": "desligar", "qual": 1})),
        ""
    );
    assert_eq!(
        pede(json!({"op": "modificar", "acao": "ligar", "qual": 1})),
        ""
    );
    assert_eq!(pede(json!({"op": "modificar", "acao": "aplicar"})), "");
    let m = pede(json!({"op": "escalar", "fator": [0.05, 1, 1]}));
    assert!(m.contains("afinou a parede"), "{m}");
}
