//! A prova da etapa 4 nos dois modelos reais: 50 pedidos com resposta conhecida.
//!
//! As respostas de `lista_de_areas.json` foram escritas olhando as imagens, antes de
//! o motor existir. Errar em silêncio reprova; perguntar ou recusar, não.

use glam::DVec3;
use motor::{
    Camera, Cena,
    amostras::Achadas,
    busca::Busca,
    caso,
    etiquetas::{Gesto, Olho},
    frase::Parada,
    guia::Guia,
    lado::Lado,
    mapa::Mapa,
    recibo::{Expectativa, Recibo},
    regiao::Regioes,
    terreno::{Area, Terreno},
    zona::Zona,
};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};

fn versoes() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../casos/versoes")
}

fn ler(nome: &str) -> Value {
    let a = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(nome);
    serde_json::from_slice(&fs::read(a).unwrap()).unwrap()
}

fn cena(nome: &str) -> Option<Cena> {
    let p = versoes().join(nome);
    p.exists()
        .then(|| caso::abrir_versao(&p).unwrap().toda_no_lugar())
}

fn xyz(v: &Value) -> DVec3 {
    let p: [f64; 3] = serde_json::from_value(v.clone()).unwrap();
    p.into()
}

#[derive(Debug, PartialEq)]
enum Fim {
    Acertou,
    Perguntou(String),
    Recusou(String),
    ErrouCalado(String),
}

struct Modelo<'a, 'c> {
    b: Busca<'a, 'c>,
    pontos: &'a Value,
}

impl Modelo<'_, '_> {
    /// O pedido em palavras: o que foi escrito, ou o que o gesto quer dizer.
    fn pedido(&self, p: &Value) -> Result<String, Parada> {
        if let Some(t) = p["pede"].as_str() {
            return Ok(t.into());
        }
        let g = ["clique", "caixa", "traco"]
            .iter()
            .find(|g| p[**g].is_object());
        let g = &p[*g.unwrap()];
        let mut c = Camera::da_vista(g["vista"].as_str().unwrap(), DVec3::ZERO)?;
        c.enquadrar(self.b.cena(), 1000, 1000, None);
        let na_tela = |p: DVec3| c.projetar(p).map(|q| [q.x, q.y]).unwrap();
        let gesto = if let Some(n) = g["em"].as_str() {
            Gesto::Clique(na_tela(xyz(&self.pontos[n])))
        } else if let Some(l) = g["por"].as_array() {
            Gesto::Traco(l.iter().map(|p| na_tela(xyz(p))).collect())
        } else {
            Gesto::Caixa([na_tela(xyz(&g["de"])), na_tela(xyz(&g["ate"]))])
        };
        let olho = Olho {
            camera: &c,
            corte: None,
            pecas: &[],
        };
        gesto.pedido(&self.b, &olho)
    }

    fn responder(&self, p: &Value) -> Result<(Area, Recibo), Parada> {
        let (area, no) = self.b.pedir(&self.pedido(p)?)?;
        let r = Recibo::novo(&self.b, &no, &area)?;
        if let Some(e) = p["expectativa"].as_str() {
            let l = Expectativa::ler(e)?.conferir(&self.b, &area, &r)?;
            if !l.is_empty() {
                return Err(l.join("; ").into());
            }
        }
        Ok((area, r))
    }

    fn julgar(&self, p: &Value) -> Fim {
        let quer = p["resposta"].as_str().unwrap();
        let (area, r) = match self.responder(p) {
            Ok(x) => x,
            Err(Parada::Pergunta(q)) => {
                let quantas = p["opcoes"].as_u64().unwrap_or(0) as usize;
                let certo = quer == "pergunta" && q.opcoes.len() >= quantas;
                let texto = Parada::Pergunta(q).to_string();
                return if certo {
                    Fim::Acertou
                } else {
                    Fim::Perguntou(texto)
                };
            }
            Err(Parada::Erro(e)) if quer == "recusa" => {
                println!("    recusou: {e}");
                return Fim::Acertou;
            }
            Err(Parada::Erro(e)) => return Fim::Recusou(e),
        };
        if quer != "area" {
            return Fim::ErrouCalado(format!("devia ter dado {quer}\n{r}"));
        }
        let mut erros = Vec::new();
        for (campo, devia) in [("dentro", true), ("fora", false)] {
            for n in p[campo].as_array().unwrap() {
                let n = n.as_str().unwrap();
                let l = self.b.t.lugar(xyz(&self.pontos[n])).unwrap();
                if area[l.peca][l.face as usize] != devia {
                    erros.push(format!("{n} devia estar {campo}"));
                }
            }
        }
        let lado = match p["lado"].as_str() {
            Some("direita") => Some(Lado::Direita),
            Some("esquerda") => Some(Lado::Esquerda),
            _ => None,
        };
        if lado.is_some_and(|l| l != r.lado) {
            erros.push(format!("o lado saiu {}", r.lado.nome()));
        }
        if erros.is_empty() {
            Fim::Acertou
        } else {
            Fim::ErrouCalado(format!("{}\n{r}", erros.join(", ")))
        }
    }
}

