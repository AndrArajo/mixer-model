//! Criar, juntar, trocar e esculpir dentro de um trabalho, com toda a conferência.

use super::{entre, extremos, volume};
use crate::comum::{Pasta, consta, recusou};
use motor::{
    Cena, Objeto, arquivos,
    camadas::Config,
    conferencia::{Origem, Trava},
    formas,
    plano::Plano,
    regiao::{Forma, Regiao},
    sessao::{Resultado, Sessao},
    trabalho::{Ficha, Trabalho},
};
use serde_json::{Value, json};
use std::f64::consts::PI;

pub(super) struct Mesa {
    pub(super) s: Sessao,
    pasta: Pasta,
}

impl Mesa {
    pub(super) fn nova(nome: &str, cena: &Cena) -> Self {
        Self::com(nome, cena, &Config::padrao())
    }

    fn com(nome: &str, cena: &Cena, config: &Config) -> Self {
        let pasta = Pasta::nova(nome);
        let ficha = Ficha {
            nome: "t".into(),
            entrada: "t.stl".into(),
            perfil: "fdm".into(),
            estilo: String::new(),
            criterio: Default::default(),
            criado_em: String::new(),
        };
        let t = Trabalho::criar_com(&pasta.0.join("t"), ficha, cena, config).unwrap();
        let s = Sessao::continuar(t).unwrap();
        Self { s, pasta }
    }

    fn pedir(&mut self, op: Value) -> Result<Resultado, String> {
        self.s
            .corrigir(&Plano::ler(&json!({"operacoes": [op]})).unwrap())
    }

    #[track_caller]
    pub(super) fn certo(&mut self, op: Value) -> Vec<String> {
        let r = self.pedir(op).unwrap();
        assert_eq!(r.motivos, Vec::<String>::new());
        r.avisos
    }

    #[track_caller]
    pub(super) fn negado(&mut self, op: Value, diz: &str) {
        let antes = self.s.cena().clone();
        match self.pedir(op) {
            Err(e) => assert!(e.contains(diz), "{e}"),
            Ok(r) => consta(&r.motivos, diz),
        }
        assert!(*self.s.cena() == antes);
    }

    pub(super) fn peca(&self, nome: &str) -> &Objeto {
        let c = self.s.cena();
        &c.objetos[c.peca(nome).unwrap()]
    }

    /// O maior e o menor raio em volta de `x`,`y` entre as alturas dadas, até `ate` mm dele.
    fn raio(&self, nome: &str, [x, y]: [f64; 2], [a, b]: [f64; 2], ate: f64) -> [f64; 2] {
        extremos(&self.peca(nome).malha, |p| {
            let r = (p[0] - x).hypot(p[1] - y);
            (p[2] > a && p[2] < b && r < ate).then_some(r)
        })
    }
}

/// Um boneco: caixa de 20 mm em cima do chão, com outra peça longe, para a cena não ser vazia.
fn figura() -> Cena {
    let mut c = Cena::de("Figura", formas::caixa(20.0, 20.0, 30.0));
    c.objetos[0].posicao = [0.0; 3];
    c
}

fn base() -> Value {
    json!({"op": "peca_formula", "nome": "base", "medidas": {
            "diametro": 60, "altura": 8, "pino": 5, "furo": "pino + 2 * folga(pino)"
        }, "passos": [
            {"nome": "corpo", "forma": {"tipo": "cilindro", "diametro": "diametro", "altura": "altura"}},
            {"nome": "pinos", "forma": {"tipo": "cilindro", "diametro": "pino", "altura": 5},
             "posicao": [15, 0, "altura"], "repetir": {"vezes": 2, "gira": 180}},
            {"nome": "furos", "faz": "tirar", "forma": {"tipo": "furo", "diametro": "furo", "altura": "altura"},
             "posicao": [0, 15, 0], "repetir": {"vezes": 2, "gira": 180}},
        ], "posicao": [100, 0, 0]})
}

const E: f64 = 0.0105;

