//! Prova da etapa 5 com as duas figuras reais, eudes47 v06 e sololeving v215: mudar o
//! tamanho pela própria área, dividir pelo nome, "tudo" como a figura inteira, as operações
//! novas pela conferência e os casos antigos que só usam operações desta etapa. São modelos
//! de cliente e ficam só na máquina do André: sem eles, os testes daqui passam sem conferir
//! nada.

mod figura;

use figura::{Oficina, cena, em_volta, guardado, raiz, recorte};
use glam::DVec3;
use motor::{
    Arvore, Camera, Cena, Malha, Objeto,
    amostras::Achadas,
    arquivos,
    busca::Busca,
    formas,
    guia::Guia,
    mapa::Mapa,
    obra::lados,
    regiao::{Forma, Regiao, Regioes, gravar_regioes},
    selecao::{Gesto, Mesa, Modo},
    sessao::Resultado,
    terreno::{Area, Terreno},
    zona::Zona,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeSet, HashSet},
    fs,
    sync::OnceLock,
    time::Instant,
};

/// Uma figura dividida, com os nomes que esta prova usa.
struct Pronta {
    modelo: &'static str,
    cena: Cena,
    posta: Cena,
    mapa: Mapa,
    /// Que área ganha outro tamanho, e o tamanho final pedido, em mm.
    area: &'static str,
    final_mm: f64,
    /// Os cantos de cada face dessa área.
    faces: Vec<Cantos>,
}

type Cantos = [[f32; 3]; 3];

impl Pronta {
    /// A figura só em volta da área, com 10 mm de folga, e a área como região dela. As faces
    /// são as mesmas da figura inteira.
    fn em_volta(&self) -> (Cena, Regiao) {
        let l = self.faces.iter().flatten();
        let l = l.map(|p| DVec3::from(p.map(f64::from)));
        let [min, max] = l.fold([DVec3::INFINITY, DVec3::NEG_INFINITY], |s, p| {
            [s[0].min(p), s[1].max(p)]
        });
        let c = recorte(&self.cena, min - 10.0, max + 10.0);
        let posta = c.toda_no_lugar();
        let bits = |c: &Cantos| c.map(|p| p.map(f32::to_bits));
        let dela: HashSet<_> = self.faces.iter().map(bits).collect();
        let t = Terreno::novo(&posta);
        let area = t.onde(|i, f| dela.contains(&bits(&cantos(&posta, i, f as usize))));
        let quantas = area.iter().flatten().filter(|x| **x).count();
        assert_eq!(quantas, self.faces.len(), "o recorte partiu a área");
        let regiao = Regiao::nova(Forma::da_area(&t, &area));
        drop(t);
        (c, regiao)
    }
}

fn cantos(c: &Cena, i: usize, f: usize) -> Cantos {
    let m = &c.objetos[i].malha;
    m.triangulos[f].map(|v| m.posicoes[v as usize])
}

const EUDES: [&str; 2] = ["cabeça > orelha direita", "camisa"];
const SOLO: [&str; 4] = [
    "mão direita",
    "mão esquerda",
    "chama do pulso direito",
    "botas",
];

/// A divisão da figura, com os nomes, e as faces da área pedida.
fn dividida(posta: &Cena, modelo: &str, quero: &[&str], area: &str) -> (Mapa, Vec<Cantos>) {
    let t = Terreno::novo(posta);
    let mut m = Mapa::novo(&t).unwrap();
    let mut a = m.achar(&t);
    let nomes = fs::read(raiz("motor/tests/nomes_de_areas.json")).unwrap();
    let nomes: Value = serde_json::from_slice(&nomes).unwrap();
    for n in nomes[modelo].as_array().unwrap() {
        let [nome, pedido] = [0, 1].map(|i| n[i].as_str().unwrap());
        if quero.contains(&nome) {
            let area = pedir(&t, &m, &a, pedido);
            m.nomear(&t, &mut a, nome, &area, "teste", false).unwrap();
        }
    }
    let dela = pedir(&t, &m, &a, area);
    let faces = dela.iter().enumerate().flat_map(|(i, l)| {
        let l = l.iter().enumerate().filter(|x| *x.1);
        l.map(move |(f, _)| cantos(posta, i, f))
    });
    let faces = faces.collect();
    (m, faces)
}

