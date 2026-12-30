//! Itens 8.19, 8.21, 8.55, 8.57 e 8.83: a linha vira JSON e o JSON vira linha, sem perder
//! nada, com qualquer combinação dos pedaços dela.

use crate::comum::{consta, recusou};
use motor::{
    contrato::{Registro, Uso},
    linha::{CAMPOS, Campo, Condicao, Conta, Linha, Medida, Nomes},
    medida::Medidas,
};
use serde_json::{Value, json};

fn ler(t: &str) -> Linha {
    Linha::ler(t, &Registro::default()).unwrap_or_else(|e| panic!("{t}\n{e}"))
}

/// A linha dá este JSON, o JSON dá a mesma linha, e a escrita volta igual.
#[track_caller]
fn vale(t: &str, v: Value) {
    let r = Registro::default();
    let l = ler(t);
    assert_eq!(l.em_json(), v, "{t}");
    assert_eq!(Linha::de_json(&v).unwrap(), l, "{t}");
    assert_eq!(l.escrever(&r), t);
}

#[track_caller]
fn nega(t: &str, diz: &str) {
    recusou(Linha::ler(t, &Registro::default()), diz);
}

fn nomes() -> Nomes {
    let m: Medidas = serde_json::from_value(json!({
        "Furo de cima": {"valor_mm": 31.9, "fonte": "medida", "confirmada": true,
                         "encaixe": false, "nota": "", "em": ""}
    }))
    .unwrap();
    Nomes::novos(&Uso::padrao().unwrap(), &m)
}

#[test]
fn o_pedido_simples_vira_o_json_de_sempre() {
    vale(
        "em \"capa\": engrossar ate=1.6",
        json!({"pedido": "engrossar", "em": "capa", "ate": 1.6}),
    );
    vale(
        "em \"cabeça\": separar folga=0.2 nome=Figura.cabeca",
        json!({"pedido": "separar", "em": "cabeça", "nome": "Figura.cabeca", "folga": 0.2}),
    );
    vale(
        "consertar P1 P3",
        json!({"pedido": "consertar", "quais": ["P1", "P3"]}),
    );
    vale(
        "unir Figura.a Figura.b",
        json!({"pedido": "unir", "pecas": ["Figura.a", "Figura.b"]}),
    );
    vale(
        "em bola 1,2.5,-3 raio 7: alisar",
        json!({"pedido": "alisar", "em": {"tipo": "esfera", "centro": [1.0, 2.5, -3.0], "raio": 7.0}}),
    );
    vale(
        "preparar altura=120",
        json!({"pedido": "preparar", "altura": 120}),
    );
}

#[test]
fn as_operacoes_viram_o_plano_de_sempre() {
    vale(
        "em \"manga\": suavizar iteracoes=5",
        json!({"zona": {"area": "manga"}, "operacoes": [{"op": "suavizar", "iteracoes": 5}]}),
    );
    // O mesmo nome nos dois níveis: sozinho é o pedido.
    vale(
        "em tudo: operação engrossar minimo_mm=1.2",
        json!({"zona": "tudo", "operacoes": [{"op": "engrossar", "minimo_mm": 1.2}]}),
    );
    vale(
        "em \"a\" (1 pedaço, até 40 mm): suavizar; em região \"b\": subdividir; sem área: trazer \
         arquivo=casos/x-1.glb",
        json!({"operacoes": [
            {"op": "suavizar", "zona": {"area": "a"}, "espera": "1 pedaço, até 40 mm"},
            {"op": "subdividir", "zona": {"regiao": "b"}},
            {"op": "trazer", "arquivo": "casos/x-1.glb"}]}),
    );
    vale(
        "em caixa 0,0,0 até 1,2,3: escalar fator=1.1 aceitando parede \"é enfeite\" usando \
         perfil=petg porque \"ficou \\\"áspera\\\"\" guardando {\"rotulo\":\"v2\"}",
        json!({"zona": {"tipo": "caixa", "min": [0.0, 0.0, 0.0], "max": [1.0, 2.0, 3.0]},
               "operacoes": [{"op": "escalar", "fator": 1.1}], "aceitar": {"parede": "é enfeite"},
               "perfil": "petg", "descricao": "ficou \"áspera\"", "rotulo": "v2"}),
    );
}

