//! Item 8.23: o que pode vir depois de meia linha, e a palavra que se quis escrever.

use motor::{
    camadas::Config,
    contrato::Registro,
    linha::{MOLDES, Saber, completar, corrigir},
};

fn saber() -> Saber {
    let l = |t: &[&str]| t.iter().map(|t| (*t).to_owned()).collect();
    Saber {
        areas: l(&["cabeça", "cabeça > óculos", "camisa", "mão direita"]),
        pecas: l(&["Figura.corpo", "Figura.base"]),
        perfis: l(&["fdm", "petg"]),
        nomes: l(&["parede_min"]),
        versoes: l(&["v00", "v01", "v02", "v03", "v05"]),
        encaixes: l(&["pino", "atrito", "rosca"]),
        problemas: l(&["P3", "P7"]),
    }
}

/// O começo que fica e as opções no lugar do resto.
fn pede(t: &str) -> (String, Vec<String>) {
    let c = completar(t, &Registro::de(&Config::padrao()), &saber());
    (t[..c.de].into(), c.opcoes)
}

/// Estas opções aparecem, e a última lista não.
#[track_caller]
fn cabe(t: &str, sim: &[&str], nao: &[&str]) {
    let (_, l) = pede(t);
    for o in sim {
        assert!(l.iter().any(|x| x == o), "{t}: falta {o:?} em {l:?}");
    }
    for o in nao {
        assert!(!l.iter().any(|x| x == o), "{t}: sobra {o:?} em {l:?}");
    }
}

/// Só sobra esta, e a linha fica assim.
#[track_caller]
fn vira(t: &str, fica: &str) {
    let (antes, l) = pede(t);
    assert_eq!(l.len(), 1, "{t}: {l:?}");
    assert_eq!(format!("{antes}{}", l[0]), fica);
}

#[test]
fn completa_o_pedido() {
    cabe(
        "",
        &["em ", "mostrar ", "simular ", "consertar "],
        &["engrossar "],
    );
    vira("sim", "simular ");
    cabe("simular ", &["em "], &["mostrar ", "simular "]);
    cabe(
        "em ",
        &[
            "tudo",
            "partes onde ",
            "bola ",
            "\"camisa\"",
            "\"cabeça > óculos\"",
        ],
        &["onde "],
    );
    vira("em cam", "em \"camisa\"");
    vira("em \"cam", "em \"camisa\"");
    vira("em \"ócu", "em \"cabeça > óculos\"");
    vira("em \"camisa + mao", "em \"camisa + mão direita\"");
    cabe("em \"camisa\"", &[" onde ", ": "], &[]);
    vira("em \"camisa\" on", "em \"camisa\" onde ");
    vira("em bola 1,2,3 r", "em bola 1,2,3 raio ");
    vira("em caixa 1,2,3 ", "em caixa 1,2,3 até ");
    cabe("em bola 1,2,3 raio 4 ", &["onde "], &[]);
    cabe("em região \"x\" ", &["onde "], &[]);
    cabe("em região ", &[], &["tudo"]);
    vira("sem ", "sem área: ");
    cabe("sem área: ", &["engrossar "], &[]);
    cabe(
        "em \"camisa\" (1 pedaço): ",
        &["engrossar ", "escalar "],
        &["em "],
    );
    vira("em tudo: engros", "em tudo: engrossar ");
    vira("em tudo: operação escal", "em tudo: operação escalar ");
    vira("em tudo: escalar fat", "em tudo: escalar fator=");
    cabe(
        "em tudo: engrossar ",
        &["ate=", "; ", "com imagem"],
        &["em="],
    );
    cabe(
        "em tudo: engrossar ate=1.2 ",
        &["; ", "aceitando "],
        &["ate="],
    );
    cabe("em tudo: engrossar ate=", &["parede_min"], &[]);
    cabe("em tudo: engrossar ate=parede_min + ", &["parede_min"], &[]);
    cabe("em tudo: engrossar ate=parede de \"cam", &["camisa\""], &[]);
    cabe(
        "em tudo: mover z=1; ",
        &["em ", "engrossar "],
        &["mostrar "],
    );
    cabe("consertar ", &["seguros"], &[]);
    cabe("consertar P1 ", &["seguros"], &[]);
    cabe("em tudo: separar corte=", &["curvo", "plano"], &[]);
    vira(
        "em tudo: separar peca=\"Figura.c",
        "em tudo: separar peca=\"Figura.corpo\"",
    );
}

