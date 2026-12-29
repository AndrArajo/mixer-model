//! Prova da etapa 6 com as duas figuras reais, eudes47 e sololeving: a booleana e o tempo
//! dela, a versão defeituosa que tem de ser recusada, os casos antigos que usam operações
//! desta etapa e cada operação nova pela conferência. São modelos de cliente e ficam só na
//! máquina do André: sem eles, os testes daqui passam sem conferir nada.

mod figura;

use figura::{Oficina, cena, em_volta, guardado, raiz};
use glam::{DVec3, IVec3};
use motor::{
    Aresta, Arvore, Cena, Malha, Vizinhanca,
    arquivos::npz::Tabelas,
    contrato::Registro,
    defeitos::{Cascas, cruzamentos},
    impressao::Espessura,
    sessao::Resultado,
    superficie::frestas,
};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::HashMap, fs, io::Write, path::Path, sync::Arc, time::Instant};

/// O que uma peça tem de ruim.
#[derive(Serialize, Deserialize)]
struct Defeitos {
    borda: usize,
    /// Arestas com mais de duas faces.
    ramificadas: usize,
    /// Pares de faces que se atravessam.
    cruzadas: Vec<[u32; 2]>,
}

impl Defeitos {
    fn contar(m: &Malha) -> Self {
        let v = Vizinhanca::nova(m);
        let conta = |f: fn(&Aresta) -> bool| v.arestas().iter().filter(|a| f(a)).count();
        Self {
            borda: conta(Aresta::e_borda),
            ramificadas: conta(Aresta::e_ramificada),
            cruzadas: cruzamentos(&Arvore::nova(m)),
        }
    }
}

/// Uma figura com os defeitos de cada peça, contados uma vez só.
struct Contada {
    cena: Cena,
    defeitos: Vec<Arc<Defeitos>>,
}

impl Contada {
    fn nova(cena: Cena) -> Self {
        Self::depois(cena, None)
    }

    /// Peça igual à de antes tem os mesmos defeitos, e não é contada de novo.
    fn depois(cena: Cena, antes: Option<&Self>) -> Self {
        let igual = |o: &motor::Objeto| {
            let a = antes?;
            let i = a.cena.objetos.iter().position(|x| x.malha == o.malha)?;
            Some(a.defeitos[i].clone())
        };
        let l = cena.objetos.iter();
        let defeitos = l.map(|o| igual(o).unwrap_or_else(|| Arc::new(Defeitos::contar(&o.malha))));
        Self {
            defeitos: defeitos.collect(),
            cena,
        }
    }

    /// Arestas de borda, arestas com mais de duas faces e pares de faces que se atravessam.
    fn soma(&self) -> [usize; 3] {
        self.defeitos.iter().fold([0; 3], |s, d| {
            [
                s[0] + d.borda,
                s[1] + d.ramificadas,
                s[2] + d.cruzadas.len(),
            ]
        })
    }
}

/// Uma versão da figura, já contada. Várias provas usam a mesma, que é contada uma vez só.
fn contada(versao: &str) -> Option<Contada> {
    let cena = cena(versao)?;
    let l = guardado(versao, || {
        let l = cena.objetos.iter();
        l.map(|o| Defeitos::contar(&o.malha)).collect::<Vec<_>>()
    });
    Some(Contada {
        defeitos: l.into_iter().map(Arc::new).collect(),
        cena,
    })
}

/// Roda os planos como o motor roda: com a zona, os limites e a conferência. São ensaios da
/// mesma figura, que é aberta uma vez só.
fn rodar(nome: &str, cena: &Cena, planos: &[Value]) -> Vec<Resultado> {
    let mut o = Oficina::nova(nome, cena, None);
    let mut planos = planos.to_vec();
    // As áreas com nome que os planos usam, como o comando area as guarda.
    for p in &mut planos {
        if let Some(a) = p.as_object_mut().unwrap().remove("areas") {
            fs::write(o.pasta.join("regioes.json"), a.to_string()).unwrap();
        }
    }
    let l = o.ensaiar(&planos).into_iter();
    l.map(|r| r.unwrap_or_else(|e| panic!("{nome}: {e}")))
        .collect()
}

/// O mesmo com um plano só, e exige que a conferência aceite.
#[track_caller]
fn aceita(nome: &str, antes: &Contada, plano: &Value) -> Contada {
    let r = rodar(nome, &antes.cena, std::slice::from_ref(plano));
    aceito(nome, antes, r.into_iter().next().unwrap())
}

/// A figura que saiu do ensaio, que a conferência tem de ter aceitado.
#[track_caller]
fn aceito(nome: &str, antes: &Contada, r: Resultado) -> Contada {
    println!("{nome}: {:.1} s {:?}", r.segundos, r.motivos);
    assert!(r.motivos.is_empty(), "{nome}: {:?}", r.motivos);
    sem_defeito_novo(nome, antes, r.cena.unwrap())
}