#[track_caller]
fn pedir(t: &Terreno, m: &Mapa, a: &Achadas, pedido: &str) -> Area {
    let regioes = Regioes::new();
    let b = Busca {
        t,
        mapa: Some((m, a)),
        regioes: &regioes,
    };
    b.pedir(pedido)
        .unwrap_or_else(|e| panic!("{pedido}: {e}"))
        .0
}

/// Os dois modelos. Dividir e dar os nomes é feito uma vez só para todas as provas.
fn prontas() -> Option<&'static [Pronta; 2]> {
    static L: OnceLock<Option<[Pronta; 2]>> = OnceLock::new();
    let fazer = |modelo, versao: &str, nomes: &[&str], area: &'static str, final_mm| {
        let cena = cena(versao)?;
        let posta = cena.toda_no_lugar();
        let (mapa, faces) = guardado(modelo, || dividida(&posta, modelo, nomes, area));
        Some(Pronta {
            modelo,
            cena,
            posta,
            mapa,
            area,
            final_mm,
            faces,
        })
    };
    L.get_or_init(|| {
        std::thread::scope(|s| {
            let a = s.spawn(|| fazer("eudes47", "eudes47_v06", &EUDES, "orelha direita", 16.0));
            let b = s.spawn(|| fazer("sololeving", "sololeving_v215", &SOLO, "mão direita", 8.8));
            Some([a.join().unwrap()?, b.join().unwrap()?])
        })
    })
    .as_ref()
}

/// Quanto cada vértice andou, peça por peça.
fn andou(antes: &Cena, depois: &Cena) -> Vec<Vec<DVec3>> {
    let p = |m: &Malha, v: usize| DVec3::from(m.posicoes[v].map(f64::from));
    let l = antes.objetos.iter().zip(&depois.objetos);
    l.map(|(a, b)| {
        assert_eq!(a.malha.triangulos, b.malha.triangulos);
        (0..a.malha.posicoes.len())
            .map(|v| p(&b.malha, v) - p(&a.malha, v))
            .collect()
    })
    .collect()
}

/// Os vértices das faces de uma área.
fn vertices(c: &Cena, area: &Area) -> Vec<BTreeSet<u32>> {
    let l = c.objetos.iter().zip(area);
    l.map(|(o, a)| {
        let t = o.malha.triangulos.iter().zip(a);
        t.filter(|x| *x.1).flat_map(|x| *x.0).collect()
    })
    .collect()
}

fn caixa(c: &Cena, area: &[BTreeSet<u32>]) -> [DVec3; 2] {
    let l = c.objetos.iter().zip(area);
    let l = l.flat_map(|(o, a)| a.iter().map(|&v| o.malha.posicoes[v as usize]));
    l.map(|p| DVec3::from(p.map(f64::from)))
        .fold([DVec3::INFINITY, DVec3::NEG_INFINITY], |s, p| {
            [s[0].min(p), s[1].max(p)]
        })
}

