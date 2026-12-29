//! Passos 4.4, 4.5, 4.9 e 4.11 dentro de um plano: a zona em palavras, a expectativa
//! que impede a operação de começar e a área que mudou demais.

use crate::{
    boneco::{Boneco, boneco, cena},
    comum::{Pasta, blocos, consta, recusou},
    versoes::ficha,
};
use glam::DVec3;
use motor::{
    Cena,
    contrato::{Dado, Exigencia, Operacao},
    frase::limpo,
    guia::Guia,
    plano::Plano,
    recibo::Expectativa,
    regiao::{Forma, Regiao, Regioes},
    sessao::{Proposta, Resultado, Sessao},
    trabalho::{Fim, MAPA, Trabalho, gravar_json},
    zona::{Alcance, Zona},
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

/// Empurra os vértices de dentro de uma caixa.
#[derive(Deserialize, JsonSchema)]
struct Empurrar {
    de: [f32; 3],
    ate: [f32; 3],
    /// Para onde, em mm.
    passo: [f32; 3],
}

impl Operacao for Empurrar {
    const NOME: &'static str = "empurrar";
    const DESCRICAO: &'static str = "só para teste";
    const SERVE_PARA: &'static [&'static str] = &["teste"];
    const ALTERA: &'static [Dado] = &[Dado::Forma];
    const EXIGE: &'static [Exigencia] = &[Exigencia::ZonaLocal];
    const MUDANCA_MAX_MM: f64 = 5.0;

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        for p in &mut cena.objetos[alvo[0]].malha.posicoes {
            if (0..3).all(|i| (self.de[i]..=self.ate[i]).contains(&p[i])) {
                (0..3).for_each(|i| p[i] += self.passo[i]);
            }
        }
        Ok(())
    }
}

fn guia(b: &Boneco) -> Guia {
    Guia {
        regioes: Regioes::new(),
        mapa: Some(b.mapa.clone()),
        ..Guia::default()
    }
}

fn area(p: &str) -> Zona {
    Zona::Area(p.into())
}

fn espera(t: &str) -> [Expectativa; 1] {
    [Expectativa::ler(t).unwrap()]
}

fn sessao(p: &Pasta) -> Sessao {
    let t = Trabalho::criar(&p.0.join("t"), ficha(), cena()).unwrap();
    assert!(
        t.mapa().unwrap().unwrap().nomes.is_empty(),
        "nasce dividido"
    );
    gravar_json(&t.pasta.join(MAPA), &boneco().mapa).unwrap();
    let mut s = Sessao::abrir(t).unwrap();
    s.registro.registrar::<Empurrar>();
    s
}

/// Empurra 0,3 mm para fora o dorso de uma mão: `sinal` é o lado do X.
fn na_mao(sinal: f32) -> Value {
    let (a, b) = (15.0 * sinal, 17.0 * sinal);
    json!({"op": "empurrar", "de": [a.min(b), -3.0, 15.0], "ate": [a.max(b), -3.0, 18.0],
        "passo": [0.0, -0.3, 0.0]})
}

fn corrigir(s: &mut Sessao, v: Value) -> Result<Resultado, String> {
    s.corrigir(&Plano::ler(&v).unwrap())
}

#[test]
fn a_descricao_vira_a_superficie_dela() {
    let b = boneco();
    let g = guia(&b);
    let a = g.achar(&area("mão direita"), &[], cena()).unwrap();
    consta(&a.avisos, "zona entendida como: mão direita");
    let s = a.zona.marcar(cena(), &g.regioes).unwrap();
    let m = &cena().objetos[0].malha;
    for (v, p) in m.posicoes.iter().enumerate() {
        assert_eq!(s.vertices[0][v], p[0] <= -14.0, "{p:?}");
    }
    // O nome de uma parte também serve onde ia o de uma região.
    let nome = g.achar(&Zona::Nome("mão direita".into()), &[], cena());
    assert_eq!(nome.unwrap().zona, a.zona);
    // Região guardada continua valendo, e ganha do nome de parte.
    let mut g = g;
    let topo = Regiao::nova(Forma::Esfera {
        centro: [0.0, 0.0, 27.0],
        raio: 2.0,
    });
    g.regioes.insert("camisa".into(), topo);
    let z = Zona::Nome("camisa".into());
    assert_eq!(g.achar(&z, &[], cena()).unwrap().zona, z);
    assert_eq!(g.trocar(&Zona::Tudo, cena()).unwrap(), Zona::Tudo);
}

