//! O que a peça por fórmula recusa, e o que ela diz: cada pedido errado, direto na operação.

use crate::comum::{consta, recusou};
use glam::{DMat3, DVec3};
use motor::{
    Arvore, Cena, Malha, Objeto,
    camadas::Config,
    contrato::{Dado, Registro, Uso},
    formas,
    obra::Obra,
    sessao::Proposta,
    solidos::{Conta, combinar},
    zona::Zona,
};
use serde_json::{Value, json};

fn fazer(cena: &mut Cena, mut op: Value) -> Result<(), String> {
    let nome = op.as_object_mut().unwrap().remove("op").unwrap();
    let uso = Uso::novo(&Config::padrao(), "fdm").unwrap();
    let alvo: Vec<usize> = (0..cena.objetos.len()).collect();
    let r = Registro::default();
    r.chamar_com(nome.as_str().unwrap(), &op, &uso)?
        .aplicar(cena, &alvo)
}

/// Pede, e precisa ser recusado com estas palavras, sem mudar nada.
#[track_caller]
fn negado(cena: &Cena, op: Value, diz: &str) {
    recusou(fazer(&mut cena.clone(), op), diz);
}

fn bola() -> Cena {
    Cena::de("Figura", formas::esfera([0.0, 0.0, 20.0], 20.0, 5))
}

/// Um círculo deitado no alto da bola, com o que o teste troca.
fn no_alto(muda: &Value) -> Value {
    let mut p = json!({"nome": "c", "faz": "tirar", "forma": {"tipo": "na_pele",
        "curva": {"circulo": 6}, "largura": 0.6, "profundidade": 0.3,
        "centro": [0, 0, 40], "normal": [0, 0, 1]}});
    for (k, v) in muda.as_object().unwrap() {
        let onde = if p["forma"].get(k).is_some() || k == "cor" {
            &mut p["forma"]
        } else {
            &mut p
        };
        onde[k] = v.clone();
    }
    json!({"op": "juntar_formula", "peca": "Figura", "passos": [p]})
}

#[test]
fn o_contorno_mal_pedido_diz_o_que_falta() {
    let c = bola();
    fazer(&mut c.clone(), no_alto(&json!({}))).unwrap();
    for (muda, diz) in [
        (json!({"cor": [1, 0, 0, 1]}), "pintura não tem profundidade"),
        (json!({"profundidade": null}), "diga a profundidade"),
        (
            json!({"faz": "cruzar"}),
            "use tirar para sulco e unir para relevo",
        ),
        (
            json!({"repetir": {"vezes": 2, "gira": 90}}),
            "não se repete",
        ),
        (json!({"giro": [10, 0, 0]}), "o giro é só em Z"),
        (json!({"posicao": [0, 0, 2]}), "a posição só em X e Y"),
        (json!({"centro": [0, 0, 90]}), "não há pele em"),
        (json!({"normal": [0, 0, 0]}), "a normal não pode ser 0,0,0"),
        (
            json!({"curva": {"circulo": 44}}),
            "a pele dobra demais ou acaba perto de",
        ),
        (json!({"curva": {"circulo": 39}}), "a pele dobra demais"),
    ] {
        negado(&c, no_alto(&muda), diz);
    }
}

/// Um bloco com um vinco de 90 graus no alto, ao longo de Y.
fn com_vinco() -> Cena {
    let bloco = Obra::de(&formas::caixa(30.0, 30.0, 20.0));
    let mut cunha = formas::caixa(20.0, 60.0, 20.0);
    let gira = DMat3::from_rotation_y(45f64.to_radians());
    for p in &mut cunha.posicoes {
        let q = gira * (DVec3::from(p.map(f64::from)) - DVec3::Z * 10.0);
        *p = (q + DVec3::Z * (15.0 + 200f64.sqrt())).as_vec3().to_array();
    }
    let mut o = combinar(&bloco, &Obra::de(&cunha), Conta::Subtrair)
        .unwrap()
        .obra;
    o.compactar();
    Cena::de("Figura", o.malha())
}

