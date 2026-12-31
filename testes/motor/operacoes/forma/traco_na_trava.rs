//! O traço que encosta numa área travada, pela sessão: para na borda, avisa e passa na
//! conferência, que continua ligada por cima.

use crate::{comum::consta, oficina::grupo, pedir::Balcao};
use motor::{
    Cena,
    amostras::Amostras,
    conferencia::{Origem, Trava},
    contrato::Registro,
    formas::esfera,
    pele::Pele,
    plano::Plano,
    regiao::{Forma, Regiao},
    selecao::Modo,
    sessao::Resultado,
};
use serde_json::{Value, json};

fn bola() -> Cena {
    Cena::de("Bola", esfera([0.0; 3], 10.0, 5))
}

fn trava(area: Regiao) -> Trava {
    Trava {
        area,
        por: Origem::Aprovada,
        motivo: "ficou bom".into(),
        versao: "v00".into(),
        em: String::new(),
    }
}

fn redonda(centro: [f64; 3], raio: f64) -> Regiao {
    Regiao::nova(Forma::Esfera { centro, raio })
}

fn superficie(c: &Cena, serve: impl Fn([f64; 3]) -> bool) -> Regiao {
    let peles: Vec<Pele> = c.malhas().map(Pele::nova).collect();
    let meio = |f| c.objetos[0].malha.cantos(f).map(|p| p.map(|x| x / 3.0));
    let dela = |f| {
        let [a, b, c] = meio(f);
        u32::from(serve([0, 1, 2].map(|k| a[k] + b[k] + c[k])))
    };
    let faces = 0..c.objetos[0].malha.triangulos.len();
    let amostras = Amostras::tirar(c, &peles, &vec![faces.map(dela).collect()]);
    Regiao::nova(Forma::Superficie { amostras })
}

/// O balcão com estas travas.
fn balcao(nome: &str, c: &Cena, travas: &[(&str, Regiao)]) -> Balcao {
    let mut b = Balcao::novo(nome, c);
    for (n, r) in travas {
        b.s.trabalho.travar(n, trava(r.clone())).unwrap();
    }
    b
}

fn pedir(b: &mut Balcao, op: Value) -> Resultado {
    let p = Plano::ler(&json!({"operacoes": [op]})).unwrap();
    b.s.corrigir(&p).unwrap()
}

fn risco(muda: Value) -> Value {
    let mut v = json!({"op": "traco", "tracos": [{"pincel": "relevo",
        "pontos": [[-4, 0, 9.2], [-2, 0, 9.8], [0, 0, 10], [2, 0, 9.8], [4, 0, 9.2]]}]});
    let muda = muda.as_object().cloned().unwrap_or_default();
    v.as_object_mut().unwrap().extend(muda);
    v
}

fn bits(c: &Cena) -> Vec<[u32; 3]> {
    let l = c.objetos[0].malha.posicoes.iter();
    l.map(|p| p.map(f32::to_bits)).collect()
}

/// Onde o mesmo pedido deixaria a figura sem trava nenhuma.
fn sem_trava(nome: &str, c: &Cena, op: &Value) -> Vec<[u32; 3]> {
    let mut b = balcao(&format!("na-trava-livre-{nome}"), c, &[]);
    let r = pedir(&mut b, op.clone());
    assert_eq!(r.motivos, Vec::<String>::new());
    assert!(!r.avisos.iter().any(|a| a.contains("trava")));
    bits(b.s.cena())
}

fn diferem(a: &[[u32; 3]], b: &[[u32; 3]]) -> usize {
    a.iter().zip(b).filter(|x| x.0 != x.1).count()
}

/// Quatro jeitos de travar o lado de `x > 1`, e quem é de dentro.
fn travas(c: &Cena) -> Vec<(&'static str, Regiao)> {
    let caixa = Regiao::nova(Forma::Caixa {
        min: [1.0, -12.0, -12.0],
        max: [12.0; 3],
    });
    vec![
        ("esfera", redonda([4.0, 0.0, 9.2], 3.0)),
        ("caixa", caixa),
        ("faces", grupo(c, Modo::Face, |p| p.x > 1.0)),
        ("vértices", grupo(c, Modo::Vertice, |p| p.x > 1.0)),
        ("superfície", superficie(c, |p| p[0] > 1.0)),
    ]
}

