//! Os comandos de área da etapa 4: partes, nomes, pedido em palavras, clique,
//! etiquetas e a expectativa no `corrigir`.

use crate::{
    area::{area, dividir, etiquetas, juntar, nomear, partes},
    combinado::travar,
    linha::linha,
    testes::{
        comum::{Pasta, boneco_pintado},
        curta, diz, gravar, recusa,
    },
    trabalho::{corrigir, novo},
};
use motor::{Camera, Cena, formas, tela::Tela, trabalho::Trabalho};
use serde_json::{Value, json};
use std::{fs, path::Path};

/// Um trabalho com o boneco de cubinhos e os nomes dele.
fn boneco(p: &Pasta) -> String {
    let (entrada, nome) = (gravar(p, "b.mixer", &boneco_pintado()), p.em("boneco"));
    novo(&[&entrada, "--nome", &nome], None).unwrap();
    let lista = json!([
        [
            "camisa > gola",
            "vermelho + virado para cima + acima de 19,9 mm"
        ],
        ["camisa", "vermelho"],
        ["calça", "azul"],
        ["cabeça", "bege acima de 20 mm"],
        ["mão direita", "caixa_direita"],
        ["mão esquerda", "caixa_esquerda"]
    ]);
    // Do dedo até o fim da palma, em X = 14; o braço começa ali.
    let regioes = json!({
        "caixa_direita": {"tipo": "caixa", "min": [-25, -4, 13], "max": [-14, 4, 20]},
        "caixa_esquerda": {"tipo": "caixa", "min": [14, -4, 13], "max": [25, 4, 20]}
    });
    p.com("boneco/regioes.json", regioes.to_string());
    let r = nomear(&[&nome, "--lista", &lista.to_string(), "--por", "teste"]).unwrap();
    diz(&r, &["camisa > gola, camisa, calça", "em todas as versões"]);
    nome
}

fn mapa(nome: &str) -> Value {
    serde_json::from_slice(&fs::read(Path::new(nome).join("mapa.json")).unwrap()).unwrap()
}

#[test]
fn partes_da_figura() {
    let p = Pasta::nova("partes");
    let nome = boneco(&p);
    let r = partes(&[&nome]).unwrap();
    curta(&r);
    diz(
        &r,
        &[
            "partes, ",
            " com nome, em ",
            "nomes: cabeça, calça, camisa",
            "sem nome (--todas)",
        ],
    );
    diz(&r, &["mm², ", " mm em ", "parede ", ", cor #"]);
    let todas = partes(&[&nome, "--todas"]).unwrap();
    assert!(todas.lines().count() > r.lines().count() - 1);
    assert!(!todas.contains("sem nome (--todas)"));
    let uma = mapa(&nome)["nomes"]["calça"]["partes"][0].to_string();
    diz(
        &partes(&[&nome, &uma]).unwrap(),
        &[" calça: ", "vizinhas: "],
    );
    recusa(partes(&[&nome, "x"]), "x não é o número de uma parte");
    recusa(partes(&[&nome, "9999"]), "não há parte 9999");
    recusa(partes(&[]), "uso: mixer partes");
    recusa(
        partes(&[&nome, "--refazer"]),
        "refazer apaga os nomes já dados",
    );
    partes(&[&nome, "--confirmar"]).unwrap();
}

#[test]
fn arquivo_solto_guarda_o_mapa_ao_lado_da_analise() {
    let p = Pasta::nova("solto");
    let bola = Cena::de("Figura", formas::esfera([0.0, 0.0, 10.0], 10.0, 3));
    let a = gravar(&p, "bola.stl", &bola);
    let r = partes(&[&a]).unwrap();
    diz(
        &r,
        &["1 partes, 0 com nome", "bola", "mapa.json", "vizinhas"]
            .map(|t| if t == "vizinhas" { "1 " } else { t }),
    );
    diz(&partes(&[&a, "1"]).unwrap(), &["vizinhas: nenhuma"]);
    partes(&[&a, "--refazer"]).unwrap();
    recusa(nomear(&[&p.em("nada.stl"), "a", "b"]), "nada.stl");
    fs::remove_file(p.em("bola.stl")).unwrap();
}