#[test]
fn na_duvida_a_zona_e_recusada() {
    let g = guia(&boneco());
    let achar = |p: &str| g.achar(&area(p), &[], cena());
    recusou(achar("mão"), "zona: \"mão\" serve para 2 áreas");
    recusou(achar("asa"), "zona: não conheço \"asa\"");
    let sem = Guia::default();
    recusou(
        sem.achar(&area("em 0, 0, 27"), &[], cena()),
        "ainda não foi dividida",
    );
    recusou(
        area("camisa").area(&Regioes::new()),
        "só se acha dentro de um trabalho",
    );
    recusou(
        sem.trocar(&Zona::Nome("pe".into()), cena())
            .and_then(|z| z.area(&sem.regioes)),
        "não há região pe",
    );
}

#[test]
fn a_expectativa_vale_para_qualquer_zona() {
    let g = guia(&boneco());
    let topo = Zona::Forma(Forma::Caixa {
        min: [-4.0, -4.0, 26.9],
        max: [4.0, 4.0, 28.0],
    });
    let certo = g.achar(&topo, &espera("um pedaço, só o cabelo, 36 mm²"), cena());
    let certo = certo.unwrap();
    assert_eq!((certo.zona, certo.avisos.len()), (topo.clone(), 0));
    let r = g.achar(&topo, &espera("só a mão direita"), cena());
    recusou(
        r,
        "nada começou: 100% da área está fora de \"a mão direita\"",
    );
    let r = g.achar(&Zona::Tudo, &espera("até 15 mm"), cena());
    recusou(r, "tem 48.0 mm, e não até 15 mm");
}

#[test]
fn com_a_expectativa_errada_a_operacao_nem_comeca() {
    let p = Pasta::nova("espera");
    let mut s = sessao(&p);
    let r = corrigir(
        &mut s,
        json!({"zona": {"area": "mão direita"}, "espera": "um pedaço, até 5 mm",
            "operacoes": [na_mao(-1.0)]}),
    );
    recusou(r, "nada começou: tem 10.0 mm, e não até 5 mm");
    // A da operação vale junto com a do plano.
    let mut op = na_mao(-1.0);
    op["espera"] = "só a mão esquerda".into();
    let r = corrigir(
        &mut s,
        json!({"zona": {"area": "mão direita"}, "espera": "um pedaço", "operacoes": [op]}),
    );
    recusou(r, "nada começou: 100% da área está fora");
    assert_eq!(s.cena(), cena(), "a figura não mudou");
    assert!(s.passos().is_empty());
    let l: Vec<_> = s.trabalho.tentativas().collect();
    assert!(
        l.iter()
            .all(|t| t.resultado == Fim::Erro && t.medidas.is_empty())
    );
    assert_eq!(l.len(), 2, "o pedido errado também fica no histórico");

    let r = corrigir(
        &mut s,
        json!({"zona": {"area": "mão direita"}, "espera": "um pedaço, só a mão direita, até 15 mm",
            "operacoes": [na_mao(-1.0)]}),
    );
    let r = r.unwrap();
    assert_eq!(r.motivos, [""; 0]);
    consta(&r.avisos, "zona entendida como: mão direita");
    assert_eq!(s.passos().len(), 1);
}