fn nomear(m: &mut Mapa, a: &mut Achadas, t: &Terreno, nomes: &Value) {
    let regioes = Regioes::new();
    for n in nomes.as_array().unwrap() {
        let [nome, pedido] = [0, 1].map(|i| n[i].as_str().unwrap());
        let area = {
            let b = Busca {
                t,
                mapa: Some((m, a)),
                regioes: &regioes,
            };
            b.pedir(pedido).unwrap_or_else(|e| panic!("{nome}: {e}")).0
        };
        m.nomear(t, a, nome, &area, "teste", false)
            .unwrap_or_else(|e| panic!("{nome}: {e}"));
    }
}

/// Um modelo real dividido e com os nomes que uma pessoa daria.
struct Pronto {
    t: Terreno<'static>,
    mapa: Mapa,
    achadas: Achadas,
}

const MODELOS: [&str; 2] = ["eudes47", "sololeving"];

/// Os dois modelos, feitos uma vez só para todas as provas.
fn prontos() -> Option<&'static [Pronto]> {
    static PRONTOS: OnceLock<Option<Vec<Pronto>>> = OnceLock::new();
    let fazer = |modelo: &str, versao: &str| {
        let t = Terreno::novo(Box::leak(Box::new(cena(versao)?)));
        let mut mapa = Mapa::novo(&t).unwrap();
        let mut achadas = mapa.achar(&t);
        let nomes = ler("nomes_de_areas.json");
        nomear(&mut mapa, &mut achadas, &t, &nomes[modelo]);
        Some(Pronto { t, mapa, achadas })
    };
    let l = PRONTOS.get_or_init(|| {
        std::thread::scope(|s| {
            let l = ["eudes47_v06", "sololeving_v215"];
            let l: Vec<_> = MODELOS
                .into_iter()
                .zip(l)
                .map(|(m, v)| s.spawn(move || fazer(m, v)))
                .collect();
            l.into_iter().map(|f| f.join().unwrap()).collect()
        })
    });
    if l.is_none() {
        println!("sem os modelos reais nesta máquina: nada a provar");
    }
    l.as_deref()
}

/// Quantos acertaram, viraram pergunta, viraram recusa e erraram calados.
fn provar(modelo: &str, f: &Pronto) -> [usize; 4] {
    let lista = ler("lista_de_areas.json");
    let regioes = Regioes::new();
    let m = Modelo {
        b: Busca {
            t: &f.t,
            mapa: Some((&f.mapa, &f.achadas)),
            regioes: &regioes,
        },
        pontos: &lista["pontos"][modelo],
    };
    let mut conta = [0; 4];
    let pedidos = lista["pedidos"].as_array().unwrap();
    for p in pedidos.iter().filter(|p| p["modelo"] == modelo) {
        let fim = match p["versao"].as_str() {
            None => m.julgar(p),
            Some(outra) => {
                let cena = cena(outra).unwrap();
                let t = Terreno::novo(&cena);
                let b = Busca {
                    t: &t,
                    mapa: None,
                    regioes: &regioes,
                };
                let pontos = m.pontos;
                Modelo { b, pontos }.julgar(p)
            }
        };
        let (i, texto) = match fim {
            Fim::Acertou => (0, String::new()),
            Fim::Perguntou(t) => (1, format!("PERGUNTOU {t}")),
            Fim::Recusou(t) => (2, format!("RECUSOU {t}")),
            Fim::ErrouCalado(t) => (3, format!("ERROU CALADO {t}")),
        };
        conta[i] += 1;
        println!("{} {} {texto}", p["n"], p["pede"]);
    }
    println!("{modelo}: {conta:?}");
    conta
}

