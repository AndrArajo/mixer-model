//! Passos 3.3, 3.4, 3.5, 3.7, 3.8 e 3.13: a sessão, com operações feitas para
//! quebrar a malha.

use crate::{
    comum::{Pasta, consta, recusou},
    versoes::{bola, ficha},
};
use motor::{
    Cena,
    conferencia::{Origem, Trava},
    contrato::{Dado, Exigencia, Operacao},
    plano::Plano,
    regiao::{Forma, Regiao},
    sessao::{Proposta, Sessao},
    trabalho::{Fim, Trabalho},
    zona::Zona,
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::fs;

/// Estraga a figura de um jeito escolhido, sem avisar.
#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Estrago {
    Furar,
    Avesso,
    Sumir,
    ForaDaLista,
    Nada,
    Falhar,
}

#[derive(Deserialize, JsonSchema)]
struct Quebrar {
    /// Como estragar.
    como: Estrago,
}

impl Operacao for Quebrar {
    const NOME: &'static str = "quebrar";
    const DESCRICAO: &'static str = "só para teste";
    const SERVE_PARA: &'static [&'static str] = &["teste"];
    const ALTERA: &'static [Dado] = &[Dado::Forma, Dado::Triangulos];
    const EXIGE: &'static [Exigencia] = &[Exigencia::MalhaFechada];
    const MUDANCA_MAX_MM: f64 = 50.0;

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let m = &mut cena.objetos[alvo[0]].malha;
        match self.como {
            Estrago::Furar => drop(m.triangulos.pop()),
            Estrago::Avesso => m.triangulos.iter_mut().for_each(|t| t.swap(0, 1)),
            Estrago::Sumir => cena.objetos.clear(),
            Estrago::ForaDaLista => m.triangulos[0] = [0, 1, 1_000_000],
            Estrago::Nada => {}
            Estrago::Falhar => return Err("não achei onde".into()),
        }
        Ok(())
    }
}

fn sessao(p: &Pasta) -> Sessao {
    let t = Trabalho::criar(&p.0.join("t"), ficha(), &bola()).unwrap();
    let mut s = Sessao::abrir(t).unwrap();
    s.registro.registrar::<Quebrar>();
    s
}

fn plano(v: Value) -> Plano {
    Plano::ler(&v).unwrap()
}

fn maior(fator: f64) -> Plano {
    plano(
        json!({"zona": "tudo", "descricao": "cresce", "operacoes": [{"op": "escalar", "fator": fator}]}),
    )
}

fn altura(c: &Cena) -> f64 {
    c.objetos[0].malha.medir().maximo[2]
}

#[test]
fn operacao_que_quebra_a_malha_volta_sozinha() {
    let p = Pasta::nova("quebra");
    let mut s = sessao(&p);
    for (como, diz) in [
        (
            "furar",
            "quebrar: Figura: quebrou a malha: de 0 para 3 arestas de borda",
        ),
        ("avesso", "virada do avesso"),
        ("sumir", "sumiu a peça Figura"),
        ("fora_da_lista", "quebrou a malha"),
        ("nada", "não mudou nada"),
        ("falhar", "quebrar: não achei onde"),
    ] {
        let v = json!({"zona": "tudo", "operacoes": [{"op": "quebrar", "como": como}]});
        let r = s.corrigir(&plano(v)).unwrap();
        consta(&r.motivos, diz);
        assert!(r.cena.is_none());
        assert_eq!(
            s.cena(),
            &bola(),
            "{como}: a figura precisa continuar igual"
        );
        assert!(s.passos().is_empty());
        recusou(s.gravar(None), "não há nada novo para gravar");
    }
    assert_eq!(s.trabalho.versoes().count(), 1);
    let l: Vec<Fim> = s.trabalho.tentativas().map(|t| t.resultado).collect();
    assert_eq!(
        l,
        [Fim::Recusada; 6],
        "a tentativa ruim também fica no histórico"
    );
}