#[test]
fn a_zona_em_palavras_segura_a_operacao() {
    let p = Pasta::nova("segura");
    let mut s = sessao(&p);
    let plano = |op: Value| json!({"zona": {"area": "mão direita"}, "operacoes": [op]});
    let r = corrigir(&mut s, plano(na_mao(1.0))).unwrap();
    consta(&r.motivos, "mudou fora da zona");
    assert_eq!(s.cena(), cena());
    recusou(
        corrigir(
            &mut s,
            json!({"zona": {"area": "mão"}, "operacoes": [na_mao(1.0)]}),
        ),
        "serve para 2 áreas",
    );

    // A face de dentro do dedo vizinho está a 1 mm, dentro da margem, mas só pelo ar.
    let dedo = json!({"op": "empurrar", "de": [-24.0, 0.0, 15.0], "ate": [-20.0, 0.0, 18.0],
        "passo": [0.0, 0.2, 0.0]});
    let no_dedo = json!({"area": "até 4 mm de -23.5, -1, 16.5"});
    let r = corrigir(&mut s, json!({"zona": no_dedo, "operacoes": [dedo]})).unwrap();
    consta(&r.motivos, "mudou fora da zona");
}

#[test]
fn a_margem_anda_pela_superficie() {
    // Chapa de 1 mm: a zona é um disco em cima, com 1,5 mm de margem.
    let c = Cena::de("Figura", blocos([0, 0, 0], [20, 20, 1], &|_| true));
    let g = Guia::default();
    let z = g
        .achar(&area("até 4 mm de 10, 10, 1"), &[], &c)
        .unwrap()
        .zona;
    let a = z.achar(&c, &g.regioes, 1.5).unwrap();
    let dentro = |p: [f64; 3]| a.dentro("Figura", &[DVec3::from(p)])[0];
    assert!(dentro([10.0, 10.0, 1.0]) && dentro([15.0, 10.0, 1.0]));
    assert!(!dentro([17.0, 10.0, 1.0]), "passou da margem");
    assert!(!dentro([10.0, 10.0, 0.0]), "é o outro lado da parede");
    assert!(dentro([10.0, 10.0, 1.4]), "o que cresceu a partir dela");
    assert!(!dentro([10.0, 10.0, 3.0]));
    assert_eq!(a.dentro("outra", &[DVec3::ZERO]), [false]);
    // Sem margem, a beirada da área ainda é dela.
    let mut r = z.area(&g.regioes).unwrap().unwrap();
    r.peca = Some("Figura".into());
    let a = Alcance::novo(&r, &c, 0.0).unwrap();
    assert!(a.dentro("Figura", &[[10.0, 10.0, 1.0].into()])[0]);
    assert!(!a.dentro("Figura", &[[16.0, 10.0, 1.0].into()])[0]);
    r.peca = Some("pe".into());
    recusou(Alcance::novo(&r, &c, 0.0), "não existe");
}

#[test]
fn area_que_mudou_demais_avisa_e_nao_comeca() {
    let p = Pasta::nova("mudou");
    let mut s = sessao(&p);
    let mao = [-24.0, -3.0, 14.0];
    let sobe =
        json!({"op": "empurrar", "de": mao, "ate": [-14.5, 3.0, 19.0], "passo": [0.0, 0.0, 2.0]});
    let plano = json!({"zona": {"area": "mão direita"}, "zona_margem_mm": 3, "aceitar": {"parede": "é teste"},
        "operacoes": [sobe]});
    let r = corrigir(&mut s, plano.clone()).unwrap();
    assert_eq!(r.motivos, [""; 0]);
    // De novo: a superfície não é mais a que ganhou nome.
    recusou(
        corrigir(&mut s, plano.clone()),
        "a superfície mudou demais desde que ganhou nome",
    );
    // No mesmo plano, quem mudou foi o passo de antes: aí é só aviso.
    s.desfazer().unwrap();
    let dois = json!({"zona": {"area": "mão direita"}, "zona_margem_mm": 3, "aceitar": {"parede": "é teste"},
        "operacoes": [sobe, sobe]});
    let r = corrigir(&mut s, dois).unwrap();
    consta(&r.avisos, "zona: a superfície mudou demais");
}

