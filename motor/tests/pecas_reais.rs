//! Prova da etapa 7 com as figuras reais: as peças da sololeving, com a folga e os pinos que
//! foram para a impressora, a base que deu errado e a que deu certo, e a eudes47 cortada em
//! duas. São modelos de cliente: sem eles, os testes daqui passam sem conferir nada.

mod figura;

use figura::{Oficina, cena, raiz};
use glam::DVec3;
use motor::{
    Arvore, Cena, Vizinhanca,
    analise::{Relatorio, analisar_com},
    camadas::Config,
    caminho::{montar, sair},
    contrato::Uso,
    cortador::cortadores,
    cupom::{self, De},
    entre::{Entre, Espera, conferir},
    guia::Guia,
    livre::Livre,
    mapas::diferenca,
    plano::Plano,
    regra::Forca,
    zona::Zona,
};
use serde_json::{Value, json};
use std::{fs, time::Instant};

fn uso() -> Uso {
    Uso::padrao().unwrap()
}

/// Só estas peças, no lugar delas.
fn so(c: &Cena, nomes: &[&str]) -> Cena {
    let l = nomes.iter().map(|n| c.objetos[c.peca(n).unwrap()].clone());
    Cena {
        objetos: l.collect(),
        ..c.clone()
    }
}

fn encaixe(c: &Cena, [a, b]: [&str; 2], tipo: &str) -> Entre {
    let (u, t) = (uso(), Instant::now());
    let espera = Espera {
        tipo: tipo.into(),
        eixo: Some(DVec3::Z),
    };
    let par = [c.peca(a).unwrap(), c.peca(b).unwrap()];
    let e = conferir(c, par, &espera, &u.encaixes, &u.perfil).unwrap();
    println!("{} ({:.1} s)", e.em_texto(), t.elapsed().as_secs_f64());
    e
}

fn fechadas(c: &Cena) {
    for o in &c.objetos {
        let v = Vizinhanca::nova(&o.malha);
        let ruins = v
            .arestas()
            .iter()
            .filter(|a| a.e_borda() || a.e_ramificada());
        assert_eq!(ruins.count(), 0, "{} não fecha", o.nome);
    }
}

fn analise(c: &Cena) -> Relatorio {
    analisar_com(c, "fdm", &Config::padrao(), &Guia::default())
        .unwrap()
        .0
}

/// Se a regra não passou em alguma peça.
fn falhou(r: &Relatorio, regra: &str) -> bool {
    r.avaliadas.iter().any(|a| a.regra == regra && !a.certo)
}

/// O STL antigo da fumaça e do personagem abria no fatiador: 4 arestas com quatro faces.
#[test]
fn a_v215_desencostada_sai_fechada_no_stl() {
    let Some(c) = cena("sololeving_v215") else {
        return;
    };
    let soldadas = |c: &Cena| -> usize {
        let l = analise(c).pecas;
        l.iter().map(|p| p.defeitos.ramificadas_apos_soldar).sum()
    };
    let c = so(&c, &["coluna", "personagem"]);
    assert!(soldadas(&c) > 0);
    let mut o = Oficina::nova("desencostar", &c, None);
    let t = Instant::now();
    let r = o.corrigir(&json!({"zona": "tudo", "operacoes": [{"op": "desencostar"}]}));
    println!(
        "desencostar: {:.1} s, {:?}",
        t.elapsed().as_secs_f64(),
        r.medidas[0].1.mudanca
    );
    assert_eq!(soldadas(o.s.cena()), 0);
}

#[test]
fn pinos_da_v215_tem_folga_e_entram_sem_bater() {
    let Some(c) = cena("sololeving_v215") else {
        return;
    };
    let c = so(&c, &["base", "coluna"]);
    fechadas(&c);
    let e = encaixe(&c, ["base", "coluna"], "pino");
    assert!(e.motivos.is_empty(), "{:?}", e.motivos);
    let f = e.folga_tipica_mm.unwrap();
    assert!((f - 0.3).abs() < 0.02, "folga de {f}");
    // A coluna desce reta na base, com os três pinos entrando nos furos.
    let s = montar(&c, &[0, 1], DVec3::Z, &uso().encaixes.conferir).unwrap();
    assert!(s[0].sai, "{}", s[0].em_texto());
    // Andando de lado, os pinos batem: a simulação enxerga eles.
    let lado = [DVec3::X * 30.0];
    let s = sair(&c, 1, &[0], DVec3::Z, Some(&lado), &uso().encaixes.conferir).unwrap();
    assert!(!s.sai && s.batidas[0].andou_mm < 0.5, "{}", s.em_texto());
}

