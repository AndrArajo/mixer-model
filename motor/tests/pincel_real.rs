//! Prova da etapa 9, parte 1, nas duas figuras reais: o traço muda só o que alcança, desfaz com
//! os mesmos bits e não depende dos núcleos. E, na maior peça de cada uma e numa esfera de 1,3
//! milhão de faces, quanto tempo ele leva com a peça já aberta na memória. São modelos de
//! cliente e ficam só na máquina do André: sem eles, sobra a esfera.

mod figura;

use glam::DVec3;
use motor::{
    Arvore, Cena,
    contrato::Registro,
    escultura::{
        barro::{Barro, Contas},
        caminho::{Traco, sorte},
        pinceis::escolher,
        pincel::{Carimbo, Efeito, Jeito, Pincel},
        queda::Queda,
    },
    formas,
};
use serde_json::{Value, json};
use std::time::Instant;

/// Anda pela superfície a partir de um vértice sorteado, e diz as batidas e o caminho.
fn andar(b: &Barro, v: u32, raio: f64, mm: f64) -> Vec<Carimbo> {
    let passo = raio * 0.2;
    let mut p = b.ponto(v);
    let mut lado = DVec3::new(0.3, 0.5, 0.81);
    let mut l = Vec::new();
    for passo_n in 0..(mm / passo).round() as u32 {
        let Some(q) = b.mais_perto(p, raio) else {
            break;
        };
        let n = b.vetor(q.face).normalize_or_zero();
        lado = lado.reject_from(n).normalize_or(n.any_orthonormal_vector());
        l.push(Carimbo {
            centro: q.ponto,
            face: q.face,
            raio,
            forca: 1.0,
            passo: passo_n,
            olho: None,
        });
        p = q.ponto + lado * passo;
    }
    l
}

fn relevo(raio: f64, mm: f64, acumular: bool) -> Pincel {
    let v = json!({"raio_mm": raio, "efeito": {"tipo": "relevo", "mm": mm}, "acumular": acumular});
    serde_json::from_value(v).unwrap()
}

fn pelos(pontos: &[DVec3]) -> Traco {
    let l: Vec<[f64; 3]> = pontos.iter().map(DVec3::to_array).collect();
    serde_json::from_value(json!({"pincel": "", "pontos": l})).unwrap()
}

fn medir(nome: &str, cena: &Cena, i: usize) {
    let t = Instant::now();
    let mut b = Barro::abrir(cena, i, vec![]).unwrap();
    let nv = cena.objetos[i].malha.posicoes.len() as u64;
    println!(
        "{nome}: {} triângulos, aberta em {:.0} ms",
        cena.objetos[i].malha.triangulos.len(),
        t.elapsed().as_secs_f64() * 1e3
    );
    let j = Jeito {
        efeito: Efeito::Relevo { mm: 0.3 },
        queda: Queda::default().abrir().unwrap(),
        acumular: false,
        so_frente: false,
        so_ligado: true,
    };
    for (raio, mm, vezes) in [
        (2.0, 20.0, 31),
        (5.0, 40.0, 41),
        (10.0, 40.0, 21),
        (10.0, 200.0, 9),
    ] {
        for acumular in [false, true] {
            let mut ms = Vec::new();
            let mut total = Contas::default();
            let mut recusas = 0;
            let mut maior: f64 = 0.0;
            for k in 0..vezes {
                let v = (k * 7_919_993 + 13) % nv;
                let mut t = Instant::now();
                let mut l = andar(&b, v as u32, raio, mm);
                let feito = if acumular {
                    // Como quem usa: o traço inteiro, que encosta de novo e conta as passadas.
                    let centros: Vec<DVec3> = l.drain(..).map(|c| c.centro).collect();
                    let (p, risco) = (relevo(raio, 0.3, true), pelos(&centros));
                    t = Instant::now();
                    b.tracar(&p, &risco)
                } else {
                    b.carimbar(&l, &j)
                };
                ms.push(t.elapsed().as_secs_f64() * 1e3);
                match feito {
                    Ok(c) => {
                        // Cada traço pega a figura como ela é, e não em cima dos outros.
                        b.desfazer();
                        maior = maior.max(c.maior_mm);
                        total.carimbos += c.carimbos;
                        total.visitas += c.visitas;
                        total.pontos += c.pontos;
                        total.recuaram += c.recuaram;
                    }
                    Err(_) => recusas += 1,
                }
            }
            ms.sort_by(f64::total_cmp);
            let n = vezes as usize;
            println!(
                "  raio {raio}, {mm} mm, acumula {acumular}: mediana {:.1} ms, pior {:.1} ms; {} \
                 batidas, {} visitas, {} pontos, {} recuos, {recusas} recusas de {n}, até {maior:.2} mm",
                ms[n / 2],
                ms[n - 1],
                total.carimbos / n,
                total.visitas / n,
                total.pontos / n,
                total.recuaram / n
            );
        }
    }
}