/// Auxílio 1: o tamanho da área muda pelo nome dela, sozinha e sem degrau na borda.
fn tamanho(p: &Pronta) {
    let t0 = Instant::now();
    let t = Terreno::novo(&p.posta);
    let achadas = p.mapa.achar(&t);
    let dela = vertices(&p.posta, &pedir(&t, &p.mapa, &achadas, p.area));
    let vizinha = (p.modelo == "sololeving").then(|| {
        vertices(
            &p.posta,
            &pedir(&t, &p.mapa, &achadas, "chama do pulso direito"),
        )
    });
    let antes = caixa(&p.posta, &dela);
    let mut o = Oficina::nova(&format!("{}-tamanho", p.modelo), &p.cena, Some(&p.mapa));
    for (fator, espera) in [
        (json!(1.1), None),
        (json!({"medida_mm": p.final_mm}), Some(p.final_mm)),
    ] {
        let v = json!({"operacoes": [
            {"op": "escalar", "fator": fator, "zona": {"area": p.area}}]});
        let r = o.ensaiar(&[v]).remove(0).unwrap();
        assert!(r.motivos.is_empty(), "{}: {:?}", p.modelo, r.motivos);
        let nova = r.cena.unwrap().toda_no_lugar();
        let d = andou(&p.posta, &nova);
        let depois = caixa(&nova, &dela);
        let (x, y) = (antes[1] - antes[0], depois[1] - depois[0]);
        let mut fora = 0;
        let mut esticou = Vec::new();
        for (i, l) in d.iter().enumerate() {
            fora += (0..l.len() as u32)
                .filter(|v| l[*v as usize] != DVec3::ZERO && !dela[i].contains(v))
                .count();
            let m = &p.posta.objetos[i].malha;
            let arestas: BTreeSet<[u32; 2]> = (m.triangulos.iter())
                .filter(|t| t.iter().any(|v| dela[i].contains(v)))
                .flat_map(lados)
                .collect();
            for [a, b] in arestas {
                let q = [a, b].map(|v| DVec3::from(m.posicoes[v as usize].map(f64::from)));
                let mm = q[0].distance(q[1]).max(1e-3);
                esticou.push((l[a as usize] - l[b as usize]).length() / mm);
            }
        }
        esticou.sort_by(f64::total_cmp);
        let q = |f: f64| esticou[((esticou.len() - 1) as f64 * f) as usize];
        println!(
            "{} {fator}: {x:.2} → {y:.2} fora {fora}; entre vizinhos {:.3} {:.3} {:.3} {:.3} {:.3}, {:.1} s",
            p.modelo,
            q(0.5),
            q(0.9),
            q(0.99),
            q(0.999),
            q(1.0),
            t0.elapsed().as_secs_f64()
        );
        assert_eq!(fora, 0, "{}: mexeu fora da área", p.modelo);
        if let Some(v) = &vizinha {
            let n: usize = v.iter().map(BTreeSet::len).sum();
            let parada = |(i, l): (usize, &BTreeSet<u32>)| {
                l.iter()
                    .all(|&v| dela[i].contains(&v) || d[i][v as usize] == DVec3::ZERO)
            };
            assert!(n > 100 && v.iter().enumerate().all(parada), "a chama mudou");
        }
        if let Some(mm) = espera {
            assert!((y.max_element() - mm).abs() < 0.01, "{}: {y}", p.modelo);
        }
    }
}

#[test]
fn o_tamanho_muda_pela_propria_area() {
    let Some(l) = prontas() else { return };
    std::thread::scope(|s| l.iter().for_each(|p| drop(s.spawn(|| tamanho(p)))));
}

/// Auxílio 2: `dividir` pelo nome, e "só a metade de cima" do mesmo jeito nos dois. Nome que
/// junta várias partes é explicado, nunca adivinhado.
#[test]
fn a_parte_se_divide_pelo_nome() {
    let Some(l) = prontas() else { return };
    let meio = |(p, muitas): (&Pronta, &str)| {
        let t = Terreno::novo(&p.posta);
        let mut m = p.mapa.clone();
        let mut a = m.achar(&t);
        // Uma parte só, com o nome dado a ela.
        let partes = m.do_nome(muitas);
        let uma = format!("{muitas} > pedaço");
        let so_uma = |r: &Vec<u32>| r.iter().map(|c| Some(c) == partes.first()).collect();
        let area: Area = a.rotulos.iter().map(so_uma).collect();
        m.nomear(&t, &mut a, &uma, &area, "teste", false).unwrap();
        let regioes = Regioes::new();
        let b = Busca {
            t: &t,
            mapa: Some((&m, &a)),
            regioes: &regioes,
        };
        let Err(e) = b.uma_parte(muitas) else {
            panic!("{}: {muitas} devia juntar várias partes", p.modelo)
        };
        let e = e.to_string();
        assert!(e.contains(" partes: ") && e.contains("mixer juntar"), "{e}");
        let c = b
            .uma_parte("pedaço")
            .unwrap_or_else(|e| panic!("{}: {e}", p.modelo));
        let area = b.pedir_na_parte(c, "só a metade de cima").unwrap().0;
        let novas = m.dividir_em(&t, &mut a, c, &area).unwrap();
        assert_eq!(novas.len(), 2, "{}: {novas:?}", p.modelo);
        // Uma fica em cima da outra, com os meios das faces separados pela altura.
        let faixa = |c: u32| {
            let area = a
                .rotulos
                .iter()
                .map(|r| r.iter().map(|x| *x == c).collect());
            let area: Area = area.collect();
            let z = area.iter().zip(&p.posta.objetos).flat_map(|(a, o)| {
                let f = a.iter().enumerate().filter(|x| *x.1);
                f.map(|(f, _)| o.malha.cantos(f).iter().map(|p| p[2]).sum::<f64>() / 3.0)
            });
            z.fold((f64::MAX, f64::MIN), |s, z| (s.0.min(z), s.1.max(z)))
        };
        let (x, y) = (faixa(novas[0]), faixa(novas[1]));
        let (baixo, cima) = if x.0 < y.0 { (x, y) } else { (y, x) };
        println!("{} {uma}: {baixo:.2?} e {cima:.2?}", p.modelo);
        assert!(baixo.1 <= cima.0 + 0.3, "{}: {baixo:?} {cima:?}", p.modelo);
    };
    std::thread::scope(|s| {
        s.spawn(|| meio((&l[0], "cabeça > orelha direita")));
        s.spawn(|| meio((&l[1], "botas")));
    });
}