#[test]
fn cria_troca_e_guarda_no_arquivo() {
    let mut m = Mesa::nova("formula-cria", &figura());
    m.certo(base());
    volume(&m.peca("base").malha);
    let figura = m.peca("Figura").clone();
    let avisos =
        m.certo(json!({"op": "trocar_medida", "peca": "base", "medidas": {"diametro": 70}}));
    consta(&avisos, "base: diametro: de 60 para 70 mm");
    consta(
        &avisos,
        "base: tamanho: de 60 × 60 × 13 para 70 × 70 × 13 mm",
    );
    assert!(*m.peca("Figura") == figura);
    let v = m.s.gravar(Some("base")).unwrap();
    let cena = m.s.trabalho.cena(&v).unwrap();
    assert!(cena == *m.s.cena());
    // Lida do disco, a fórmula refaz a mesma malha.
    let o = &cena.objetos[cena.peca("base").unwrap()];
    assert!(o.formula.as_ref().unwrap().gerar().unwrap().malha == o.malha);
    m.negado(
        json!({"op": "trocar_medida", "medidas": {"diametr": 3}}),
        "nenhuma peça tem",
    );
    m.negado(
        json!({"op": "trocar_medida", "peca": "base", "medidas": {"diametr": 3}}),
        "a peça não tem a medida diametr",
    );
    m.negado(
        json!({"op": "trocar_medida", "peca": "Figura", "medidas": {}}),
        "não é uma peça",
    );
    m.negado(
        json!({"op": "trocar_medida", "medidas": {"pino": -1}}),
        "diametro = -1 mm (pino)",
    );
    m.negado(
        json!({"op": "trocar_medida", "confirmar": ["pino"]}),
        "não tem origem",
    );
}

#[test]
fn a_formula_vai_junto_quando_a_peca_anda() {
    let mut m = Mesa::nova(
        "formula-anda",
        &Cena::de("Figura", formas::caixa(20.0, 20.0, 30.0)),
    );
    m.certo(base());
    m.certo(json!({"op": "transformar", "objeto": "base", "zona": "tudo", "mover": [0, 40, 0]}));
    m.certo(json!({"op": "trocar_medida", "peca": "base", "medidas": {"diametro": 50}}));
    let c = m.s.cena();
    let d = c.malha_no_lugar(c.peca("base").unwrap()).medir();
    entre(d.minimo[1], 15.0, 15.0);
    entre(d.maximo[0], 125.0, 125.0);
    // Copiada, ganha a própria fórmula.
    m.certo(json!({"op": "duplicar", "objeto": "base", "zona": "tudo", "passo": [0, 100, 0]}));
    let com =
        m.s.cena()
            .objetos
            .iter()
            .filter(|o| o.formula.is_some())
            .count();
    assert_eq!(com, 2);
}

#[test]
fn esculpir_peca_por_formula_pede_licenca() {
    let mut m = Mesa::nova("formula-licenca", &figura());
    m.certo(base());
    let beira = json!({"tipo": "esfera", "centro": [130, 0, 8], "raio": 5});
    let alisa = json!({"op": "puxar", "objeto": "base", "zona": "tudo", "vetor": [0, 0, 1], "regiao": beira});
    m.negado(alisa.clone(), "é uma peça por fórmula");
    m.negado(alisa.clone(), "esculpir_casca");
    m.negado(
        json!({"op": "esculpir_casca", "peca": "base"}),
        "Proponho pinos, furos",
    );
    m.negado(
        json!({"op": "esculpir_casca", "peca": "base", "exato": ["rosca"]}),
        "não há a parte rosca",
    );
    m.negado(
        json!({"op": "esculpir_casca", "peca": "base", "exato": ["corpo"]}),
        "é o corpo da peça",
    );
    m.negado(
        json!({"op": "esculpir_casca", "peca": "Figura", "exato": ["a"]}),
        "já é malha",
    );
    m.negado(json!({"op": "virar_malha", "peca": "Figura"}), "já é malha");
    m.certo(json!({"op": "virar_malha", "peca": "base"}));
    assert!(m.peca("base").formula.is_none());
    m.certo(alisa);
    // Voltar uma versão traz a fórmula.
    m.s.desfazer().unwrap();
    m.s.desfazer().unwrap();
    assert!(m.peca("base").formula.is_some());
}

/// Uma base sozinha, com a casca livre.
fn mista(nome: &str) -> Mesa {
    let mut m = Mesa::nova(nome, &figura());
    let mut b = base();
    b["posicao"] = json!([0, 0, 0]);
    m.certo(b);
    m.certo(json!({"op": "esculpir_casca", "peca": "base", "exato": ["pinos", "furos", "apoio"]}));
    m
}

