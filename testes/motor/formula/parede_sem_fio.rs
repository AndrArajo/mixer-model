//! F9: na peça por fórmula com rosca, a parede é medida também sem o fio, sem precisar de projeto.

use super::{com, uma};
use motor::{
    Cena, Mesa, Modificador, Objeto,
    analise::{Peca, Relatorio, analisar_com, analisar_de_novo},
    camadas::Config,
    guia::Guia,
};
use serde_json::{Value, json};

const FORA: &str = "fora_da_rosca";

/// A regra do projeto de geometria: conta a parede fina, menos o fio.
fn config() -> Config {
    let v = json!({"regras": {
        "paredes_finas": {"forca": "avisa"},
        "fora_da_rosca": {"medida": "parede_abaixo_do_minimo_fora_da_rosca_pct",
            "forca": "impede", "limite": 0.5, "diz": "parede abaixo do mínimo"},
    }});
    Config::padrao().com("teste", &v).unwrap()
}

/// Porca M20x1.5 com parede de `parede` mm por fora do fundo do fio, ou o furo liso desse tamanho.
fn porca(parede: f64, lisa: bool) -> Cena {
    let fundo = 20.4;
    let furo = if lisa {
        json!({"tipo": "cilindro", "diametro": fundo, "altura": 12})
    } else {
        json!({"tipo": "rosca", "norma": "M20x1.5", "comprimento": 12, "folga": 0.2})
    };
    let passos = json!([
        {"nome": "corpo", "forma": {"tipo": "cilindro", "diametro": fundo + 2.0 * parede, "altura": 10}},
        {"nome": "fio", "faz": "tirar", "posicao": [0, 0, -1], "forma": furo},
    ]);
    let f = com(json!({}), passos);
    let malha = f.gerar().unwrap().malha;
    let o = Objeto {
        formula: Some(Box::new(f)),
        ..Objeto::novo("porca", malha)
    };
    Cena {
        objetos: vec![o],
        ..Cena::default()
    }
}

fn medir(c: &Cena, config: &Config) -> Relatorio {
    let vista = c.clone().no_lugar();
    analisar_com(&vista, "fdm", config, &Guia::default())
        .unwrap()
        .0
}

fn peca(c: &Cena) -> Peca {
    medir(c, &config()).pecas.remove(0)
}

fn impede(r: &Relatorio) -> Vec<&str> {
    let l = r.problemas.iter().filter(|a| a.impede);
    l.map(|a| &*a.regra).collect()
}

/// O que a peça tem de parede fina sem o fio, em % da área.
fn sem_fio(p: &Peca) -> f64 {
    p.parede
        .fora_da_rosca
        .expect("devia medir sem o fio")
        .abaixo_do_minimo_pct
}

#[test]
fn o_fio_nao_conta_como_parede_e_a_parede_atras_dele_conta() {
    let boa = porca(3.0, false);
    let p = peca(&boa);
    assert!(p.parede.area_abaixo_do_minimo_pct > 0.5, "{:?}", p.parede);
    assert!(sem_fio(&p) < 0.1, "{:?}", p.parede);
    assert_eq!(impede(&medir(&boa, &config())), Vec::<&str>::new());

    let fina = medir(&porca(0.5, false), &config());
    assert!(sem_fio(&fina.pecas[0]) > 50.0);
    assert!(impede(&fina).contains(&FORA));
}

/// Só acrescenta: a peça inteira é medida com o fio, como sempre, e o resto do relatório é igual.
#[test]
fn os_numeros_da_peca_inteira_nao_mudam() {
    let c = porca(3.0, false);
    let mut solta = c.clone();
    solta.objetos[0].formula = None;
    let (mut a, b) = (peca(&c), peca(&solta));
    assert!(a.parede.fora_da_rosca.take().is_some());
    assert_eq!(a, b);
    // Sem a fórmula ninguém sabe onde o fio fica: vale a peça inteira, como num STL.
    assert!(impede(&medir(&solta, &config())).contains(&FORA));
    // Sem rosca não há o que medir de novo.
    assert_eq!(peca(&porca(3.0, true)).parede.fora_da_rosca, None);
    // Nenhuma regra pergunta: nada é medido nem dito.
    let padrao = Config::padrao();
    assert_eq!(medir(&c, &padrao), medir(&solta, &padrao));
}