/// O que o nome pega, em mm², e o aviso de que a superfície dele mudou.
fn com_nome(m: &Mapa, posta: &Cena, nome: &str) -> (f64, Option<String>) {
    let t = Terreno::novo(posta);
    let a = m.achar(&t);
    let quais = m.do_nome(nome);
    let area: Area = (a.rotulos.iter())
        .map(|r| r.iter().map(|c| quais.contains(c)).collect())
        .collect();
    (
        t.medir(&area).map_or(0.0, |t| t.area_mm2),
        m.mudou(&t, &a, &area),
    )
}

/// 8.69: sem as peças que saíram, cada face das que ficaram continua da mesma parte.
#[test]
fn tirar_pecas_nao_muda_o_nome_das_que_ficam() {
    let Some([_, p]) = prontas() else { return };
    let inteira = p.mapa.achar(&Terreno::novo(&p.posta));
    for nome in ["base", "personagem"] {
        let i = p.posta.peca(nome).unwrap();
        let so = Cena {
            objetos: vec![p.posta.objetos[i].clone()],
            ..p.posta.clone()
        };
        let t = Terreno::novo(&so);
        let a = p.mapa.achar(&t);
        assert_eq!(a.escala, None, "{nome}");
        assert!(a.rotulos[0] == inteira.rotulos[i], "{nome}: mudou de parte");
        assert!(a.saiu[0] == inteira.saiu[i], "{nome}: saiu do lugar");
    }
}

/// 8.69: cortar a figura no meio da camisa não põe a tampa do corte na camisa.
#[test]
fn a_tampa_do_corte_nao_entra_na_camisa() {
    let Some([p, _]) = prontas() else { return };
    let (antes, _) = com_nome(&p.mapa, &p.posta, "camisa");
    let t = Terreno::novo(&p.posta);
    let area = pedir(&t, &p.mapa, &p.mapa.achar(&t), "camisa");
    let [min, max] = caixa(&p.posta, &vertices(&p.posta, &area));
    let mut o = Oficina::nova("tampa", &p.cena, None);
    let corte = json!({"operacoes": [{"op": "separar_acima_de_z", "para": "cima",
        "z_corte": (min.z + max.z) / 2.0}], "zona": "tudo"});
    let r = o.ensaiar(&[corte]).remove(0).unwrap();
    let c = r.cena.unwrap().toda_no_lugar();
    assert_eq!(c.objetos.len(), 2);
    let (depois, mudou) = com_nome(&p.mapa, &c, "camisa");
    println!("camisa: {antes:.0} mm² antes do corte e {depois:.0} depois");
    assert_eq!(mudou, None);
    assert!((depois - antes).abs() < antes * 0.03);
    // Com uma metade só, a soma das duas continua sendo a camisa, sem tampa.
    let metades = [0, 1].map(|i| {
        let so = Cena {
            objetos: vec![c.objetos[i].clone()],
            ..c.clone()
        };
        com_nome(&p.mapa, &so, "camisa").0
    });
    println!("em cada metade: {metades:.0?}");
    assert!((metades[0] + metades[1] - antes).abs() < antes * 0.05);
}