#[test]
fn um_erro_no_meio_desfaz_o_plano_inteiro() {
    let p = Pasta::nova("meio");
    let mut s = sessao(&p);
    let r = s.corrigir(&plano(json!({"zona": "tudo", "operacoes": [
        {"op": "escalar", "fator": 1.2},
        {"op": "quebrar", "como": "furar"},
        {"op": "escalar", "fator": 1.2},
    ]})));
    let r = r.unwrap();
    assert_eq!(r.medidas.len(), 2, "para na que quebrou");
    assert!(r.medidas[0].1.passou());
    assert_eq!(s.cena(), &bola());
}

#[test]
fn sem_zona_o_motor_pergunta() {
    let p = Pasta::nova("sem-zona");
    let mut s = sessao(&p);
    let sem = plano(json!({"op": "escalar", "fator": 2}));
    recusou(s.corrigir(&sem), "falta dizer a zona");
    let t = s.trabalho.tentativas().last().unwrap();
    assert_eq!(t.resultado, Fim::Erro);
    consta(&t.motivos, "escalar: escalar: falta dizer a zona");
    recusou(
        s.corrigir(&plano(json!({"op": "voar"}))),
        "não conheço a operação voar",
    );
    // A região da própria operação já diz a área.
    let topo = json!({"tipo": "esfera", "centro": [0, 0, 20], "raio": 6});
    let r = s.corrigir(&plano(
        json!({"op": "escalar", "fator": 1.1, "regiao": topo}),
    ));
    assert!(r.unwrap().motivos.is_empty());
}

#[test]
fn zona_e_trava_valem_na_sessao() {
    let p = Pasta::nova("zona-trava");
    let mut s = sessao(&p);
    let v = json!({"zona": {"centro": [0, 0, 20], "raio": 3}, "operacoes": [{"op": "escalar", "fator": 1.1}]});
    consta(
        &s.corrigir(&plano(v)).unwrap().motivos,
        "mudou fora da zona",
    );
    let t = Trava {
        area: Regiao::nova(Forma::Esfera {
            centro: [0.0, -10.0, 10.0],
            raio: 3.0,
        }),
        por: Origem::Mao,
        motivo: "fiz à mão".into(),
        versao: "v00".into(),
        em: String::new(),
    };
    s.trabalho.travar("rosto", t).unwrap();
    consta(
        &s.corrigir(&maior(1.1)).unwrap().motivos,
        "área travada rosto",
    );
    assert_eq!(s.cena(), &bola());
    s.trabalho.aceitar_zona("rosto", "pode").unwrap();
    assert!(s.corrigir(&maior(1.1)).unwrap().motivos.is_empty());
}

#[test]
fn parede_fina_aceita_por_escrito() {
    let p = Pasta::nova("parede");
    let placa = Cena::de("Placa", motor::formas::chapa_fina(1.0));
    let t = Trabalho::criar(&p.0.join("t"), ficha(), &placa).unwrap();
    let mut s = Sessao::abrir(t).unwrap();
    let mut v = json!({"zona": "tudo", "operacoes": [{"op": "escalar", "fator": [1, 1, 0.4]}]});
    consta(
        &s.corrigir(&plano(v.clone())).unwrap().motivos,
        "afinou a parede",
    );
    v["aceitar"] = json!({"parede": "é a lâmina"});
    let r = s.corrigir(&plano(v)).unwrap();
    assert!(r.motivos.is_empty(), "{:?}", r.motivos);
    consta(&r.avisos, "parede fina aceita: é a lâmina");
}

#[test]
fn varios_comandos_seguidos_viram_uma_versao() {
    let p = Pasta::nova("varios");
    let mut s = sessao(&p);
    for f in [1.1, 1.2, 1.5] {
        s.corrigir(&maior(f)).unwrap();
    }
    assert_eq!(s.lugar(), "v00 + 3 passo(s) sem gravar");
    assert!((altura(s.cena()) - 20.0 * 1.1 * 1.2 * 1.5).abs() < 1e-3);
    assert_eq!(s.gravar(None), Ok("v01".into()));
    let v = s.trabalho.versao("v01").unwrap();
    assert_eq!(
        (v.rotulo.as_str(), v.descricao.as_str()),
        ("escalar", "cresce")
    );
    assert_eq!(v.tentativas, [1, 2, 3]);
    assert_eq!(&s.trabalho.cena("v01").unwrap(), s.cena());
    assert_eq!(s.lugar(), "v01");
}