#[test]
fn quanto_leva_um_traco() {
    println!("núcleos: {}", rayon::current_num_threads());
    let esfera = Cena::de("esfera", formas::esfera([0.0; 3], 40.0, 8));
    medir("esfera", &esfera, 0);
    for nome in ["eudes47_v06", "sololeving_v215"] {
        let Some(cena) = figura::cena(nome) else {
            continue;
        };
        let maior = (0..cena.objetos.len()).max_by_key(|&i| cena.objetos[i].malha.triangulos.len());
        medir(nome, &cena, maior.unwrap());
    }
}

/// Os pontos da frente da peça em cada (x, z).
fn na_frente(cena: &Cena, i: usize, l: &[[f64; 2]]) -> Vec<[f64; 3]> {
    let posta = cena.malha_no_lugar(i);
    let a = Arvore::nova(&posta);
    let achar = |&[x, z]: &[f64; 2]| {
        let p = DVec3::new(x, -200.0, z);
        let b = a.raio(p, DVec3::Y, 400.0).unwrap();
        [x, p.y + b.distancia, z].map(|c| (c * 100.0).round() / 100.0)
    };
    // Pontos juntos: entre dois longe um do outro a curva sairia da superfície.
    let entre = |p: &[[f64; 2]]| {
        let ([a, b], [c, d]) = (p[0], p[1]);
        [0.0, 0.2, 0.4, 0.6, 0.8].map(|k| [a + (c - a) * k, b + (d - b) * k])
    };
    let juntos = l.windows(2).flat_map(entre);
    juntos.map(|q| achar(&q)).collect()
}

fn bits(cena: &Cena, i: usize) -> Vec<[u32; 3]> {
    let l = cena.objetos[i].malha.posicoes.iter();
    l.map(|p| p.map(f32::to_bits)).collect()
}

/// Aresta curta, em mm: nela os dois lados têm de andar quase igual.
const CURTA: f64 = 0.3;

fn pontos(b: &Barro, cena: &Cena, i: usize) -> Vec<DVec3> {
    let n = cena.objetos[i].malha.posicoes.len() as u32;
    (0..n).map(|v| b.ponto(v)).collect()
}

/// A maior diferença de caminho entre dois vértices ligados por aresta curta, e onde.
fn entre_vizinhos(cena: &Cena, i: usize, antes: &[DVec3], depois: &[DVec3]) -> (f64, DVec3) {
    let mut maior = (0.0, DVec3::ZERO);
    for &[a, b, c] in &cena.objetos[i].malha.triangulos {
        for (v, w) in [(a, b), (b, c), (c, a)].map(|(v, w)| (v as usize, w as usize)) {
            let d = (depois[v] - antes[v]).distance(depois[w] - antes[w]);
            if d > maior.0 && antes[v].distance(antes[w]) < CURTA {
                maior = (d, antes[v]);
            }
        }
    }
    maior
}