#[test]
fn proposta_de_fora_tambem_aceita_descricao() {
    let p = Pasta::nova("fora");
    let mut s = sessao(&p);
    let mut nova = cena().clone();
    for p in &mut nova.objetos[0].malha.posicoes {
        if p[2] == 27.0 {
            p[2] += 0.5;
        }
    }
    let mut proposta = |zona: Zona| {
        s.propor(Proposta {
            nome: "à mão".into(),
            cena: nova.clone(),
            zona,
            margem: 1.0,
            altera: vec![Dado::Forma],
            mudanca_max_mm: 2.0,
            pedido: json!({}),
            plugin: None,
        })
    };
    consta(
        &proposta(area("calça")).unwrap().motivos,
        "mudou fora da zona",
    );
    let r = proposta(area("cabelo")).unwrap();
    assert_eq!(r.motivos, [""; 0]);
    consta(&r.avisos, "cabeça > cabelo");
}

#[test]
fn o_plano_le_a_zona_e_a_expectativa() {
    let v = json!({"zona": {"area": "camisa - gola"}, "espera": "um pedaço",
        "operacoes": [{"op": "x", "espera": "até 9 mm", "zona": {"area": "gola"}}]});
    let p = Plano::ler(&v).unwrap();
    assert_eq!(p.zona, Some(area("camisa - gola")));
    assert_eq!(p.espera, Some(espera("um pedaço")[0].clone()));
    assert_eq!(p.operacoes[0].zona, Some(area("gola")));
    assert_eq!(p.operacoes[0].espera, Some(espera("até 9 mm")[0].clone()));
    assert_eq!(p.operacoes[0].parametros, json!({}));
    assert_eq!(Zona::ler(&area("gola").em_json()).unwrap(), area("gola"));
    recusou(Zona::ler(&json!({"area": " "})), "não entendi a zona");
    recusou(
        Plano::ler(&json!({"espera": "bonita", "operacoes": [{"op": "x"}]})),
        "não entendi \"bonita\"",
    );
    recusou(
        Plano::ler(&json!({"espera": 3, "operacoes": [{"op": "x"}]})),
        "espera precisa ser um texto",
    );
    recusou(
        Plano::ler(&json!({"op": "x", "espera": 3})),
        "espera precisa ser um texto",
    );
    assert_eq!(limpo("Mão"), "mao");
}

#[test]
fn duas_cascas_no_mesmo_ponto_nao_se_adivinha() {
    let lasca = blocos([4, 0, 0], [6, 2, 2], &|_| true);
    let corpo = blocos([0, 0, 0], [4, 4, 4], &|_| true);
    let c = Cena::de("Figura", motor::formas::juntar(&[corpo, lasca]));
    let achar = |centro: [f64; 3]| Regiao::nova(Forma::Casca { centro }).achar(&c);
    recusou(
        achar([4.0, 1.0, 1.0]),
        "duas cascas se encostam neste ponto",
    );
    assert_eq!(
        achar([6.0, 1.0, 1.0]).unwrap().tamanho.maximo,
        [6.0, 2.0, 2.0]
    );
}

/// Auxílio de tamanho 3: `--area "tudo"` tinha virado uma casca de 1 mm em volta da
/// figura, e aumentar a figura inteira era recusado.
#[test]
fn tudo_em_palavras_e_a_figura_inteira() {
    let g = guia(&boneco());
    let a = g.achar(&area("tudo"), &[], cena()).unwrap();
    assert_eq!(a.zona, Zona::Tudo);
    consta(&a.avisos, "zona entendida como");
    let a = g.achar(&area("tudo"), &espera("48 mm"), cena()).unwrap();
    assert_eq!(a.zona, Zona::Tudo);
    recusou(
        g.achar(&area("tudo"), &espera("até 15 mm"), cena()),
        "tem 48.0 mm, e não até 15 mm",
    );

    let p = Pasta::nova("tudo-em-palavras");
    let mut s = sessao(&p);
    let maior = json!({"zona": {"area": "tudo"}, "operacoes": [{"op": "escalar", "fator": 1.2}]});
    let r = corrigir(&mut s, maior).unwrap();
    assert_eq!(r.motivos, [""; 0]);
    // Quem exige uma área de verdade continua recusando a figura inteira.
    let r = corrigir(
        &mut s,
        json!({"zona": {"area": "tudo"}, "operacoes": [na_mao(-1.0)]}),
    );
    recusou(r, "empurrar exige uma zona de verdade");
}
