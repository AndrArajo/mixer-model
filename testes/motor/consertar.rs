//! Passos 8.8 e 8.9: consertar, medir de novo, recusar o que cria problema e repetir.

use crate::{
    comum::{Pasta, blocos, recusou},
    problemas::estragada,
    versoes::ficha,
};
use motor::{
    Cena,
    analise::{Relatorio, analisar_com, analisar_de_novo},
    camadas::Config,
    consertar::{Conserto, Medidor, Quais, Troca, consertar},
    exame::Exame,
    formas,
    guia::Guia,
    plugin::Autorizacao,
    problemas::Lista,
    sessao::Sessao,
    trabalho::Trabalho,
};
use serde_json::{Value, json};

struct Mesa {
    s: Sessao,
    antes: (Relatorio, Lista),
    config: Config,
    guia: Guia,
    pasta: Pasta,
}

impl Mesa {
    fn nova(nome: &str, cena: &Cena) -> Self {
        let p = Pasta::nova(nome);
        let t = Trabalho::criar(&p.0.join("t"), ficha(), cena).unwrap();
        let (config, guia) = (t.config.clone(), t.guia().unwrap());
        let e = Exame {
            config: &config,
            perfil: "fdm",
            guia: &guia,
            pasta: &p.0,
            autorizado: Autorizacao::default(),
        };
        let r = e.fazer(cena).unwrap();
        let l = Lista::default().seguinte("v00", "fdm", e.achados(&r).unwrap());
        Self {
            s: Sessao::abrir(t).unwrap(),
            antes: (r, l),
            config,
            guia,
            pasta: p,
        }
    }

    fn fazer(&mut self, quais: &Quais, troca: Troca) -> Result<Conserto, String> {
        let e = Exame {
            config: &self.config,
            perfil: "fdm",
            guia: &self.guia,
            pasta: &self.pasta.0,
            autorizado: Autorizacao::default(),
        };
        consertar(&mut self.s, &e, self.antes.clone(), quais, troca)
    }

    fn codigo(&self, regra: &str) -> String {
        let l = &self.antes.1.itens;
        let p = l.iter().find(|p| p.achado.regra == regra);
        p.unwrap_or_else(|| panic!("falta {regra} em {l:?}"))
            .codigo
            .clone()
    }
}

fn so_o_motor(_: &motor::imprimir::Achado) -> Result<Option<Value>, String> {
    Ok(None)
}

#[test]
fn os_seguros_somem_e_nao_nasce_outro() {
    let mut m = Mesa::nova("conserto-seguros", &Cena::de("Figura", estragada()));
    let havia = m.antes.1.itens.len();
    assert!(havia >= 3);
    let c = m.fazer(&Quais::Seguros, &so_o_motor).unwrap();
    assert!(c.recusados.is_empty(), "{:?}", c.recusados);
    assert!(c.lista.itens.iter().all(|p| !p.achado.seguro));
    assert_eq!(c.feitos.len() + c.lista.itens.len(), havia, "nenhum novo");
    assert!(c.novos.is_empty() && c.faltou_tentar.is_empty());
    assert!((1..=3).contains(&c.medidas));
    let f = &c.relatorio.pecas[0];
    assert!(f.defeitos.furos.is_empty() && f.farelos == 0 && f.defeitos.vertices_soltos == 0);
    // Os passos estão na sessão e viram uma versão só.
    assert_eq!(m.s.passos().len(), c.passos.len());
    assert_eq!(m.s.gravar(None).unwrap(), "v01");
    // De novo: não há o que fazer.
    m.antes = (c.relatorio, c.lista);
    let c = m.fazer(&Quais::Seguros, &so_o_motor).unwrap();
    assert!(c.passos.is_empty() && c.medidas == 0 && c.feitos.is_empty());
}

#[test]
fn um_codigo_conserta_so_aquele() {
    let mut m = Mesa::nova("conserto-um", &Cena::de("Figura", estragada()));
    let p = m.codigo("furos");
    let c = m
        .fazer(&Quais::Codigos(vec![p.to_lowercase()]), &so_o_motor)
        .unwrap();
    assert_eq!(c.feitos.iter().map(|p| &p.codigo).collect::<Vec<_>>(), [&p]);
    assert!(c.lista.itens.iter().any(|p| p.achado.regra == "farelos"));
    recusou(
        m.fazer(&Quais::Codigos(vec!["P99".into()]), &so_o_motor),
        "não conheço P99",
    );
}