fn exata(m: &Mesa, pino: f64, folga: f64) {
    let [a, b] = m.raio("base", [15.0, 0.0], [8.1, 12.9], 6.0);
    entre(a, pino - E, pino);
    entre(b, pino - E, pino);
    let furo = pino + folga;
    let [a, b] = m.raio("base", [0.0, 15.0], [0.1, 7.9], furo + 0.2);
    entre(a, furo, furo + E);
    entre(b, furo, furo + E);
}

#[test]
fn a_peca_mista_alisa_a_lateral_e_guarda_o_encaixe() {
    let mut m = mista("formula-mista");
    exata(&m, 2.5, 0.3);
    let lisa = m.peca("base").malha.clone();
    // A borda de cima em toda a volta: o meio da face é plano e não anda.
    let lado = json!({"tipo": "caixa", "min": [-40, -40, 0.5], "max": [40, 40, 9]});
    let avisos = m.certo(json!({"op": "suavizar", "objeto": "base", "zona": "tudo", "regiao": lado, "iteracoes": 5, "taubin": false}));
    consta(&avisos, "continua exato: pinos, furos, apoio");
    let alisada = m.peca("base").malha.clone();
    assert!(alisada != lisa);
    volume(&alisada);
    exata(&m, 2.5, 0.3);
    entre(alisada.medir().minimo[2], 0.0, 0.0);
    // Trocar o pino refaz só o encaixe: a escultura continua.
    let casca = m.peca("base").casca.clone();
    m.certo(json!({"op": "trocar_medida", "peca": "base", "medidas": {"pino": 6}}));
    assert!(m.peca("base").casca == casca);
    exata(&m, 3.0, 0.3);
    volume(&m.peca("base").malha);
    // O diâmetro é da casca: a escultura não estica.
    m.negado(
        json!({"op": "trocar_medida", "peca": "base", "medidas": {"diametro": 70}}),
        "esta medida muda a casca",
    );
    // Do disco volta igual, e a casca não aparece como peça.
    let v = m.s.gravar(Some("mista")).unwrap();
    assert!(m.s.trabalho.cena(&v).unwrap() == *m.s.cena());
    assert_eq!(m.s.cena().objetos.len(), 2);
    m.negado(
        json!({"op": "esculpir_casca", "peca": "base", "exato": ["pinos"]}),
        "já tem a casca livre",
    );
}

#[test]
fn escultura_perto_do_encaixe_e_recusada_com_o_lugar() {
    let mut m = mista("formula-invade");
    let perto = json!({"tipo": "esfera", "centro": [15, 0, 8], "raio": 6});
    let puxa = json!({"op": "puxar", "objeto": "base", "zona": perto, "vetor": [0, 0, 1],
                      "regiao": {"tipo": "esfera", "centro": [15, 0, 8], "raio": 5}});
    m.negado(
        puxa,
        "a escultura entra na parte exata (pinos, furos, apoio)",
    );
    // Longe, pode.
    let longe = json!({"op": "puxar", "objeto": "base", "zona": "tudo", "vetor": [0, 0, 1],
                       "regiao": {"tipo": "esfera", "centro": [-15, 15, 8], "raio": 5}});
    m.certo(longe);
    exata(&m, 2.5, 0.3);
    // Levada de lugar, a casca e o encaixe vão juntos.
    m.certo(json!({"op": "transformar", "objeto": "base", "zona": "tudo", "mover": [0, 0, 3]}));
    let [a, b] = m.raio("base", [15.0, 0.0], [11.1, 15.9], 6.0);
    entre(a, 2.5 - E, 2.5);
    entre(b, 2.5 - E, 2.5);
}

/// O pincel age na casca, para na trava, e o encaixe exato volta por cima.
#[test]
fn na_peca_mista_o_traco_para_na_trava_e_o_encaixe_continua_exato() {
    let mut m = mista("formula-trava");
    let perto = json!({"tipo": "caixa", "min": [-40, 8, 7], "max": [40, 40, 9]});
    m.certo(json!({"op": "subdividir", "objeto": "base", "zona": perto, "vezes": 4}));
    let t = Trava {
        area: Regiao::nova(Forma::Esfera {
            centro: [-17.0, 15.0, 8.0],
            raio: 3.0,
        }),
        por: Origem::Aprovada,
        motivo: "ok".into(),
        versao: "v00".into(),
        em: String::new(),
    };
    m.s.gravar(None).unwrap();
    let versao = m.s.trabalho.estado.atual.clone();
    m.s.trabalho.travar("selo", Trava { versao, ..t }).unwrap();
    let lisa = m.peca("base").malha.clone();
    let pincel = json!({"raio_mm": 4, "efeito": {"tipo": "relevo", "mm": 0.4}});
    let avisos = m.certo(json!({"op": "traco", "objeto": "base", "tracos": [
        {"pincel": pincel, "pontos": [[-11, 15, 8], [-13, 15, 8]]}]}));
    assert!(
        avisos[0].contains("presos pela área travada selo"),
        "{avisos:?}"
    );
    consta(&avisos, "continua exato: pinos, furos, apoio");
    assert!(m.peca("base").malha != lisa);
    exata(&m, 2.5, 0.3);
}