#[test]
fn completa_a_condicao_e_os_finais() {
    cabe("em partes onde ", &["parede ", "não ", "em "], &["folga "]);
    cabe("em partes onde parede ", &["< ", "entre "], &["é um de "]);
    cabe("em partes onde lado ", &["= ", "é um de "], &["< "]);
    cabe("em partes onde lado = ", &["\"direita\""], &[]);
    cabe("em partes onde lado é um de ", &["\"direita\""], &[]);
    cabe("em partes onde nome = \"cam", &["camisa\""], &[]);
    cabe("em partes onde peca = ", &["\"Figura.base\""], &[]);
    cabe("em partes onde parede < par", &["parede_min"], &[]);
    cabe("em partes onde parede < 1 + ", &["parede_min"], &[]);
    cabe(
        "em partes onde parede < 1 mm ",
        &["e ", "ou ", ": ", "unir "],
        &[],
    );
    cabe(
        "em partes onde parede < 1 e não em ",
        &["\"camisa\""],
        &["parede "],
    );
    cabe("em partes onde não em \"camisa\" e ", &["parede "], &[]);
    cabe(
        "em partes onde parede entre 1 e ",
        &["parede_min"],
        &["parede "],
    );
    cabe("em partes onde parede entre 1 e 2 e ", &["parede "], &[]);
    cabe("em (partes onde parede < 1) unir ", &["partes onde "], &[]);
    let feita = "em tudo: mover z=1 ";
    cabe(&format!("{feita}aceitando "), &["parede "], &[]);
    cabe(&format!("{feita}aceitando parede \"po"), &[], &["camisa\""]);
    cabe(&format!("{feita}usando "), &["perfil="], &[]);
    cabe(&format!("{feita}usando perfil="), &["petg"], &[]);
    cabe(&format!("{feita}com "), &["imagem"], &[]);
    cabe(&format!("{feita}com="), &[], &["imagem"]);
    cabe(
        &format!("{feita}com imagem porque \"x\" "),
        &["usando "],
        &["; "],
    );
    assert_eq!(pede("em tudo: mover {\"z").1, Vec::<String>::new());
}

#[test]
fn completa_a_pergunta() {
    cabe("mostrar ", &["parede"], &["em "]);
    cabe(
        "mostrar ",
        &["contar", "partes ", "codigo", "\"camisa\""],
        &[],
    );
    cabe("mostrar parede ", &["de ", ", "], &["onde "]);
    cabe("mostrar parede, ", &["area"], &[]);
    cabe("mostrar contar ", &["de "], &[]);
    cabe("mostrar menor ", &["parede"], &[]);
    cabe(
        "mostrar parede de ",
        &["partes ", "peças ", "\"camisa\""],
        &[],
    );
    cabe(
        "mostrar parede de partes ",
        &["onde ", "por ", "em ordem de "],
        &[": "],
    );
    cabe("mostrar problemas onde ", &["impede "], &["parede "]);
    cabe("mostrar problemas onde impede = ", &["\"sim\""], &[]);
    cabe("mostrar versões onde ", &["rotulo "], &[]);
    cabe("mostrar \"camisa\" ", &["até "], &[]);
    let p = "mostrar parede de partes onde parede < 1 ";
    cabe(p, &["e ", "por ", "até "], &[": "]);
    cabe(&format!("{p}por "), &["peca "], &[]);
    cabe(&format!("{p}por peca "), &["em ordem de "], &[]);
    cabe(&format!("{p}em ordem de "), &["area ", "menor "], &[]);
    cabe(&format!("{p}em ordem de menor "), &["area "], &[]);
    cabe(
        &format!("{p}em ordem de area "),
        &["decrescente ", "até "],
        &[],
    );
    cabe(&format!("{p}até "), &[], &["parede "]);
    let p = "mostrar folga de partes a com partes b onde a ";
    vira(
        "mostrar folga de partes a ",
        "mostrar folga de partes a com partes b onde a ",
    );
    cabe(p, &["encosta em b", "par de b"], &[]);
    cabe(&format!("{p}par de b "), &["e "], &["encosta em b"]);
    cabe(
        &format!("{p}par de b e "),
        &["folga ", "a.parede "],
        &["parede "],
    );
}

