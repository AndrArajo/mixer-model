//! Passos 8.1 a 8.6 e 8.10 a 8.12: o pedido do começo ao fim, o que veio do perfil, a
//! simulação, e a recusa que diz o que dá para fazer.

use crate::{
    comum::{AZUL, BEGE, Pasta, consta, pintar, recusou},
    destacar::{da_cabeca, pescocudo},
    entre::cilindro,
    oficina::{abertos, ruins},
    problemas::estragada,
    versoes::ficha,
};
use motor::{
    Cena, Objeto,
    camadas::Config,
    contrato::Uso,
    cumprir::Cumprida,
    exame::Exame,
    falta::{Item, com_as_medidas},
    figura::Figura,
    guia::Guia,
    linha::{Linha, Nomes, Pergunta},
    mapa::Mapa,
    mostrar::Resposta,
    pedir::{Atendente, Atendido},
    plugin::Autorizacao,
    problemas::Lista,
    regiao::{Forma, Regiao, Regioes, gravar_regioes},
    seguir::Seguida,
    sessao::Sessao,
    terreno::Terreno,
    trabalho::{Evento, MAPA, Trabalho, gravar_json},
};
use serde_json::{Value, json};

/// Um trabalho aberto e tudo o que o atendimento precisa.
pub struct Balcao {
    pub s: Sessao,
    config: Config,
    guia: Guia,
    /// Some com o trabalho no fim do teste.
    _pasta: Pasta,
}

impl Balcao {
    pub fn novo(nome: &str, cena: &Cena) -> Self {
        Self::com(Pasta::nova(nome), cena, &Config::padrao(), &Regioes::new())
    }

    pub fn com(pasta: Pasta, cena: &Cena, config: &Config, regioes: &Regioes) -> Self {
        let onde = pasta.0.join("t");
        let t = Trabalho::criar_com(&onde, ficha(), cena, config).unwrap();
        gravar_regioes(&onde.join("regioes.json"), regioes).unwrap();
        Self {
            config: t.config.clone(),
            guia: t.guia().unwrap(),
            s: Sessao::abrir(t).unwrap(),
            _pasta: pasta,
        }
    }

    /// O boneco de cubinhos, com os nomes dele.
    pub fn do_boneco(nome: &str) -> Self {
        let mapa = crate::boneco::boneco().mapa;
        Self::com_mapa(Pasta::nova(nome), crate::boneco::cena(), &mapa)
    }

    /// Uma figura com nomes nas partes.
    pub fn com_mapa(pasta: Pasta, cena: &Cena, mapa: &Mapa) -> Self {
        let mut b = Self::com(pasta, cena, &Config::padrao(), &Regioes::new());
        gravar_json(&b.s.trabalho.pasta.join(MAPA), mapa).unwrap();
        b.guia = b.s.trabalho.guia().unwrap();
        b
    }

    /// Responde a uma pergunta escrita.
    pub fn mostrar(&mut self, linha: &str) -> Result<Resposta, String> {
        let p = Pergunta::ler(linha)?;
        let uso = Uso::novo(&self.config, "fdm")?;
        let nomes = Nomes::novos(&uso, &self.s.trabalho.medidas()?);
        self.balcao(false, |a, s| a.mostrar(s, &p, &nomes))
    }

    fn atender(&mut self, pedido: Value, simular: bool) -> Result<Atendido, String> {
        self.balcao(simular, |a, s| a.atender(s, &pedido))
    }

    /// Segue uma linha escrita.
    pub fn seguir(&mut self, linha: &str) -> Result<Seguida, String> {
        let l = Linha::ler(linha, &self.s.registro)?;
        let uso = Uso::novo(&self.config, "fdm")?;
        let nomes = Nomes::novos(&uso, &self.s.trabalho.medidas()?);
        self.balcao(false, |a, s| a.seguir(s, &l, &nomes))
    }

    fn nomes(&self) -> Nomes {
        let uso = Uso::novo(&self.config, "fdm").unwrap();
        Nomes::novos(&uso, &self.s.trabalho.medidas().unwrap())
    }