#[test]
fn a_figura_ganha_base_por_formula() {
    let mut m = Mesa::nova("formula-figura", &figura());
    let antes = m.peca("Figura").malha.clone();
    let juntar = |d: f64| {
        json!({"op": "juntar_formula", "peca": "Figura", "medidas": {"d": d, "furo": 4},
        "passos": [
            {"nome": "base", "forma": {"tipo": "cilindro", "diametro": "d", "altura": 3}, "posicao": [0, 0, -2]},
            {"nome": "furo", "faz": "tirar", "forma": {"tipo": "furo", "diametro": "furo", "altura": 6}, "posicao": [0, 0, -2]},
        ]})
    };
    m.certo(juntar(50.0));
    let o = m.peca("Figura").clone();
    let certo = 20.0 * 20.0 * 29.0 + PI * 625.0 * 3.0 - PI * 4.0 * 6.0;
    entre(volume(&o.malha), certo - 6.0, certo + 0.5);
    assert!(o.casca.as_ref().unwrap().malha == antes);
    m.certo(json!({"op": "trocar_medida", "medidas": {"d": 40}}));
    assert!(m.peca("Figura").casca.as_ref().unwrap().malha == antes);
    let direto = {
        let mut n = Mesa::nova("formula-figura-2", &figura());
        n.certo(juntar(40.0));
        n.peca("Figura").malha.clone()
    };
    // Trocar dá a mesma figura de quem pediu 40 desde o começo: não sobra marca.
    assert!(direto == m.peca("Figura").malha);
    // Mais uma parte na mesma peça.
    let logo = json!({"op": "juntar_formula", "peca": "Figura", "passos": [
        {"nome": "marca", "forma": {"tipo": "texto", "texto": "A", "altura": 6, "espessura": 2},
         "posicao": [0, 0, 29]}]});
    m.certo(logo.clone());
    m.negado(logo, "já tem uma parte chamada marca");
    entre(m.peca("Figura").malha.medir().maximo[2], 31.0, 31.0);
    // A mudança fora da caixa da fórmula seria recusada; aqui o resto não anda.
    let v = m.s.gravar(Some("com base")).unwrap();
    let lida = arquivos::ler(&m.s.trabalho.pasta.join(format!("{v}.mixer")), None)
        .unwrap()
        .cena;
    assert!(lida == *m.s.cena());
    assert!(m.pasta.0.exists());
}

#[test]
fn o_numero_gravado_na_figura_e_na_peca_mista_segue_a_medida() {
    let gravar = |texto: &str, d: f64| {
        json!({"op": "juntar_formula", "peca": "Figura", "medidas": {"d": d}, "passos": [
            {"nome": "base", "forma": {"tipo": "cilindro", "diametro": 50, "altura": 3}, "posicao": [0, 0, -2]},
            {"nome": "numero", "faz": "tirar", "forma": {"tipo": "texto", "texto": texto, "altura_letra": 6,
             "espessura": 1}, "posicao": [0, -17, 0.4]}]})
    };
    let mut m = Mesa::nova("formula-numero", &figura());
    let antes = m.peca("Figura").malha.clone();
    m.certo(gravar("{d:.1f}", 25.5));
    let primeira = m.peca("Figura").malha.clone();
    m.certo(json!({"op": "trocar_medida", "medidas": {"d": 31}}));
    let mut n = Mesa::nova("formula-numero-2", &figura());
    n.certo(gravar("31.0", 1.0));
    assert!(m.peca("Figura").malha != primeira);
    assert!(m.peca("Figura").malha == n.peca("Figura").malha);
    assert!(m.peca("Figura").casca.as_ref().unwrap().malha == antes);

    // Peça mista: o número é exato, a casca fica como está.
    let mut m = mista_com_numero();
    let casca = m.peca("base").casca.clone();
    let primeira = m.peca("base").malha.clone();
    m.certo(json!({"op": "trocar_medida", "medidas": {"d": 31}}));
    assert!(m.peca("base").malha != primeira);
    assert!(m.peca("base").casca == casca);
    volume(&m.peca("base").malha);
}