/// Uma figura, uma peça, e um traço num lugar liso e outro numa dobra.
fn provar(versao: &str, peca: &str, lisos: &[[f64; 2]], dobra: &[[f64; 2]]) {
    let Some(cena) = figura::cena(versao) else {
        return;
    };
    let i = cena.peca(peca).unwrap();
    let alto = json!({"base": "relevo", "efeito": {"mm": 0.5}});
    let fundo = json!({"base": "vinco", "raio_mm": 1.5});
    let tracos = json!([
        {"pincel": alto, "tipo": "curva", "pontos": na_frente(&cena, i, lisos)},
        {"pincel": fundo, "tipo": "curva", "pontos": na_frente(&cena, i, dobra)},
    ]);
    println!(
        "{versao}: {}",
        json!({"op": "traco", "objeto": peca, "tracos": tracos})
    );
    let com = |n: usize| {
        let nucleos = rayon::ThreadPoolBuilder::new().num_threads(n).build();
        let mut c = cena.clone();
        nucleos.unwrap().install(|| {
            let r = Registro::default();
            let op = r.chamar("traco", &json!({"tracos": tracos})).unwrap();
            op.aplicar(&mut c, &[i]).unwrap();
        });
        c
    };
    let feita = com(3);
    assert_eq!(bits(&feita, i), bits(&com(1), i), "1 e 3 núcleos");
    let (a, b) = (cena.malha_no_lugar(i), feita.malha_no_lugar(i));
    // Longe do caminho mais do que o raio e o que encostar anda, nada muda.
    let em = |p: &[f32; 3]| DVec3::from(p.map(f64::from));
    let perto: Vec<DVec3> = [lisos, dobra]
        .iter()
        .flat_map(|l| na_frente(&cena, i, l))
        .map(DVec3::from)
        .collect();
    let (min, max) = perto
        .iter()
        .fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |m, p| {
            (m.0.min(*p), m.1.max(*p))
        });
    let (mut andou, mut maior) = (0, 0.0_f64);
    for (p, q) in a.posicoes.iter().zip(&b.posicoes).filter(|x| x.0 != x.1) {
        let (p, q) = (em(p), em(q));
        assert!(
            p.distance(p.clamp(min, max)) < 4.0 + 2.0,
            "mexeu longe, em {p}"
        );
        andou += 1;
        maior = maior.max(p.distance(q));
    }
    println!("  andaram {andou} pontos, até {maior:.3} mm");
    assert!(andou > 1000 && maior > 0.4 && maior < 0.85);
    // Nenhuma face vira do avesso.
    let vetor = |m: &motor::Malha, t: &[u32; 3]| {
        let [p, q, r] = t.map(|v| em(&m.posicoes[v as usize]));
        (q - p).cross(r - p)
    };
    let faces = a.triangulos.iter();
    let viradas = faces.filter(|t| vetor(&a, t).dot(vetor(&b, t)) < 0.0);
    assert_eq!(viradas.count(), 0, "faces viradas");
    // Direto na malha viva: desfazer tudo devolve cada bit, e refazer também.
    let mut b = Barro::abrir(&cena, i, vec![]).unwrap();
    let pinceis = motor::camadas::Config::padrao().pinceis();
    // O quanto a queda sobe por mm, no pior ponto dela: a suave, 1,5·mm/raio; a aguda, 2.
    for (t, ladeira) in (tracos.as_array().unwrap().iter()).zip([1.5 * 0.5 / 2.0, 2.0 * 0.3 / 1.5])
    {
        let t: Traco = serde_json::from_value(Value::clone(t)).unwrap();
        let antes = pontos(&b, &cena, i);
        let c = b
            .tracar(&escolher(&t.pincel, &pinceis).unwrap(), &t)
            .unwrap();
        println!("  {c:?}");
        let (maior, onde) = entre_vizinhos(&cena, i, &antes, &pontos(&b, &cena, i));
        // Mais metade de folga: quem viraria anda como a média do anel, cujo meio fica até meia
        // aresta para o lado.
        let limite = 1.5 * ladeira * CURTA;
        println!("  entre vizinhos, até {maior:.4} mm em {onde:.2}, de {limite:.4}");
        assert!(maior <= limite, "{maior} mm entre vizinhos, em {onde}");
    }
    let mut viva = cena.clone();
    b.fechar(&mut viva);
    let depois = bits(&viva, i);
    while b.desfazer() {}
    b.fechar(&mut viva);
    assert!(bits(&viva, i) == bits(&cena, i), "desfazer");
    while b.refazer() {}
    b.fechar(&mut viva);
    assert!(bits(&viva, i) == depois, "refazer");
}

#[test]
fn o_traco_na_eudes47() {
    let peito = [[-11.0, 63.0], [-4.0, 60.0], [4.0, 63.0], [11.0, 61.0]];
    let short = [[-15.0, 48.0], [-10.0, 45.0], [-4.0, 44.0]];
    provar("eudes47_v06", "Figura", &peito, &short);
}