#[test]
fn o_que_nao_cabia_vai_em_passos() {
    vale(
        "simular em partes onde parede < 0.8 e não em \"rosto\": engrossar ate=1.2; em \"capa\": \
         operação alisar; consertar seguros com imagem",
        json!({"simular": true, "imagem": true, "passos": [
            {"pedido": "engrossar", "em": {"partes": true},
             "condicao": "parede < 0.8 e não em \"rosto\"", "ate": 1.2},
            {"op": "alisar", "zona": {"area": "capa"}},
            {"pedido": "consertar", "em": "capa", "quais": ["seguros"]}]}),
    );
    // A espera do plano inteiro soma com a do passo.
    let l = Linha::de_json(&json!({"zona": "tudo", "espera": "1 pedaço", "operacoes": [
        {"op": "a"}, {"op": "b", "espera": "até 3 mm"}]}))
    .unwrap();
    let e: Vec<_> = l
        .passos
        .iter()
        .map(|p| p.lugar.as_ref().unwrap().espera.clone())
        .collect();
    assert_eq!(
        e,
        [Some("1 pedaço".into()), Some("1 pedaço, até 3 mm".into())]
    );
}

#[test]
fn escreve_de_varios_jeitos() {
    // Maiúscula, acento e aspas do celular não importam.
    let l = ler("EM “capa”: engrossar ate=1.6;");
    assert_eq!(l, ler("em \"capa\": engrossar ate=1.6"));
    let c = |t: &str| ler(&format!("sem area: x {t}")).passos[0].campos.clone();
    assert_eq!(
        json!(c("a=sim b=não c=nulo d=nao")),
        json!({"a": true, "b": false, "c": null, "d": false})
    );
    assert_eq!(
        json!(c("a=\"sim\" b=1,2,z c=[1] d={\"e\":1}")),
        json!({"a": "sim", "b": [1, 2, "z"], "c": [1], "d": {"e": 1}})
    );
    assert_eq!(
        json!(c("a=1.6 mm b=1.6mm mm=3 c=-2 d=1e-7")),
        json!({"a": "1.6 mm", "b": "1.6mm", "mm": 3, "c": -2, "d": 1e-7})
    );
    assert_eq!(
        json!(c("a=p+0.4 b=(p - 1 mm)*-2 c=1 -2 com=x")),
        json!({"a": "p + 0.4", "b": "(p - 1) * -2", "c": "1 - 2", "com": "x"})
    );
    assert_eq!(
        json!(c("{\"campo estranho\": 1} y=2")),
        json!({"campo estranho": 1, "y": 2})
    );
    assert_eq!(
        ler("consertar P1, P3").em_json()["quais"],
        json!(["P1", "P3"])
    );
    assert_eq!(ler("em \" tudo \": alisar").em_json()["em"], "tudo");
    assert_eq!(
        ler("em {\"centro\": [1,2,3], \"raio\": 4}: alisar"),
        ler("em bola 1,2,3 raio 4 mm: alisar")
    );
    assert_eq!(
        ler("em \"a\" (\"só a (mão)\"): alisar").passos[0]
            .lugar
            .as_ref()
            .unwrap()
            .espera
            .as_deref(),
        Some("só a (mão)")
    );
}