#[test]
fn corrige_a_palavra_errada() {
    let corrige = |t: &str| corrigir(t, &Registro::de(&Config::padrao()), &saber());
    for (t, certa) in [
        (
            "em tudo ond parede < 1: mover z=1",
            "em tudo onde parede < 1: mover z=1",
        ),
        ("em camisa: alisar", "em \"camisa\": alisar"),
        ("em mao direita: mover z=1", "em \"mão direita\": mover z=1"),
        ("em oculos: mover z=1", "em \"cabeça > óculos\": mover z=1"),
        ("em tudo: engrosar at=1.2", "em tudo: engrossar ate=1.2"),
        (
            "em partes onde pared < 1: mover z=1",
            "em partes onde parede < 1: mover z=1",
        ),
        ("simula em tudo: mover z=1", "simular em tudo: mover z=1"),
        (
            "em tudo: mover z=1 com imagen",
            "em tudo: mover z=1 com imagem",
        ),
        ("mostra parede de partes", "mostrar parede de partes"),
        ("mostrar pared de partez", "mostrar parede de partes"),
    ] {
        assert_eq!(corrige(t).as_deref(), Some(certa), "{t}");
    }
    // Linha certa não muda, e a que não dá para ler nem assim não vira sugestão.
    for t in [
        "em \"camisa\": engrossar ate=1.2 mm; mover z=parede_min",
        "consertar P1 P3",
        "em partes onde parede < parede_min + 0.2 mm: mover z=1 usando perfil=petg",
        "mostrar folga de partes a com partes b onde a par de b e folga < 1",
        "em xyzwk: mover z=1",
        "em tudo ond parede <: mover z=1",
        "bom dia",
        "em \"camisa",
        "",
    ] {
        assert_eq!(corrige(t), None, "{t}");
    }
}

/// Cada palavra de uma linha certa precisa aparecer no Tab: na hora de escrever e com as duas
/// primeiras letras. Diz as que faltam.
fn faltam(linha: &str) -> Vec<String> {
    let mut l = Vec::new();
    let mut de = 0;
    let mut aspas = false;
    let e_palavra = |c: char| c.is_alphanumeric() || c == '_' || c == '.';
    let mut fim_da_palavra = 0;
    for (i, c) in linha.char_indices() {
        if c == '"' {
            aspas = !aspas;
            continue;
        }
        // `3mf` e `P3` começam ou acabam em número: valem inteiros.
        let antes = linha[..i]
            .rsplit(|c| !e_palavra(c))
            .next()
            .unwrap_or_default();
        let depois_de_numero = antes.starts_with(|c: char| c.is_ascii_digit());
        if aspas || i < fim_da_palavra || !c.is_alphabetic() || depois_de_numero {
            continue;
        }
        de = de.max(i);
        let palavra = linha[i..]
            .split(|c| !e_palavra(c))
            .next()
            .unwrap_or_default();
        fim_da_palavra = i + palavra.len();
        let duas = palavra.char_indices().nth(2).map_or(palavra.len(), |x| x.0);
        for ate in [i, i + duas] {
            let (_, o) = pede(&linha[..ate]);
            let tem = |o: &String| {
                let o = o.trim_start().trim_start_matches('"');
                o.split(|c| !e_palavra(c)).next() == Some(palavra)
            };
            if !o.iter().any(tem) {
                l.push(format!("{}|{palavra}", &linha[..ate]));
            }
        }
    }
    l
}