/// Um cupom tirado do encaixe que foi para a impressora.
#[test]
fn cupom_do_pino_da_v215_sai_com_tres_folgas() {
    let Some(c) = cena("sololeving_v215") else {
        return;
    };
    let de = De::Peca {
        peca: c.peca("base").unwrap(),
        cena: &c,
        centro: DVec3::new(-35.28, -17.28, 7.78),
        eixo: DVec3::Z,
        lado_mm: 12.0,
    };
    let f = cupom::montar(&de, None, &uso()).unwrap();
    assert_eq!(f.folgas, [0.2, 0.3, 0.4]);
    fechadas(&f.cena);
    let r = analise(&f.cena);
    println!("{:?} {:?}", r.impede, r.avisos);
    // O recorte leva a rocha em volta do pino, e a beira dele pode ser fina: o resto, não.
    let ruim = (r.avaliadas.iter()).filter(|a| !a.certo && a.forca == Forca::Impede);
    let ruim: Vec<_> = ruim
        .map(|a| &a.regra)
        .filter(|r| *r != "paredes_finas")
        .collect();
    assert!(ruim.is_empty(), "{ruim:?}");
}

/// A v216 é a que saiu com degraus e quebrou os pinos; a v218, a que consertou os dois.
#[test]
fn a_base_v216_avisa_e_a_v218_passa() {
    let (Some(ruim), Some(boa)) = (cena("sololeving_v216"), cena("sololeving_v218")) else {
        return;
    };
    let r = analise(&so(&ruim, &["base"]));
    println!("v216: {:?}", r.avisos);
    assert!(falhou(&r, "degraus") && falhou(&r, "pinos_fracos"));
    let mut o = Oficina::nova("v218", &so(&boa, &["base", "pinos"]), None);
    o.corrigir(&json!({"zona": "tudo", "operacoes": [
        {"op": "mesa", "objeto": "Figura.base", "ponto": [32.296, -32.386, -0.247]},
        {"op": "mesa", "objeto": "Figura.pinos", "ponto": [45.33, -43.049, -0.334], "soltas": true},
    ]}));
    let r = analise(o.s.cena());
    println!("v218: {:?}", r.avisos);
    assert!(
        !falhou(&r, "degraus") && !falhou(&r, "pinos_fracos"),
        "{:?}",
        r.avisos
    );
    // As lâminas da rocha entregue são finas de propósito: já eram assim na v216.
    assert!(
        r.impede.len() <= 1 && r.impede.iter().all(|m| m.contains("parede")),
        "{:?}",
        r.impede
    );
}

/// Refaz o plano antigo e mede quanto a peça ficou longe da que o Blender entregou.
fn refazer(antes: &str, depois: &str, peca: &str) {
    let (Some(a), Some(d)) = (cena(antes), cena(depois)) else {
        return;
    };
    let caso = raiz("casos/casos").join(depois);
    let texto = fs::read_to_string(caso.join("plano.json")).unwrap();
    let mut plano: Value = serde_json::from_str(&texto).unwrap();
    for op in plano["operacoes"].as_array_mut().unwrap() {
        let nome = op["arquivo"].as_str().unwrap().rsplit('/').next().unwrap();
        op["arquivo"] = json!(caso.join(nome));
    }
    // O vão entre os traços do logo entregue tem 0,7 mm: a conferência avisa, e foi aceito.
    plano["aceitar"] = json!({"parede": "o plano é o que foi para a impressora"});
    let t = Instant::now();
    let mut o = Oficina::nova(depois, &a, None);
    let r = o.s.corrigir(&Plano::ler(&plano).unwrap()).unwrap();
    assert!(r.motivos.is_empty(), "{depois}: {:?}", r.motivos);
    let feita = o.s.cena().malha_no_lugar(o.s.cena().peca(peca).unwrap());
    let certa = d.malha_no_lugar(d.peca(peca).unwrap());
    let longe = |a: &motor::Malha, b: &motor::Malha| {
        let l = diferenca(a, &Arvore::nova(b));
        l.iter().fold(0.0_f32, |m, x| m.max(x.abs()))
    };
    let (ida, volta) = (longe(&feita, &certa), longe(&certa, &feita));
    let (v, w) = (feita.medir().volume, certa.medir().volume);
    println!(
        "{depois}: {ida:.4} e {volta:.4} mm, volume {v:.1} e {w:.1} mm³, em {:.1} s",
        t.elapsed().as_secs_f64()
    );
    assert!(ida < 0.02 && volta < 0.02 && (v - w).abs() < w * 1e-4);
}

