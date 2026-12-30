//! A base da figura: fundo plano, logo gravado, e tampa, disco ou peça inteira trocados por
//! um sólido calculado fora.

use crate::operacoes::{
    entrada::{faces, uma},
    registro::operacao,
    solidos::com_nome,
};
use crate::{
    Cena, Malha, Objeto,
    arquivos::npz::Tabelas,
    contrato::{Dado, Operacao, Uso},
    grade::Grade,
    obra::Obra,
    pele::Pele,
    solidos::{Conta, combinar, cortar},
    zona::Zona,
};
use glam::DVec3;
use schemars::JsonSchema;
use serde::Deserialize;
use std::{collections::BTreeSet, path::Path};

/// O sólido fechado guardado em duas tabelas: pontos e triângulos.
pub(in crate::operacoes) fn solido(t: &Tabelas, v: &[&str], f: &[&str]) -> Result<Obra, String> {
    let p = t.pontos(v)?;
    let f = faces(t, f, p.len())?;
    let mut o = Obra::feita(p, f);
    let furos = o.furos().len();
    if furos > 0 {
        return Err(format!(
            "o sólido {} do arquivo tem {furos} furos: ele precisa ser fechado",
            v[0]
        ));
    }
    if o.malha().medir().volume < 0.0 {
        o.avesso();
    }
    Ok(o)
}

/// Tira as cascas com menos vértices do que `menos`. A maior sempre fica.
pub(in crate::operacoes) fn sem_poeira(o: &mut Obra, menos: u32) -> usize {
    if menos == 0 {
        return 0;
    }
    o.compactar();
    let (de, tamanho) = Pele::nova(&o.malha()).cascas();
    let mut usados: Vec<BTreeSet<u32>> = vec![BTreeSet::new(); tamanho.len()];
    for (t, &c) in o.t.iter().zip(&de) {
        usados[c as usize].extend(t);
    }
    let maior = usados.iter().map(BTreeSet::len).max().unwrap_or(0);
    let sai = |c: usize| usados[c].len() < menos as usize && usados[c].len() < maior;
    let quantas = (0..usados.len()).filter(|&c| sai(c)).count();
    for (f, &c) in de.iter().enumerate() {
        if sai(c as usize) {
            o.matar(f as u32);
        }
    }
    quantas
}

/// Dá a cada face de `faces` a cor lisa de uma face de `de`: a que `qual` escolher.
fn cor_lisa(o: &mut Obra, de: &Obra, faces: &[u32], qual: impl Fn(&Obra, u32) -> u32) {
    if !de.uv.is_empty() {
        o.uv.resize(o.t.len(), [[0.0; 2]; 3]);
    }
    if !de.material.is_empty() {
        o.material.resize(o.t.len(), 0);
    }
    if !de.cor.is_empty() {
        o.cor.resize(o.p.len(), [255; 4]);
    }
    for &f in faces {
        let g = qual(o, f) as usize;
        if let Some(uv) = de.uv.get(g) {
            let meio = [0, 1].map(|c| uv.iter().map(|p| p[c]).sum::<f32>() / 3.0);
            o.uv[f as usize] = [meio; 3];
        }
        if let Some(m) = de.material.get(g) {
            o.material[f as usize] = *m;
        }
        if !de.cor.is_empty() {
            let t = de.t[g];
            let meio = [0, 1, 2, 3].map(|c| {
                let soma: u32 = t.iter().map(|&v| u32::from(de.cor[v as usize][c])).sum();
                (soma / 3) as u8
            });
            for v in o.t[f as usize] {
                o.cor[v as usize] = meio;
            }
        }
    }
}

/// A maior face que olha para cima (`sinal` 1) ou para baixo (-1).
fn maior_deitada(o: &Obra, sinal: f64) -> Option<u32> {
    let l = (0..o.t.len() as u32).filter(|&f| !o.mortas[f as usize]);
    let l = l.filter(|&f| o.normal(f).z * sinal > 0.98);
    l.max_by(|&a, &b| {
        let area = |f| o.vetor(f).length_squared();
        area(a).total_cmp(&area(b)).then(b.cmp(&a))
    })
}

fn todas(o: &Obra) -> Vec<u32> {
    (0..o.t.len() as u32).collect()
}

/// Peça nova na cena, com o lugar da peça `i`, pronta para receber a malha.
pub(in crate::operacoes) fn outra_peca(
    cena: &mut Cena,
    i: usize,
    nome: &str,
) -> Result<usize, String> {
    if cena.objetos.iter().any(|o| o.nome == nome) {
        return Err(format!("já há uma peça {nome}"));
    }
    let nova = Objeto {
        nome: nome.into(),
        malha: Malha::default(),
        arestas_vivas: vec![],
        ..cena.objetos[i].clone()
    };
    cena.objetos.push(nova);
    Ok(cena.objetos.len() - 1)
}