    /// Mede a figura com um arquivo dela escrito aqui.
    pub fn comparar(&mut self, texto: &str) -> Result<Vec<Item>, String> {
        let f = Figura::ler(texto)?;
        let nomes = com_as_medidas(&f, &self.nomes())?;
        self.balcao(true, |a, s| a.comparar(s, &f, &nomes))
    }

    /// Faz o que falta para a figura ficar como este arquivo manda.
    pub fn cumprir(&mut self, texto: &str) -> Result<Cumprida, String> {
        let f = Figura::ler(texto)?;
        let nomes = com_as_medidas(&f, &self.nomes())?;
        self.balcao(false, |a, s| a.cumprir(s, &f, &nomes))
    }

    fn balcao<R>(
        &mut self,
        simular: bool,
        faz: impl FnOnce(&Atendente, &mut Sessao) -> Result<R, String>,
    ) -> Result<R, String> {
        let pasta = self.s.trabalho.pasta.clone();
        let exame = Exame {
            config: &self.config,
            perfil: "fdm",
            guia: &self.guia,
            pasta: &pasta,
            autorizado: Autorizacao::default(),
        };
        let atual = self.s.trabalho.estado.atual.clone();
        let cena = self.s.trabalho.cena(&atual)?;
        let antes = || {
            let r = exame.fazer(&cena)?;
            let l = motor::consertar::Medidor::achados(&exame, &r)?;
            Ok((r, Lista::default().seguinte(&atual, "fdm", l)))
        };
        let a = Atendente {
            medidor: &exame,
            antes: &antes,
            simular,
            imagem: false,
            ensaio: false,
            finais: serde_json::Map::new(),
        };
        faz(&a, &mut self.s)
    }

    pub fn pedir(&mut self, pedido: Value) -> Result<Atendido, String> {
        self.atender(pedido, false)
    }

    pub fn simular(&mut self, pedido: Value) -> Result<Atendido, String> {
        self.atender(pedido, true)
    }

    /// Pede e precisa dar certo.
    #[track_caller]
    pub fn certo(&mut self, pedido: Value) -> Atendido {
        let a = self.pedir(pedido).unwrap();
        assert_eq!(a.recusa, None);
        a
    }

    /// Pede e precisa ser recusado com este motivo. A figura não muda.
    #[track_caller]
    pub fn negado(&mut self, pedido: Value, motivo: &str) -> Vec<String> {
        let antes = self.s.cena().clone();
        let r = self.pedir(pedido).unwrap().recusa.expect("devia recusar");
        assert!(r.motivo.contains(motivo), "esperava {motivo}: {r:?}");
        assert!(*self.s.cena() == antes && self.s.passos().is_empty());
        r.saidas
    }
}

fn cabeca() -> Regioes {
    let de = Forma::Caixa {
        min: [-10.5, -10.5, 15.9],
        max: [10.5, 10.5, 40.0],
    };
    Regioes::from([("cabeca".to_owned(), Regiao::nova(de))])
}

fn pescocudo_aberto(nome: &str) -> Balcao {
    let c = Cena::de("Figura", pescocudo());
    Balcao::com(Pasta::nova(nome), &c, &Config::padrao(), &cabeca())
}

#[test]
fn separa_a_cabeca_com_pinos_e_confere_a_montagem() {
    let mut b = pescocudo_aberto("pedir-separar");
    let a = b.certo(json!({"pedido": "separar", "em": "cabeca", "pinos": 1}));
    consta(&a.valores, "peça nova Figura.cabeca");
    consta(&a.valores, "folga entre as faces");
    consta(&a.valores, "(encaixes)");
    consta(&a.valores, "corte com 196 mm² de contato, 14.");
    consta(&a.valores, "1 pino(s), folga 0.3 mm por lado");
    let c = a.conjunto.unwrap();
    assert_eq!(c.motivos, Vec::<String>::new());
    assert_eq!(c.pecas, ["Figura", "Figura.cabeca"]);
    assert!(c.sai_por.unwrap()[2] > 0.9);
    let s = b.s.cena();
    for n in ["Figura", "Figura.cabeca"] {
        let m = &s.objetos[s.peca(n).unwrap()].malha;
        assert_eq!((abertos(m), ruins(m)), (0, 0), "{n}");
    }
    // O histórico guarda o pedido, e não só as operações que ele virou.
    let v = b.s.gravar(None).unwrap();
    assert_eq!(b.s.trabalho.versao(&v).unwrap().rotulo, "separar cabeca");
    let t = b.s.trabalho.tentativas().last().unwrap();
    assert_eq!(t.pedido["pedido"]["pedido"], "separar");
    assert_eq!(t.pedido["pedido"]["em"], "cabeca");
}

