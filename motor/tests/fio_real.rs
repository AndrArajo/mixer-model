//! Prova da etapa 3 com as duas figuras reais, eudes47 v06 e sololeving v215: o fio
//! completo, a recusa, o tamanho das versões e da resposta, e o plug-in de exemplo.
//! São modelos de cliente e ficam só na máquina do André: sem eles, os testes daqui
//! passam sem conferir nada.

use motor::{
    Cena, arquivos,
    caso::abrir_versao,
    contrato::{Dado, Exigencia, Operacao},
    exportar::exportar,
    plano::Plano,
    plugin::{Autorizacao, Chamado, achar},
    regiao::Forma,
    sessao::Sessao,
    trabalho::{Ficha, Trabalho},
    zona::Zona,
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use std::{fs, path::PathBuf, time::Instant};

fn raiz(nome: &str) -> PathBuf {
    [env!("CARGO_MANIFEST_DIR"), "..", nome].iter().collect()
}

/// Some no fim, mesmo quando o teste falha: a cópia é de modelo de cliente.
struct Pasta(PathBuf);

impl Drop for Pasta {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Tira um em cada mil triângulos, como faria uma operação com defeito.
#[derive(Deserialize, JsonSchema)]
struct Esburacar {}

impl Operacao for Esburacar {
    const NOME: &'static str = "esburacar";
    const DESCRICAO: &'static str = "só para teste";
    const SERVE_PARA: &'static [&'static str] = &["teste"];
    const ALTERA: &'static [Dado] = &[Dado::Forma, Dado::Triangulos];
    const EXIGE: &'static [Exigencia] = &[];
    const MUDANCA_MAX_MM: f64 = 50.0;

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        for &i in alvo {
            let m = &mut cena.objetos[i].malha;
            let mut n = 0;
            let mut fica = || {
                n += 1;
                n % 1000 != 0
            };
            let fica: Vec<bool> = (0..m.triangulos.len()).map(|_| fica()).collect();
            let mut l = fica.iter();
            m.triangulos.retain(|_| l.next() == Some(&true));
            let mut l = fica.iter();
            m.uv.retain(|_| l.next() == Some(&true));
            let mut l = fica.iter();
            m.material.retain(|_| l.next() == Some(&true));
            let mut l = fica.iter();
            m.regiao.retain(|_| l.next() == Some(&true));
        }
        Ok(())
    }
}

/// O ponto mais alto das peças visíveis: nas duas figuras, é cabelo ou ponta.
fn topo(cena: &Cena) -> [f64; 3] {
    let c = cena.clone().no_lugar();
    let pontos = c.malhas().flat_map(|m| m.posicoes.iter());
    let p = pontos.max_by(|a, b| a[2].total_cmp(&b[2])).unwrap();
    p.map(f64::from)
}

fn altura(cena: &Cena) -> f64 {
    let c = cena.clone().no_lugar();
    let m = c.malhas().map(motor::Malha::medir);
    let (a, b) = m.fold((f64::MAX, f64::MIN), |s, m| {
        (s.0.min(m.minimo[2]), s.1.max(m.maximo[2]))
    });
    b - a
}