#[test]
fn o_traco_na_sololeving() {
    let coxa = [[-10.0, 50.0], [-16.0, 45.0], [-19.0, 36.0]];
    let camisa = [[-5.0, 58.0], [1.0, 56.0], [6.0, 55.0]];
    provar("sololeving_v215", "Figura.personagem", &coxa, &camisa);
}

/// A maior diferença de caminho aceita entre dois vizinhos, em mm: metade de folga sobre o que a
/// queda suave sobe numa aresta curta, com 0,5 mm e raio 2.
const MARCA: f64 = 1.5 * (1.5 * 0.5 / 2.0) * CURTA;

/// Os traços de `medir`, sem acumular: nenhum deixa um ponto parado ao lado de outro que subiu, e
/// nenhuma face fica virada.
fn sem_marca(versao: &str, constante: u64) {
    let Some(cena) = figura::cena(versao) else {
        return;
    };
    let i = (0..cena.objetos.len())
        .max_by_key(|&i| cena.objetos[i].malha.triangulos.len())
        .unwrap();
    let mut b = Barro::abrir(&cena, i, vec![]).unwrap();
    let nv = cena.objetos[i].malha.posicoes.len() as u64;
    let faces = cena.objetos[i].malha.triangulos.len() as u32;
    let antes = pontos(&b, &cena, i);
    let era: Vec<DVec3> = (0..faces).map(|f| b.vetor(f)).collect();
    let j = Jeito {
        efeito: Efeito::Relevo { mm: 0.3 },
        queda: Queda::default().abrir().unwrap(),
        acumular: false,
        so_frente: false,
        so_ligado: true,
    };
    let mut ruins = Vec::new();
    for (raio, mm, vezes) in [
        (2.0, 20.0, 31),
        (5.0, 40.0, 41),
        (10.0, 40.0, 21),
        (10.0, 200.0, 9),
    ] {
        let (mut maior, mut feitos, mut recuos, mut acima) = ((0.0, DVec3::ZERO), 0, 0, 0);
        for k in 0..vezes {
            let v = (k * 7_919_993 + constante) % nv;
            let l = andar(&b, v as u32, raio, mm);
            let c = match b.carimbar(&l, &j) {
                Ok(c) => c,
                Err(e) => {
                    println!("  raio {raio}, traço {k}: {e}");
                    continue;
                }
            };
            let depois = pontos(&b, &cena, i);
            let viradas = (0..faces).filter(|&f| b.vetor(f).dot(era[f as usize]) < 0.0);
            let viradas = viradas.count();
            b.desfazer();
            let d = entre_vizinhos(&cena, i, &antes, &depois);
            feitos += 1;
            recuos += c.recuaram;
            acima += usize::from(d.0 > MARCA);
            if d.0 > maior.0 {
                maior = d;
            }
            if d.0 > MARCA || viradas > 0 {
                ruins.push(format!(
                    "raio {raio}, traço {k}: {:.3} mm entre vizinhos em {:.2}, {viradas} viradas",
                    d.0, d.1
                ));
            }
        }
        println!(
            "{versao}, raio {raio}, {mm} mm: {feitos} feitos, {} recusas, {recuos} recuos, \
             {acima} acima, entre vizinhos até {:.3} mm em {:.2}",
            vezes as usize - feitos,
            maior.0,
            maior.1
        );
        assert!(feitos * 10 >= vezes as usize * 9, "recusou demais");
    }
    assert!(ruins.is_empty(), "{ruins:#?}");
}

#[test]
fn sem_marca_na_eudes47() {
    sem_marca("eudes47_v06", 13);
}

#[test]
fn sem_marca_na_sololeving() {
    sem_marca("sololeving_v215", 13);
}

/// O traço que encosta na área travada com a ponta para na borda dela: a área fica com os mesmos
/// bits, o resto anda, e o aviso diz quantos pontos ficaram presos.
fn trava(versao: &str, peca: &str, l: &[[f64; 2]]) {
    let Some(cena) = figura::cena(versao) else {
        return;
    };
    let i = cena.peca(peca).unwrap();
    let pontos = na_frente(&cena, i, l);
    let [antes, ponta] = [2, 1].map(|k| DVec3::from(pontos[pontos.len() - k]));
    // O pincel alcança 2 mm da ponta, e a bola começa a 1. A outra fica no meio do caminho.
    na_bola(
        &cena,
        (versao, peca),
        &pontos,
        ponta + (ponta - antes).normalize() * 2.5,
    );
    na_bola(
        &cena,
        (versao, peca),
        &pontos,
        pontos[pontos.len() / 2].into(),
    );
}

