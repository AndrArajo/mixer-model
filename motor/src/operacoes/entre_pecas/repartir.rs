//! Dividir a figura em peças que se encostam: por cortadores, por altura ou passando um
//! pedaço de uma para a outra. E dizer que lado de cada peça vai para a mesa.

use crate::operacoes::{
    entrada::uma,
    registro::operacao,
    solidos::{Posta, Solido, com_nome},
    trocas::{outra_peca, sem_poeira, solido},
};
use crate::{
    Arvore, Cena, Mesa,
    arquivos::npz::Tabelas,
    camada,
    contrato::{Dado, Operacao, Uso},
    obra::Obra,
    pele::Pele,
    perfil::Perfil,
    solidos::{Conta, combinar, cortar},
    zona::Zona,
};
use glam::DVec3;
use schemars::JsonSchema;
use serde::Deserialize;
use std::path::Path;

fn vazia(o: &Obra) -> bool {
    o.mortas.iter().all(|m| *m)
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SepararPecas {
    /// O arquivo que `mixer pecas-campo` gravou para esta mesma versão.
    pub cortadores_npz: String,
    /// Vão entre a base e o resto, somando os dois lados. O mesmo de `pecas-campo`.
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 5.0))]
    pub folga_mm: f64,
    /// Nomes das três peças.
    #[serde(default)]
    pub nomes: Nomes,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, default)]
pub struct Nomes {
    pub personagem: String,
    pub proximos: String,
    pub base: String,
}

impl Default for Nomes {
    fn default() -> Self {
        Self {
            personagem: "Figura.personagem".into(),
            proximos: "Figura.efeitos_proximos".into(),
            base: "Figura.base".into(),
        }
    }
}