#[test]
fn a_escrita_errada_diz_o_que_caberia() {
    for (t, diz) in [
        ("", "a linha está vazia"),
        ("em capa: alisar", "a área vai entre aspas: em \"capa\""),
        ("em \" \": alisar", "a área está vazia"),
        ("em partes: alisar", "`em partes` pede uma condição"),
        ("em : alisar", "depois de `em` vai a área"),
        ("em região x: alisar", "nome dela entre aspas"),
        ("em bola 1,2,3: alisar", "faltou o raio"),
        ("em bola 1,2: alisar", "entre os três números"),
        ("em bola a: alisar", "esperava um número"),
        ("em caixa 1,2,3: alisar", "faltou o outro canto"),
        ("em {\"x\": 1}: alisar", "não entendi a zona"),
        ("em \"a\" alisar", "faltou `:` depois da área"),
        ("em \"a\" (1 pedaço: alisar", "faltou fechar o parêntese"),
        ("em \"a\" (): alisar", "está vazia"),
        ("em \"a: alisar", "faltou fechar as aspas"),
        ("em “a: alisar", "faltou fechar as aspas"),
        ("em \"a\\q\": alisar", "não entendi o texto"),
        ("em \"a\": x b={1", "não entendi o JSON"),
        ("em \"a\": alisar \"b\"", "A área vai antes"),
        ("em \"a\": alisar 3", "use campo=valor"),
        ("em \"a\":", "esperava uma ação"),
        ("em \"a\": alisar vezes=1 vezes=2", "vezes está duas vezes"),
        ("em \"a\": alisar vezes=;", "esperava um valor"),
        ("em \"a\": alisar ! x", "não entendi"),
        ("em \"a\": unir b c", "já diz em que mexe"),
        ("sem capa: alisar", "depois de `sem` vai `área:`"),
        ("sem área alisar", "faltou `:`"),
        ("em \"a\": alisar com fé", "depois de `com` vai `imagem`"),
        ("em \"a\": alisar com imagem com imagem", "duas vezes"),
        ("em \"a\": alisar porque sim", "motivo entre aspas"),
        ("em \"a\": alisar usando petg", "perfil=NOME"),
        ("em \"a\": alisar usando perfil=3", "o perfil é um nome"),
        ("em \"a\": alisar aceitando parede", "falta o motivo"),
        ("em \"a\": alisar aceitando \"x\"", "o que se aceita"),
        ("em \"a\": alisar guardando x", "em JSON"),
        (
            "em \"a\": alisar guardando {\"zona\": 1}",
            "zona se escreve na linha",
        ),
        (
            "em \"a\": alisar porque \"x\"; alisar",
            "vão uma vez só, no fim",
        ),
        ("em \"a\": alisar porque \"x\" sim", "Depois da ação vai"),
    ] {
        nega(t, diz);
    }
    for (v, diz) in [
        (json!("x"), "grupo de campos"),
        (json!({"passos": []}), "nenhum passo"),
        (json!({"passos": 1}), "uma lista"),
        (json!({"passos": [1]}), "cada passo"),
        (json!({"em": "a"}), "sem o campo op nem pedido"),
        (json!({"pedido": 1}), "pedido precisa ser um texto"),
        (json!({"pedido": "alisar", "em": 1}), "não entendi a área"),
        (
            json!({"pedido": "alisar", "condicao": "parede < 1"}),
            "não tem nenhuma",
        ),
        (
            json!({"espera": "x", "operacoes": [{"op": "a"}]}),
            "mas não a zona",
        ),
        (
            json!({"simular": 1, "passos": [{"op": "a"}]}),
            "true ou false",
        ),
        (
            json!({"aceitar": {"x": "y"}, "passos": [{"op": "a"}]}),
            "só vale para a parede",
        ),
    ] {
        recusou(Linha::de_json(&v), diz);
    }
}

/// Uma parte de mentira.
struct Falsa;

impl Medida for Falsa {
    fn numero(&self, c: &Campo) -> Result<f64, String> {
        Ok(match c.nome {
            "parede" => 0.8,
            "furos" => 2.0,
            _ => 10.0,
        })
    }
    fn texto(&self, _: &Campo) -> String {
        "braço > Mão direita".into()
    }
    fn em(&self, a: &str) -> Result<bool, String> {
        match a {
            "erro" => Err("não achei".into()),
            a => Ok(a == "rosto"),
        }
    }
}

