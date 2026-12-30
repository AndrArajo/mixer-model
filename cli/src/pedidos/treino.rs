//! O treino da linha: uma cópia que some no fim, e um arquivo com o que se digitou, o que o
//! motor respondeu e o que ele não entendeu.

use super::terminal::Resposta;
use crate::trabalho::{TRABALHOS, novo, separar};
use motor::{
    arquivos,
    boneco::{boneco_pintado, mapa_do_boneco},
    data,
    trabalho::{MAPA, gravar_json},
};
use std::{
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
};

pub struct Treino {
    /// Some quando o treino acaba.
    pasta: PathBuf,
    registro: PathBuf,
    figura: String,
    linhas: Vec<(String, Resposta)>,
}

fn erro(p: &Path) -> impl Fn(std::io::Error) -> String {
    move |e| format!("{}: {e}", p.display())
}

fn copiar(de: &Path, para: &Path) -> Result<(), String> {
    fs::create_dir_all(para).map_err(erro(para))?;
    for i in fs::read_dir(de).map_err(erro(de))? {
        let i = i.map_err(erro(de))?;
        let destino = para.join(i.file_name());
        if i.path().is_dir() {
            copiar(&i.path(), &destino)?;
        } else {
            fs::copy(i.path(), &destino).map_err(erro(&destino))?;
        }
    }
    Ok(())
}

impl Treino {
    /// `alvo` é um trabalho, um arquivo de figura ou nada, para o boneco.
    pub fn novo(alvo: Option<&str>, registro: Option<&str>) -> Result<Self, String> {
        let registro = registro.map_or_else(
            || {
                let quando = data::agora().replace(':', "-");
                Path::new(TRABALHOS).join(format!("treinos/{quando}.txt"))
            },
            PathBuf::from,
        );
        if registro.exists() {
            return Err(format!("{} já existe: escolha outro", registro.display()));
        }
        let pasta = registro.with_extension("copia");
        if pasta.exists() {
            return Err(format!("{} já existe: escolha outro", pasta.display()));
        }
        let t = Self {
            pasta,
            registro,
            figura: alvo.unwrap_or("boneco").into(),
            linhas: vec![],
        };
        fs::create_dir_all(&t.pasta).map_err(erro(&t.pasta))?;
        t.preparar(alvo)?;
        Ok(t)
    }

    fn preparar(&self, alvo: Option<&str>) -> Result<(), String> {
        let destino = self.pasta.join("figura");
        let nome = destino.to_string_lossy();
        let Some(alvo) = alvo else {
            let cena = boneco_pintado();
            let entrada = self.pasta.join("boneco.mixer");
            arquivos::gravar(&cena, &entrada)?;
            novo(&[&entrada.to_string_lossy(), "--nome", &nome], None)?;
            return gravar_json(&destino.join(MAPA), &mapa_do_boneco(&cena)?);
        };
        if Path::new(alvo).is_file() {
            return novo(&[alvo, "--nome", &nome], None).map(|_| ());
        }
        let (de, _) = separar(alvo);
        if !de.join("trabalho.json").exists() {
            return Err(format!("{alvo} não é um trabalho nem um arquivo de figura"));
        }
        copiar(&de, &destino)
    }

    /// O nome do trabalho copiado, com a versão pedida.
    pub fn alvo(&self) -> String {
        let nome = self.pasta.join("figura").to_string_lossy().into_owned();
        match separar(&self.figura).1 {
            Some(v) => format!("{nome}/{v}"),
            None => nome,
        }
    }

    pub fn aviso(&self) -> String {
        format!(
            "treino com {}: é uma cópia, que some no fim. Nada aqui muda a figura de verdade",
            self.figura
        )
    }

    /// Guarda no arquivo a cada linha: se o terminal cair, nada se perde.
    pub fn anotar(&mut self, digitado: &str, r: &Resposta) -> Result<(), String> {
        self.linhas.push((digitado.into(), r.clone()));
        fs::write(&self.registro, self.texto()).map_err(erro(&self.registro))
    }

    fn nao_entendidas(&self) -> impl Iterator<Item = &(String, Resposta)> {
        self.linhas.iter().filter(|l| l.1.nao_entendi)
    }

    fn texto(&self) -> String {
        let mut t = format!("treino com {}\n\nnão entendi:\n", self.figura);
        for (l, _) in self.nao_entendidas() {
            let _ = writeln!(t, "- {l}");
        }
        if self.nao_entendidas().next().is_none() {
            t += "- nada\n";
        }
        t += "\ntudo o que foi digitado:\n";
        for (l, r) in &self.linhas {
            let _ = writeln!(t, "\n> {l}\n{}", r.texto);
        }
        t
    }

    pub fn fim(&self) -> String {
        if self.linhas.is_empty() {
            return "treino sem nenhuma linha: não gravei nada".into();
        }
        format!(
            "{} linha(s), {} que não entendi. Está tudo em {}",
            self.linhas.len(),
            self.nao_entendidas().count(),
            self.registro.display()
        )
    }
}

/// Só apaga a pasta que o próprio treino criou.
impl Drop for Treino {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.pasta);
    }
}