fn mista_com_numero() -> Mesa {
    let mut m = Mesa::nova("formula-numero-mista", &figura());
    m.certo(json!({"op": "peca_formula", "nome": "base", "medidas": {"d": 25.5}, "passos": [
        {"nome": "corpo", "forma": {"tipo": "cilindro", "diametro": 80, "altura": 6}},
        {"nome": "numero", "faz": "tirar", "forma": {"tipo": "texto", "texto": "{d}", "altura_letra": 12,
         "espessura": 2}, "posicao": [0, 0, 5]}], "posicao": [100, 0, 0]}));
    m.certo(json!({"op": "esculpir_casca", "peca": "base", "exato": ["numero"]}));
    m
}

#[test]
fn a_folga_do_perfil_so_muda_quando_se_pede() {
    let mut m = Mesa::nova("formula-folga", &figura());
    m.certo(base());
    let outra = json!({"encaixes": {"tipos": {"pino": {"folga_mm": 0.4}}}});
    let plano = |op: Value| Plano::ler(&json!({"config": outra, "operacoes": [op]})).unwrap();
    let r =
        m.s.corrigir(&plano(json!({"op": "trocar_medida", "peca": "base"})))
            .unwrap();
    assert_eq!(r.motivos, Vec::<String>::new());
    consta(&r.avisos, "base: folga(pino): de 0,3 para 0,4 mm");
    consta(&r.avisos, "base: furo: de 5,6 para 5,8 mm");
}

#[test]
fn medida_de_encaixe_sem_confirmar_nao_se_exporta() {
    let mut m = Mesa::nova("formula-confirma", &figura());
    let mut b = base();
    b["medidas"]["pino"] = json!({"valor": 5, "fonte": "foto", "encaixe": true});
    m.certo(b);
    let nada = Default::default();
    assert_eq!(
        m.s.cena().medidas_sem_confirmar(&nada),
        ["base: pino = 5 mm (tirada de foto)"]
    );
    m.certo(json!({"op": "trocar_medida", "peca": "base", "confirmar": ["pino"]}));
    assert!(m.s.cena().medidas_sem_confirmar(&nada).is_empty());
}

#[test]
fn peca_em_pedacos_ou_so_de_nome_errado_e_recusada() {
    let mut m = Mesa::nova("formula-pedacos", &figura());
    let bola = |x: f64| json!({"forma": {"tipo": "esfera", "raio": 3}, "posicao": [x, 50, 0]});
    let mut p = json!({"op": "peca_formula", "nome": "bolas", "passos": [bola(0.0), bola(20.0)]});
    m.negado(p.clone(), "saiu em 2 partes soltas");
    p["soltas"] = json!(true);
    m.certo(p);
    recusou(
        m.pedir(
            json!({"op": "peca_formula", "nome": "x", "passos": [{"forma": {"tipo": "nada"}}]}),
        )
        .map(|_| ()),
        "",
    );
}

/// A recusa de nome em branco só vale para peça e parte novas: o arquivo antigo continua servindo.
#[test]
fn arquivo_com_nome_em_branco_abre_e_troca_medida() {
    for (nome, peca, parte) in [
        ("branco-peca", " ", "corpo"),
        ("sinal-peca", "--", "corpo"),
        ("branco-parte", "base", ""),
    ] {
        let mut m = Mesa::nova(nome, &figura());
        m.certo(base());
        let mut c = m.s.cena().clone();
        let i = c.peca("base").unwrap();
        c.objetos[i].nome = peca.into();
        let f = c.objetos[i].formula.as_mut().unwrap();
        f.passos[0].nome = parte.into();
        let arquivo = m.pasta.0.join("antigo.mixer");
        arquivos::gravar(&c, &arquivo).unwrap();
        let aberta = arquivos::ler(&arquivo, None).unwrap().cena;
        assert!(aberta.objetos[i] == c.objetos[i]);
        let mut m = Mesa::nova(&format!("{nome}-aberto"), &aberta);
        m.certo(json!({"op": "trocar_medida", "medidas": {"diametro": 70}}));
        let d = m.s.cena().objetos[i].malha.medir();
        entre(d.maximo[0] - d.minimo[0], 69.98, 70.0);
    }
}
