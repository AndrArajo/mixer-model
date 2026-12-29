//! Tabelas do NumPy: um `.npy` sozinho ou várias num `.npz`. É assim que conta feita
//! fora entra no motor.

use crate::Malha;
use glam::DVec3;
use std::{collections::BTreeMap, fs::File, io::Read, path::Path};

/// Uma tabela, com os números em linha.
#[derive(Clone, Debug, PartialEq)]
pub struct Tabela {
    pub forma: Vec<usize>,
    pub numeros: Vec<f64>,
}

impl Tabela {
    pub fn ler(b: &[u8]) -> Result<Self, String> {
        let curto = || "a tabela está cortada".to_owned();
        if !b.starts_with(b"\x93NUMPY") {
            return Err("isto não é uma tabela do NumPy".into());
        }
        let largo = *b.get(6).ok_or_else(curto)? >= 2;
        let (de, n) = if largo {
            let l = b.get(8..12).ok_or_else(curto)?;
            (12, u32::from_le_bytes([l[0], l[1], l[2], l[3]]) as usize)
        } else {
            let l = b.get(8..10).ok_or_else(curto)?;
            (10, usize::from(u16::from_le_bytes([l[0], l[1]])))
        };
        let topo = b.get(de..de + n).ok_or_else(curto)?;
        let topo = String::from_utf8_lossy(topo);
        let campo = |nome: &str| -> Option<&str> {
            let (_, r) = topo.split_once(&format!("'{nome}':"))?;
            Some(r.trim_start())
        };
        let ruim = || format!("não entendi o cabeçalho da tabela: {}", topo.trim());
        let tipo = campo("descr")
            .and_then(|r| r.split('\'').nth(1))
            .ok_or_else(ruim)?;
        let em_colunas = campo("fortran_order").ok_or_else(ruim)?.starts_with("True");
        let forma = campo("shape").and_then(|r| r.strip_prefix('(')?.split(')').next());
        let forma = forma
            .ok_or_else(ruim)?
            .split(',')
            .map(str::trim)
            .filter(|t| !t.is_empty());
        let forma: Vec<usize> = forma
            .map(str::parse)
            .collect::<Result<_, _>>()
            .map_err(|_| ruim())?;
        let dados = &b[de + n..];
        let quantos = forma
            .iter()
            .try_fold(1_usize, |a, &b| a.checked_mul(b))
            .ok_or_else(ruim)?;
        macro_rules! numeros {
            ($t:ty) => {{
                const N: usize = size_of::<$t>();
                let l = dados.as_chunks::<N>().0.iter().take(quantos);
                l.map(|c| <$t>::from_le_bytes(*c) as f64).collect()
            }};
        }
        let mut numeros: Vec<f64> = match tipo {
            "<f8" => numeros!(f64),
            "<f4" => numeros!(f32),
            "<i8" => numeros!(i64),
            "<i4" => numeros!(i32),
            "<i2" => numeros!(i16),
            "<u8" => numeros!(u64),
            "<u4" => numeros!(u32),
            "<u2" => numeros!(u16),
            "|u1" | "|b1" => numeros!(u8),
            "|i1" => numeros!(i8),
            _ => return Err(format!("a tabela é do tipo {tipo}, que não sei ler")),
        };
        if numeros.len() < quantos {
            return Err(curto());
        }
        if em_colunas && let [l, c] = forma[..] {
            numeros = (0..l * c).map(|i| numeros[(i % c) * l + i / c]).collect();
        }
        Ok(Self { forma, numeros })
    }

    /// Uma linha de três números para cada ponto.
    pub fn pontos(&self) -> Result<Vec<DVec3>, String> {
        if !self.numeros.len().is_multiple_of(3) || self.forma.last().is_some_and(|&n| n % 3 != 0) {
            return Err(format!(
                "esperava linhas de três números, e a forma é {:?}",
                self.forma
            ));
        }
        let l = self
            .numeros
            .as_chunks::<3>()
            .0
            .iter()
            .map(|p| DVec3::from(*p));
        let l: Vec<DVec3> = l.collect();
        if l.iter().any(|p| !p.is_finite()) {
            return Err("há ponto que não é número".into());
        }
        Ok(l)
    }

    /// Números de vértice, todos menores que `limite`.
    pub fn indices(&self, limite: usize) -> Result<Vec<u32>, String> {
        let serve = |n: &f64| *n >= 0.0 && *n < limite as f64 && n.fract() == 0.0;
        if let Some(n) = self.numeros.iter().find(|n| !serve(n)) {
            return Err(format!("o vértice {n} não existe: a malha tem {limite}"));
        }
        Ok(self.numeros.iter().map(|&n| n as u32).collect())
    }
}