fn na_bola(cena: &Cena, (versao, peca): (&str, &str), pontos: &[[f64; 3]], meio: DVec3) {
    let i = cena.peca(peca).unwrap();
    let mut o = figura::Oficina::nova(&format!("trava-{versao}"), cena, None);
    let area = json!({"tipo": "esfera", "centro": meio.to_array(), "raio": 1.5, "peca": peca,
        "por": "aprovada", "motivo": "prova", "versao": o.s.trabalho.estado.atual, "em": ""});
    let area = serde_json::from_value(area).unwrap();
    o.s.trabalho.travar("pronta", area).unwrap();
    let plano = json!({"operacoes": [{"op": "traco", "objeto": peca, "tracos": [
        {"pincel": "relevo", "tipo": "curva", "pontos": pontos}]}]});
    let era: Vec<_> = (0..cena.objetos.len()).map(|k| bits(cena, k)).collect();
    let mut com = |n: usize| {
        let nucleos = rayon::ThreadPoolBuilder::new().num_threads(n).build();
        let t = Instant::now();
        let r = nucleos.unwrap().install(|| o.corrigir(&plano));
        println!("{versao}, {n} núcleos: {:.1} s", t.elapsed().as_secs_f64());
        let feita = o.s.cena().clone();
        o.s.desfazer().unwrap();
        assert!(bits(o.s.cena(), i) == era[i], "desfazer");
        (feita, r)
    };
    let (feita, r) = com(3);
    let (outra, _) = com(1);
    let agora = bits(&feita, i);
    assert!(agora == bits(&outra, i), "1 e 3 núcleos");
    drop(outra);
    for (k, era) in era.iter().enumerate().filter(|x| x.0 != i) {
        assert!(bits(&feita, k) == *era, "a peça {k} mudou");
    }
    // Solta a trava, o mesmo traço mostra quem ela segurou.
    o.s.trabalho.aceitar_zona("pronta", "prova").unwrap();
    let solto = o.corrigir(&plano);
    assert!(solto.avisos.iter().all(|a| !a.contains("trava")));
    let livre = bits(o.s.cena(), i);
    let posta = |c: &Cena| -> Vec<DVec3> {
        let l = c.malha_no_lugar(i).posicoes.into_iter();
        l.map(|p| DVec3::from(p.map(f64::from))).collect()
    };
    let (a, b) = (posta(cena), posta(&feita));
    let na_area = |v: &usize| a[*v].distance(meio) <= 1.5;
    let todos = 0..era[i].len();
    let travados: Vec<usize> = todos.clone().filter(na_area).collect();
    assert!(travados.iter().all(|&v| agora[v] == era[i][v]));
    let ao_alcance = travados.iter().filter(|&&v| livre[v] != era[i][v]);
    let ao_alcance = ao_alcance.count();
    let presos = todos.clone().filter(|&v| livre[v] != agora[v]);
    let parados = presos.clone().filter(|&v| agora[v] == era[i][v]).count();
    let presos = presos.count();
    let andaram = todos.clone().filter(|&v| agora[v] != era[i][v]).count();
    let (maior, onde) = entre_vizinhos(cena, i, &a, &b);
    println!(
        "{versao}: {} na área, {ao_alcance} deles ao alcance; {presos} presos, {parados} \
         parados; {andaram} andaram; entre vizinhos até {maior:.4} mm em {onde:.2}, de \
         {MARCA:.4}\n  {:?}",
        travados.len(),
        r.avisos
    );
    let andariam = todos.filter(|&v| livre[v] != era[i][v]).count();
    assert!(
        ao_alcance > 0 && andaram * 2 > andariam,
        "{andaram} de {andariam}"
    );
    assert!(maior <= MARCA, "{maior} mm entre vizinhos, em {onde}");
    let diz = format!("traco: {presos} pontos ficaram presos pela área travada pronta");
    assert!(r.avisos[0].starts_with(&diz), "{diz}");
    let diz = format!(
        "({parados} não andaram, {} andaram menos)",
        presos - parados
    );
    assert!(r.avisos[0].ends_with(&diz), "{diz}");
}