/// No fundo de um vinco, o relevo não tem uma altura certa.
#[test]
fn relevo_dentro_de_um_vinco_e_recusado_com_o_lugar() {
    let muda = json!({"faz": "unir", "centro": [0, 0, 15], "curva": {"circulo": 4},
                      "profundidade": 1.0, "largura": 1.0});
    negado(
        &com_vinco(),
        no_alto(&muda),
        "Alise ali antes, ou diminua a profundidade",
    );
}

fn aspera(tremor: f32) -> Cena {
    let mut c = Cena::de("Figura", formas::esfera([0.0, 0.0, 20.0], 20.0, 6));
    for (i, p) in c.objetos[0].malha.posicoes.iter_mut().enumerate() {
        let k = 1.0 + (i * 7919 % 101) as f32 / 101.0 * tremor / 20.0;
        *p = [p[0] * k, p[1] * k, 20.0 + (p[2] - 20.0) * k];
    }
    c
}

/// Pele bem áspera: as direções do fundo se cruzam, e o motor as alisa só ali.
#[test]
fn em_pele_aspera_o_fundo_sai_inteiro() {
    let c = aspera(0.09);
    let arvore = Arvore::nova(&c.objetos[0].malha);
    for (largura, fundo) in [(0.6, 0.9), (0.15, 0.3)] {
        let mut n = c.clone();
        let muda = json!({"largura": largura, "profundidade": fundo, "centro": [0, 0, 40]});
        fazer(&mut n, no_alto(&muda)).unwrap();
        let m: &Malha = &n.objetos[0].malha;
        let longe = |p: &[f32; 3]| {
            let p = DVec3::from(p.map(f64::from));
            arvore.mais_perto(p, 5.0).unwrap().distancia
        };
        let l: Vec<f64> = m
            .posicoes
            .iter()
            .map(longe)
            .filter(|d| *d > fundo * 0.3)
            .collect();
        assert!(l.len() > 100);
        assert!(l.iter().all(|d| (d - fundo).abs() < 0.02));
    }
}

fn cubo() -> Cena {
    Cena::de("Figura", formas::cubo(20.0))
}

fn pino(muda: Value) -> Value {
    let mut p = json!({"op": "juntar_formula", "peca": "Figura", "medidas": {"d": 4},
        "passos": [{"forma": {"tipo": "cilindro", "diametro": "d", "altura": 4}, "posicao": [0, 0, 18]}]});
    for (k, v) in muda.as_object().unwrap() {
        p[k] = v.clone();
    }
    p
}

#[test]
fn juntar_mais_partes_confere_nome_medida_e_lugar() {
    let mut c = cubo();
    // Parte sem nome ganha um, e o próximo não repete.
    fazer(&mut c, pino(json!({}))).unwrap();
    fazer(&mut c, pino(json!({}))).unwrap();
    let nomes: Vec<String> = (c.objetos[0].formula.as_ref().unwrap().passos.iter())
        .map(|p| p.nome.clone())
        .collect();
    assert_eq!(nomes, ["parte 1", "parte 2"]);
    negado(
        &c,
        pino(json!({"medidas": {"d": 5}})),
        "já tem a medida d com outro valor",
    );
    // O que cruza muda a peça toda.
    let corte = json!([{"nome": "corte", "faz": "cruzar",
        "forma": {"tipo": "caixa", "lados": [10, 10, 30]}}]);
    fazer(&mut c, pino(json!({"passos": corte}))).unwrap();
    assert!(c.objetos[0].malha.medir().maximo[0] < 5.01);
    c.objetos[0].posicao = [0.0, 0.0, 3.0];
    negado(
        &c,
        pino(json!({})),
        "saiu do lugar em que a fórmula dela foi feita",
    );
}