/// Quantos pares de faces se cruzam onde antes ninguém se cruzava. O corte parte em mais
/// triângulos a face que já cruzava outra: são mais pares, e o defeito é o mesmo.
fn cruzou_onde_nao_cruzava(antes: &Contada, depois: &Contada) -> usize {
    let l = depois
        .cena
        .objetos
        .iter()
        .zip(&depois.defeitos)
        .map(|(o, d)| {
            let Some(i) = antes.cena.objetos.iter().position(|x| x.nome == o.nome) else {
                return d.cruzadas.len();
            };
            let era = &antes.cena.objetos[i].malha;
            let ja = Malha {
                posicoes: era.posicoes.clone(),
                triangulos: (antes.defeitos[i].cruzadas.iter().flatten())
                    .map(|&f| era.triangulos[f as usize])
                    .collect(),
                ..Malha::default()
            };
            let ja = Arvore::nova(&ja);
            let novo = |f: u32| {
                let l = o.malha.cantos(f as usize).map(DVec3::from);
                ja.mais_perto(l.iter().sum::<DVec3>() / 3.0, 0.001)
                    .is_none()
            };
            let l = d.cruzadas.iter();
            l.filter(|p| p.iter().any(|&f| novo(f))).count()
        });
    l.sum()
}

#[track_caller]
fn sem_defeito_novo(nome: &str, antes: &Contada, depois: Cena) -> Contada {
    let depois = Contada::depois(depois, Some(antes));
    let (a, d) = (antes.soma(), depois.soma());
    println!("{nome}: borda, ramificadas e cruzadas {a:?} -> {d:?}");
    assert!(
        (0..2).all(|k| d[k] <= a[k])
            && (d[2] <= a[2] || cruzou_onde_nao_cruzava(antes, &depois) == 0),
        "{nome}: defeito novo, {a:?} -> {d:?}"
    );
    depois
}

/// Quanto o pior ponto de uma superfície está longe da outra, nos dois sentidos, e quantos
/// pontos estão a mais de 0,05 mm.
fn diferenca(a: &Malha, b: &Malha) -> (f64, usize) {
    let ida = |a: &Malha, b: &Malha| {
        let b = Arvore::nova(b);
        let l = a.posicoes.par_iter().map(|p| {
            let p = DVec3::from(p.map(f64::from));
            // O certo é estar em cima: a busca começa curta, que é bem mais rápida.
            let d = b.mais_perto(p, 0.05).or_else(|| b.mais_perto(p, 20.0));
            d.map_or(20.0, |x| x.distancia)
        });
        let l: Vec<f64> = l.collect();
        (
            l.iter().copied().fold(0.0, f64::max),
            l.iter().filter(|d| **d > 0.05).count(),
        )
    };
    let (x, y) = (ida(a, b), ida(b, a));
    (x.0.max(y.0), x.1 + y.1)
}

/// A figura nova contra a versão que o motor antigo fez: nenhuma peça passa de `ate` mm.
#[track_caller]
fn como_antes(nome: &str, nova: &Cena, velha: &Cena, ate: f64) {
    assert_eq!(nova.objetos.len(), velha.objetos.len(), "{nome}");
    for (a, b) in nova.objetos.iter().zip(&velha.objetos) {
        if a.malha == b.malha {
            continue;
        }
        let (d, n) = diferenca(&a.malha, &b.malha);
        let v = (a.malha.medir().volume - b.malha.medir().volume).abs();
        println!(
            "{nome} {}: até {d:.4} mm da antiga, {n} pontos a mais de 0,05, volume {v:.3} mm³",
            a.nome
        );
        assert!(d <= ate, "{nome} {}: {d} mm da versão antiga", a.nome);
    }
}

/// O ponto da superfície mais para a frente, de lado ou de cima.
fn ponta(c: &Cena, i: usize, d: DVec3) -> DVec3 {
    let m = c.malha_no_lugar(i);
    let l = m.posicoes.iter().map(|p| DVec3::from(p.map(f64::from)));
    l.max_by(|a, b| a.dot(d).total_cmp(&b.dot(d))).unwrap()
}

/// O tempo máximo de uma booleana na figura inteira, em segundos.
const LIMITE: f64 = 2.1;

/// Roda a operação sozinha e diz quanto demorou, sem contar a conferência. São até três
/// tentativas, porque outro programa pode estar usando a máquina: a que cabe no limite já
/// serve.
fn cronometrar(c: &Cena, i: usize, op: &str, p: &Value) -> (Cena, f64) {
    let r = Registro::default();
    let op = r.chamar(op, p).unwrap();
    let mut vez = 0;
    loop {
        let mut n = c.clone();
        let h = Instant::now();
        op.aplicar(&mut n, &[i]).unwrap();
        let s = h.elapsed().as_secs_f64();
        vez += 1;
        if s <= LIMITE || vez == 3 {
            return (n, s);
        }
    }
}