/// A parede fina só engrossa quando a pessoa pede pelo código.
#[test]
fn o_que_muda_a_figura_so_com_o_codigo() {
    let chapa = blocos([-15, -15, 0], [15, 15, 25], &|[x, y, z]| {
        z < 10 || (x == 0 && y.abs() < 10)
    });
    let mut m = Mesa::nova("conserto-parede", &Cena::de("Figura", chapa));
    let p = m.codigo("paredes_finas");
    let c = m.fazer(&Quais::Seguros, &so_o_motor).unwrap();
    assert!(c.lista.achar(&p).is_ok());
    let c = m
        .fazer(&Quais::Codigos(vec![p.clone()]), &so_o_motor)
        .unwrap();
    assert!(
        c.feitos.iter().chain(&c.parte).any(|x| x.codigo == p),
        "{:?}",
        c.recusados
    );
}

/// O conserto de uma parede age só no lugar dela, e não na peça inteira.
#[test]
fn a_parede_engrossa_so_onde_o_codigo_diz() {
    let duas = blocos([-30, -10, 0], [30, 10, 25], &|[x, y, z]| {
        z < 10 || ([-20, 20].contains(&x) && y.abs() < 8)
    });
    let mut m = Mesa::nova("conserto-lugar", &Cena::de("Figura", duas.clone()));
    let p = m.codigo("paredes_finas");
    let centro = m.antes.1.achar(&p).unwrap().achado.centro.unwrap();
    let c = m.fazer(&Quais::Codigos(vec![p]), &so_o_motor).unwrap();
    assert!(c.recusados.is_empty(), "{:?}", c.recusados);
    // A outra chapa, do outro lado, fica como estava.
    let agora = &m.s.cena().objetos[0].malha.posicoes;
    let mexeu = duas.posicoes.iter().zip(agora).filter(|(a, b)| a != b);
    let lados: Vec<bool> = mexeu
        .map(|(a, _)| f64::from(a[0]) * centro[0] > 0.0)
        .collect();
    assert!(!lados.is_empty() && lados.iter().all(|l| *l));
}

/// Dois consertos juntos, um bom e um que estraga: o bom fica e o outro volta.
#[test]
fn conserto_que_cria_problema_volta_sozinho() {
    let mut m = Mesa::nova("conserto-ruim", &Cena::de("Figura", estragada()));
    // O jeito de tirar o farelo aqui é cortar a bola quase no meio, que deixa a sola redonda.
    let ruim = |a: &motor::imprimir::Achado| {
        Ok((a.regra == "farelos").then(|| {
            json!({"op": "puxar", "objeto": "Figura", "vetor": [0, 0, 8], "zona": "tudo",
                "regiao": {"tipo": "esfera", "centro": [0, 0, 0], "raio": 9}})
        }))
    };
    let (furo, farelo) = (m.codigo("furos"), m.codigo("farelos"));
    let quais = Quais::Codigos(vec![furo.clone(), farelo.clone()]);
    let c = m.fazer(&quais, &ruim).unwrap();
    assert!(c.feitos.iter().any(|p| p.codigo == furo), "{c:?}");
    assert_eq!(c.recusados.len(), 1);
    let (p, e) = &c.recusados[0];
    assert_eq!(p.codigo, farelo);
    assert!(
        e.contains("criaria outro problema: Figura: ") || e.contains("continua igual"),
        "{e}"
    );
    // A operação que não existe e a que a conferência recusa dizem por quê.
    let nada = |_: &motor::imprimir::Achado| Ok(Some(json!({"op": "voar"})));
    let c = m
        .fazer(&Quais::Codigos(vec![farelo.clone()]), &nada)
        .unwrap();
    assert!(c.recusados[0].1.contains("não conheço a operação voar"));
    let erro = |_: &motor::imprimir::Achado| Err("sem o jeito".to_owned());
    recusou(m.fazer(&Quais::Codigos(vec![farelo]), &erro), "sem o jeito");
}