/// O corte é reto: um canto que ficou fora da área vai junto e é avisado. Metade da cabeça, não.
#[test]
fn o_corte_leva_um_canto_que_nao_e_da_area_mas_nao_a_metade() {
    let caixa = |min, max| Regiao::nova(Forma::Caixa { min, max });
    let regioes = Regioes::from([
        (
            "cabeca".to_owned(),
            caixa([-11.0, -11.0, 16.0], [11.0, 11.0, 37.0]),
        ),
        (
            "canto".to_owned(),
            caixa([5.0, 5.0, 30.0], [11.0, 11.0, 37.0]),
        ),
        (
            "fatia".to_owned(),
            caixa([0.0, -11.0, 16.0], [11.0, 11.0, 37.0]),
        ),
    ]);
    let c = Cena::de("Figura", pescocudo());
    let mut b = Balcao::com(Pasta::nova("pedir-junto"), &c, &Config::padrao(), &regioes);
    let p = |em: &str| json!({"pedido": "separar", "em": em, "nome": "topo", "encaixe": "nenhum"});
    let l = b.negado(p("cabeca - fatia"), "iriam junto no corte reto");
    consta(&l, "corte=curvo");
    let a = b.certo(p("cabeca - canto"));
    consta(&a.valores, "que não são da área vão junto");
    let s = b.s.cena();
    let topo = s.objetos[s.peca("topo").unwrap()].malha.medir();
    // A cabeça inteira e os 4 mm de pescoço, com o canto.
    assert!(
        (topo.volume - (6400.0 + 784.0)).abs() < 1.0,
        "{}",
        topo.volume
    );
}

#[test]
fn separar_diz_o_que_nao_da_e_o_que_da() {
    let mut b = pescocudo_aberto("pedir-separar-nao");
    let p = |mais: Value| {
        let mut v = json!({"pedido": "separar", "em": "cabeca"});
        let o = mais.as_object().unwrap().clone();
        v.as_object_mut().unwrap().extend(o);
        v
    };
    let l = b.negado(p(json!({"diametro": 14})), "o pino de 14 mm não cabe");
    consta(&l, "o maior que cabe");
    consta(&l, "encaixe=nenhum");
    b.negado(
        p(json!({"corte": "curvo", "encaixe": "pinos"})),
        "pino precisa de face plana",
    );
    b.negado(p(json!({"em": "tudo"})), "a figura inteira");
    let fora = json!({"centro": [0, 0, 24], "raio": 3});
    b.negado(p(json!({"em": fora})), "não pegou nenhum vértice");
    let toda = json!({"caixa": [[-20, -20, -1], [20, 20, 40]]});
    b.negado(p(json!({"em": toda})), "a área não divide peça nenhuma");
    let meio = json!({"caixa": [[-9, -9, 13.9], [9, 9, 18.1]]});
    let l = b.negado(
        p(json!({"em": meio, "nome": "Figura.fatia"})),
        "dos dois lados",
    );
    consta(&l, "corte=curvo");
    b.negado(p(json!({"em": meio})), "diga o nome da peça nova");
    recusou(b.pedir(json!({"pedido": "separar", "area": "x"})), "area");
    recusou(b.pedir(json!({"em": "cabeca"})), "falta o campo pedido");
    recusou(b.pedir(json!("separar")), "grupo de campos");

    // Com menos exigência, dá.
    let a = b.certo(p(
        json!({"encaixe": "nenhum", "folga": 0.2, "nome": "Figura.topo"}),
    ));
    consta(&a.valores, "folga entre as faces 0.2 mm");
    assert!((a.conjunto.unwrap().vao_mm.unwrap() - 0.2).abs() < 0.01);
}