#[test]
fn dar_e_tirar_nome() {
    let p = Pasta::nova("nomear");
    let nome = boneco(&p);
    recusa(nomear(&[&nome, "camisa", "azul"]), "já existe camisa");
    recusa(nomear(&[&nome, "short", "calça"]), "já é de calça");
    nomear(&[&nome, "short", "calça", "--trocar"]).unwrap();
    diz(
        &area(&[&nome, "short"]).unwrap(),
        &["entendi: short", "316 mm²"],
    );
    recusa(
        nomear(&[&nome, "luva", "mão"]),
        "luva: \"mão\" serve para 2 áreas",
    );
    diz(
        &nomear(&[&nome, "short", "--esquecer"]).unwrap(),
        &["short esquecido"],
    );
    recusa(area(&[&nome, "short"]), "não conheço \"short\"");
    recusa(nomear(&[&nome, "short", "--esquecer"]), "não conheço");
    recusa(nomear(&[&nome]), "uso: mixer nomear");
    recusa(nomear(&[&nome, "--lista", "[[\"a\"]]"]), "a lista é");
    recusa(nomear(&[&nome, "--lista", "3"]), "3");
    nomear(&[
        &nome,
        "--lista",
        r#"{"cabeça > cabelo": "cabeça virada para cima"}"#,
    ])
    .unwrap();
    assert_eq!(mapa(&nome)["nomes"]["cabeça > cabelo"]["por"], "pessoa");
}

#[test]
fn juntar_e_dividir_partes() {
    let p = Pasta::nova("juntar");
    let nome = boneco(&p);
    let l = mapa(&nome)["nomes"]["calça"]["partes"].clone();
    let l: Vec<String> = l.as_array().unwrap().iter().map(Value::to_string).collect();
    let r = juntar(&[&nome, &l[0], &l[1]]).unwrap();
    diz(&r, &["viraram a parte ", " calça: "]);
    let nova = r.split_whitespace().nth(3).unwrap().to_owned();
    recusa(juntar(&[&nome, &l[0], &l[1]]), &format!("virou {nova}"));
    recusa(juntar(&[&nome, &nova]), "duas partes ou mais");
    recusa(juntar(&[&nome, "a"]), "a não é o número");
    recusa(juntar(&[]), "uso: mixer juntar");
    let r = dividir(&[&nome, &nova, "abaixo de 4 mm"]).unwrap();
    diz(&r, &[&format!("a parte {nova} virou 2\n"), "calça"]);
    recusa(dividir(&[&nome, &nova]), "não existe mais");
    recusa(dividir(&[&nome, "b"]), "b não é o número");
    recusa(dividir(&[&nome]), "uso: mixer dividir");
}

#[test]
fn dividir_sem_descricao() {
    let p = Pasta::nova("dividir");
    let a = gravar(&p, "b.mixer", &boneco_pintado());
    let l = partes(&[&a, "--todas"]).unwrap();
    let todas: Vec<&str> = l
        .lines()
        .skip(1)
        .filter_map(|l| l.split(' ').next())
        .collect();
    let mut args = vec![a.as_str()];
    args.extend(&todas);
    juntar(&args).unwrap();
    let uma = (todas.len() + 1).to_string();
    let r = dividir(&[&a, &uma]).unwrap();
    assert!(r.lines().count() > 3, "{r}");
}

#[test]
fn a_area_em_palavras() {
    let p = Pasta::nova("area");
    let nome = boneco(&p);
    let r = area(&[&nome, "camisa + costas - gola"]).unwrap();
    curta(&r);
    diz(
        &r,
        &[
            "entendi: camisa, só a face das costas, sem camisa > gola",
            "pega: camisa 100%",
            "lado: no meio",
            "vizinhas: ",
        ],
    );
    let r = area(&[&nome, "mão direita", "--espera", "um pedaço, até 15 mm"]).unwrap();
    diz(
        &r,
        &[
            "direita da figura, à esquerda na vista de frente",
            "bate com o esperado",
        ],
    );
    let r = area(&[&nome, "mão direita", "--espera", "até 5 mm"]);
    recusa(r, "não é o que se esperava: tem 10.0 mm, e não até 5 mm");
    recusa(area(&[&nome, "mão"]), "1) mão direita: direita da figura");
    recusa(area(&[&nome]), "diga a área em palavras");
    recusa(area(&[]), "uso: mixer area");
    let img = p.em("a.png");
    let r = area(&[
        &nome, "camisa", "--imagem", &img, "--vistas", "frente", "--lado", "200",
    ]);
    diz(&r.unwrap(), &["1 vista(s), 200 × 1"]);
    assert!(Path::new(&img).exists());
}