/// O contato entre duas peças precisa nascer paralelo à mesa: inclinado de leve, ele sai em
/// degraus. `limites` são as inclinações em que a escada aparece.
pub(in crate::operacoes) fn sem_degrau(
    n: DVec3,
    limites: [f64; 2],
    aceita: bool,
) -> Result<(), String> {
    let graus = n
        .normalize_or(DVec3::Z)
        .z
        .abs()
        .min(1.0)
        .acos()
        .to_degrees();
    if !aceita && graus >= limites[0] && graus <= limites[1] {
        return Err(format!(
            "o contato ficaria a {graus:.2}° da mesa, e a impressão sai em degraus. Use um \
             plano paralelo a ela, ou aceitar_degrau: true"
        ));
    }
    Ok(())
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AchatarBase {
    /// Quanto se corta do ponto mais baixo para cima.
    #[serde(default = "quatro_decimos")]
    #[schemars(range(min = 0.001, max = 20.0))]
    pub altura_mm: f64,
}

fn quatro_decimos() -> f64 {
    0.4
}

operacao! {
    AchatarBase: "achatar_base",
    "corta o fundo da figura num plano só e a apoia em Z = 0",
    ["base plana", "achatar base", "fundo plano", "não para em pé", "aderência"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 20.0;

    const JA_DIZ_ONDE: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn folga(&self) -> f64 {
        self.altura_mm
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let obras: Vec<(usize, Obra)> = alvo.iter().map(|&i| (i, Obra::abrir(cena, i))).collect();
        let z = |o: &Obra| o.p.iter().map(|p| p.z).fold(f64::INFINITY, f64::min);
        let chao = obras.iter().map(|o| z(&o.1)).fold(f64::INFINITY, f64::min) + self.altura_mm;
        for (i, mut o) in obras {
            if z(&o) < chao {
                let alto = o.p.iter().map(|p| p.z).fold(f64::NEG_INFINITY, f64::max);
                if alto <= chao {
                    let nome = &cena.objetos[i].nome;
                    return Err(format!("{nome} inteira sumiria: use uma altura_mm menor"));
                }
                o = com_nome(cena, i, cortar(&o, DVec3::Z * chao, DVec3::Z))?.obra;
            }
            o.p.iter_mut().for_each(|p| p.z -= chao);
            o.mexida();
            o.fechar(cena, i);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Gravacao {
    /// Rebaixo.
    #[default]
    Difference,
    /// Relevo.
    Union,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GravarNpz {
    /// `.npz` com `V` (pontos, em mm da cena) e `F` (triângulos) de um sólido fechado.
    pub arquivo: String,
    /// `DIFFERENCE` grava para dentro; `UNION` deixa em relevo.
    #[serde(default)]
    pub operacao: Gravacao,
}

operacao! {
    GravarNpz: "gravar_npz",
    "grava na peça um sólido calculado fora, como o logo no fundo da base",
    ["gravar", "logo", "marca", "relevo", "rebaixo", "npz"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 50.0;

    fn folga(&self) -> f64 {
        50.0
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let i = uma(alvo)?;
        let o = solido(&Tabelas::ler(Path::new(&self.arquivo))?, &["V", "v"], &["F", "f"])?;
        let conta = match self.operacao {
            Gravacao::Difference => Conta::Subtrair,
            Gravacao::Union => Conta::Unir,
        };
        let f = com_nome(cena, i, combinar(&Obra::abrir(cena, i), &o, conta))?;
        if !f.cortou || f.obra.mortas.iter().all(|m| *m) {
            let nome = &cena.objetos[i].nome;
            return Err(format!("o sólido do arquivo não encosta em {nome}, ou a apagaria inteira"));
        }
        f.obra.fechar(cena, i);
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TrocarBaseNpz {
    /// `.npz` com `V` e `F` da base nova, fechada, com o topo no mesmo plano.
    pub arquivo: String,
    /// O topo da base nova: `z = a·x + b·y + c`.
    pub plano: [f64; 3],
    /// Nome da peça que fica com o que está acima do plano.
    #[serde(default = "coluna")]
    pub para: String,
    /// Casca solta com menos vértices do que isto, no que ficou acima, sai.
    #[serde(default = "duzentos")]
    #[schemars(range(min = 0, max = 100000))]
    pub apagar_poeira_vertices: u32,
    /// De onde vem a cor do topo e da lateral. Sem dizer, do ponto mais perto de cada face.
    pub cor_topo_ponto: Option<[f64; 3]>,
    /// Aceitar o topo inclinado, que sai da impressora em degraus.
    #[serde(default)]
    pub aceitar_degrau: bool,
    #[serde(skip)]
    #[schemars(skip)]
    limites: [f64; 2],
}

fn coluna() -> String {
    "Figura.coluna".into()
}

fn duzentos() -> u32 {
    200
}

operacao! {
    TrocarBaseNpz: "trocar_base_npz",
    "troca a base por uma lisa calculada fora; o que está acima dela vira outra peça",
    ["trocar base", "base lisa", "disco", "npz"],
    altera [Dado::Pecas, Dado::Forma, Dado::Triangulos], exige [], ate 500.0;

    fn configurar(&mut self, uso: &Uso) -> Result<(), String> {
        let d = uso.perfil.degrau;
        self.limites = [d.inclinacao_min_graus, d.inclinacao_max_graus];
        Ok(())
    }

    const JA_DIZ_ONDE: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let i = uma(alvo)?;
        let [a, b, c] = self.plano;
        let n = DVec3::new(-a, -b, 1.0).normalize();
        sem_degrau(n, self.limites, self.aceitar_degrau)?;
        let mut nova = solido(&Tabelas::ler(Path::new(&self.arquivo))?, &["V", "v"], &["F", "f"])?;
        let antes = Obra::abrir(cena, i);
        let mut cima = com_nome(cena, i, cortar(&antes, DVec3::Z * c, n))?.obra;
        if cima.mortas.iter().all(|m| *m) {
            return Err(format!("não há nada de {} acima do plano", cena.objetos[i].nome));
        }
        sem_poeira(&mut cima, self.apagar_poeira_vertices);
        let l = todas(&nova);
        if let Some(p) = self.cor_topo_ponto {
            let m = antes.malha();
            let topo = crate::Arvore::nova(&m).mais_perto(p.into(), 1000.0).map(|x| x.face);
            let fundo = maior_deitada(&antes, -1.0);
            let (Some(topo), Some(fundo)) = (topo, fundo) else {
                return Err("não achei a cor do topo ou do fundo na base de antes".into());
            };
            let z = nova.p.iter().map(|p| p.z).fold(f64::INFINITY, f64::min) + 1.0;
            cor_lisa(&mut nova, &antes, &l, |o, f| {
                if o.cantos(f).iter().all(|p| p.z < z) { fundo } else { topo }
            });
        } else {
            let v: Vec<u32> = (0..nova.p.len() as u32).collect();
            crate::pintura::repintar(&mut nova, &antes, &v, &l);
        }
        let k = outra_peca(cena, i, &self.para)?;
        cima.fechar(cena, k);
        nova.fechar(cena, i);
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TrocarTampaNpz {
    /// `.npz` com `v` e `f` da tampa nova: uma superfície aberta, com Z a partir do fundo.
    pub arquivo: String,
    /// Sai a face que está inteira abaixo desta altura, a contar do fundo.
    #[serde(default = "tres_quartos")]
    #[schemars(range(min = 0.01, max = 20.0))]
    pub z_max: f64,
    /// Quanto o aro novo pode estar longe do antigo.
    #[serde(default = "dois_centesimos")]
    #[schemars(range(min = 0.0001, max = 0.5))]
    pub tol_mm: f64,
}

fn tres_quartos() -> f64 {
    0.75
}

fn dois_centesimos() -> f64 {
    0.02
}

operacao! {
    TrocarTampaNpz: "trocar_tampa_npz",
    "troca só o fundo da base por um pronto e solda o aro, sem tocar no resto",
    ["trocar tampa", "fundo", "logo", "npz"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 20.0;

    const JA_DIZ_ONDE: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn folga(&self) -> f64 {
        self.z_max
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let i = uma(alvo)?;
        let t = Tabelas::ler(Path::new(&self.arquivo))?;
        let v = t.pontos(&["v", "V"])?;
        let f = faces(&t, &["f", "F"], v.len())?;
        let antes = Obra::abrir(cena, i);
        let mut o = antes.clone();
        let z0 = o.p.iter().map(|p| p.z).fold(f64::INFINITY, f64::min);
        let cor = maior_deitada(&antes, -1.0).ok_or("a peça não tem fundo plano")?;
        let abertas = |o: &Obra| {
            let vivas: Vec<bool> = o.mortas.iter().map(|m| !m).collect();
            o.borda(&vivas)
        };
        let furos = abertas(&o).len() + o.arestas_ruins().len();
        for g in todas(&o) {
            if o.cantos(g).iter().all(|p| p.z < z0 + self.z_max) {
                o.matar(g);
            }
        }
        let aro: BTreeSet<u32> = abertas(&o).iter().flat_map(|l| [l.de, l.ate]).collect();
        let aro: Vec<u32> = aro.into_iter().collect();
        // O aro da tampa nova: os lados que só uma face dela tem.
        let nova = Obra::feita(v.iter().map(|p| *p + DVec3::Z * z0).collect(), f);
        let dela: BTreeSet<u32> = abertas(&nova).iter().flat_map(|l| [l.de, l.ate]).collect();
        let lugar: Vec<DVec3> = aro.iter().map(|&v| o.p[v as usize]).collect();
        let grade = Grade::nova(&lugar, self.tol_mm);
        let casa = |v: u32| {
            let p = nova.p[v as usize];
            let l = grade.perto(p, self.tol_mm);
            let l = l.min_by(|&a, &b| {
                let d = |k: u32| lugar[k as usize].distance_squared(p);
                d(a).total_cmp(&d(b)).then(a.cmp(&b))
            });
            l.map(|k| aro[k as usize])
        };
        let pares: Vec<(u32, Option<u32>)> = dela.iter().map(|&v| (v, casa(v))).collect();
        let achou: BTreeSet<u32> = pares.iter().filter_map(|x| x.1).collect();
        if achou.len() != dela.len() || dela.len() != aro.len() {
            return Err(format!(
                "o aro não casa: o antigo tem {} vértices, o novo {}, e {} se encontram a menos \
                 de {} mm",
                aro.len(), dela.len(), achou.len(), self.tol_mm
            ));
        }
        let mut para: Vec<Option<u32>> = vec![None; nova.p.len()];
        for (v, w) in pares {
            para[v as usize] = w;
        }
        let quem: Vec<u32> = (0..nova.p.len())
            .map(|v| para[v].unwrap_or_else(|| o.novo(nova.p[v], &[])))
            .collect();
        let novas: Vec<u32> = (nova.t.iter())
            .map(|t| o.por(t.map(|v| quem[v as usize]), None))
            .collect();
        cor_lisa(&mut o, &antes, &novas, |_, _| cor);
        let agora = abertas(&o).len() + o.arestas_ruins().len();
        if agora > furos {
            return Err(format!(
                "a costura ficaria ruim: {agora} arestas abertas ou viradas, e antes eram \
                 {furos}. A tampa precisa olhar para baixo"
            ));
        }
        o.fechar(cena, i);
        Ok(())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TrocarPecaNpz {
    /// `.npz` com `V` e `F` da peça nova, fechada, no lugar dela na cena.
    pub arquivo: String,
    /// Nome da peça nova com as avulsas do mesmo arquivo (`PV` e `PF`), como pinos soltos.
    pub soltas: Option<String>,
}

operacao! {
    TrocarPecaNpz: "trocar_peca_npz",
    "troca a malha inteira de uma peça lisa por outra pronta, e traz as avulsas do arquivo",
    ["trocar peça", "peça nova", "pinos soltos", "npz"],
    altera [Dado::Pecas, Dado::Forma, Dado::Triangulos], exige [], ate 500.0;

    const JA_DIZ_ONDE: bool = true;

    fn zona(&self) -> Option<Zona> {
        Some(Zona::Tudo)
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let i = uma(alvo)?;
        let t = Tabelas::ler(Path::new(&self.arquivo))?;
        let antes = Obra::abrir(cena, i);
        let cima = maior_deitada(&antes, 1.0).ok_or("a peça de antes não tem topo plano")?;
        let baixo = maior_deitada(&antes, -1.0).ok_or("a peça de antes não tem fundo plano")?;
        let pintar = |o: &mut Obra| {
            let l = todas(o);
            cor_lisa(o, &antes, &l, |o, f| if o.normal(f).z < -0.9 { baixo } else { cima });
        };
        let mut nova = solido(&t, &["V", "v"], &["F", "f"])?;
        pintar(&mut nova);
        if let Some(nome) = &self.soltas {
            let mut avulsas = solido(&t, &["PV"], &["PF"])?;
            pintar(&mut avulsas);
            let k = outra_peca(cena, i, nome)?;
            cena.objetos[k].soltas = true;
            avulsas.fechar(cena, k);
        }
        nova.fechar(cena, i);
        Ok(())
    }
}