#[test]
fn trocar_e_esculpir_dizem_o_que_nao_ha() {
    let troca = json!({"op": "trocar_medida", "medidas": {"d": 3}});
    negado(
        &cubo(),
        troca.clone(),
        "a cena não tem nenhuma peça por fórmula",
    );
    let mut c = cubo();
    fazer(&mut c, pino(json!({}))).unwrap();
    let com = |k: &str, v: Value| {
        let mut t = troca.clone();
        t[k] = v;
        t
    };
    negado(
        &c,
        com("medidas", json!({"x": 3})),
        "nenhuma peça tem essas medidas. Por fórmula: Figura",
    );
    let nomeada = json!({"op": "trocar_medida", "peca": "Figura", "confirmar": ["x"]});
    negado(&c, nomeada, "não tem a medida x");
    let mut so = Cena::default();
    let corpo = json!({"op": "peca_formula", "nome": "base",
        "passos": [{"nome": "corpo", "forma": {"tipo": "caixa", "lados": [9, 9, 9]}}]});
    fazer(&mut so, corpo).unwrap();
    negado(
        &so,
        json!({"op": "esculpir_casca", "peca": "base"}),
        "use virar_malha",
    );
}

/// Quem mexe na escala ou deixa um pedaço com a fórmula do todo é pego depois da operação.
#[test]
fn escala_e_pedaco_nao_ficam_com_a_formula() {
    use crate::pedir::Balcao;
    let mut b = Balcao::com(
        crate::comum::Pasta::nova("formula-pedaco"),
        &cubo(),
        &Config::padrao(),
        &Default::default(),
    );
    b.certo(
        json!({"pedido": "construir", "peca": "base", "forma": "cilindro",
                   "diametro": 20, "altura": 8, "x": 60}),
    );
    let mut cena = b.s.cena().clone();
    let i = cena.peca("base").unwrap();
    let mut outra: Objeto = cena.objetos[i].clone();
    outra.nome = "pedaço".into();
    outra.malha = formas::cubo(5.0);
    let proposta = |cena: Cena| Proposta {
        nome: "edição à mão".into(),
        cena,
        zona: Zona::Tudo,
        margem: 1.0,
        altera: vec![Dado::Forma, Dado::Triangulos, Dado::Pecas, Dado::Arranjo],
        mudanca_max_mm: 100.0,
        pedido: json!({}),
        plugin: None,
    };
    cena.objetos[i].escala = [1.1; 3];
    let r = b.s.propor(proposta(cena.clone())).unwrap();
    consta(&r.motivos, "mudar a escala tira as medidas");
    cena.objetos[i].escala = [1.0; 3];
    cena.objetos.push(outra);
    let r = b.s.propor(proposta(cena)).unwrap();
    consta(
        &r.avisos,
        "pedaço: saiu de uma peça por fórmula e virou malha",
    );
}

#[test]
fn nome_em_branco_na_operacao_e_recusado() {
    let c = bola();
    let p = |n: &str| json!([{"nome": n, "forma": {"tipo": "esfera", "raio": 21}, "posicao": [0, 0, 20]}]);
    for n in ["", " "] {
        negado(
            &c,
            json!({"op": "peca_formula", "nome": n, "passos": p("a")}),
            "\"nome\": \"base\"",
        );
    }
    let branco = "passos[0].nome está em branco";
    negado(
        &c,
        json!({"op": "peca_formula", "nome": "x", "passos": p(" ")}),
        branco,
    );
    negado(
        &c,
        json!({"op": "juntar_formula", "peca": "Figura", "passos": p(" ")}),
        branco,
    );
    // Sem nome a parte ganha um, como antes.
    for op in [
        json!({"op": "peca_formula", "nome": "x", "passos": p("")}),
        json!({"op": "juntar_formula", "peca": "Figura", "passos": p("")}),
    ] {
        fazer(&mut c.clone(), op).unwrap();
    }
}