/// Auxílio 3: "tudo" em palavras é a figura inteira, e não uma casca em volta dela.
#[test]
fn tudo_em_palavras_e_a_figura_inteira() {
    let Some(l) = prontas() else { return };
    let provar = |p: &Pronta| {
        let guia = Guia {
            regioes: Regioes::new(),
            mapa: Some(p.mapa.clone()),
            ..Guia::default()
        };
        let a = guia
            .achar(&Zona::Area("tudo".into()), &[], &p.posta)
            .unwrap();
        assert_eq!(a.zona, Zona::Tudo, "{}", p.modelo);
        // Crescer 5% leva a superfície vários mm para fora, e isso continua valendo.
        let mut o = Oficina::nova(&format!("{}-tudo", p.modelo), &p.cena, Some(&p.mapa));
        let v = json!({"operacoes": [
            {"op": "escalar", "fator": 1.05, "zona": {"area": "tudo"}}]});
        let r = o.ensaiar(&[v]).remove(0).unwrap();
        assert!(r.motivos.is_empty(), "{}: {:?}", p.modelo, r.motivos);
        assert!(r.medidas[0].1.mudanca.maior_mm > 5.0);
    };
    std::thread::scope(|s| l.iter().for_each(|p| drop(s.spawn(|| provar(p)))));
}