/// `liso` é onde o plug-in pode mexer sem estragar, quando o topo não serve.
fn prova(nome: &str, liso: Option<[f64; 3]>) {
    let origem = raiz("casos").join("versoes").join(nome);
    if !origem.exists() {
        return;
    }
    let pasta =
        Pasta(std::env::temp_dir().join(format!("mixer-fio-{}-{nome}", std::process::id())));
    let _ = fs::remove_dir_all(&pasta.0);
    let t0 = Instant::now();
    let conta = |o_que: &str| println!("{nome}: {o_que} aos {:.1} s", t0.elapsed().as_secs_f64());
    let cena = abrir_versao(&origem).unwrap();
    let ficha = Ficha {
        nome: nome.into(),
        entrada: nome.into(),
        perfil: "fdm".into(),
        estilo: String::new(),
        criterio: Default::default(),
        criado_em: String::new(),
    };
    let t = Trabalho::criar(&pasta.0, ficha, &cena).unwrap();
    let mut s = Sessao::abrir(t).unwrap();
    s.registro.registrar::<Esburacar>();
    conta(&format!("importada, {} triângulos", cena.triangulos()));
    drop(cena);

    // O fio completo: escalar, conferir e gravar.
    let antes = altura(s.cena());
    let plano = json!({"zona": "tudo", "operacoes": [{"op": "escalar", "fator": 1.05}]});
    let r = s.corrigir(&Plano::ler(&plano).unwrap()).unwrap();
    assert!(r.motivos.is_empty(), "{nome}: {:?}", r.motivos);
    let depois = altura(s.cena());
    assert!(
        (depois / antes - 1.05).abs() < 1e-5,
        "{nome}: {antes} → {depois}"
    );
    assert_eq!(s.gravar(None).unwrap(), "v01");
    conta(&format!(
        "escalar conferido em {:.1} s e gravado",
        r.segundos
    ));

    let figura = s.cena().clone();

    // A operação feita para quebrar volta sozinha.
    let plano = json!({"zona": "tudo", "operacoes": [{"op": "esburacar"}]});
    let r = s.corrigir(&Plano::ler(&plano).unwrap()).unwrap();
    assert!(
        r.motivos.iter().any(|m| m.contains("quebrou a malha")),
        "{nome}: {:?}",
        r.motivos
    );
    assert!(s.cena() == &figura && s.passos().is_empty());
    conta(&format!("quebra recusada em {:.1} s", r.segundos));

    // O plug-in de exemplo propõe, e o motor confere.
    if let Ok(plugin) = achar(&raiz("plugins"), "inflar") {
        let mut propor = |centro: [f64; 3]| {
            let c = Chamado {
                plugin: &plugin,
                zona: Zona::Forma(Forma::Esfera { centro, raio: 4.0 }),
                parametros: json!({"mm": 0.2, "queda_mm": 1.5}),
                autorizado: Autorizacao::default(),
                cargas: Default::default(),
            };
            c.propor(&mut s).unwrap_or_else(|e| panic!("{nome}: {e}"))
        };
        let centro = match liso {
            None => topo(&figura),
            Some(p) => {
                // No cabelo o empurrão faz as dobras se atravessarem: precisa voltar.
                let r = propor(topo(&figura));
                let m = r.motivos.join("; ");
                assert!(m.contains("afinou a parede"), "{nome}: {m}");
                p
            }
        };
        let r = propor(centro);
        assert!(r.motivos.is_empty(), "{nome}: {:?}", r.motivos);
        let mm = r.medidas[0].1.mudanca.maior_mm;
        assert!(mm > 0.05 && mm <= 0.21, "{nome}: {mm}");
        assert_eq!(s.gravar(None).unwrap(), "v02");
        let mb = |v: &str| fs::metadata(s.trabalho.arquivo(v).unwrap()).unwrap().len() as f64 / 1e6;
        println!(
            "{nome}: v00 {:.2} MB, v01 {:.2} MB, v02 {:.3} MB",
            mb("v00"),
            mb("v01"),
            mb("v02")
        );
        // Mudança pequena, versão pequena.
        assert!(
            mb("v02") * 20.0 < mb("v00"),
            "{nome}: a versão guardou mais do que mudou"
        );
        conta("plug-in conferido e gravado");
    }

    // Reabre do disco e exporta.
    let ultima = s.trabalho.estado.atual.clone();
    let tamanho = altura(s.cena());
    let onde = pasta.0.clone();
    drop(s);
    let mut t = Trabalho::abrir(&onde).unwrap();
    assert!(t.avisos.is_empty(), "{:?}", t.avisos);
    let feitos = exportar(&mut t, &ultima, &["stl"], &[], None).unwrap();
    let volta = arquivos::ler(&feitos[0], None).unwrap().cena;
    assert!((altura(&volta) - tamanho).abs() < 1e-4);
    conta("exportada em STL e conferida");
}

#[test]
fn a_eudes47_passa_pelo_fio_inteiro() {
    prova("eudes47_v06", Some([0.64, -21.03, 64.04]));
}

#[test]
fn a_sololeving_passa_pelo_fio_inteiro() {
    prova("sololeving_v215", None);
}
