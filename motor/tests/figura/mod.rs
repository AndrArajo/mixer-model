//! O que as provas com as figuras reais dividem: abrir uma versão, montar um trabalho em
//! volta dela, guardar o que demora a achar e recortar um pedaço da figura na hora.
//!
//! O recorte existe porque as figuras têm 2 milhões de triângulos: quando a prova é sobre um
//! lugar, o resto da figura só gasta tempo. Ele é feito em memória, e nunca vira arquivo do
//! projeto: é modelo de cliente.

#![allow(dead_code)] // cada grupo usa só uma parte

use glam::DVec3;
use motor::{
    Cena,
    caso::abrir_versao,
    contrato::Registro,
    formas,
    mapa::Mapa,
    plano::Plano,
    sessao::{Resultado, Sessao},
    trabalho::{Ficha, Trabalho},
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{fs, path::PathBuf, time::UNIX_EPOCH};

pub fn raiz(nome: &str) -> PathBuf {
    [env!("CARGO_MANIFEST_DIR"), "..", nome].iter().collect()
}

pub fn cena(versao: &str) -> Option<Cena> {
    let p = raiz("casos").join("versoes").join(versao);
    if !p.exists() {
        println!("sem {versao} nesta máquina: nada a provar");
        return None;
    }
    Some(abrir_versao(&p).unwrap())
}

/// Um trabalho de verdade numa pasta que some no fim, mesmo quando o teste falha.
pub struct Oficina {
    pub s: Sessao,
    pub pasta: PathBuf,
}

impl Drop for Oficina {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.pasta);
    }
}

impl Oficina {
    /// Todo trabalho novo divide a figura em partes, e numa figura inteira isso leva mais do
    /// que quase toda operação. Quem prova essa conta é o `fio_real`. Aqui o trabalho nasce
    /// de um cubo, e a figura entra como a versão seguinte, com o mapa que o teste já tem.
    pub fn nova(nome: &str, cena: &Cena, mapa: Option<&Mapa>) -> Self {
        let pasta = std::env::temp_dir().join(format!("mixer-prova-{}-{nome}", std::process::id()));
        let _ = fs::remove_dir_all(&pasta);
        let ficha = Ficha {
            nome: nome.into(),
            entrada: nome.into(),
            perfil: "fdm".into(),
            estilo: String::new(),
            criterio: Default::default(),
            criado_em: String::new(),
        };
        let mut t = Trabalho::criar(&pasta, ficha, &Cena::de("cubo", formas::cubo(1.0))).unwrap();
        t.gravar(cena, None, "base", "a figura da prova", vec![])
            .unwrap();
        let arquivo = pasta.join("mapa.json");
        match mapa {
            Some(m) => fs::write(arquivo, serde_json::to_vec(m).unwrap()).unwrap(),
            None => fs::remove_file(arquivo).unwrap(),
        }
        let s = Sessao::abrir(t).unwrap();
        Self { s, pasta }
    }

    /// Faz, e exige que a conferência aceite.
    #[track_caller]
    pub fn corrigir(&mut self, v: &Value) -> Resultado {
        let r = self.s.corrigir(&Plano::ler(v).unwrap()).unwrap();
        assert!(r.motivos.is_empty(), "{v}: {:?}", r.motivos);
        r
    }

    /// Ensaia cada plano sobre a mesma figura, sem mudar nada.
    pub fn ensaiar(&mut self, l: &[Value]) -> Vec<Result<Resultado, String>> {
        let planos: Vec<Plano> = l.iter().map(|v| Plano::ler(v).unwrap()).collect();
        self.s.ensaiar(&planos).unwrap()
    }
}