const VERSOES: [&str; 2] = ["eudes47_v06", "sololeving_v215"];

#[test]
fn a_booleana_e_rapida_e_nao_estraga_nada() {
    for v in VERSOES {
        let Some(antes) = contada(v) else { continue };
        let c = &antes.cena;
        for i in 0..c.objetos.len() {
            if c.objetos[i].malha.triangulos.is_empty() {
                continue;
            }
            let q = ponta(c, i, DVec3::NEG_Y);
            let volume = c.malha_no_lugar(i).medir().volume;
            let bola = std::f64::consts::PI * 4.0 / 3.0 * 8.0;
            for (op, mm, sinal) in [
                ("adicionar_forma", 0.0, 1.0),
                ("adicionar_forma", 1.0, 1.0),
                ("remover_forma", 0.0, -1.0),
            ] {
                let p = json!({"forma": "esfera", "centro": q.to_array(),
                    "dimensoes": [4, 4, 4], "suavizar_juncao_mm": mm});
                let (n, s) = cronometrar(c, i, op, &p);
                let mudou = (n.malha_no_lugar(i).medir().volume - volume) * sinal;
                let nome = format!("{v} {} {op} {mm}", c.objetos[i].nome);
                println!("{nome}: {s:.2} s, {mudou:.2} mm³");
                assert!(s <= LIMITE, "{nome}: {s:.2} s");
                assert!(mudou > 0.0 && mudou < bola * 1.02, "{nome}: {mudou} mm³");
                sem_defeito_novo(&nome, &antes, n);
            }
        }
    }
}

#[test]
fn a_versao_defeituosa_e_recusada() {
    let Some(c) = cena("eudes47_v07") else { return };
    let q = ponta(&c, 0, DVec3::NEG_Y).to_array();
    let r = Registro::default();
    let forma = json!({"forma": "esfera", "centro": q, "dimensoes": [4, 4, 4]});
    for (op, p) in [
        ("adicionar_forma", forma.clone()),
        ("remover_forma", forma),
        ("dividir", json!({"ponto": [0, 0, 60]})),
    ] {
        let e = r
            .chamar(op, &p)
            .unwrap()
            .aplicar(&mut c.clone(), &[0])
            .unwrap_err();
        println!("eudes47_v07 {op}: {e}");
        assert!(e.contains("1167 arestas com quatro faces"), "{op}: {e}");
    }
}

#[test]
fn furos_antigos_da_eudes47() {
    let (Some(c), Some(velha)) = (contada("eudes47_v01"), contada("eudes47_v04")) else {
        return;
    };
    let oculos = raiz("casos/arquivos/oculos_C.npz");
    // A beira do óculos é fina, e na época isso foi aprovado.
    let plano = json!({"zona": "tudo", "aceitar": {"parede": "aprovada na época"}, "operacoes": [
        {"op": "reparar_furos"},
        {"op": "fechar_npz", "arquivo": oculos},
    ]});
    let r = rodar("eudes47_v04", &c.cena, &[plano]).remove(0);
    println!("eudes47_v04: {:.1} s {:?}", r.segundos, r.motivos);
    assert!(r.motivos.is_empty(), "{:?}", r.motivos);
    let n = Contada::nova(r.cena.unwrap());
    // O enchimento daquele arquivo já vem com 465 cruzamentos dentro dele. A conta não pode
    // pôr mais nenhum, e a versão da época ficou com 610.
    let t = Tabelas::ler(&oculos).unwrap();
    let p = t.pontos(&["V"]).unwrap();
    let f = t.uma(&["F"]).unwrap().indices(p.len()).unwrap();
    let cheio = Malha {
        posicoes: p.iter().map(|p| p.to_array().map(|x| x as f32)).collect(),
        triangulos: f.as_chunks::<3>().0.to_vec(),
        ..Malha::default()
    };
    let trouxe = cruzamentos(&Arvore::nova(&cheio)).len();
    let (era, e, antiga) = (c.soma(), n.soma(), velha.soma());
    println!("eudes47_v04: {era:?} -> {e:?}, o arquivo trouxe {trouxe}, a antiga {antiga:?}");
    assert!(e[0] == 0 && e[1] == 0, "{e:?}");
    assert!(e[2] <= era[2] + trouxe && e[2] < antiga[2], "{e:?}");
    como_antes("eudes47_v04", &n.cena, &velha.cena, 0.5);
}