#[test]
fn a_area_guardada_vira_regiao() {
    let p = Pasta::nova("guardar");
    let nome = boneco(&p);
    let r = area(&[&nome, "gola", "--guardar", "colarinho"]).unwrap();
    diz(&r, &["guardada como região colarinho em "]);
    recusa(
        area(&[&nome, "gola", "--guardar", "colarinho"]),
        "já existe",
    );
    area(&[&nome, "gola", "--guardar", "colarinho", "--trocar"]).unwrap();
    diz(
        &area(&[&nome, "colarinho"]).unwrap(),
        &["a região colarinho", "60 mm²"],
    );
}

#[test]
fn etiquetas_e_o_clique_nelas() {
    let p = Pasta::nova("etiquetas");
    let nome = boneco(&p);
    let img = p.em("e.png");
    let r = etiquetas(&[&nome, &img, "--vistas", "frente,costas", "--lado", "400"]).unwrap();
    diz(&r, &["2 vista(s), "]);
    let t = Tela::ler(Path::new(&img)).unwrap();
    // Onde um ponto da figura caiu na imagem, em cada vista.
    let em = |vista: &str, q: [f64; 3]| {
        let j = t.janelas.iter().find(|j| j.camera.vista == vista).unwrap();
        let c: &Camera = &j.camera;
        let q = c.projetar(q.into()).unwrap();
        [q.x - j.dentro[0], q.y - j.dentro[1]]
            .map(|v| v * j.escala)
            .into_iter()
            .zip([j.x, j.y])
            .map(|(v, o)| format!("{:.1}", v + o))
            .collect::<Vec<_>>()
            .join(",")
    };
    let mao = em("frente", [-16.0, -3.0, 16.5]);
    diz(
        &area(&[&nome, "--na", &img, "--clique", &mao]).unwrap(),
        &["entendi: mão direita\n"],
    );
    let de_tras = em("costas", [-16.0, 3.0, 14.5]);
    diz(
        &area(&[&nome, "--na", &img, "--clique", &de_tras]).unwrap(),
        &["entendi: mão direita\n"],
    );
    let caixa = format!(
        "{},{}",
        em("frente", [-6.5, 0.0, 21.0]),
        em("frente", [6.5, 0.0, 7.5])
    );
    diz(
        &area(&[&nome, "--na", &img, "--caixa", &caixa]).unwrap(),
        &["entendi: camisa"],
    );
    let traco = format!(
        "{};{}",
        em("frente", [-3.0, 0.0, 12.0]),
        em("frente", [3.0, 0.0, 12.0])
    );
    let r = area(&[&nome, "metade de cima", "--na", &img, "--traco", &traco]).unwrap();
    diz(&r, &["entendi: camisa, só a metade de cima"]);

    let duas = format!("{mao};{de_tras}");
    recusa(
        area(&[&nome, "--na", &img, "--traco", &duas]),
        "dentro de uma vista só",
    );
    recusa(
        area(&[&nome, "--na", &img, "--clique", "1,1"]),
        "não está em nenhuma vista",
    );
    recusa(
        area(&[&nome, "--na", &img]),
        "use --na IMAGEM.png com um só",
    );
    recusa(
        area(&[&nome, "--clique", "1,1"]),
        "use --na IMAGEM.png com um só",
    );
    recusa(etiquetas(&[&nome]), "uso: mixer etiquetas");
}

#[test]
fn corrigir_e_travar_por_descricao() {
    let p = Pasta::nova("descricao");
    let nome = boneco(&p);
    let op = r#"{"op": "escalar", "fator": 1.1}"#;
    let r = corrigir(&[
        &nome,
        "--op",
        op,
        "--area",
        "camisa",
        "--espera",
        "até 5 mm",
    ]);
    recusa(r, "nada começou: tem 12.0 mm, e não até 5 mm");
    // Com a área dita, o pedido vale só nela. Quem escreve "tudo" quer a figura inteira,
    // e aí a área continua sendo o limite.
    let r = corrigir(&[
        &nome,
        "--op",
        r#"{"op": "escalar", "fator": 1.1, "regiao": "tudo"}"#,
        "--area",
        "camisa",
        "--espera",
        "um pedaço",
    ]);
    recusa(r, "mudou fora da zona");
    let r = corrigir(&[&nome, "--op", op, "--area", "camisa", "--zona", "tudo"]);
    recusa(r, "use --zona, --regiao ou --area: um só");
    let plano = r#"{"zona": "tudo", "espera": "um pedaço", "operacoes": [{"op": "escalar", "fator": 1.1}]}"#;
    recusa(
        corrigir(&[&nome, plano, "--espera", "9 mm"]),
        "o plano já diz a espera",
    );
    recusa(
        travar(&[&nome, "rosto", "aprovado", "--area", "mão"]),
        "serve para 2 áreas",
    );
    travar(&[&nome, "rosto", "aprovado", "--area", "cabeça"]).unwrap();
    recusa(corrigir(&[&nome, "--op", op, "--zona", "tudo"]), "rosto");
    let t = Trabalho::olhar(Path::new(&nome)).unwrap();
    assert_eq!(t.estado.atual, "v00", "nada disso criou versão");
}