/// O que `fazer` devolve, feito uma vez só para todos os testes deste executável: cada um
/// roda no seu processo, e quem chega no meio da conta espera por ela. Executável novo refaz
/// tudo, e a pasta some com o contêiner.
pub fn guardado<T: Serialize + DeserializeOwned>(nome: &str, fazer: impl FnOnce() -> T) -> T {
    let exe = std::env::current_exe().unwrap();
    let quando = fs::metadata(&exe).unwrap().modified().unwrap();
    let quando = quando.duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let exe = exe.file_name().unwrap().to_string_lossy().into_owned();
    let pasta = std::env::temp_dir().join(format!("mixer-guardado-{exe}-{quando}"));
    let arquivo = pasta.join(format!("{nome}.json"));
    fs::create_dir_all(&pasta).unwrap();
    // A trava se solta sozinha se o processo cair, e aí o próximo refaz.
    let trava = fs::File::create(pasta.join(format!("{nome}.trava"))).unwrap();
    trava.lock().unwrap();
    if let Ok(b) = fs::read(&arquivo) {
        return serde_json::from_slice(&b).unwrap();
    }
    let x = fazer();
    let novo = arquivo.with_extension("novo");
    fs::write(&novo, serde_json::to_vec(&x).unwrap()).unwrap();
    fs::rename(&novo, &arquivo).unwrap();
    x
}

/// O pedaço da figura dentro da caixa, fechado com tampas planas. A superfície lá dentro é a
/// da figura, triângulo por triângulo, com os defeitos que ela tiver.
pub fn recorte(c: &Cena, min: DVec3, max: DVec3) -> Cena {
    let r = Registro::default();
    let mut c = c.clone();
    let caixa = |c: &Cena, i: usize| {
        let m = c.malha_no_lugar(i).medir();
        [DVec3::from(m.minimo), DVec3::from(m.maximo)]
    };
    let longe: Vec<usize> = (0..c.objetos.len())
        .filter(|&i| {
            let [a, b] = caixa(&c, i);
            a.cmpge(max).any() || b.cmple(min).any()
        })
        .collect();
    c.tirar(&longe, None).unwrap();
    let mut saem = Vec::new();
    for i in 0..c.objetos.len() {
        let lados = [2, 0, 1]
            .into_iter()
            .flat_map(|k| [(k, 1.0, 0), (k, -1.0, 0)]);
        let mut faltam: Vec<(usize, f64, u32)> = lados.collect();
        while !faltam.is_empty() {
            let m = c.malha_no_lugar(i);
            let onde = |(eixo, sinal, passo): (usize, f64, u32)| {
                let lado = if sinal > 0.0 { max } else { min };
                lado[eixo] * sinal + 0.13 * f64::from(passo)
            };
            let corta = |l: (usize, f64, u32)| {
                let onde = onde(l);
                let sai = |v: u32| f64::from(m.posicoes[v as usize][l.0]) * l.1 > onde;
                let l = m.triangulos.iter().map(|t| t.map(sai));
                l.filter(|t| t.contains(&true) && t.contains(&false))
                    .count()
            };
            // Primeiro o plano que corta menos faces: tampar um contorno enorme leva meio
            // minuto, e depois dos outros cortes sobra só um pedaço dele.
            let k = (0..faltam.len()).min_by_key(|&k| (faltam[k].2, corta(faltam[k])));
            let (eixo, sinal, passo) = faltam.swap_remove(k.unwrap());
            assert!(passo < 20, "nenhum plano perto dali corta e tampa");
            let onde = onde((eixo, sinal, passo));
            let [a, b] = caixa(&c, i).map(|p| p[eixo] * sinal);
            if a.min(b) >= onde {
                saem.push(i);
                break;
            }
            if a.max(b) <= onde {
                continue;
            }
            let mut ponto = DVec3::ZERO;
            ponto[eixo] = onde * sinal;
            let mut normal = DVec3::ZERO;
            normal[eixo] = sinal;
            let p = json!({"tirar": "cima",
                "plano": {"ponto": ponto.to_array(), "normal": normal.to_array()}});
            let mut n = c.clone();
            match r.chamar("cortar_plano", &p).unwrap().aplicar(&mut n, &[i]) {
                Ok(()) => c = n,
                // Um plano pode passar bem onde a superfície se cruza e não dar para tampar: um
                // pouco mais para fora dá.
                Err(_) => faltam.push((eixo, sinal, passo + 1)),
            }
        }
    }
    c.tirar(&saem, None).unwrap();
    c.verificar().unwrap();
    println!("recorte: {} triângulos", c.triangulos());
    c
}

/// O recorte em volta de um ponto, até `raio` mm para cada lado.
pub fn em_volta(c: &Cena, meio: DVec3, raio: f64) -> Cena {
    recorte(c, meio - raio, meio + raio)
}