#[test]
fn vale_virada_levada_espelhada_e_dentro_de_conjunto() {
    let certo = sem_fio(&peca(&porca(0.5, false)));
    let mut c = porca(0.5, false);
    let o = &mut c.objetos[0];
    o.posicao = [40.0, -7.0, 12.0];
    o.rotacao = glam::DQuat::from_rotation_x(1.1).to_array();
    o.escala = [-1.0, 1.0, 1.0];
    o.mesa = Some(Mesa {
        normal: [0.0, 0.0, -1.0],
    });
    assert!((sem_fio(&peca(&c)) - certo).abs() < 0.5, "{certo}");
    // Quatro vezes maior, a parede de 0,5 mm tem 2 mm, e passa.
    let mut c = porca(0.5, false);
    c.objetos[0].escala = [4.0; 3];
    assert!(sem_fio(&peca(&c)) < 0.1);

    let mut c = porca(3.0, false);
    let f = c.objetos[0].formula.take().unwrap();
    let dentro: Value = serde_json::to_value(&f.passos).unwrap();
    let f = com(
        json!({}),
        json!([{"nome": "tudo", "forma": {"tipo": "conjunto", "passos": dentro}}]),
    );
    c.objetos[0].formula = Some(Box::new(f));
    assert!(sem_fio(&peca(&c)) < 0.1);
}

/// O modificador muda a peça depois da fórmula: na dúvida, vale a peça com o fio.
#[test]
fn com_modificador_vale_a_peca_com_o_fio() {
    let mut c = porca(3.0, false);
    c.objetos[0].modificadores.push(Modificador {
        op: "repetir".into(),
        parametros: json!({"vezes": 2, "passo": [40, 0, 0]}),
        ligado: true,
    });
    let p = peca(&c);
    assert_eq!(p.parede.fora_da_rosca, None);
    c.objetos[0].modificadores[0].ligado = false;
    assert!(sem_fio(&peca(&c)) < 0.1);
}

/// A peça que não mudou não é medida outra vez, e perder a fórmula conta como mudar.
#[test]
fn a_analise_de_novo_reusa_so_o_que_continua_igual() {
    let config = config();
    let c = porca(3.0, false);
    let vista = c.clone().no_lugar();
    let mut r = medir(&c, &config);
    r.pecas[0].vertices = 7;
    let de_novo = |agora: &Cena| {
        let g = Guia::default();
        analisar_de_novo((&vista, &r), agora, "fdm", &config, &g).unwrap()
    };
    assert_eq!(de_novo(&vista).pecas[0].vertices, 7);
    let mut solta = c;
    solta.objetos[0].formula = None;
    let p = de_novo(&solta.no_lugar()).pecas.remove(0);
    assert!(p.vertices != 7 && p.parede.fora_da_rosca.is_none());
}

/// A peça mista, com a casca esculpida, é refeita inteira sem o fio.
#[test]
fn a_casca_esculpida_tambem_e_medida_sem_o_fio() {
    let mut c = porca(3.0, false);
    let o = &mut c.objetos[0];
    let corpo = json!({"tipo": "cilindro", "diametro": 26.4, "altura": 10});
    let corpo = uma(corpo).unwrap().malha;
    o.casca = Some(Box::new(Objeto::novo("porca", corpo)));
    if let Some(f) = &mut o.formula {
        f.passos.remove(0);
    }
    assert!(sem_fio(&peca(&c)) < 0.1);
}