/// A nota dos dois modelos juntos. Fica num teste só porque a regra é dos 50.
#[test]
fn os_50_pedidos_nao_erram_calados() {
    let Some(l) = prontos() else { return };
    let l: Vec<_> = MODELOS.iter().zip(l).map(|(m, f)| provar(m, f)).collect();
    let soma: [usize; 4] = std::array::from_fn(|i| l.iter().map(|c| c[i]).sum());
    let [acertos, perguntas, recusas, calados] = soma;
    println!(
        "50 pedidos: {acertos} certos de primeira, {perguntas} viraram pergunta, {recusas} viraram recusa, {calados} erraram calados"
    );
    assert_eq!(soma.iter().sum::<usize>(), 50);
    assert_eq!(calados, 0, "nenhum erro pode passar calado");
    assert!(acertos >= 45, "só {acertos} de 50 acertaram de primeira");
}

/// Passos 4.2 e 4.11: em outra versão, com outra malha, cada nome pega os mesmos
/// pontos conhecidos, ou avisa que a superfície mudou.
#[test]
fn os_nomes_valem_em_outra_versao() {
    let Some(l) = prontos() else { return };
    let lista = ler("lista_de_areas.json");
    for ((modelo, outra), f) in MODELOS
        .into_iter()
        .zip(["eudes47_v07", "sololeving_v212"])
        .zip(l)
    {
        let cena = cena(outra).unwrap();
        let t = Terreno::novo(&cena);
        let achadas = f.mapa.achar(&t);
        let regioes = Regioes::new();
        let pegar = |t: &Terreno, achadas: &Achadas, nome: &str| {
            let b = Busca {
                t,
                mapa: Some((&f.mapa, achadas)),
                regioes: &regioes,
            };
            b.pedir(nome).unwrap().0
        };
        let (mut iguais, mut avisados) = (0, Vec::new());
        for nome in f.mapa.nomes.keys() {
            let antes = pegar(&f.t, &f.achadas, nome);
            let depois = pegar(&t, &achadas, nome);
            if let Some(m) = f.mapa.mudou(&t, &achadas, &depois) {
                avisados.push(format!("{nome}: {m}"));
                continue;
            }
            for (ponto, p) in lista["pontos"][modelo].as_object().unwrap() {
                let onde = |t: &Terreno, area: &Area| {
                    let l = t.perto(xyz(p), 0.5)?;
                    Some(area[l.peca][l.face as usize])
                };
                if let Some(agora) = onde(&t, &depois) {
                    let antes = onde(&f.t, &antes);
                    assert_eq!(antes, Some(agora), "{outra}, {nome}, no ponto {ponto}");
                }
            }
            iguais += 1;
        }
        println!(
            "{outra}: {iguais} nomes iguais, {} avisaram: {avisados:?}",
            avisados.len()
        );
        assert!(
            iguais * 10 >= f.mapa.nomes.len() * 8,
            "{outra}: aviso demais"
        );
    }
}

/// Passo 4.9 no caminho das operações: a expectativa errada para tudo antes de começar.
#[test]
fn a_expectativa_segura_a_operacao() {
    let Some(l) = prontos() else { return };
    for (f, (pede, certa, errada)) in l.iter().zip([
        (
            "orelha direita",
            "um pedaço, até 15 mm",
            "só a orelha esquerda",
        ),
        ("mão direita", "só a mão direita", "só a mão esquerda"),
    ]) {
        let guia = Guia {
            regioes: Regioes::new(),
            mapa: Some(f.mapa.clone()),
            ..Guia::default()
        };
        let zona = Zona::Area(pede.into());
        let espera = |t: &str| [Expectativa::ler(t).unwrap()];
        let e = guia.achar(&zona, &espera(errada), f.t.cena).err().unwrap();
        assert!(e.contains("nada começou"), "{e}");
        let achada = guia.achar(&zona, &espera(certa), f.t.cena).unwrap();
        // A zona que a operação recebe é a área pedida, e não uma parecida.
        let s = achada.zona.marcar(f.t.cena, &guia.regioes).unwrap();
        let b = Busca {
            t: &f.t,
            mapa: Some((&f.mapa, &f.achadas)),
            regioes: &guia.regioes,
        };
        let area = b.pedir(pede).unwrap().0;
        let (mut todos, mut tortos) = (0, 0);
        for (i, o) in f.t.cena.objetos.iter().enumerate() {
            for (n, tri) in o.malha.triangulos.iter().enumerate() {
                let marcada = tri.iter().all(|v| s.vertices[i][*v as usize]);
                todos += usize::from(area[i][n]);
                tortos += usize::from(area[i][n] && !marcada);
            }
        }
        println!("{pede}: {todos} faces, {tortos} fora da zona");
        assert!(
            todos > 100 && tortos * 50 < todos,
            "{pede}: {tortos} de {todos}"
        );
    }
}