#[test]
fn plano_da_v215_da_os_mesmos_pinos() {
    refazer("sololeving_v214", "sololeving_v215", "base");
    refazer("sololeving_v214", "sololeving_v215", "coluna");
}

#[test]
fn plano_da_v216_da_a_mesma_tampa() {
    refazer("sololeving_v215", "sololeving_v216", "base");
}

#[test]
fn plano_da_v218_da_a_mesma_peca() {
    refazer("sololeving_v217", "sololeving_v218", "base");
}

/// A eudes47 nasceu inteira: cortada na cintura, vira duas peças com pinos soltos.
#[test]
fn eudes47_em_duas_pecas_encaixa_e_monta() {
    let Some(c) = cena("eudes47_v06") else { return };
    let mut o = Oficina::nova("eudes-duas", &c, None);
    let t = Instant::now();
    o.corrigir(&json!({"zona": "tudo", "operacoes": [
        {"op": "dividir", "ponto": [0, 0, 60], "normal": [0, 0, 1]},
        {"op": "pinos", "objeto_pino": "inferior", "objeto_furo": "superior",
         "lista": [{"centro": [-8, 0, 60]}, {"centro": [8, 0, 60]}]},
    ]}));
    println!("cortar e pôr os pinos: {:.1} s", t.elapsed().as_secs_f64());
    fechadas(o.s.cena());
    let e = encaixe(o.s.cena(), ["inferior", "superior"], "colado");
    println!("{:?}", e.motivos);
    let i = o.s.cena().peca("superior").unwrap();
    let j = o.s.cena().peca("inferior").unwrap();
    let s = montar(o.s.cena(), &[j, i], DVec3::Z, &uso().encaixes.conferir).unwrap();
    assert!(s[0].sai, "{}", s[0].em_texto());
}

/// O corte com tampa levava meio minuto numa figura destas, e errava onde ela se cruza.
#[test]
fn cortar_plano_e_rapido_e_fecha() {
    for (nome, z) in [("eudes47_v06", 60.0), ("sololeving_v215", 70.0)] {
        let Some(c) = cena(nome) else { return };
        let maior = c.objetos.iter().max_by_key(|o| o.malha.triangulos.len());
        let c = so(&c, &[&maior.unwrap().nome]);
        let mut o = Oficina::nova(&format!("corte-{nome}"), &c, None);
        let t = Instant::now();
        o.corrigir(&json!({"zona": "tudo", "operacoes": [{"op": "cortar_plano",
            "plano": {"ponto": [0, 0, z], "normal": [0, 0, 1]}, "tirar": "cima"}]}));
        let s = t.elapsed().as_secs_f64();
        println!("{nome}: cortar_plano em {s:.1} s");
        fechadas(o.s.cena());
        let topo = o.s.cena().malha_no_lugar(0).medir().maximo[2];
        assert!((topo - z).abs() < 1e-3 && s < 20.0, "{topo} em {s:.1} s");
    }
}

/// O corte por área: os sapatos da eudes47 viram a base, com 0,1 mm de vão.
#[test]
fn cortadores_do_campo_separam_as_pecas() {
    let Some(c) = cena("eudes47_v06") else { return };
    let caixa = Zona::ler(&json!({"caixa": [[-80, -80, -5], [80, 80, 12]]})).unwrap();
    let posta = c.toda_no_lugar();
    let base = Guia::default().faces(&caixa, &posta).unwrap().remove(0);
    let t = Instant::now();
    let k = cortadores(&posta.objetos[0].malha, Some(&base), None, 0.1, 0.5).unwrap();
    println!("pecas-campo: {:.1} s", t.elapsed().as_secs_f64());
    let mut o = Oficina::nova("campo", &c, None);
    let a = o.pasta.join("cortadores.npz");
    k.gravar(&a).unwrap();
    let t = Instant::now();
    o.corrigir(&json!({"zona": "tudo", "operacoes": [
        {"op": "separar_pecas", "cortadores_npz": a, "folga_mm": 0.1}]}));
    println!("separar_pecas: {:.1} s", t.elapsed().as_secs_f64());
    fechadas(o.s.cena());
    let volume = |c: &Cena| c.malhas().map(|m| m.medir().volume).sum::<f64>();
    let (antes, depois) = (volume(&c), volume(o.s.cena()));
    assert!(o.s.cena().objetos.len() >= 2 && depois < antes && depois > antes * 0.99);
}