#[test]
fn o_tab_mostra_toda_palavra_que_a_linha_aceita() {
    let r = Registro::de(&Config::padrao());
    let mut erros = Vec::new();
    // Toda ação, com cada campo dela, depois de uma área e depois de outra ação.
    let com_area =
        |c: &str| ["em \"camisa\": ", "em \"camisa\": mover z=1; "].map(|a| format!("{a}{c}"));
    for c in r.contratos() {
        let campos = c.parametros["properties"].as_object().unwrap();
        for k in campos.keys().map(String::as_str).chain(["objeto"]) {
            // Com o nome de um pedido simples, só `operação` na frente chama a operação.
            let nome = match r.verbo(&c.nome) {
                Ok(_) => format!("operação {}", c.nome),
                Err(_) => c.nome.clone(),
            };
            for t in com_area(&format!("{nome} {k}=")) {
                erros.extend(faltam(&t));
            }
            if c.ja_diz_onde {
                erros.extend(faltam(&format!("{nome} {k}=")));
            }
        }
    }
    for v in r.verbos() {
        let campos = v.parametros["properties"].as_object().unwrap();
        let pede_area = campos.contains_key("em");
        for k in campos.keys().filter(|k| *k != "em") {
            let t = format!("{} {k}=", v.nome);
            if ["igualar", "ir_para", "como", "deitar"].contains(&v.nome.as_str()) {
                continue;
            }
            if pede_area {
                com_area(&t).iter().for_each(|t| erros.extend(faltam(t)));
            } else {
                erros.extend(faltam(&t));
            }
        }
    }
    // Toda ordem, pelo exemplo dela.
    for m in MOLDES {
        erros.extend(faltam(m.exemplo));
    }
    for t in [
        "em \"camisa\" onde parede < 1 e não em \"cabeça\": engrossar ate=1.2 com imagem sem sombra",
        "em (partes onde parede < 1) cruzar (partes onde lado = \"direita\"): alisar",
        "em bola 1,2,3 raio 4: alisar",
        "em caixa 1,2,3 até 4,5,6: alisar",
        "em região \"rosto\": alisar",
        "em ponto 1,2,3: mover z=1",
        "em vértice 12 de v01: mover z=1",
        "em clique 350,420 de \"frente.png\": mover z=1",
        "sem área: separar corte=curvo",
        "simular em tudo: mover z=1",
        "simular apagar_peca objeto=\"Figura.base\"",
        "em \"camisa\": igual a \"cabeça\" com cor",
        "deitar \"Figura.base\" com \"camisa\" na mesa",
        "em \"camisa\": passar para=\"Figura.base\"",
        "em \"camisa\": aumentar 10%",
        "em \"camisa\": ir para 1,2,3",
        "em \"camisa\": como em v01",
        "consertar problemas onde impede = \"sim\"",
        "consertar seguros",
        "em \"camisa\": engrossar ate=1.2 senão ate=1 aceitando parede \"x\" usando perfil=petg porque \"y\"",
        "mostrar menor parede de partes onde em \"camisa\" por peca em ordem de area decrescente até 3",
        "mostrar contar de problemas onde seguro = \"sim\"",
        "mostrar versao, rotulo de versões",
        "mostrar a.nome, folga de partes a com partes b onde a encosta em b",
        "mostrar a.nome de partes a com partes b onde a na mesma peça de b",
        "mostrar a.nome de partes a com partes b onde a perto de b até 2",
        "em \"camisa\": engrossar ate=parede_min; ver \"cabeça\" de frente",
        "em \"camisa\": alisar; conferir montagem",
    ] {
        erros.extend(faltam(t));
    }
    erros.sort();
    erros.dedup();
    assert!(
        erros.is_empty(),
        "{} faltam:\n{}",
        erros.len(),
        erros.join("\n")
    );
}