#[test]
fn o_traco_que_atravessa_a_borda_para_nela_e_avisa() {
    let c = bola();
    let livre = sem_trava("borda", &c, &risco(json!({})));
    let era = bits(&c);
    for (nome, r) in travas(&c) {
        let dentro = r.achar(&c).unwrap().vertices.remove(0);
        let mut b = balcao("na-trava", &c, &[("rosto", r)]);
        let feito = pedir(&mut b, risco(json!({})));
        assert_eq!(feito.motivos, Vec::<String>::new(), "{nome}");
        let agora = bits(b.s.cena());
        for (v, _) in dentro.iter().enumerate().filter(|x| *x.1) {
            assert_eq!(agora[v], era[v], "{nome}: o vértice {v} é da trava");
        }
        let tocados = (0..era.len()).filter(|&v| dentro[v] && livre[v] != era[v]);
        assert!(tocados.count() > 20, "{nome}: o traço não chega na trava");
        // O aviso é o primeiro e bate com a conta feita aqui.
        let n = diferem(&livre, &agora);
        let l = (0..era.len()).filter(|&v| livre[v] != agora[v] && agora[v] == era[v]);
        let parados = l.count();
        assert!(n > parados && parados > 0);
        assert_eq!(
            feito.avisos[0],
            format!(
                "traco: {n} pontos ficaram presos pela área travada rosto ({parados} não \
                 andaram, {} andaram menos)",
                n - parados
            ),
            "{nome}"
        );
        // Longe da trava, o traço é o mesmo, bit a bit.
        let longe = |v: &usize| c.objetos[0].malha.posicoes[*v][0] < -2.0;
        let l = (0..era.len()).filter(longe);
        assert!(l.clone().any(|v| agora[v] != era[v]));
        assert!(l.into_iter().all(|v| agora[v] == livre[v]), "{nome}");
        b.s.gravar(None).unwrap();
        b.s.desfazer().unwrap();
        assert_eq!(bits(b.s.cena()), era, "{nome}: desfazer");
        b.s.refazer().unwrap();
        assert_eq!(bits(b.s.cena()), agora, "{nome}: refazer");
    }
}

#[test]
fn duas_travas_avisam_as_duas_e_antes_dos_outros_avisos() {
    let c = bola();
    let l = [
        ("olho", redonda([-4.0, 0.0, 9.2], 2.0)),
        ("rosto", redonda([4.0, 0.0, 9.2], 2.0)),
        ("sola", redonda([0.0, 0.0, -10.0], 3.0)),
    ];
    let mut b = balcao("na-trava-duas", &c, &l);
    let p = json!({"operacoes": [risco(json!({}))], "sobra": 1});
    let r = b.s.corrigir(&Plano::ler(&p).unwrap()).unwrap();
    assert_eq!(r.motivos, Vec::<String>::new());
    assert!(r.avisos[0].contains("área travada olho") && r.avisos[1].contains("travada rosto"));
    consta(&r.avisos[2..], "o plano tem sobra");
    assert!(!r.avisos.iter().any(|a| a.contains("sola")));
    let agora = bits(b.s.cena());
    let l = c.objetos[0].malha.posicoes.iter().zip(bits(&c)).zip(&agora);
    let mut andou = false;
    for ((p, era), agora) in l {
        let perto = |x: f32| (p[0] - x).hypot(p[1]).hypot(p[2] - 9.2) <= 2.0;
        assert!(!(perto(4.0) || perto(-4.0)) || era == *agora);
        andou |= era != *agora;
    }
    assert!(andou);
}

#[test]
fn sem_encostar_na_trava_nao_ha_aviso_e_os_bits_sao_os_mesmos() {
    let c = bola();
    let livre = sem_trava("longe", &c, &risco(json!({})));
    let mut b = balcao(
        "na-trava-longe",
        &c,
        &[("sola", redonda([0.0, 0.0, -10.0], 5.0))],
    );
    let r = pedir(&mut b, risco(json!({})));
    assert_eq!((r.motivos.len(), r.avisos.len()), (0, 0), "{:?}", r.avisos);
    assert_eq!(bits(b.s.cena()), livre);
}

#[test]
fn o_traco_todo_dentro_e_recusado_com_o_nome_e_o_motivo() {
    let c = bola();
    let mut b = balcao(
        "na-trava-dentro",
        &c,
        &[("rosto", redonda([0.0, 0.0, 10.0], 8.0))],
    );
    let r = pedir(&mut b, risco(json!({})));
    consta(&r.motivos, "traco: nenhum ponto do traço anda");
    consta(&r.motivos, "pela área travada rosto (aprovada: ficou bom)");
    assert_eq!(bits(b.s.cena()), bits(&c));
    // Quem atende sabe dizer como soltar.
    let linha = r#"traco tracos=[{"pincel":"relevo","pontos":[[0,0,10]]}]"#;
    let recusa = b.seguir(linha).unwrap().recusa.unwrap();
    consta(&recusa.saidas, "destravar \"rosto\"");
}

#[test]
fn so_o_traco_para_na_borda() {
    let param: Vec<String> = (Registro::default().contratos())
        .filter(|c| c.para_na_trava)
        .map(|c| c.nome.clone())
        .collect();
    assert_eq!(param, ["traco"]);
    let manual = Registro::default().contrato("traco").unwrap().manual();
    assert!(manual.contains("para na borda"));
    let c = bola();
    let mut b = balcao(
        "na-trava-puxar",
        &c,
        &[("rosto", redonda([4.0, 0.0, 9.2], 3.0))],
    );
    let puxa = json!({"op": "puxar", "zona": "tudo", "vetor": [0, 0, 0.3],
        "regiao": {"tipo": "esfera", "centro": [0, 0, 10], "raio": 4}});
    consta(
        &pedir(&mut b, puxa).motivos,
        "mudou a forma da área travada rosto",
    );
    assert_eq!(bits(b.s.cena()), bits(&c));
}