#[test]
fn furos_antigos_da_sololeving() {
    for (antes, depois) in [("v50", "v52"), ("v68", "v69"), ("v151", "v152")] {
        let nome = format!("sololeving_{depois}");
        let (Some(c), Some(velha)) = (contada(&format!("sololeving_{antes}")), cena(&nome)) else {
            continue;
        };
        let n = aceita(
            &nome,
            &c,
            &json!({"zona": "tudo", "operacoes": [{"op": "reparar_furos"}]}),
        );
        assert_eq!(n.soma()[0], 0);
        como_antes(&nome, &n.cena, &velha, 0.5);
    }
}

/// As faces que chegam perto de um dos pontos, numa malha só delas, e os cantos das outras.
fn so_em_volta(m: &Malha, onde: &[DVec3], raio: f64) -> (Malha, Vec<[[f64; 3]; 3]>) {
    let perto = |t: &[u32; 3]| {
        let l = t.map(|v| DVec3::from(m.posicoes[v as usize].map(f64::from)));
        l.iter()
            .any(|p| onde.iter().any(|c| c.distance(*p) <= raio))
    };
    let (dentro, fora): (Vec<[u32; 3]>, Vec<[u32; 3]>) =
        m.triangulos.iter().partition(|t| perto(t));
    let mut so = motor::obra::Obra::de(&Malha {
        triangulos: dentro,
        ..m.clone()
    });
    so.sem_soltos();
    so.compactar();
    let fora = fora
        .iter()
        .map(|t| t.map(|v| m.posicoes[v as usize].map(f64::from)));
    (so.malha(), fora.collect())
}

#[test]
fn pontes_antigas_da_sololeving() {
    for (antes, depois) in [("v182", "v183"), ("v207", "v208"), ("v211", "v212")] {
        let nome = format!("sololeving_{depois}");
        let (Some(c), Some(velha)) = (contada(&format!("sololeving_{antes}")), cena(&nome)) else {
            continue;
        };
        let plano = fs::read(raiz("casos/casos").join(&nome).join("plano.json")).unwrap();
        let mut plano: Value = serde_json::from_slice(&plano).unwrap();
        let l = plano["operacoes"].as_array().unwrap();
        let peca = l[0]["objeto"].as_str().unwrap().to_owned();
        let centro = |o: &Value| serde_json::from_value::<[f64; 3]>(o["centro"].clone());
        let onde: Vec<DVec3> = l.iter().map(|o| centro(o).unwrap().into()).collect();
        let mut planos = Vec::new();
        if depois == "v212" {
            // A ponte tem 0,8 mm, menos que a parede mínima: só passa com o aceite escrito.
            planos.push(plano.clone());
            plano["aceitar"] = json!({"parede": "aprovada na época"});
        }
        planos.push(plano.clone());
        let mut r = rodar(&nome, &c.cena, &planos);
        let n = aceito(&nome, &c, r.pop().unwrap()).cena;
        for r in r {
            println!("{nome} sem aceitar: {:?}", r.motivos);
            assert!(r.motivos.iter().any(|m| m.contains("afinou a parede")));
        }
        // Perto da ponte, como a antiga. O antigo também tirava as películas do resto da
        // peça; aqui quem está longe das pontes não muda.
        let perto = |c: &Cena| {
            let i = c.peca(&peca).unwrap();
            so_em_volta(&c.objetos[i].malha, &onde, 3.0)
        };
        let (nova, antiga, era) = (perto(&n), perto(&velha), perto(&c.cena));
        let (d, k) = diferenca(&nova.0, &antiga.0);
        println!("{nome}: até {d:.4} mm da antiga, {k} pontos a mais de 0,05");
        assert!(d <= 0.1, "{nome}: {d} mm da versão antiga");
        assert!(nova.1 == era.1, "{nome}: mudou longe da ponte");
    }
}

/// Os vértices de uma área e quantos deles têm parede abaixo do mínimo. Só eles são medidos.
fn finos(c: &Cena, minimo: f64, area: &(dyn Fn(DVec3) -> bool + Sync)) -> (usize, usize) {
    let m = &c.objetos[0].malha;
    let a = Arvore::nova(m);
    let k = Cascas::nova(&a);
    let e = Espessura::nova(&a, &k);
    let l = (0..m.posicoes.len() as u32).into_par_iter();
    let l = l.filter(|&v| area(DVec3::from(m.posicoes[v as usize].map(f64::from))));
    let fino = |v: u32| {
        e.no_vertice(v)
            .is_some_and(|e| f64::from(e as f32) < minimo)
    };
    l.map(|v| (1, usize::from(fino(v))))
        .reduce(|| (0, 0), |s, x| (s.0 + x.0, s.1 + x.1))
}