#[test]
fn separa_pelo_plano_que_se_escreve() {
    let mut b = pescocudo_aberto("pedir-separar-plano");
    let p = |mais: Value| {
        let mut v = json!({"pedido": "separar", "em": "cabeca", "encaixe": "nenhum"});
        v.as_object_mut()
            .unwrap()
            .extend(mais.as_object().unwrap().clone());
        v
    };
    b.negado(p(json!({"direcao": [0, 0, 0]})), "não pode ser 0,0,0");
    b.negado(p(json!({"ponto": [0, 0, 90]})), "o corte não passa por ela");
    let a = b.certo(p(json!({"direcao": [0.2, 0, 1], "folga": 0})));
    consta(&a.valores, "inclinado");
    let c = b.s.cena();
    let v: Vec<f64> = c.malhas().map(|m| m.medir().volume).collect();
    let total = pescocudo().medir().volume;
    assert!((v.iter().sum::<f64>() - total).abs() < 0.5, "{v:?} {total}");
}

#[test]
fn separa_seguindo_a_borda() {
    let coluna = crate::comum::blocos([-3, -3, 0], [3, 3, 14], &|_| true);
    let coluna = Cena::de("Figura", coluna);
    // Uma bola fora do meio: a borda desce mais de um lado.
    let de = Forma::Esfera {
        centro: [2.0, 0.0, 14.0],
        raio: 7.5,
    };
    let r = Regioes::from([("boina".to_owned(), Regiao::nova(de))]);
    let mut b = Balcao::com(Pasta::nova("pedir-curvo"), &coluna, &Config::padrao(), &r);
    let a = b.certo(json!({"pedido": "separar", "em": "boina", "corte": "curvo"}));
    let c = a.conjunto.unwrap();
    assert!((0.15..0.45).contains(&c.vao_mm.unwrap()), "{c:?}");
    assert_eq!(b.s.cena().objetos.len(), 2);
}

#[test]
fn separar_sem_area_propoe_e_nao_corta() {
    let mut c = Cena::de("Figura", pescocudo());
    pintar(&mut c, &[AZUL, BEGE], &|p| u16::from(da_cabeca(p)));
    let mut b = Balcao::novo("pedir-propor", &c);
    let mapa = b.s.trabalho.pasta.join(MAPA);
    std::fs::remove_file(&mapa).unwrap();
    recusou(
        b.pedir(json!({"pedido": "separar"})),
        "falta o mapa das partes",
    );
    {
        let t = Terreno::novo(&c);
        gravar_json(&mapa, &Mapa::novo(&t).unwrap()).unwrap();
    }
    let a = b.certo(json!({"pedido": "separar"}));
    assert!(!a.cortes.is_empty() && a.passos.is_empty());
    consta(&a.cortes[0].motivos, "cor própria");
    assert!(b.s.passos().is_empty());
}

/// Duas metades de uma coluna, encostadas.
fn coluna() -> Cena {
    let mut c = Cena::de("Figura.base", cilindro(10.0, 0.0, 15.0));
    let cima = cilindro(10.0, 15.0, 30.0);
    c.objetos.push(Objeto::novo("Figura.topo", cima));
    c
}

#[test]
fn une_e_encaixa_pecas_que_se_encostam() {
    let mut b = Balcao::novo("pedir-encaixar", &coluna());
    let pecas = json!(["Figura.base", "Figura.topo"]);
    let a = b.certo(json!({"pedido": "encaixar", "pecas": pecas, "pinos": 1}));
    consta(&a.valores, "mm² de contato");
    let c = a.conjunto.unwrap();
    assert!(c.vao_mm.unwrap() < 0.01, "{c:?}");
    assert!(
        c.volume_mm3[1] < c.volume_mm3[0],
        "o furo tira material: {c:?}"
    );
    b.s.desfazer().unwrap();

    let a = b.certo(json!({"pedido": "unir", "pecas": pecas}));
    consta(&a.valores, "peças Figura.base + Figura.topo");
    let s = b.s.cena();
    assert_eq!(s.objetos.len(), 1);
    let v = s.objetos[0].malha.medir().volume;
    assert!(
        (v - std::f64::consts::PI * 100.0 * 30.0).abs() < 60.0,
        "{v}"
    );
}