#[test]
fn trava_perdida_e_peca_travada_continuam_recusando() {
    let c = bola();
    let some = grupo(&c, Modo::Face, |p| p.x > 9.0);
    let mut b = balcao("na-trava-perdida", &c, &[("rosto", some)]);
    let maior = json!({"operacoes": [{"op": "escalar", "fator": 1.2, "zona": "tudo"}]});
    // A figura muda de tamanho com a trava solta, e ela volta sem achar o lugar.
    let guardadas = b.s.trabalho.travas().unwrap();
    b.s.trabalho.aceitar_zona("rosto", "mudar").unwrap();
    let r = b.s.corrigir(&Plano::ler(&maior).unwrap()).unwrap();
    assert_eq!(r.motivos, Vec::<String>::new());
    let arquivo = b.s.trabalho.pasta.join("travas.json");
    std::fs::write(arquivo, serde_json::to_vec(&guardadas).unwrap()).unwrap();
    let toque = json!({"op": "traco", "tracos": [{"pincel": "relevo", "pontos": [[0, 0, 12]]}]});
    let r = pedir(&mut b, toque);
    consta(&r.motivos, "não sei mais onde fica a área travada rosto");

    let mut presa = c.clone();
    presa.objetos[0].travado = true;
    let mut b = balcao("na-trava-peca", &presa, &[]);
    consta(
        &pedir(&mut b, risco(json!({}))).motivos,
        "a peça Bola está travada",
    );
}

#[test]
fn zona_e_trava_juntas_vale_a_menor_das_duas() {
    let c = bola();
    // A zona acaba em x = -1, e a trava começa em x = 1.
    let zona = json!({"zona": {"caixa": [[-12, -12, -12], [-1, 12, 12]]}});
    let so_zona = sem_trava("zona", &c, &risco(zona.clone()));
    let so_trava = {
        let mut b = balcao("na-trava-so", &c, &travas(&c)[1..2]);
        assert!(pedir(&mut b, risco(json!({}))).motivos.is_empty());
        bits(b.s.cena())
    };
    let mut b = balcao("na-trava-zona", &c, &travas(&c)[1..2]);
    let r = pedir(&mut b, risco(zona));
    assert_eq!(r.motivos, Vec::<String>::new());
    let as_duas = bits(b.s.cena());
    let anda = |l: &[[u32; 3]], v: usize| {
        let p = c.objetos[0].malha.posicoes[v];
        let d = |k: usize| f64::from(f32::from_bits(l[v][k]) - p[k]);
        d(0).hypot(d(1)).hypot(d(2))
    };
    for v in 0..as_duas.len() {
        let menor = anda(&so_zona, v).min(anda(&so_trava, v));
        assert!((anda(&as_duas, v) - menor).abs() < 1e-5, "{v}");
    }
    assert!((0..as_duas.len()).any(|v| anda(&as_duas, v) > 0.1));
}

/// O traço que a operação aceita, a conferência não recusa por ter roçado a borda: pincel fino e
/// grosso, subindo e descendo, um traço ou vários, e malha de triângulo pequeno e grande.
#[test]
fn a_conferencia_nunca_recusa_a_trava_que_o_traco_respeitou() {
    let c = Cena::de("Bola", esfera([0.0; 3], 10.0, 4));
    let (mut aceitos, mut feitos) = (0, 0);
    for (nome, r) in travas(&c) {
        let mut b = balcao("na-trava-roca", &c, &[("rosto", r)]);
        for (raio, mm, vezes) in [
            (2.0, 0.3, 1),
            (2.0, 1.5, 1),
            (2.0, -1.5, 1),
            (4.0, 3.0, 1),
            (4.0, -3.0, 2),
            (2.0, 0.6, 6),
        ] {
            let pincel = json!({"raio_mm": raio, "efeito": {"tipo": "relevo", "mm": mm}});
            for x in [-1.5, 0.0, 0.8] {
                let z = (100.0_f64 - x * x).sqrt();
                let um = json!({"pincel": pincel, "pontos": [[x, 0, z], [x, 3, z - 0.4]]});
                let r = pedir(&mut b, json!({"op": "traco", "tracos": vec![um; vezes]}));
                let diz = r.motivos.join("; ");
                assert!(!diz.contains("mudou a"), "{nome} {raio} {mm} {x}: {diz}");
                feitos += 1;
                if r.motivos.is_empty() {
                    aceitos += 1;
                    assert!(r.avisos[0].contains("pela área travada rosto"));
                    b.s.desfazer().unwrap();
                }
            }
        }
    }
    println!("{aceitos} aceitos de {feitos}");
    assert!(aceitos * 2 > feitos, "só {aceitos} de {feitos}");
}