/// Faces que viraram mais de 60 graus: farpas e furinhos que se veem na peça impressa. As
/// faces estão na mesma ordem, ainda que os vértices tenham outro número.
fn farpas(antes: &Cena, depois: &Cena) -> usize {
    let (a, d) = (&antes.objetos[0].malha, &depois.objetos[0].malha);
    let normal = |m: &Malha, f: usize| {
        let [p, q, r] = m.cantos(f).map(DVec3::from);
        (q - p).cross(r - p)
    };
    let virou = |f: &usize| {
        let (era, e) = (normal(a, *f), normal(d, *f));
        // Lasca sem área não se vê.
        era.length().min(e.length()) > 1e-3 && era.normalize().dot(e.normalize()) < 0.5
    };
    (0..a.triangulos.len()).filter(virou).count()
}

/// As áreas daqueles planos, com os números que elas tinham.
const CAPA: [DVec3; 2] = [DVec3::new(-25.0, -10.0, 42.0), DVec3::new(39.0, 38.0, 76.0)];

fn capa() -> Value {
    let [min, max] = CAPA.map(|p| p.to_array());
    json!({"tipo": "caixa", "min": min, "max": max, "borda": 1.5})
}

fn na_capa(p: DVec3) -> bool {
    p.cmpge(CAPA[0]).all() && p.cmple(CAPA[1]).all()
}

fn pontas() -> Vec<[f64; 3]> {
    let l = fs::read(raiz("casos/arquivos/pontas_impressao.json")).unwrap();
    let l: Value = serde_json::from_slice(&l).unwrap();
    serde_json::from_value(l["pontos"].clone()).unwrap()
}

#[test]
fn a_capa_antiga_engrossa_mais_do_que_na_epoca() {
    let (Some(c), Some(velha)) = (contada("sololeving_v147"), cena("sololeving_v148")) else {
        return;
    };
    let plano = json!({"zona": "tudo", "operacoes": [
        {"op": "engrossar", "regiao": capa(), "minimo_mm": 1.2}]});
    let nova = aceita("sololeving_v148", &c, &plano).cena;
    let c = &c.cena;
    let [a, v, n] = [c, &velha, &nova].map(|c| finos(c, 1.2, &na_capa));
    println!("sololeving_v148, abaixo de 1,2 mm: {a:?}, na época {v:?}, agora {n:?}");
    assert!(n.1 <= v.1, "{n:?} contra {v:?}");
    let (era, agora) = (farpas(c, &velha), farpas(c, &nova));
    println!("sololeving_v148, farpas: na época {era}, agora {agora}");
    assert!(agora <= era, "{agora} farpas contra {era}");
}

#[test]
fn as_pontas_antigas_engrossam_mais_do_que_na_epoca() {
    let (Some(c), Some(velha)) = (contada("sololeving_v148"), cena("sololeving_v149")) else {
        return;
    };
    let l = pontas();
    let areas = json!({"pontas": {"tipo": "pontos", "pontos": l, "tolerancia": 0.6}});
    let plano = json!({"areas": areas, "zona": {"regiao": "pontas"}, "operacoes": [
        {"op": "engrossar", "minimo_mm": 1.2}]});
    let n = aceita("sololeving_v149", &c, &plano).cena;
    // Uma casa de 0,6 mm por ponto: perto dele só pode ser esta casa ou uma vizinha.
    let casa = |p: DVec3| (p / 0.6).floor().as_ivec3();
    let mut casas: HashMap<IVec3, Vec<DVec3>> = HashMap::new();
    for p in l.iter().map(|p| DVec3::from(*p)) {
        casas.entry(casa(p)).or_default().push(p);
    }
    let nelas = |p: DVec3| {
        let vizinha = |k: i32| casa(p) + IVec3::new(k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1);
        let l = (0..27).filter_map(|k| casas.get(&vizinha(k)));
        l.flatten().any(|q| q.distance(p) <= 0.6)
    };
    let [a, v, n] = [&c.cena, &velha, &n].map(|c| finos(c, 1.2, &nelas));
    println!("sololeving_v149, abaixo de 1,2 mm: {a:?}, na época {v:?}, agora {n:?}");
    // Na época sobraram menos, mas com 15 mil pares de faces atravessadas a mais.
    assert!(n.1 * 3 < a.1 * 2, "{n:?} de {a:?}");
}