#[test]
fn desfazer_e_refazer_passo_e_versao() {
    let p = Pasta::nova("passos");
    let t = Trabalho::criar(&p.0.join("t"), ficha(), &bola()).unwrap();
    let mut s = Sessao::continuar(t).unwrap();
    s.corrigir(&maior(1.1)).unwrap();
    s.gravar(Some("um")).unwrap();
    s.corrigir(&maior(1.2)).unwrap();
    s.corrigir(&maior(1.3)).unwrap();
    assert_eq!(s.desfazer(), Ok("v01 + 1 passo(s) sem gravar".into()));
    assert!((altura(s.cena()) - 26.4).abs() < 1e-3);
    assert_eq!(s.refazer(), Ok("v01 + 2 passo(s) sem gravar".into()));
    recusou(s.refazer(), "não há o que refazer");
    s.desfazer().unwrap();
    // Um passo novo apaga o que tinha sido desfeito.
    s.corrigir(&maior(2.0)).unwrap();
    recusou(s.refazer(), "não há o que refazer");
    s.desfazer().unwrap();
    s.desfazer().unwrap();
    assert_eq!(s.desfazer(), Ok("v00".into()), "sem passos, volta a versão");
    assert_eq!(s.cena(), &bola());
    recusou(s.desfazer(), "a v00 é a primeira");
    assert_eq!(s.refazer(), Ok("v01".into()));
    assert!((altura(s.cena()) - 22.0).abs() < 1e-3);
}

#[test]
fn salva_sozinha_e_recupera_depois_de_cair() {
    let p = Pasta::nova("recupera");
    let pasta = p.0.join("t");
    let t = Trabalho::criar(&pasta, ficha(), &bola()).unwrap();
    let mut s = Sessao::continuar(t).unwrap();
    s.corrigir(&maior(1.1)).unwrap();
    s.corrigir(&maior(1.2)).unwrap();
    let como_estava = s.cena().clone();
    drop(s); // Caiu sem gravar.
    let r = Sessao::abrir(Trabalho::abrir(&pasta).unwrap());
    recusou(r.map(|_| ()), "há um rascunho de 2 passo(s) sobre a v00");
    let mut s = Sessao::continuar(Trabalho::abrir(&pasta).unwrap()).unwrap();
    assert_eq!(s.cena(), &como_estava);
    s.desfazer().unwrap();
    s.corrigir(&maior(1.5)).unwrap();
    s.gravar(Some("recuperada")).unwrap();
    assert!((altura(s.cena()) - 33.0).abs() < 1e-3);
    let sobra = fs::read_dir(&pasta).unwrap().filter(|a| {
        a.as_ref()
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with("rascunho")
    });
    assert_eq!(sobra.count(), 0);
}

#[test]
fn rascunho_nao_troca_de_versao() {
    let p = Pasta::nova("rascunho-preso");
    let mut s = sessao(&p);
    s.corrigir(&maior(1.1)).unwrap();
    s.gravar(None).unwrap();
    let pasta = s.trabalho.pasta.clone();
    drop(s);
    let mut s = Sessao::continuar(Trabalho::abrir(&pasta).unwrap()).unwrap();
    s.corrigir(&maior(1.2)).unwrap();
    drop(s);
    // Em cima de outra versão, o rascunho seria gravado com a base errada.
    let mut t = Trabalho::abrir(&pasta).unwrap();
    recusou(t.ir("v00"), "há um rascunho de 1 passo(s) sobre a v01");
    t.ir("v01").unwrap();
    let mut s = Sessao::continuar(t).unwrap();
    assert_eq!(s.gravar(None), Ok("v02".into()));
    let base = s.trabalho.versao("v02").unwrap().base.clone();
    assert_eq!(base.as_deref(), Some("v01"));
}