#[test]
fn a_condicao_tem_ordem_e_unidade() {
    let vale = |t: &str| {
        let c = Condicao::ler(t).unwrap_or_else(|e| panic!("{t}: {e}"));
        assert_eq!(Condicao::ler(&c.to_string()).unwrap(), c, "{t} virou {c}");
        c.vale(&Falsa, &|n| nomes().valor(n)).unwrap()
    };
    for t in [
        "parede <= 0.8",
        "parede >= 0.8 mm",
        "parede = 0.8mm",
        "parede < 0.4 + 0.5",
        "PAREDE entre 0.8 e 1.2",
        "área != 3 mm2",
        "furos > 0 e não parede < 0.8",
        "furos > 9 e furos > 9 ou parede < 1",
        "não (furos > 9 e parede < 1)",
        "não não em \"rosto\"",
        "nome = \"mao direita\"",
        "nome = \"braço > mão direita\"",
        "nome é um de \"pé\", \"mão direita\"",
        "nome e uma de \"mão direita\"",
        "nome != \"braço\"",
        "(em \"rosto\" ou furos = 0) e parede > 0.1",
    ] {
        assert!(vale(t), "{t}");
    }
    for t in [
        "parede < 0.8",
        "parede > 0.8",
        "furos > 9 e (furos > 9 ou parede < 1)",
        "em \"pé\"",
    ] {
        assert!(!vale(t), "{t}");
    }
    for (t, diz) in [
        ("espessura < 1", "não conheço espessura. Existem: parede"),
        ("parede 3", "`entre` ou `é um de`"),
        ("parede < 0,8", "decimal vai com ponto"),
        ("parede < 1 cm", "parede é em mm, e veio cm"),
        ("furos > 1 mm", "é uma contagem"),
        ("parede < 1cm", "parede é em mm"),
        ("parede = \"fina\"", "sobrou"),
        ("parede é um de \"fina\"", "é um número"),
        ("nome < 3", "se compara com = ou"),
        ("nome = mão", "texto entre aspas"),
        ("nome = \"a\", \"b\"", "use `nome é um de`"),
        ("parede entre 1", "falta `e` e o outro"),
        ("(parede < 1", "faltou `)`"),
        ("em rosto", "uma área entre aspas"),
        ("\"x\"", "esperava uma condição"),
        ("parede < 1 parede", "sobrou `parede` na condição"),
        ("parede < parede_min-0.1", "ponha espaço"),
    ] {
        if t == "parede = \"fina\"" {
            // Vira o nome de uma medida, que não existe.
            let c = Condicao::ler(t).unwrap();
            recusou(
                c.vale(&Falsa, &|n| nomes().valor(n)),
                "não sei quanto vale fina",
            );
            continue;
        }
        recusou(Condicao::ler(t), diz);
    }
    let erro = |t: &str| Condicao::ler(t).unwrap().vale(&Falsa, &|_| Ok(1.0));
    recusou(erro("parede entre 2 e 1"), "o primeiro valor é o menor");
    recusou(erro("não em \"erro\""), "não achei");
    assert!(
        Condicao::ler("não (parede < 1 ou em \"x\")")
            .unwrap()
            .usa("parede")
    );
    assert!(CAMPOS.iter().all(|c| !c.para.is_empty()));
}

#[test]
fn a_conta_respeita_a_ordem() {
    let v = |t: &str| {
        let c = Conta::ler(t).unwrap();
        assert_eq!(Conta::ler(&c.to_string()).unwrap(), c, "{t} virou {c}");
        c.valor(&|n| nomes().valor(n))
    };
    for (t, n) in [
        ("0.8 + 0.4", 1.2),
        ("2 + 3 * 4", 14.0),
        ("(2 + 3) * 4", 20.0),
        ("10 - (4 - 1)", 7.0),
        ("10 - 4 - 1", 5.0),
        ("8 / (4 / 2)", 4.0),
        ("-(1 + 2)", -3.0),
        ("0.5mm * 2", 1.0),
        ("\"furo de cima\" + 0.1", 32.0),
    ] {
        assert_eq!(v(t).unwrap(), n, "{t}");
    }
    assert_eq!(v("parede_min").unwrap(), v("parede_min_mm").unwrap());
    recusou(v("1 / 0"), "não dá um número");
    recusou(
        v("altura_do_sol + 1"),
        "não sei quanto vale altura_do_sol. Existem: ",
    );
    recusou(Conta::ler("1 2"), "sobrou `2` na conta");
    recusou(Conta::ler("(1"), "para fechar a conta");
    recusou(Conta::ler("+"), "esperava um número");
}

#[test]
fn a_conta_do_plano_b_tambem_e_feita() {
    let r = Registro::default();
    let l = "em \"a\": engrossar ate=parede_min + 1 senão ate=parede_min + 0.5 \
             senão inflar mm=0.1 * 2 senão perguntar";
    let (l, contas) = ler(l).ajustar(&r, &nomes()).unwrap();
    assert_eq!(contas.len(), 3, "{contas:?}");
    let escrita = l.escrever(&r);
    assert!(escrita.contains("inflar mm=0.2"), "{escrita}");
    assert!(!escrita.contains("parede_min"), "{escrita}");
    let l = ler("em \"a\": engrossar ate=1.6 senão ate=altura_do_sol + 1");
    recusou(l.ajustar(&r, &nomes()), "não sei quanto vale altura_do_sol");
}