operacao! {
    SepararPecas: "separar_pecas",
    "divide a figura em base, efeitos e personagem pelos cortadores do pecas-campo",
    ["separar peças", "dividir por cor", "dividir por material", "multicor", "peças"],
    altera [Dado::Pecas, Dado::Forma, Dado::Triangulos], exige [], ate 500.0;

    const JA_DIZ_ONDE: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let i = uma(alvo)?;
        let t = Tabelas::ler(Path::new(&self.cortadores_npz))?;
        let numero = |nome: &str| t.tem(nome).then(|| t.uma(&[nome]).ok()?.numeros.first().copied());
        let folga = numero("folga").flatten().unwrap_or(0.0);
        if (folga - self.folga_mm).abs() > 1e-6 {
            return Err(format!(
                "folga_mm é {} e os cortadores foram feitos com {folga}: refaça com pecas-campo",
                self.folga_mm
            ));
        }
        let mut resto = Obra::abrir(cena, i);
        let n = cena.objetos[i].malha.posicoes.len();
        if let Some(Some(era)) = numero("nverts") && era != n as f64 {
            return Err(format!(
                "os cortadores são de uma malha de {era} vértices, e esta tem {n}: refaça com \
                 pecas-campo"
            ));
        }
        let ler = |nome: &str| -> Result<Option<Obra>, String> {
            let (v, f) = (format!("{nome}_v"), format!("{nome}_f"));
            t.tem(&v).then(|| solido(&t, &[&v], &[&f])).transpose()
        };
        let mut novas: Vec<(&str, Obra)> = Vec::new();
        if let (Some(base), Some(fora)) = (ler("A_base")?, ler("A_resto")?) {
            novas.push((&self.nomes.base, com_nome(cena, i, combinar(&resto, &base, Conta::Intersectar))?.obra));
            resto = com_nome(cena, i, combinar(&resto, &fora, Conta::Subtrair))?.obra;
        }
        if let Some(p) = ler("P")? {
            novas.push((&self.nomes.proximos, com_nome(cena, i, combinar(&resto, &p, Conta::Intersectar))?.obra));
            resto = com_nome(cena, i, combinar(&resto, &p, Conta::Subtrair))?.obra;
        }
        if novas.is_empty() {
            return Err("o arquivo não tem cortadores: faça um com pecas-campo".into());
        }
        if let Some((nome, _)) = novas.iter().find(|x| vazia(&x.1)) {
            return Err(format!("{nome} ficaria vazia: confira as áreas dadas ao pecas-campo"));
        }
        if vazia(&resto) {
            return Err(format!("{} ficaria vazia: confira as áreas", self.nomes.personagem));
        }
        cena.objetos[i].nome.clear();
        for (nome, o) in novas {
            let k = outra_peca(cena, i, nome)?;
            o.fechar(cena, k);
        }
        resto.fechar(cena, i);
        cena.objetos[i].nome = cena.nome_livre(&self.nomes.personagem);
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SepararAcimaDeZ {
    /// Nome da peça nova.
    pub para: String,
    /// Altura do corte, em mm.
    #[schemars(range(min = -1000.0, max = 1000.0))]
    pub z_corte: f64,
    /// Pontos `[x, y]` em cima do corte: só vai para a peça nova o pedaço que passa neles.
    /// Sem dizer, vai tudo o que está acima.
    #[serde(default)]
    pub ancoras: Vec<Vec<f64>>,
    /// Até quantos mm do ponto o pedaço pode passar.
    #[serde(default = "um")]
    #[schemars(range(min = 0.01, max = 100.0))]
    pub raio_ancora: f64,
    /// Casca solta com menos vértices do que isto sai das duas peças.
    #[serde(default)]
    #[schemars(range(min = 0, max = 100000))]
    pub apagar_poeira_vertices: u32,
}

fn um() -> f64 {
    1.0
}

operacao! {
    SepararAcimaDeZ: "separar_acima_de_z",
    "faz outra peça do que está acima de uma altura; as duas se encostam no corte",
    ["separar por altura", "acima de", "base separada", "cortar na altura"],
    altera [Dado::Pecas, Dado::Forma, Dado::Triangulos], exige [], ate 500.0;

    const JA_DIZ_ONDE: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let i = uma(alvo)?;
        if self.ancoras.iter().any(|a| a.len() < 2) {
            return Err("cada âncora precisa de x e y".into());
        }
        let antes = Obra::abrir(cena, i);
        let c = DVec3::Z * self.z_corte;
        let mut cima = com_nome(cena, i, cortar(&antes, c, DVec3::Z))?.obra;
        let mut baixo = com_nome(cena, i, cortar(&antes, c, DVec3::NEG_Z))?.obra;
        if vazia(&cima) || vazia(&baixo) {
            return Err(format!("o corte não passa em {}: um lado ficaria vazio", cena.objetos[i].nome));
        }
        if !self.ancoras.is_empty() {
            cima.compactar();
            let (de, tamanho) = Pele::nova(&cima.malha()).cascas();
            let perto = |p: DVec3| {
                (p.z - self.z_corte).abs() < 1e-3
                    && self.ancoras.iter().any(|a| (p.x - a[0]).hypot(p.y - a[1]) <= self.raio_ancora)
            };
            let mut toca = vec![0_u32; tamanho.len()];
            for (t, &k) in cima.t.iter().zip(&de) {
                toca[k as usize] += t.iter().filter(|&&v| perto(cima.p[v as usize])).count() as u32;
            }
            if toca.iter().all(|n| *n < 3) {
                return Err("nada acima do corte passa nas âncoras: confira z_corte e os pontos".into());
            }
            let mut fica = cima.clone();
            for (f, &k) in de.iter().enumerate() {
                let vai = toca[k as usize] >= 3;
                if vai { &mut fica } else { &mut cima }.matar(f as u32);
            }
            if !vazia(&fica) {
                baixo = com_nome(cena, i, combinar(&baixo, &fica, Conta::Unir))?.obra;
            }
        }
        sem_poeira(&mut cima, self.apagar_poeira_vertices);
        sem_poeira(&mut baixo, self.apagar_poeira_vertices);
        let k = outra_peca(cena, i, &self.para)?;
        cima.fechar(cena, k);
        baixo.fechar(cena, i);
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UmaForma {
    /// O sólido.
    #[serde(default = "cilindro")]
    pub forma: Solido,
    /// Onde fica o meio dele, em mm.
    pub centro: [f64; 3],
    /// Lados da forma antes de girar, em mm.
    #[schemars(inner(range(min = 0.05, max = 500.0)))]
    pub dimensoes: [f64; 3],
    /// Giro em X, depois em Y, depois em Z.
    #[serde(default)]
    #[schemars(inner(range(min = -360.0, max = 360.0)))]
    pub rotacao_graus: [f64; 3],
}

fn cilindro() -> Solido {
    Solido::Cilindro
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TransferirVolume {
    /// A peça que recebe. Com só `cascas_pontos`, pode ser uma peça nova.
    pub para: String,
    /// O pedaço que passa é o que está dentro destas formas.
    #[serde(default)]
    pub formas: Vec<UmaForma>,
    /// Vão em volta do pedaço, para peças de impressões diferentes. Com 0, elas se encostam.
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 5.0))]
    pub folga_mm: f64,
    /// Passa inteira a casca mais perto de cada ponto.
    #[serde(default)]
    pub cascas_pontos: Vec<[f64; 3]>,
}

impl TransferirVolume {
    fn cascas(&self, cena: &mut Cena, i: usize) -> Result<(), String> {
        let mut de = Obra::abrir(cena, i);
        de.compactar();
        let m = de.malha();
        let a = Arvore::nova(&m);
        let (casca, _) = Pele::nova(&m).cascas();
        let vao: Vec<u32> = (self.cascas_pontos.iter())
            .filter_map(|&p| a.mais_perto(p.into(), 1000.0))
            .map(|p| casca[p.face as usize])
            .collect();
        if casca.iter().all(|c| vao.contains(c)) {
            return Err(format!("{} ficaria vazia", cena.objetos[i].nome));
        }
        let mut vai = de.clone();
        for (f, c) in casca.iter().enumerate() {
            if vao.contains(c) { &mut de } else { &mut vai }.matar(f as u32);
        }
        if let Ok(k) = cena.peca(&self.para) {
            let mut o = Obra::abrir(cena, k);
            vai.compactar();
            o.juntar(&vai);
            o.fechar(cena, k);
        } else {
            let k = outra_peca(cena, i, &self.para)?;
            vai.fechar(cena, k);
        }
        de.fechar(cena, i);
        Ok(())
    }
}