#[test]
fn sem_conserto_automatico_diz_o_que_fazer() {
    let torto = blocos([-3, -10, 0], [30, 10, 30], &|[x, y, z]| {
        z > 24 || (x < 3 && y.abs() < 3)
    });
    let mut m = Mesa::nova("conserto-tomba", &Cena::de("Figura", torto));
    let p = m.codigo("tomba");
    recusou(
        m.fazer(&Quais::Codigos(vec![p.clone()]), &so_o_motor),
        &format!("{p} não tem conserto automático: uma base maior"),
    );
}

/// Medidor que sempre acha problema novo: o conserto para no limite de contas.
#[test]
fn para_quando_a_conta_passa_do_limite() {
    struct Implicante<'a>(Exame<'a>, std::cell::Cell<usize>);
    impl Medidor for Implicante<'_> {
        fn medir(&self, a: (&Cena, &Relatorio), c: &Cena) -> Result<Relatorio, String> {
            self.0.medir(a, c)
        }
        fn achados(&self, r: &Relatorio) -> Result<Vec<motor::imprimir::Achado>, String> {
            self.1.set(self.1.get() + 1);
            Ok(vec![motor::imprimir::Achado {
                peca: "Figura".into(),
                regra: format!("nova {}", self.1.get()),
                impede: true,
                seguro: true,
                conserto: Some(json!({"op": "escalar", "fator": 1.01, "zona": "tudo"})),
                problema: format!("{} peças", r.pecas.len()),
                ..Default::default()
            }])
        }
    }
    let mut m = Mesa::nova("conserto-limite", &Cena::de("Figura", formas::cubo(20.0)));
    let e = Implicante(
        Exame {
            config: &m.config,
            perfil: "fdm",
            guia: &m.guia,
            pasta: &m.pasta.0,
            autorizado: Autorizacao::default(),
        },
        std::cell::Cell::new(0),
    );
    // Trinta problemas de mentira, cada um com um conserto que sempre deixa outro no lugar.
    let l: Vec<_> = (0..30)
        .map(|i| motor::imprimir::Achado {
            regra: format!("velha {i}"),
            ..e.achados(&m.antes.0).unwrap().remove(0)
        })
        .collect();
    let lista = Lista::default().seguinte("v00", "fdm", l);
    let antes = (m.antes.0.clone(), lista);
    let c = consertar(&mut m.s, &e, antes, &Quais::Seguros, &so_o_motor).unwrap();
    assert!(c.passos.is_empty() && c.medidas == 16, "{}", c.medidas);
    assert!(c.faltou_tentar.len() + c.recusados.len() == 30 && !c.faltou_tentar.is_empty());
}

/// Peça igual não é medida de novo, e o resultado é o mesmo da conta inteira.
#[test]
fn so_mede_de_novo_o_que_mudou() {
    let mut antes = Cena::de("A", formas::cubo(20.0));
    let mut b = motor::Objeto::novo("B", formas::esfera([0.0, 0.0, 0.0], 5.0, 3));
    b.posicao = [40.0, 0.0, 5.0];
    antes.objetos.push(b);
    let antes = antes.no_lugar();
    let config = Config::padrao()
        .com(
            "projeto",
            &json!({"regras": {"topo": {"medida": "parede_mm", "forca": "avisa", "limite": 50,
                "area": r#"{"centro": [0, 0, 10], "raio": 30}"#}}}),
        )
        .unwrap();
    let guia = Guia::default();
    let conta = |c: &Cena, k: &Config| analisar_com(c, "fdm", k, &guia).unwrap().0;
    for k in [&Config::padrao(), &config] {
        let mut r = conta(&antes, k);
        let mut depois = antes.clone();
        depois.objetos[1].malha.triangulos.pop();
        let de_novo = |r: &Relatorio| analisar_de_novo((&antes, r), &depois, "fdm", k, &guia);
        assert_eq!(de_novo(&r).unwrap(), conta(&depois, k));
        // Uma marca na conta velha prova que a peça igual veio de lá.
        r.pecas[0].cascas = 77;
        let n = de_novo(&r).unwrap();
        assert_eq!((n.pecas[0].cascas, n.pecas[1].cascas), (77, 1));
    }
}