#[test]
fn rascunho_jogado_fora() {
    let p = Pasta::nova("joga-fora");
    let pasta = p.0.join("t");
    let t = Trabalho::criar(&pasta, ficha(), &bola()).unwrap();
    let mut s = Sessao::continuar(t).unwrap();
    s.corrigir(&maior(1.1)).unwrap();
    drop(s);
    let mut t = Trabalho::abrir(&pasta).unwrap();
    assert_eq!(t.apagar_rascunho(), Ok(1));
    assert_eq!(t.apagar_rascunho(), Ok(0));
    assert_eq!(Sessao::abrir(t).unwrap().cena(), &bola());
}

#[test]
fn ensaiar_nao_cria_versao() {
    let p = Pasta::nova("ensaio");
    let mut s = sessao(&p);
    let l = [
        maior(1.1),
        plano(json!({"zona": "tudo", "operacoes": [{"op": "quebrar", "como": "furar"}]})),
        maior(1.3),
        plano(json!({"op": "voar"})),
    ];
    let r = s.ensaiar(&l).unwrap();
    assert!((altura(r[0].as_ref().unwrap().cena.as_ref().unwrap()) - 22.0).abs() < 1e-3);
    consta(&r[1].as_ref().unwrap().motivos, "quebrou a malha");
    assert!((altura(r[2].as_ref().unwrap().cena.as_ref().unwrap()) - 26.0).abs() < 1e-3);
    assert!(r[3].is_err());
    assert_eq!(s.cena(), &bola());
    assert!(s.passos().is_empty() && s.trabalho.versoes().count() == 1);
    assert!(s.trabalho.tentativas().all(|t| t.ensaio) && s.trabalho.tentativas().count() == 4);
    let resumo = s.trabalho.historico.last().unwrap().evento.resumo();
    assert!(
        resumo.starts_with("tentativa 4 (ensaio): recusada"),
        "{resumo}"
    );
}

fn proposta(cena: Cena, zona: Zona) -> Proposta {
    Proposta {
        nome: "de fora".into(),
        cena,
        zona,
        margem: 1.0,
        altera: vec![Dado::Forma],
        mudanca_max_mm: 1.0,
        pedido: json!({"de": "fora"}),
        plugin: Some(json!({"nome": "x"})),
    }
}

#[test]
fn proposta_de_fora_passa_pela_mesma_conferencia() {
    let p = Pasta::nova("proposta");
    let mut s = sessao(&p);
    let mut grande = bola();
    grande.objetos[0]
        .malha
        .posicoes
        .iter_mut()
        .for_each(|p| p[2] *= 1.04);
    let topo = Zona::Forma(Forma::Esfera {
        centro: [0.0, 0.0, 20.0],
        raio: 3.0,
    });
    consta(
        &s.propor(proposta(grande.clone(), topo)).unwrap().motivos,
        "mudou fora da zona",
    );
    recusou(
        s.propor(proposta(grande.clone(), Zona::Nome("x".into()))),
        "não há região x",
    );
    let r = s.propor(proposta(grande.clone(), Zona::Tudo)).unwrap();
    assert!(r.motivos.is_empty(), "{:?}", r.motivos);
    assert_eq!(s.cena(), &grande);
    let t = s.trabalho.tentativas().last().unwrap();
    assert_eq!(t.plugin, Some(json!({"nome": "x"})));
    assert_eq!(s.falhou("y", "caiu".into(), &json!({}), json!({})), "caiu");
    assert_eq!(s.trabalho.tentativas().last().unwrap().resultado, Fim::Erro);
}

#[test]
fn tentativas_saem_com_o_que_foi_decidido() {
    let p = Pasta::nova("julgadas");
    let mut s = sessao(&p);
    s.corrigir(&maior(1.1)).unwrap();
    s.gravar(None).unwrap();
    s.corrigir(&maior(1.2)).unwrap();
    s.gravar(None).unwrap();
    s.corrigir(&maior(1.3)).unwrap();
    s.trabalho.julgar("v01", true, "bom").unwrap();
    s.trabalho.descartar("v02", "ruim").unwrap();
    let l = s.trabalho.tentativas_julgadas();
    assert_eq!(
        l.iter().map(|t| t.1).collect::<Vec<_>>(),
        [Some(true), Some(false), None]
    );
    assert_eq!(l[0].0.pedido["operacoes"][0]["fator"], 1.1);
    assert!(l[0].0.medidas[0].1.mudanca.maior_mm > 1.0);
}