/// "Nada chega a menos de 0,5 mm dos óculos": o rosto pode crescer um pouco, e não muito.
#[test]
fn nada_invade_a_zona_livre_dos_oculos() {
    let Some(c) = cena("eudes47_v06") else { return };
    let meio = DVec3::new(-12.9, 17.36, 109.46);
    let c = figura::em_volta(&c, meio, 14.0);
    // Um lugar vago à frente da pele. Ela é funda ali: quem diz o raio é a parte mais
    // perto, para a esfera ficar a 1 mm dela e sobrar 0,5 mm além da distância pedida.
    let m = c.malha_no_lugar(0);
    let pele = Arvore::nova(&m);
    let b = pele.mais_perto(meio, 14.0).unwrap();
    let [p, q, r] = m.cantos(b.face as usize).map(DVec3::from);
    let vago = b.ponto + (q - p).cross(r - p).normalize() * 4.0;
    let b = pele.mais_perto(vago, 14.0).unwrap();
    let raio = b.distancia - 1.0;
    println!("esfera de raio {raio:.2} mm");
    assert!(raio > 0.5 && !pele.dentro(vago));
    let mut o = Oficina::nova("livre", &c, None);
    let l = Livre {
        de: Zona::ler(&json!({"centro": vago.to_array(), "raio": raio})).unwrap(),
        formula: None,
        distancia_mm: 0.5,
        pecas: vec![],
        motivo: "os óculos entram depois".into(),
    };
    o.s.trabalho.deixar_livre("oculos", Some(l)).unwrap();
    // Inchar aperta a parede das dobras do rosto. Aqui se mede só o lugar vago.
    let cresce = |mm: f64| {
        json!({"aceitar": {"parede": "a prova é da zona livre"}, "zona": "tudo",
            "operacoes": [{"op": "inflar", "mm": mm,
                "regiao": {"tipo": "esfera", "centro": b.ponto.to_array(), "raio": 5}}]})
    };
    let invade = |r: &Result<motor::sessao::Resultado, String>| {
        let r = r.as_ref().unwrap();
        println!("{:?}", r.motivos);
        r.motivos
            .iter()
            .any(|m| m.contains("invadiu a zona livre oculos"))
    };
    let r = o.ensaiar(&[cresce(0.2), cresce(1.5)]);
    assert!(!invade(&r[0]) && invade(&r[1]));
}

/// O logo da base, refeito da imagem que foi para a impressora.
#[test]
fn logo_real_sai_com_traco_que_o_bico_consegue() {
    let a = raiz("casos/arquivos/v216_logo70_mascara.png");
    if !a.exists() {
        return;
    }
    let chapa = Cena::de("base", motor::formas::caixa(100.0, 100.0, 7.88));
    let antes = chapa.objetos[0].malha.medir().volume;
    let mut o = Oficina::nova("logo", &chapa, None);
    let r = o.s.corrigir(
        &Plano::ler(&json!({"zona": "tudo", "operacoes": [{"op": "gravar_logo",
        "imagem": a, "centro": [0, 0, 0], "normal": [0, 0, -1], "largura_mm": 70}]}))
        .unwrap(),
    );
    let r = r.unwrap();
    println!("{:?}", r.motivos);
    fechadas(o.s.cena());
    let area = (antes - o.s.cena().objetos[0].malha.medir().volume) / 0.8;
    println!("logo de 70 mm: {area:.0} mm² de traço");
    // O desenho da imagem cobre 15 % de um retângulo de 70 × 38 mm; com o traço no limite do
    // bico, um pouco menos.
    assert!((250.0..450.0).contains(&area), "{area}");
    assert!(r.motivos.is_empty(), "{:?}", r.motivos);
}