#[test]
fn o_traco_para_na_trava_na_eudes47() {
    trava("eudes47_v06", "Figura", &[[-4.0, 60.0], [4.0, 63.0]]);
}

#[test]
fn o_traco_para_na_trava_na_sololeving() {
    let coxa = [[-10.0, 50.0], [-16.0, 45.0]];
    trava("sololeving_v215", "Figura.personagem", &coxa);
}

/// Sessenta riscos retos na tela, sorteados e levados até a frente da peça. Cada um para no fim da
/// silhueta, e o que perdeu mais da metade fica de fora.
fn riscos(posta: &motor::Malha, a: &Arvore, mm: f64, semente: u64) -> Vec<Vec<DVec3>> {
    let em = |p: &[f32; 3]| DVec3::from(p.map(f64::from));
    let (min, max) = (posta.posicoes.iter().map(em))
        .fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |m, p| {
            (m.0.min(p), m.1.max(p))
        });
    let parte = |n: u64| (sorte(semente, n) >> 11) as f64 / (1_u64 << 53) as f64;
    let n = (mm / 0.5) as usize;
    let um = |k: u64| -> Vec<DVec3> {
        let (x, z) = (parte(3 * k), parte(3 * k + 1));
        let comeco = min + (max - min) * DVec3::new(x, 0.0, z);
        let (s, c) = (parte(3 * k + 2) * std::f64::consts::TAU).sin_cos();
        (0..=n)
            .map_while(|i| {
                let p = comeco + DVec3::new(c, 0.0, s) * (i as f64 * 0.5);
                let p = p.with_y(min.y - 10.0);
                let b = a.raio(p, DVec3::Y, max.y - min.y + 20.0)?;
                Some(p + DVec3::Y * b.distancia)
            })
            .collect()
    };
    (0..2000)
        .map(um)
        .filter(|l| 2 * l.len() > n)
        .take(60)
        .collect()
}

/// Acumulando, um traço sobe no máximo o pedido, na ida só e na ida e volta.
fn acumular(versao: &str, peca: &str) {
    const MM: f64 = 0.3;
    // Cada ponto arredonda para `f32` no fim: até 128 mm da origem o passo é de 7,6e-6 mm, e o
    // erro, nos três eixos, de 6,6e-6. Dez vezes isso, para a conta de levar a peça ao lugar.
    const F32: f64 = 1e-4;
    let Some(cena) = figura::cena(versao) else {
        return;
    };
    let i = cena.peca(peca).unwrap();
    let posta = cena.malha_no_lugar(i);
    let a = Arvore::nova(&posta);
    let mut b = Barro::abrir(&cena, i, vec![]).unwrap();
    let mut acima = 0;
    for semente in [5, 101, 102, 103, 104] {
        for vezes in [1, 2] {
            let (mut feitos, mut recusados, mut passam, mut maior) = (0, 0, 0, 0.0_f64);
            for (raio, mm) in [(1.5, 10.0), (2.0, 20.0), (5.0, 40.0)] {
                let p = relevo(raio, MM, true);
                for mut l in riscos(&posta, &a, mm, semente) {
                    if vezes == 2 {
                        let volta: Vec<DVec3> = l.iter().rev().skip(1).copied().collect();
                        l.extend(volta);
                    }
                    let Ok(c) = b.tracar(&p, &pelos(&l)) else {
                        recusados += 1;
                        continue;
                    };
                    b.desfazer();
                    feitos += 1;
                    maior = maior.max(c.maior_mm);
                    passam += usize::from(c.maior_mm > MM + F32);
                }
            }
            println!(
                "{versao}, semente {semente}, {vezes} vez: {feitos} feitos, {recusados} \
                 recusados, {passam} acima, maior {MM} mm {:+.1e}",
                maior - MM
            );
            assert!(feitos >= 10, "só {feitos} riscos feitos");
            acima += passam;
        }
    }
    assert_eq!(acima, 0, "passam do pedido");
}

#[test]
fn acumular_nao_passa_do_pedido_na_eudes47() {
    acumular("eudes47_v06", "Figura");
}

#[test]
fn acumular_nao_passa_do_pedido_na_sololeving() {
    acumular("sololeving_v215", "Figura.personagem");
}