#[test]
fn encaixar_longe_manda_mover() {
    let mut c = coluna();
    c.objetos[1].posicao = [0.0, 0.0, 4.0];
    let mut b = Balcao::novo("pedir-longe", &c);
    let pecas = json!(["Figura.base", "Figura.topo"]);
    let l = b.negado(
        json!({"pedido": "encaixar", "pecas": pecas}),
        "não têm face plana encostada",
    );
    consta(&l, "mover \"tudo\" peca=Figura.topo");
    let uma = json!(["Figura.base", "Figura.base"]);
    b.negado(
        json!({"pedido": "encaixar", "pecas": uma}),
        "duas peças diferentes",
    );
    b.negado(
        json!({"pedido": "unir", "pecas": ["Figura.base", "nada"]}),
        "nada",
    );
}

/// Uma placa de 1 mm em cima de uma base grossa.
fn placa() -> Cena {
    let m = crate::comum::blocos([-15, -10, 0], [15, 10, 30], &|[_, y, z]| {
        z < 6 || (0..1).contains(&y)
    });
    Cena::de("Figura", m)
}

#[test]
fn engrossa_ate_o_que_o_perfil_recomenda() {
    let mut b = Balcao::novo("pedir-engrossar", &placa());
    let em = json!({"centro": [0, 0.5, 20], "raio": 8});
    let perfil = Config::padrao().perfil("fdm").unwrap();
    let a = b.certo(json!({"pedido": "engrossar", "em": em}));
    consta(
        &a.valores,
        &format!(
            "ate {} mm (parede recomendada do perfil)",
            perfil.parede_recomendada_mm
        ),
    );
    assert_eq!(a.passos.len(), 1);
    b.s.desfazer().unwrap();
    let a = b.certo(json!({"pedido": "engrossar", "em": em, "ate": 1.5}));
    consta(&a.valores, "ate 1.5 mm");
}

#[test]
fn simular_diz_o_risco_e_as_alternativas_sem_mudar_nada() {
    let mut b = Balcao::novo("pedir-simular", &placa());
    let antes = b.s.cena().clone();
    let em = json!({"centro": [0, 0.5, 20], "raio": 8});
    let a = b
        .simular(json!({"pedido": "engrossar", "em": em, "ate": 2}))
        .unwrap();
    assert_eq!(a.passos.len(), 1);
    assert!(!a.riscos.is_empty(), "{a:?}");
    consta(&a.alternativas, "passa (anda até ");
    assert!(*b.s.cena() == antes && b.s.passos().is_empty());
    // Com um passo já dado, o risco se compara com a figura de agora.
    b.certo(json!({"pedido": "engrossar", "em": em, "ate": 2}));
    let a = b
        .simular(json!({"pedido": "alisar", "em": em, "vezes": 2}))
        .unwrap();
    assert!(!a.riscos.is_empty());
    assert_eq!(b.s.passos().len(), 1);
}

#[test]
fn mover_demais_volta_com_o_que_da() {
    // A área anda contra a parede de trás, e ela afinaria.
    let cubo = crate::comum::blocos([-10, -10, 0], [10, 10, 20], &|_| true);
    let mut b = Balcao::novo("pedir-mover", &Cena::de("Figura", cubo));
    let em = json!({"centro": [0, -10, 10], "raio": 6});
    b.negado(
        json!({"pedido": "mover", "em": em}),
        "diga quanto em x, y ou z",
    );
    let r = b
        .pedir(json!({"pedido": "mover", "em": em, "y": 19.6}))
        .unwrap();
    let r = r.recusa.expect("devia recusar");
    assert!(!r.saidas.is_empty(), "{r:?}");
    let a = b.certo(json!({"pedido": "mover", "em": json!("tudo"), "z": 2}));
    consta(&a.valores, "z 2 mm");
}