#[test]
fn o_conserto_local_antigo_da_sololeving() {
    let (Some(c), Some(velha)) = (contada("sololeving_v171"), cena("sololeving_v172")) else {
        return;
    };
    let plano = json!({"zona": "tudo", "operacoes": [
        {"op": "apagar_cascas_pequenas", "zona": {"centro": [-2.5, -2.0, 62.0], "raio": 9.0},
         "max_faces": 100_000, "max_tamanho_mm": 8.0},
        {"op": "reparar_furos"},
        {"op": "engrossar", "regiao": capa(), "minimo_mm": 0.6}]});
    let n = aceita("sololeving_v172", &c, &plano).cena;
    let [a, v, n] = [&c.cena, &velha, &n].map(|c| finos(c, 0.6, &na_capa));
    println!("sololeving_v172, abaixo de 0,6 mm: {a:?}, na época {v:?}, agora {n:?}");
    // Na época sobraram menos, mas com 5 mil pares de faces atravessadas a mais.
    assert!(n.1 * 10 < a.1, "{n:?} de {a:?}");
}

/// A limpeza da v114 cola folhas vizinhas e abre a malha: ela continua recusada, e nada
/// estragado chega a virar versão. Sem essa limpeza, o conserto fecha todos os furos.
#[test]
fn a_v114_so_passa_sem_a_limpeza_que_abre() {
    let (Some(c), Some(velha)) = (contada("sololeving_v113"), cena("sololeving_v114")) else {
        return;
    };
    let planos = [
        json!({"zona": "tudo", "operacoes": [
            {"op": "reparar_furos"}, {"op": "limpar", "mesclar_mm": 0.005}, {"op": "reparar_furos"}]}),
        json!({"zona": "tudo", "operacoes": [{"op": "reparar_furos"}]}),
    ];
    let mut feitos = rodar("sololeving_v114", &c.cena, &planos).into_iter();
    let r = feitos.next().unwrap();
    println!("sololeving_v114: {:.1} s {:?}", r.segundos, r.motivos);
    let motivo = |t: &str| r.motivos.iter().any(|m| m.contains(t));
    assert!(
        motivo("limpar: ") && motivo("quebrou a malha"),
        "{:?}",
        r.motivos
    );

    let n = aceito("sololeving_v114 sem limpar", &c, feitos.next().unwrap());
    assert_eq!(n.soma()[..2], [0, 0]);
    como_antes("sololeving_v114", &n.cena, &velha, 0.5);
}