#[test]
fn os_valores_tomam_o_tipo_do_campo() {
    let r = Registro::default();
    let certo = |t: &str| ler(t).ajustar(&r, &nomes());
    let min = nomes().valor("parede_min").unwrap();
    let (l, contas) =
        certo("em \"a\": engrossar ate=parede_min + 0.4 peca=3; unir pecas=x").unwrap();
    let ate = ((min + 0.4) * 1e9).round() / 1e9;
    assert_eq!(l.passos[0].campos["ate"], json!(ate));
    assert_eq!(l.passos[0].campos["peca"], "3");
    assert_eq!(l.passos[1].campos["pecas"], json!(["x"]));
    consta(&contas, &format!("ate={ate} (parede_min + 0.4)"));
    let (l, contas) = certo("em \"a\": alisar vezes=2 * 3; engrossar ate=1.6 mm").unwrap();
    assert_eq!(l.passos[0].campos["vezes"], json!(6));
    assert_eq!(l.passos[1].campos["ate"], json!(1.6));
    assert_eq!(contas.len(), 1);
    for (t, diz) in [
        (
            "em \"a\": engrossar ate=1,2",
            "ate é um número só, e decimal vai com ponto: ate=1.2",
        ),
        ("em \"a\": engrossar ate=2cm", "ate é em mm"),
        ("em \"a\": engrossar ate=2 cm", "ate é em mm"),
        ("em \"a\": engrossar ate=muito", "não sei quanto vale muito"),
        ("em \"a\": engrosar ate=2", "Quis dizer engrossar?"),
        ("em \"a\": xyzw", "não conheço a operação xyzw"),
    ] {
        recusou(certo(t), diz);
    }
}

/// Escolhe sempre a mesma coisa, sem depender de biblioteca.
struct Dado(u64);

impl Dado {
    fn um<'a>(&mut self, l: &[&'a str]) -> &'a str {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963);
        l[(self.0 >> 33) as usize % l.len()]
    }
}

#[test]
fn qualquer_combinacao_vai_e_volta() {
    let r = Registro::default();
    let mut d = Dado(7);
    let onde = [
        "em \"capa, crescer 2 mm\"",
        "em \"olho \\\"d\\\"\"",
        "em tudo",
        "em região \"x\"",
        "em bola 0.1,-2,3e2 raio 0.7",
        "em caixa -1,-1,0 até 1,1,9.25",
    ];
    let campo = [
        "parede < 0.8",
        "área >= 10 mm²",
        "furos != 0",
        "em \"rosto\"",
        "lado = \"direita\"",
        "nome é um de \"a\", \"b\"",
        "altura entre 1 e 2 * 3",
        "menor_parede <= parede_min - 0.1",
    ];
    let espera = ["", " (1 pedaço)", " (até 15 mm; só a mão)", " (\"só (a)\")"];
    let acao = [
        "engrossar",
        "alisar vezes=5",
        "consertar P1 seguros",
        "separar nome=\"a b\" folga=0.2",
        "operação alisar",
        "suavizar iteracoes=3 objeto=a,b",
        "mover x=-1 y=1 - 2",
        "fulano.verbo z=\"1\"",
        "deformar pontos=[[1,2.5],[3,4]] dentro={\"a\":null} t=sim",
        "x a=\"com\" b=\"\" c=[] d=[\"x\"] e=\"1 mm\"",
    ];
    let fim = [
        "",
        " porque \"a; b\"",
        " usando perfil=\"p 1\" com imagem",
        " aceitando parede \"é\"",
        " guardando {\"rotulo\":\"r\",\"zona_margem_mm\":2.5}",
    ];
    for _ in 0..4000 {
        let mut t = d.um(&["", "simular "]).to_owned();
        for k in 0..1 + d.um(&["", ".", ".."]).len() {
            if k > 0 {
                t += "; ";
            }
            match d.um(&["", "area", "area", "partes", "sem"]) {
                "" => {}
                "sem" => t += "sem área: ",
                o => {
                    let com = o == "partes";
                    t += if com { "em partes" } else { d.um(&onde) };
                    if com || d.um(&["", "x"]) == "x" {
                        let (a, b, c) = (d.um(&campo), d.um(&campo), d.um(&campo));
                        let (e, ou) = (d.um(&["e", "ou"]), d.um(&["e", "ou"]));
                        t += &match d.um(&["1", "2", "3"]) {
                            "1" => format!(" onde {a}"),
                            "2" => format!(" onde não {a} {e} {b}"),
                            _ => format!(" onde {a} {e} não ({b} {ou} {c})"),
                        };
                    }
                    t += d.um(&espera);
                    t += ": ";
                }
            }
            t += d.um(&acao);
        }
        t += d.um(&fim);
        let l = ler(&t);
        let (v, escrita) = (l.em_json(), l.escrever(&r));
        assert_eq!(ler(&escrita), l, "{t}\nvirou\n{escrita}");
        assert_eq!(Linha::de_json(&v).unwrap(), l, "{t}\nvirou\n{v}");
    }
}