#[test]
fn a_area_em_forma_estranha_nao_serve() {
    let mut b = Balcao::novo("pedir-forma", &placa());
    let casca = json!({"tipo": "casca", "centro": [0, 0, 1]});
    b.negado(
        json!({"pedido": "alisar", "em": casca}),
        "em palavras, pelo nome",
    );
    let caixa = json!({"caixa": [[-5, -1, 15], [5, 2, 25]]});
    b.certo(json!({"pedido": "engrossar", "em": caixa, "ate": 1.4, "peca": "Figura"}));
}

#[test]
fn preparar_poe_no_chao_e_conserta_o_que_e_seguro() {
    let mut c = Cena::de("Figura", estragada());
    for p in &mut c.objetos[0].malha.posicoes {
        p[2] += 3.0;
    }
    let mut b = Balcao::novo("pedir-preparar", &c);
    let a = b.certo(json!({"pedido": "preparar", "altura": 40}));
    consta(&a.valores, "altura 40 mm");
    consta(&a.valores, "desce 3.00 mm até o chão");
    let c = a.conserto.unwrap();
    assert!(!c.feitos.is_empty());
    let d = b.s.cena().objetos[0].malha.medir();
    assert!(
        d.minimo[2].abs() < 1e-3 && (d.maximo[2] - 40.0).abs() < 0.1,
        "{d:?}"
    );
    // O que já estava pronto não ganha passo à toa.
    b.s.gravar(None).unwrap();
    let a = b.certo(json!({"pedido": "preparar"}));
    assert!(a.valores.is_empty() && a.passos.is_empty());
}

#[test]
fn consertar_pelo_pedido_e_a_recusa_dele() {
    let mut b = Balcao::novo("pedir-consertar", &Cena::de("Figura", estragada()));
    let vazio = json!({"pedido": "consertar", "quais": []});
    b.negado(vazio, "diga os códigos");
    let outro = json!({"pedido": "consertar", "quais": ["P99"]});
    recusou(b.pedir(outro), "P99");
    let a = b.certo(json!({"pedido": "consertar", "quais": ["seguros"]}));
    assert!(a.medida.is_some() && a.conserto.unwrap().feitos.len() >= 2);
}

#[test]
fn o_ensaio_do_pedido_fica_no_historico() {
    let mut b = pescocudo_aberto("pedir-historico");
    b.simular(json!({"pedido": "alisar", "em": "cabeca", "vezes": 1}))
        .unwrap();
    let ensaios = b.s.trabalho.historico.iter();
    let ensaios = ensaios.filter(|l| matches!(&l.evento, Evento::Tentativa(t) if t.ensaio));
    assert!(ensaios.count() >= 1);
}

/// A beira de um corte é uma quina e não reprova. Uma lasca da superfície reprova, no corte
/// reto e no curvo.
#[test]
fn corte_rente_a_superficie_continua_recusado() {
    let coluna = crate::comum::blocos([-4, -4, 0], [4, 4, 12], &|_| true);
    let mut b = Balcao::novo("pedir-rente", &Cena::de("Figura", coluna));
    let topo = json!({"caixa": [[-5, -5, 10.9], [5, 5, 13]]});
    for corte in ["plano", "curvo"] {
        let p = json!({"pedido": "separar", "em": topo, "nome": "Figura.lasca",
            "encaixe": "nenhum", "corte": corte});
        let l = b.negado(p, "afinou a parede");
        consta(&l, "outra área, com a borda onde a figura é mais grossa");
    }
}

/// Numa superfície inclinada, a beira do corte afina até zero. Não é lasca: avisa, e corta.
#[test]
fn a_beira_inclinada_do_corte_so_avisa() {
    let mut m = motor::formas::esfera([0.0; 3], 20.0, 5);
    for p in &mut m.posicoes {
        p[2] = p[2] * 0.3 + 6.0;
    }
    let mut b = Balcao::novo("pedir-beira", &Cena::de("Figura", m));
    let topo = json!({"caixa": [[-25, -25, 9], [25, 25, 13]]});
    let a = b.certo(
        json!({"pedido": "separar", "em": topo, "nome": "Figura.topo",
        "encaixe": "nenhum"}),
    );
    consta(
        &a.passos[0].avisos,
        "Figura.topo: na beira do corte, ficou fino demais para imprimir: ",
    );
}