#[test]
fn a_figura_maior_continua_com_os_nomes() {
    let p = Pasta::nova("versoes");
    let nome = boneco(&p);
    let op = r#"{"op": "escalar", "fator": 1.5}"#;
    corrigir(&[&nome, "--op", op, "--zona", "tudo"]).unwrap();
    diz(
        &area(&[&nome, "mão direita"]).unwrap(),
        &["15 × 9 × 7,5 mm"],
    );
    diz(
        &area(&[&format!("{nome}/v00"), "mão direita"]).unwrap(),
        &["10 × 6 × 5 mm"],
    );
}

/// Auxílio de tamanho 2: `dividir` pelo nome da parte.
#[test]
fn dividir_pelo_nome_da_parte() {
    let p = Pasta::nova("dividir-nome");
    let nome = boneco(&p);
    // Nome de várias partes: explica quais são, e não escolhe.
    recusa(
        dividir(&[&nome, "calça", "só a metade de cima"]),
        "partes: ",
    );
    recusa(dividir(&[&nome, "calça"]), "Diga o número de uma");
    recusa(dividir(&[&nome, "mão"]), "serve para 2 áreas");
    recusa(dividir(&[&nome, "asa"]), "asa não é o número nem o nome");
    // Um nome de uma parte só serve no lugar do número.
    let l = mapa(&nome)["nomes"]["calça"]["partes"].clone();
    let l: Vec<String> = l.as_array().unwrap().iter().map(Value::to_string).collect();
    let mut args = vec![nome.as_str()];
    args.extend(l.iter().map(String::as_str));
    juntar(&args).unwrap();
    recusa(
        dividir(&[&nome, "calça abaixo de 4 mm"]),
        "pega só um pedaço da parte",
    );
    recusa(dividir(&[&nome, "calça", "acima de 20 mm"]), "não corta");
    // A frase curta fala da parte, e não da figura inteira.
    let r = dividir(&[&nome, "calça", "só a metade de cima"]).unwrap();
    diz(&r, &["virou 2\n", "calça"]);
    let m = mapa(&nome);
    let l = m["nomes"]["calça"]["partes"].as_array().unwrap();
    let mut z: Vec<f64> = l
        .iter()
        .map(|c| m["partes"][c.to_string()]["maximo"][2].as_f64().unwrap())
        .collect();
    z.sort_by(f64::total_cmp);
    assert_eq!(z, [4.0, 8.0], "a calça vai de Z = 0 a 8");
}

/// Itens 8.24 e 8.60: a área conferida ganha um código, e o nome sai da própria linha.
#[test]
fn a_area_conferida_ganha_codigo_e_o_nome_sai_da_linha() {
    let p = Pasta::nova("area-codigo");
    let nome = boneco(&p);
    let r = area(&[&nome, "calça"]).unwrap();
    diz(&r, &["código A1: na linha, `em A1: ...`"]);
    // A mesma área não gasta outro código.
    diz(&area(&[&nome, "calça"]).unwrap(), &["código A1"]);
    diz(&area(&[&nome, "camisa"]).unwrap(), &["código A2"]);
    let r = linha(&[&nome, "simular em A1: inflar mm=0.2"]).unwrap();
    diz(&r, &["A1 é a área conferida na v00", "só simulei"]);
    recusa(
        linha(&[&nome, "em A9: inflar mm=0.2"]),
        "não há A9. Existem: A1, A2",
    );
    let r = linha(&[&nome, "ver \"cabeça\""]).unwrap();
    diz(&r, &["ver.png", "daqui em diante, A3 é esta área"]);

    let r = linha(&[&nome, "nomear \"roupa\" = \"camisa + calça\""]).unwrap();
    diz(&r, &["roupa"]);
    assert!(mapa(&nome)["nomes"]["roupa"]["partes"][0].is_number());
    recusa(
        linha(&[&nome, "nomear \"roupa\" = tudo"]),
        "área em palavras",
    );
}