/// Um `.npz` de tabelas com três números por linha.
fn npz(arquivo: &Path, tabelas: &[(&str, &[[f64; 3]])]) {
    let mut z = zip::ZipWriter::new(fs::File::create(arquivo).unwrap());
    for (nome, l) in tabelas {
        let mut h = format!(
            "{{'descr': '<f8', 'fortran_order': False, 'shape': ({}, 3), }}",
            l.len()
        );
        h += &" ".repeat(63 - (10 + h.len()) % 64);
        h.push('\n');
        let mut b = b"\x93NUMPY\x01\x00".to_vec();
        b.extend((h.len() as u16).to_le_bytes());
        b.extend(h.as_bytes());
        l.iter().flatten().for_each(|x| b.extend(x.to_le_bytes()));
        z.start_file(
            format!("{nome}.npy"),
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        z.write_all(&b).unwrap();
    }
    z.finish().unwrap();
}

/// Lugares de verdade na figura: um vão de 0,2 a 0,6 mm e um ponto onde faces se cruzam.
fn lugares(m: &Malha) -> (DVec3, DVec3) {
    let a = Arvore::nova(m);
    let f = frestas(&a, &Cascas::nova(&a), 0.2, 0.6);
    let l = f
        .largura
        .iter()
        .zip(&m.posicoes)
        .filter(|x| x.0.is_finite());
    let mut l: Vec<(f32, [f32; 3])> = l.map(|x| (*x.0, *x.1)).collect();
    l.sort_by(|a, b| a.0.total_cmp(&b.0));
    let x = cruzamentos(&a);
    let c = m.cantos(x[x.len() / 3][0] as usize).map(DVec3::from);
    (
        DVec3::from(l[l.len() / 2].1.map(f64::from)),
        c.iter().sum::<DVec3>() / 3.0,
    )
}

/// Cada conserto no lugar em que ele serve: o vão, o cruzamento e o ponto mais alto são
/// achados na figura inteira, e a conta vai num recorte de 8 mm em volta de cada um.
/// `dobra` fixa o cruzamento: o achado muda de lugar quando muda a conta que os lista.
fn consertos(versao: &str, peca: &str, dobra: Option<[f64; 3]>) {
    const RAIO: f64 = 8.0;
    let Some(c) = cena(versao) else { return };
    let i = c.peca(peca).unwrap();
    let (vao, achado) = lugares(&c.malha_no_lugar(i));
    let cruza = dobra.map_or(achado, DVec3::from);
    let topo = ponta(&c, i, DVec3::Z);
    let [no_vao, no_cruzamento, no_topo] =
        [vao, cruza, topo].map(|p| Contada::nova(em_volta(&c, p, RAIO)));
    drop(c);
    let topo = topo.to_array();
    let em = |p: DVec3, r: f64| json!({"centro": p.to_array(), "raio": r});
    let faz = |onde: &Contada, l: Vec<(&str, Value, Value)>| -> Vec<Contada> {
        let plano = |(op, zona, p): &(&str, Value, Value)| {
            let mut p = p.clone();
            p["op"] = json!(op);
            p["objeto"] = json!(peca);
            let areas = json!({"topo": {"tipo": "esfera", "centro": topo, "raio": 1.0}});
            let aceitar = json!({"parede": "só a prova"});
            json!({"areas": areas, "zona": zona, "aceitar": aceitar, "operacoes": [p]})
        };
        let planos: Vec<Value> = l.iter().map(plano).collect();
        let r = rodar(versao, &onde.cena, &planos).into_iter().zip(&l);
        r.map(|(r, x)| aceito(&format!("{versao} {}", x.0), onde, r))
            .collect()
    };
    let vol = |c: &Contada| {
        let i = c.cena.peca(peca).unwrap();
        c.cena.malha_no_lugar(i).medir().volume
    };
    let n = faz(
        &no_vao,
        vec![
            (
                "fechar_sdf",
                json!("tudo"),
                json!({"zonas": [em(vao, 1.5)], "g_mm": 0.4}),
            ),
            ("fresta", em(vao, 1.0), json!({"acao": "fechar"})),
        ],
    );
    assert!(vol(&n[0]) > vol(&no_vao));
    let n = faz(
        &no_cruzamento,
        vec![(
            "limpar_intersecoes",
            json!("tudo"),
            json!({"centro": cruza.to_array(), "raio_mm": 2.0}),
        )],
    );
    assert!(n[0].soma()[2] < no_cruzamento.soma()[2]);
    // Um tubo deitado no ponto mais alto, e uma face trocada por três.
    let tubo = |x: f64| [topo[0] + x, topo[1], topo[2] + 0.3];
    let o = &no_topo.cena.objetos[no_topo.cena.peca(peca).unwrap()].malha;
    let t = o.triangulos[7];
    let meio = o.cantos(7).map(DVec3::from).iter().sum::<DVec3>() / 3.0;
    let [a, b, d] = t.map(f64::from);
    let arquivo = std::env::temp_dir().join(format!("mixer-costura-{}.npz", std::process::id()));
    npz(
        &arquivo,
        &[
            ("apagar_faces_v", &[[a, b, d]]),
            ("v_novos", &[meio.to_array()]),
            ("f", &[[a, b, -1.0], [b, d, -1.0], [d, a, -1.0]]),
        ],
    );
    faz(
        &no_topo,
        vec![
            (
                "remendar_local",
                json!("tudo"),
                json!({"centro": topo, "raio_mm": 1.0}),
            ),
            (
                "refinar_tampa",
                json!({"regiao": "topo"}),
                json!({"aresta_mm": 0.1}),
            ),
            ("fairing_local", em(topo.into(), 1.5), json!({})),
            (
                "emenda_tubo_smin",
                json!("tudo"),
                json!({"p0": tubo(-2.0), "p1": tubo(2.0), "k": 0.6, "max_mm": 1.0}),
            ),
            ("costurar_npz", json!("tudo"), json!({"arquivo": arquivo})),
        ],
    );
    fs::remove_file(&arquivo).unwrap();
}

#[test]
fn consertos_na_eudes47() {
    consertos("eudes47_v06", "Figura", None);
}

#[test]
fn consertos_na_sololeving() {
    let dobra = [-33.43179, -10.91938, 61.57218];
    consertos("sololeving_v215", "Figura.personagem", Some(dobra));
}

/// Menos triângulos na figura inteira: ali já apareceu um defeito que um pedaço não mostrava.
/// Refazer com voxel vai num recorte em volta de `pelicula`, uma parede mais fina que o voxel.
fn refeita(versao: &str, peca: &str, pelicula: [f64; 3]) {
    let Some(c) = contada(versao) else { return };
    let plano = |op: &str, mut p: Value| {
        p["op"] = json!(op);
        p["objeto"] = json!(peca);
        json!({"zona": "tudo", "aceitar": {"parede": "só a prova"}, "operacoes": [p]})
    };
    let malha = |c: &Cena| c.malha_no_lugar(c.peca(peca).unwrap());
    let era = malha(&c.cena);
    // Com 0,6 a eudes47 voltava inteira, e com 0,5 dava certo: a conta não pode depender da
    // sorte.
    let razoes = [0.6, 0.5];
    let planos = razoes.map(|r| plano("decimar", json!({"razao": r, "erro_max_mm": 0.05})));
    let feitos = rodar(versao, &c.cena, &planos);
    for (razao, r) in razoes.into_iter().zip(feitos) {
        let n = malha(&aceito(&format!("{versao} decimar"), &c, r).cena);
        let d = diferenca(&era, &n);
        println!(
            "{versao} decimar {razao}: {} -> {}, até {:.4} mm",
            era.triangulos.len(),
            n.triangulos.len(),
            d.0
        );
        assert!(
            d.1 == 0 && n.triangulos.len() as f64 <= era.triangulos.len() as f64 * razao + 50.0,
            "{d:?}"
        );
    }
    // As duas figuras têm películas mais finas que o voxel: sem ninguém aceitar a perda, a
    // operação recusa e diz onde.
    let c = Contada::nova(em_volta(&c.cena, pelicula.into(), 12.0));
    let era = malha(&c.cena);
    let planos = [
        plano("remesh_voxel", json!({"voxel_mm": 0.25})),
        plano(
            "remesh_voxel",
            json!({"voxel_mm": 0.25, "pode_sumir_mm2": 25.0}),
        ),
    ];
    let mut r = rodar(versao, &c.cena, &planos);
    let n = aceito(&format!("{versao} remesh_voxel"), &c, r.pop().unwrap());
    let recusa = &r[0].motivos;
    println!("{versao} remesh sem aceitar: {recusa:?}");
    assert!(recusa.iter().any(|m| m.contains("sumiriam")));
    let n = malha(&n.cena);
    let d = diferenca(&n, &era);
    println!(
        "{versao} remesh: {} triângulos, até {:.3} mm",
        n.triangulos.len(),
        d.0
    );
}

#[test]
fn eudes47_com_outros_triangulos() {
    refeita("eudes47_v06", "Figura", [-20.9, 22.0, 97.4]);
}

#[test]
fn sololeving_com_outros_triangulos() {
    refeita("sololeving_v215", "Figura.personagem", [-46.9, -21.8, 56.9]);
}

/// Por volta de 2 mil lugares de dentro da peça, o que está mais longe da superfície.
fn mais_grosso(m: &Malha) -> DVec3 {
    let a = Arvore::nova(m);
    let l = (0..m.triangulos.len()).step_by(m.triangulos.len().div_ceil(2000));
    let l = l.filter_map(|f| {
        let [p, q, r] = m.cantos(f).map(DVec3::from);
        let para_dentro = -(q - p).cross(r - p).normalize_or_zero();
        let de = (p + q + r) / 3.0 + para_dentro * 0.01;
        let meio = (de + a.raio(de, para_dentro, 1000.0)?.ponto) / 2.0;
        Some((a.mais_perto(meio, 1000.0)?.distancia, meio))
    });
    l.max_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1
}

/// Dividir corta a figura inteira, e nada do volume pode sumir. Deixar oca é a mesma conta em
/// qualquer pedaço: vai num bloco de 30 mm em volta do lugar mais grosso.
fn oca_e_dividida(versao: &str, peca: &str) {
    let Some(c) = contada(versao) else { return };
    let m = c.cena.malha_no_lugar(c.cena.peca(peca).unwrap()).medir();
    let meio = (DVec3::from(m.minimo) + DVec3::from(m.maximo)) / 2.0;
    let faz = |c: &Contada, op: &str, mut p: Value| {
        p["op"] = json!(op);
        p["objeto"] = json!(peca);
        let plano = json!({"zona": "tudo", "aceitar": {"parede": "só a prova"}, "operacoes": [p]});
        aceita(&format!("{versao} {op}"), c, &plano).cena
    };
    let volumes = |c: &Cena| -> f64 { c.objetos.iter().map(|o| o.malha.medir().volume).sum() };
    let n = faz(&c, "dividir", json!({"ponto": [0, 0, meio.z]}));
    let (era, l) = (volumes(&c.cena), volumes(&n));
    println!("{versao} dividir: {era:.2} -> {l:.2} mm³");
    assert_eq!(n.objetos.len(), c.cena.objetos.len() + 1);
    assert!((l - era).abs() < era * 1e-4);
    let i = c.cena.peca(peca).unwrap();
    let grosso = mais_grosso(&c.cena.malha_no_lugar(i));
    let bloco = Contada::nova(em_volta(&c.cena, grosso, 15.0));
    let n = faz(&bloco, "casca", json!({"parede_mm": 2.0}));
    let [era, v] = [&bloco.cena, &n].map(|c| {
        let i = c.peca(peca).unwrap();
        c.malha_no_lugar(i).medir().volume
    });
    println!("{versao} casca: {era:.0} -> {v:.0} mm³");
    assert!(v < era);
}

#[test]
fn eudes47_oca_e_dividida() {
    oca_e_dividida("eudes47_v06", "Figura");
}

#[test]
fn sololeving_oca_e_dividida() {
    oca_e_dividida("sololeving_v215", "Figura.coluna");
}