/// O que a conferência diz de cada operação na mesma área, em cada modelo. `""` é aceita.
fn na_area() -> Vec<(Value, [&'static str; 2])> {
    let fina = "afinou a parede";
    let toda = "vale para a peça inteira";
    vec![
        (json!({"op": "girar", "graus": 5, "eixo": "z"}), ["", ""]),
        (
            json!({"op": "puxar", "vetor": [0, 0, 0.3], "orientacao": "normal"}),
            ["", ""],
        ),
        (json!({"op": "inflar", "mm": 0.05}), ["", ""]),
        (json!({"op": "suavizar", "iteracoes": 3}), ["", ""]),
        (json!({"op": "achatar", "intensidade": 0.2}), ["", ""]),
        (json!({"op": "torcer", "graus": 5}), ["", ""]),
        (json!({"op": "subdividir"}), ["", ""]),
        (json!({"op": "aresta_viva", "angulo_graus": 60}), ["", ""]),
        (
            json!({"op": "limpar", "mesclar_mm": 0.0001}),
            ["", "não mudou nada"],
        ),
        (json!({"op": "separar", "nome": "Solta"}), ["", ""]),
        (json!({"op": "extrudar", "mm": 0.2}), [fina, fina]),
        (json!({"op": "escalar", "fator": 3}), [fina, fina]),
        (json!({"op": "colapsar"}), ["quebrou a malha", ""]),
        (
            json!({"op": "transformar", "mover": [0, 0, 1]}),
            [toda, toda],
        ),
        (
            json!({"op": "virar_aresta"}),
            ["diga quais arestas", "diga quais arestas"],
        ),
    ]
}

/// O mesmo sem área, no recorte cortado na altura `z`.
fn sem_area(z: f64) -> Vec<(Value, [&'static str; 2])> {
    let corte = json!({"ponto": [0, 0, z], "normal": [0, 0, 1]});
    let cubo = json!({"tipo": "cilindro", "raio": 5, "altura": 2});
    vec![
        (
            json!({"op": "espelhar", "eixo": "x", "zona": "tudo"}),
            ["", ""],
        ),
        (json!({"op": "duplicar", "passo": [100, 0, 0]}), ["", ""]),
        (json!({"op": "criar", "forma": cubo}), ["", ""]),
        (json!({"op": "envoltoria"}), ["", ""]),
        (
            json!({"op": "cortar_plano", "plano": corte, "zona": "tudo"}),
            ["", ""],
        ),
        (
            json!({"op": "inflar", "mm": 90, "zona": "tudo"}),
            ["fora do limite", "fora do limite"],
        ),
    ]
}

/// O que acha defeito em qualquer lugar da figura. Um recorte podia não ter nenhum: aqui ela
/// vai inteira.
fn na_figura() -> Vec<(Value, [&'static str; 2])> {
    vec![
        (
            json!({"op": "limpar", "mesclar_mm": 0.005, "zona": "tudo"}),
            ["quebrou a malha", "quebrou a malha"],
        ),
        (
            json!({"op": "normais", "zona": "tudo"}),
            ["já olham para fora", ""],
        ),
    ]
}

/// Ensaia tudo na mesma figura e diz o que não saiu como o esperado.
fn ensaiadas(modelo: &str, mut o: Oficina, l: &[(Value, &str)], juntos: usize) -> Vec<String> {
    let mut errados = Vec::new();
    for lote in l.chunks(juntos) {
        let planos: Vec<Value> = lote.iter().map(|x| x.0.clone()).collect();
        for ((v, espera), r) in lote.iter().zip(o.ensaiar(&planos)) {
            let v = &v["operacoes"][0];
            let (m, s) = match r {
                Ok(r) => (r.motivos.join("; "), r.segundos),
                Err(e) => (e, 0.0),
            };
            let m: String = m.chars().take(400).collect();
            println!("{modelo} {v}: {s:.1} s {m}");
            if m.is_empty() != espera.is_empty() || !m.contains(espera) {
                errados.push(format!("{modelo} {v}: esperava \"{espera}\", veio \"{m}\""));
            }
        }
    }
    errados
}

fn operacoes(k: usize, p: &Pronta) {
    let (perto, area) = p.em_volta();
    let o = Oficina::nova(&format!("{}-operacoes", p.modelo), &perto, None);
    let l = Regioes::from([("a".to_owned(), area)]);
    gravar_regioes(&o.pasta.join("regioes.json"), &l).unwrap();
    let mut l: Vec<_> = (na_area().into_iter())
        .map(|(v, e)| (json!({"zona": {"regiao": "a"}, "operacoes": [v]}), e[k]))
        .collect();
    let inteira = |(v, e): (Value, [&'static str; 2])| (json!({"operacoes": [v]}), e[k]);
    let altura = f64::from(p.faces[0][0][2]);
    l.extend(sem_area(altura).into_iter().map(inteira));
    let mut errados = ensaiadas(p.modelo, o, &l, 4);
    let o = Oficina::nova(&format!("{}-inteira", p.modelo), &p.cena, None);
    let l: Vec<_> = na_figura().into_iter().map(inteira).collect();
    errados.extend(ensaiadas(p.modelo, o, &l, 2));
    assert!(errados.is_empty(), "{}", errados.join("\n"));
}

/// Cada operação nova passa pela conferência nos dois modelos, ou é recusada com o motivo.
#[test]
fn as_operacoes_passam_ou_dizem_por_que_nao() {
    let Some(l) = prontas() else { return };
    std::thread::scope(|s| {
        for (k, p) in l.iter().enumerate() {
            s.spawn(move || operacoes(k, p));
        }
    });
}

/// O trabalho seguido: grupo escolhido à mão, pilha, peça pronta e escultura de volta, num
/// recorte da frente da maior peça. Gravar e reabrir a figura inteira é prova do `fio_real`.
fn seguido(modelo: &str, versao: &str) {
    let Some(inteira) = cena(versao) else { return };
    let maior = (0..inteira.objetos.len()).max_by_key(|&i| {
        let o: &Objeto = &inteira.objetos[i];
        o.malha.triangulos.len()
    });
    let peca = inteira.objetos[maior.unwrap()].nome.clone();
    let clicado = {
        let malha = inteira.malha_no_lugar(maior.unwrap());
        let m = malha.medir();
        let meio = (DVec3::from(m.minimo) + DVec3::from(m.maximo)) / 2.0;
        let de = meio.with_y(m.minimo[1] - 1.0);
        Arvore::nova(&malha).mais_perto(de, 1000.0).unwrap().ponto
    };
    let base = em_volta(&inteira, clicado, 12.0);
    drop(inteira);
    let posta = base.toda_no_lugar();
    let mut o = Oficina::nova(&format!("{modelo}-seguido"), &base, None);
    let i = base.peca(&peca).unwrap();

    // 5.1 e 5.2: um clique na imagem de frente, mais duas voltas, guardado com peso.
    let mut cam = Camera::da_vista("frente", DVec3::ZERO).unwrap();
    cam.enquadrar(&posta, 800, 800, None);
    let mesa = Mesa::nova(&posta, Modo::Vertice);
    let m = posta.objetos[i].malha.medir();
    let meio = (DVec3::from(m.minimo) + DVec3::from(m.maximo)) / 2.0;
    let q = cam.projetar(clicado).unwrap();
    let um = mesa
        .na_tela(&cam, &[], &Gesto::Clique([q.x, q.y]), false)
        .unwrap();
    assert_eq!(mesa.quantas(&um), 1);
    let perto = mesa.crescer(&mesa.crescer(&um));
    let n = mesa.quantas(&perto);
    assert!((7..200).contains(&n), "{modelo}: {n}");
    let ligados = mesa.quantas(&mesa.ligados(&um));
    assert!(ligados > n * 100, "{modelo}: {ligados}");
    let grupo = mesa.guardar(&perto, 0.5).unwrap();
    let l = Regioes::from([("grupo".to_owned(), grupo)]);
    gravar_regioes(&o.pasta.join("regioes.json"), &l).unwrap();
    let r = o.corrigir(&json!({"operacoes": [
        {"op": "puxar", "vetor": [0, 0, 0.1], "zona": {"regiao": "grupo"}}]}));
    let x = &r.medidas[0].1.mudanca;
    assert_eq!(x.vertices, n);
    assert!((x.maior_mm - 0.05).abs() < 1e-4, "{}", x.maior_mm);
    o.s.desfazer().unwrap();

    // 5.5 e 5.6: um pino novo, que ganha nome, dono e lugar.
    o.corrigir(&json!({"operacoes": [
        {"op": "criar", "forma": {"tipo": "cilindro", "raio": 2, "altura": 6}, "posicao": [90, 0, 0], "nome": "Pino"},
        {"op": "renomear", "objeto": "Pino", "nome": "Encaixe"},
        {"op": "parentear", "objeto": "Encaixe", "pai": peca},
        {"op": "agrupar", "objeto": "Encaixe", "grupo": "apoios"},
        {"op": "travar_peca", "objeto": "Encaixe"}]}));

    // 5.11 e 5.12: a pilha muda o que se vê, e não a malha guardada.
    o.corrigir(
        &json!({"operacoes": [{"op": "modificar", "objeto": peca, "acao": "adicionar",
        "modificador": "repetir", "parametros": {"vezes": 2, "passo": [0, 200, 0]}}]}),
    );
    assert!(o.s.cena().objetos[i].malha == base.objetos[i].malha);
    o.corrigir(&json!({"operacoes": [
        {"op": "modificar", "objeto": peca, "acao": "desligar", "qual": 1}]}));

    // 5.15: a mesma peça, de um arquivo.
    let pino = o.pasta.join("pino.mixer");
    arquivos::gravar(&Cena::de("Base", formas::cubo(8.0)), &pino).unwrap();
    o.corrigir(&json!({"operacoes": [{"op": "trazer", "arquivo": pino, "posicao": [90, 30, 0]}]}));
    assert_eq!(o.s.cena().objetos.len(), base.objetos.len() + 2);

    // 5.13 e 5.14: uma escultura feita fora volta só onde mexeu.
    let mut fora: Objeto = base.objetos[i].clone();
    let alvo = DVec3::from(m.maximo).with_x(meio.x).with_y(meio.y);
    let topo = (0..fora.malha.posicoes.len() as u32)
        .min_by(|&a, &b| {
            let d = |v: u32| {
                DVec3::from(posta.objetos[i].malha.posicoes[v as usize].map(f64::from))
                    .distance(alvo)
            };
            d(a).total_cmp(&d(b))
        })
        .unwrap();
    fora.malha.posicoes[topo as usize][2] += 0.03;
    let certo = fora.malha.posicoes.clone();
    fora.pai = None;
    let escultura = o.pasta.join("escultura.mixer");
    let c = Cena {
        objetos: vec![fora],
        ..base.clone()
    };
    arquivos::gravar(&c, &escultura).unwrap();
    let r = o.corrigir(&json!({"operacoes": [
        {"op": "aplicar_escultura", "objeto": peca, "arquivo": escultura, "zona": "tudo"}]}));
    assert_eq!(r.medidas[0].1.mudanca.vertices, 1);
    assert!(o.s.cena().objetos[i].malha.posicoes == certo);

    // Tudo isso volta do disco igual.
    let figura = o.s.cena().clone();
    let v = o.s.gravar(None).unwrap();
    assert!(o.s.trabalho.cena(&v).unwrap() == figura);
}

#[test]
fn um_trabalho_seguido_ate_gravar() {
    std::thread::scope(|s| {
        s.spawn(|| seguido("eudes47", "eudes47_v06"));
        s.spawn(|| seguido("sololeving", "sololeving_v215"));
    });
}

/// Refaz um caso antigo e compara com a versão que ele deu, vértice por vértice. Cada item
/// de `mudar` é uma rodada do mesmo plano, e acerta o que nele dependia do Blender. A figura
/// é aberta uma vez só.
fn caso(nome: &str, mudar: &[&dyn Fn(&mut Value)]) -> Option<Vec<Resultado>> {
    let pasta = raiz("casos").join("casos").join(nome);
    let ler = |a: &str| -> Option<Value> {
        Some(serde_json::from_slice(&fs::read(pasta.join(a)).ok()?).unwrap())
    };
    let (c, mut plano) = (ler("caso.json")?, ler("plano.json")?);
    for o in plano["operacoes"].as_array_mut().unwrap() {
        if let Some(a) = o["arquivo"].as_str() {
            o["arquivo"] = json!(pasta.join(a.rsplit('/').next().unwrap()));
        }
        // O plano velho podia não dizer a zona; aqui ela é sempre dita.
        if o["zona"].is_null() {
            o["zona"] = json!("tudo");
        }
    }
    let planos: Vec<Value> = (mudar.iter())
        .map(|mudar| {
            let mut p = plano.clone();
            mudar(&mut p);
            p
        })
        .collect();
    let antes = cena(c["antes"].as_str().unwrap())?;
    let depois = cena(c["depois"].as_str().unwrap())?;
    let mut o = Oficina::nova(nome, &antes, None);
    drop(antes);
    let l = o.ensaiar(&planos).into_iter().map(|r| {
        let r = r.unwrap();
        println!("{nome}: {:?}, {:.1} s", r.motivos, r.segundos);
        if let Some(nova) = &r.cena {
            como_na_epoca(nome, nova, &depois);
        }
        r
    });
    Some(l.collect())
}

#[track_caller]
fn como_na_epoca(nome: &str, nova: &Cena, depois: &Cena) {
    assert_eq!(nova.objetos.len(), depois.objetos.len(), "{nome}");
    for (a, b) in nova.objetos.iter().zip(&depois.objetos) {
        let (x, y) = (&a.malha.posicoes, &b.malha.posicoes);
        assert_eq!(x.len(), y.len(), "{nome} {}", a.nome);
        assert_eq!(a.malha.triangulos.len(), b.malha.triangulos.len(), "{nome}");
        let l = x
            .iter()
            .zip(y)
            .map(|(p, q)| DVec3::from(p.map(f64::from)).distance(q.map(f64::from).into()));
        let longe = l.fold(0.0, f64::max);
        assert!(longe < 0.001, "{nome} {}: {longe} mm", a.nome);
    }
}

#[track_caller]
fn igual(nome: &str, mudar: &dyn Fn(&mut Value)) {
    for r in caso(nome, &[mudar]).into_iter().flatten() {
        assert!(r.motivos.is_empty(), "{:?}", r.motivos);
    }
}

#[test]
fn casos_antigos_da_eudes47() {
    igual("eudes47_v01", &|_| ());
    // O limite velho contava quadrados; aqui cada um são dois triângulos.
    igual("eudes47_v05", &|p| {
        p["operacoes"][0]["max_faces"] = json!(400)
    });
    igual("eudes47_v06", &|_| ());
}

#[test]
fn casos_antigos_da_sololeving() {
    igual("sololeving_v206", &|_| ());
    for nome in ["sololeving_v80", "sololeving_v156"] {
        // O motor novo vê a parede fina que o antigo não via, e só segue se ela for aceita.
        let aceita: &dyn Fn(&mut Value) =
            &|p| p["aceitar"] = json!({"parede": "aprovada na época"});
        if let Some(l) = caso(nome, &[&|_| (), aceita]) {
            let m = &l[0].motivos;
            assert!(
                m.len() == 1 && m[0].contains("afinou a parede"),
                "{nome}: {m:?}"
            );
            assert!(l[1].motivos.is_empty(), "{nome}: {:?}", l[1].motivos);
        }
    }
    // Esta foi descartada na época, por juntar vértices legítimos: o motor a recusa.
    if let Some(l) = caso("sololeving_v114", &[&|_| ()]) {
        let m = l[0].motivos.join("; ");
        assert!(m.contains("quebrou a malha"), "{m}");
    }
}