operacao! {
    TransferirVolume: "transferir_volume",
    "passa um pedaço de volume de uma peça para outra, sem mudar o lado de fora",
    ["transferir", "passar para outra peça", "calço", "mudar de peça"],
    altera [Dado::Pecas, Dado::Forma, Dado::Triangulos], exige [], ate 500.0;

    const JA_DIZ_ONDE: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let i = uma(alvo)?;
        if self.formas.is_empty() && self.cascas_pontos.is_empty() {
            return Err("diga formas ou cascas_pontos".into());
        }
        if cena.peca(&self.para) == Ok(i) {
            return Err("a peça de para precisa ser outra".into());
        }
        if !self.cascas_pontos.is_empty() {
            self.cascas(cena, i)?;
        }
        for f in &self.formas {
            let k = cena.peca(&self.para)?;
            let posta = |tira: f64| {
                let lados = f.dimensoes.map(|d| (d - 2.0 * tira).max(0.01));
                Posta::nova(f.forma, f.centro, lados, f.rotacao_graus).obra()
            };
            let de = Obra::abrir(cena, i);
            let vai = com_nome(cena, i, combinar(&de, &posta(self.folga_mm), Conta::Intersectar))?;
            if vazia(&vai.obra) {
                return Err(format!("as formas não pegam nada de {}", cena.objetos[i].nome));
            }
            let fica = com_nome(cena, i, combinar(&de, &posta(0.0), Conta::Subtrair))?.obra;
            if vazia(&fica) {
                return Err(format!("{} ficaria vazia", cena.objetos[i].nome));
            }
            let recebe = Obra::abrir(cena, k);
            let quantas = |o: &Obra| {
                let mut o = o.clone();
                o.compactar();
                Pele::nova(&o.malha()).cascas().1.len()
            };
            let antes = quantas(&recebe);
            let junta = com_nome(cena, k, combinar(&recebe, &vai.obra, Conta::Unir))?.obra;
            if quantas(&junta) > antes {
                return Err(format!(
                    "o pedaço não encosta em {}: aumente a forma até passar da fronteira",
                    self.para
                ));
            }
            junta.fechar(cena, k);
            fica.fechar(cena, i);
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EscolherMesa {
    /// Para onde olha o lado que vai para a mesa, com a figura montada: `[0, 0, -1]` é o de
    /// baixo.
    pub lado: Option<[f64; 3]>,
    /// Ou um ponto da face que vai para a mesa.
    pub ponto: Option<[f64; 3]>,
    /// A peça é um punhado de partes avulsas de propósito, como pinos soltos.
    pub soltas: Option<bool>,
    #[serde(skip)]
    #[schemars(skip)]
    perfil: Option<Perfil>,
}

operacao! {
    EscolherMesa: "mesa",
    "guarda que lado da peça vai para a mesa da impressora; exportar deita a peça nele",
    ["mesa", "deitar", "orientação de impressão", "lado de baixo", "peças soltas", "avulsas"],
    altera [Dado::Arranjo], exige [], ate 0.01;

    fn configurar(&mut self, uso: &Uso) -> Result<(), String> {
        self.perfil = Some(uso.perfil.clone());
        Ok(())
    }

    const JA_DIZ_ONDE: bool = true;
    const PECA_INTEIRA: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        if self.lado.is_some() && self.ponto.is_some() {
            return Err("diga lado ou ponto, um só".into());
        }
        if self.lado.is_none() && self.ponto.is_none() && self.soltas.is_none() {
            return Err("diga lado, ponto ou soltas".into());
        }
        for &i in alvo {
            if let Some(s) = self.soltas {
                cena.objetos[i].soltas = s;
            }
            let m = cena.malha_no_lugar(i);
            let n = match (self.lado, self.ponto) {
                (Some(l), _) => DVec3::from(l).try_normalize().ok_or("o lado é nulo")?,
                (_, Some(p)) => {
                    let a = Arvore::nova(&m);
                    let f = a.mais_perto(p.into(), 1.0).ok_or_else(|| {
                        format!("o ponto não está em cima de {}", cena.objetos[i].nome)
                    })?;
                    a.normal(f.face)
                }
                _ => continue,
            };
            let na_cena = Mesa { normal: n.to_array() };
            if let Some(p) = &self.perfil {
                let deitada = camada::deitar(&m, Some(&na_cena));
                if let Some(e) = camada::apoio_errado(&deitada, p, cena.objetos[i].soltas) {
                    return Err(format!("{}: {e}", cena.objetos[i].nome));
                }
            }
            cena.objetos[i].mesa = Some(na_cena.levada(&cena.matriz(i).inverse()));
        }
        Ok(())
    }
}