/// As tabelas de um arquivo, por nome. Num `.npy`, a única se chama "".
pub struct Tabelas {
    arquivo: String,
    l: BTreeMap<String, Tabela>,
}

impl Tabelas {
    pub fn ler(arquivo: &Path) -> Result<Self, String> {
        let nome = arquivo.display().to_string();
        let erro = |e: &dyn std::fmt::Display| format!("{nome}: {e}");
        let b = std::fs::read(arquivo).map_err(|e| erro(&e))?;
        let mut l = BTreeMap::new();
        if b.starts_with(b"PK") {
            let f = File::open(arquivo).map_err(|e| erro(&e))?;
            let mut z = zip::ZipArchive::new(f).map_err(|e| erro(&e))?;
            for i in 0..z.len() {
                let mut a = z.by_index(i).map_err(|e| erro(&e))?;
                let chave = a
                    .name()
                    .map_err(|e| erro(&e))?
                    .trim_end_matches(".npy")
                    .to_owned();
                let mut b = Vec::new();
                a.read_to_end(&mut b).map_err(|e| erro(&e))?;
                // Tabela de outro tipo só incomoda quem pedir por ela.
                if let Ok(t) = Tabela::ler(&b) {
                    l.insert(chave, t);
                }
            }
        } else {
            l.insert(String::new(), Tabela::ler(&b).map_err(|e| erro(&e))?);
        }
        Ok(Self { arquivo: nome, l })
    }

    pub fn tem(&self, chave: &str) -> bool {
        self.l.contains_key(chave)
    }

    /// A tabela com um destes nomes, o primeiro que houver.
    pub fn uma(&self, chaves: &[&str]) -> Result<&Tabela, String> {
        chaves.iter().find_map(|c| self.l.get(*c)).ok_or_else(|| {
            let ha: Vec<&str> = self.l.keys().map(String::as_str).collect();
            format!(
                "{}: falta a tabela {}. Há: {}",
                self.arquivo,
                chaves.join(" ou "),
                ha.join(", ")
            )
        })
    }

    pub fn pontos(&self, chaves: &[&str]) -> Result<Vec<DVec3>, String> {
        let t = self.uma(chaves)?;
        t.pontos()
            .map_err(|e| format!("{}, {}: {e}", self.arquivo, chaves[0]))
    }
}

/// Grava as tabelas num `.npz`, todas com números de 64 bits. Mesmas tabelas, mesmos bytes.
pub fn da_malha(m: &Malha, pontos: &str, faces: &str) -> BTreeMap<String, Tabela> {
    let v = m.posicoes.iter().flatten().map(|x| f64::from(*x));
    let f = m.triangulos.iter().flatten().map(|x| f64::from(*x));
    let tabela = |n: usize, numeros: Vec<f64>| Tabela {
        forma: vec![n, 3],
        numeros,
    };
    BTreeMap::from([
        (pontos.to_owned(), tabela(m.posicoes.len(), v.collect())),
        (faces.to_owned(), tabela(m.triangulos.len(), f.collect())),
    ])
}

/// Várias tabelas num `.npz`.
pub fn gravar(arquivo: &Path, tabelas: &BTreeMap<String, Tabela>) -> Result<(), String> {
    use std::io::Write;
    let erro = |e: &dyn std::fmt::Display| format!("{}: {e}", arquivo.display());
    let mut b = std::io::Cursor::new(Vec::new());
    let mut z = zip::ZipWriter::new(&mut b);
    for (nome, t) in tabelas {
        let forma: Vec<String> = t.forma.iter().map(|n| format!("{n},")).collect();
        let mut topo = format!(
            "{{'descr': '<f8', 'fortran_order': False, 'shape': ({}), }}",
            forma.join(" ")
        );
        // O cabeçalho inteiro termina num múltiplo de 64, como o NumPy faz.
        while !(10 + topo.len() + 1).is_multiple_of(64) {
            topo.push(' ');
        }
        topo.push('\n');
        let mut dados = b"\x93NUMPY\x01\x00".to_vec();
        dados.extend(
            u16::try_from(topo.len())
                .map_err(|e| erro(&e))?
                .to_le_bytes(),
        );
        dados.extend(topo.as_bytes());
        dados.extend(t.numeros.iter().flat_map(|n| n.to_le_bytes()));
        let opcoes =
            zip::write::SimpleFileOptions::default().last_modified_time(zip::DateTime::default());
        z.start_file(format!("{nome}.npy"), opcoes)
            .map_err(|e| erro(&e))?;
        z.write_all(&dados).map_err(|e| erro(&e))?;
    }
    z.finish().map_err(|e| erro(&e))?;
    std::fs::write(arquivo, b.into_inner()).map_err(|e| erro(&e))
}
