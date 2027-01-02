//! O mapa da figura: as partes em que ela se divide e o nome que alguém deu a
//! elas. O nome é uma árvore, "cabeça > cabelo > mecha 3", e vale para todas as
//! versões: as partes são achadas de novo na malha que estiver aberta.

use crate::{
    area::{
        amostras::{Achadas, Amostras, Rotulos},
        cor::em_rgb,
        frase::{No, limpo, reservada},
        lado::Lado,
        partes::{Ajuste, dividir},
        terreno::{Area, Terreno},
    },
    trabalho::ler_json,
};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

/// O rótulo da superfície que não existia quando a figura foi dividida, como a tampa de
/// um corte: ela não é de parte nenhuma.
pub const NOVA: u32 = crate::area::amostras::NINGUEM;

/// Parte com mais área do que isto fora do lugar, em %, precisa de confirmação.
const MUDOU: f64 = 15.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Parte {
    pub peca: String,
    pub area_mm2: f64,
    pub centro: [f64; 3],
    pub minimo: [f64; 3],
    pub maximo: [f64; 3],
    /// sRGB. Só quando a peça tem cor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cor: Option<[u8; 3]>,
    /// Parede comum dela, em mm.
    pub parede_mm: f64,
    /// Área em mm² à direita e à esquerda da figura.
    pub lados: [f64; 2],
    /// Partes que encostam nela, e por quantos mm.
    pub vizinhas: BTreeMap<u32, f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Nome {
    /// Só as partes deste nome, sem as dos nomes de dentro dele.
    pub partes: BTreeSet<u32>,
    /// Quem deu o nome: "andre", ou o plug-in que propôs.
    pub por: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mapa {
    pub partes: BTreeMap<u32, Parte>,
    /// Caminho inteiro do nome.
    pub nomes: BTreeMap<String, Nome>,
    /// Código que não existe mais, e o que virou. Um código nunca é reusado.
    #[serde(default)]
    aposentadas: BTreeMap<u32, Vec<u32>>,
    proximo: u32,
    amostras: Amostras,
}

/// Separa os níveis de um caminho e tira os espaços que sobram.
pub fn arrumar(caminho: &str) -> Result<String, String> {
    let l: Vec<String> = caminho
        .split('>')
        .map(|n| {
            n.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase()
        })
        .collect();
    for n in &l {
        let limpo = limpo(n);
        if limpo.is_empty() {
            return Err(format!("\"{caminho}\" tem um nome vazio"));
        }
        if !limpo
            .chars()
            .all(|c| c.is_alphanumeric() || " _.".contains(c))
        {
            return Err(format!(
                "o nome \"{n}\" só pode ter letras, números e espaço"
            ));
        }
        if let Some(p) = reservada(&limpo) {
            return Err(format!(
                "\"{n}\" não serve de nome: \"{p}\" já quer dizer outra coisa num pedido"
            ));
        }
    }
    Ok(l.join(" > "))
}

/// Se `dentro` é um nome debaixo de `fora`, ou ele mesmo.
fn debaixo(dentro: &str, fora: &str) -> bool {
    dentro
        .strip_prefix(fora)
        .is_some_and(|r| r.is_empty() || r.starts_with(" > "))
}

impl Mapa {
    /// Divide a figura em partes, só com conta, e numera da maior para a menor.
    pub fn novo(t: &Terreno) -> Result<Self, String> {
        // O objeto real não é parte da figura.
        if t.cena.tem_real() {
            return Self::novo(&Terreno::novo(&t.cena.sem_reais()));
        }
        let tudo = t.tudo();
        let total = t.medir(&tudo).ok_or("a figura está vazia")?.area_mm2;
        let mut rotulos: Rotulos = Vec::new();
        let mut proximo = 0;
        for (i, p) in t.peles.iter().enumerate() {
            let mut r = cortar(t, i, &tudo[i], total, 1.0)?;
            // As lascas soltas da peça, que não encostam em nada, viram uma parte só.
            let mut mm = BTreeMap::new();
            let mut encosta = BTreeSet::new();
            for f in 0..r.len() as u32 {
                let eu = r[f as usize];
                *mm.entry(eu).or_insert(0.0) += p.area(f);
                if p.vizinhas(f).any(|(g, _)| r[g as usize] != eu) {
                    encosta.insert(eu);
                }
            }
            let miuda = |c: &u32| mm[c] < menor(total, 1.0) && !encosta.contains(c);
            if let Some(&junta) = mm.keys().find(|c| miuda(c)) {
                r.iter_mut().filter(|c| miuda(c)).for_each(|c| *c = junta);
            }
            r.iter_mut().for_each(|c| *c += proximo);
            proximo = r.iter().max().map_or(proximo, |m| m + 1);
            rotulos.push(r);
        }
        let soltas = medir_partes(t, &rotulos, &|_| true)?;
        let mut ordem: Vec<(&u32, f64)> = soltas.iter().map(|(c, p)| (c, p.area_mm2)).collect();
        ordem.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
        let numero: BTreeMap<u32, u32> = (1..).zip(&ordem).map(|(n, o)| (*o.0, n)).collect();
        let proximo = ordem.len() as u32 + 1;
        rotulos.iter_mut().flatten().for_each(|c| *c = numero[c]);
        Ok(Self {
            partes: medir_partes(t, &rotulos, &|_| true)?,
            nomes: BTreeMap::new(),
            aposentadas: BTreeMap::new(),
            proximo,
            amostras: Amostras::tirar(t.cena, &t.peles, &rotulos),
        })
    }

    /// Lê o arquivo do mapa, se ele existe.
    pub fn ler(arquivo: &Path) -> Result<Option<Self>, String> {
        ler_json(arquivo)
    }

    /// De que parte é cada face da figura aberta.
    pub fn achar(&self, t: &Terreno) -> Achadas {
        let antes = self.partes.values().map(|p| p.area_mm2).sum();
        self.amostras.achar_sem_as_novas(t, antes)
    }

    /// As partes de um nome e de todos os nomes debaixo dele.
    pub fn do_nome(&self, caminho: &str) -> BTreeSet<u32> {
        let l = self.nomes.iter().filter(|(n, _)| debaixo(n, caminho));
        l.flat_map(|(_, n)| n.partes.iter().copied()).collect()
    }

    /// O nome mais de dentro que tem a parte.
    pub fn nome_de(&self, parte: u32) -> Option<&str> {
        let l = self.nomes.iter().find(|(_, n)| n.partes.contains(&parte));
        l.map(|(n, _)| n.as_str())
    }

    /// O nome da parte, ou "parte 12" quando ninguém deu nome a ela.
    pub fn chamar(&self, parte: u32) -> String {
        if parte == NOVA {
            return "superfície nova".into();
        }
        let nome = self.nome_de(parte).map(str::to_owned);
        nome.unwrap_or_else(|| format!("parte {parte}"))
    }

    /// Lado da figura em que as partes de um nome estão.
    pub fn lado_do_nome(&self, caminho: &str) -> Lado {
        let mut mm = [0.0; 2];
        for c in self.do_nome(caminho) {
            (0..2).for_each(|i| mm[i] += self.partes[&c].lados[i]);
        }
        Lado::da_divisao(mm)
    }

    /// Confere se o código existe, e se não, diz o que ele virou.
    pub fn existe(&self, parte: u32) -> Result<u32, String> {
        if self.partes.contains_key(&parte) {
            return Ok(parte);
        }
        if parte == NOVA {
            return Err(
                "essa superfície é nova, de um corte ou de uma peça que entrou, e ainda não é \
                 de parte nenhuma: dê um nome a ela"
                    .into(),
            );
        }
        Err(match self.aposentadas.get(&parte) {
            Some(l) => {
                let l: Vec<String> = l.iter().map(u32::to_string).collect();
                format!("a parte {parte} não existe mais: virou {}", l.join(" e "))
            }
            None => format!("não há parte {parte}: elas vão de 1 a {}", self.proximo - 1),
        })
    }

    /// Dá nome a uma área. Parte que ela pega só em pedaço é dividida ali.
    pub fn nomear(
        &mut self,
        t: &Terreno,
        achadas: &mut Achadas,
        caminho: &str,
        area: &Area,
        por: &str,
        trocar: bool,
    ) -> Result<(), String> {
        let caminho = arrumar(caminho)?;
        if self
            .nomes
            .get(&caminho)
            .is_some_and(|n| !n.partes.is_empty())
            && !trocar
        {
            return Err(format!(
                "já existe {caminho}; use --trocar para dar o nome a outra área"
            ));
        }
        let mut novo = self.clone();
        if let Some(n) = novo.nomes.get_mut(&caminho) {
            n.partes.clear();
        }
        let minhas = novo.separar(t, achadas, area)?;
        if minhas.is_empty() {
            return Err("a área está vazia".into());
        }
        let mut ficam = BTreeSet::new();
        for &c in &minhas {
            match novo.nome_de(c).map(str::to_owned) {
                // Quem já está num nome de dentro fica nele.
                Some(n) if n != caminho && debaixo(&n, &caminho) => {}
                Some(n) if debaixo(&caminho, &n) => {
                    novo.nomes.entry(n).or_default().partes.remove(&c);
                    ficam.insert(c);
                }
                Some(n) if trocar => {
                    novo.nomes.entry(n).or_default().partes.remove(&c);
                    ficam.insert(c);
                }
                Some(n) => {
                    return Err(format!(
                        "a parte {c} já é de {n}: use --trocar para passar para {caminho}, ou tire ela do pedido"
                    ));
                }
                None => {
                    ficam.insert(c);
                }
            }
        }
        // Os níveis de cima passam a existir, mesmo sem parte própria.
        let niveis: Vec<&str> = caminho.split(" > ").collect();
        for i in 1..niveis.len() {
            let acima = niveis[..i].join(" > ");
            novo.nomes.entry(acima).or_insert_with(|| Nome {
                partes: BTreeSet::new(),
                por: por.into(),
            });
        }
        novo.nomes.insert(
            caminho,
            Nome {
                partes: ficam,
                por: por.into(),
            },
        );
        novo.enxugar();
        *self = novo;
        Ok(())
    }

    /// Tira um nome e os que estão debaixo dele. As partes continuam.
    pub fn esquecer(&mut self, caminho: &str) -> Result<(), String> {
        let caminho = arrumar(caminho)?;
        let antes = self.nomes.len();
        self.nomes.retain(|n, _| !debaixo(n, &caminho));
        if self.nomes.len() == antes {
            return Err(self.nao_ha(&caminho));
        }
        Ok(())
    }

    pub(crate) fn nao_ha(&self, nome: &str) -> String {
        let l: Vec<&str> = self.nomes.keys().map(String::as_str).collect();
        if l.is_empty() {
            return format!("não conheço \"{nome}\": nenhuma parte tem nome ainda");
        }
        format!("não conheço \"{nome}\". Existem: {}", l.join(", "))
    }

    /// Nome que ficou sem parte nenhuma, nem dentro dele, some.
    fn enxugar(&mut self) {
        let vazios: Vec<String> = self
            .nomes
            .keys()
            .filter(|n| self.do_nome(n).is_empty())
            .cloned()
            .collect();
        vazios.iter().for_each(|n| drop(self.nomes.remove(n)));
    }

    /// As partes que formam a área, cortando as que ela pega só em pedaço.
    fn separar(
        &mut self,
        t: &Terreno,
        achadas: &mut Achadas,
        area: &Area,
    ) -> Result<BTreeSet<u32>, String> {
        /// Menos do que isto da parte e da área é sobra de borda, e não um pedaço.
        const SOBRA: f64 = 0.002;
        let mut mm: BTreeMap<u32, [f64; 2]> = BTreeMap::new();
        for (i, p) in t.peles.iter().enumerate() {
            for f in 0..area[i].len() {
                let c = mm.entry(achadas.rotulos[i][f]).or_default();
                c[usize::from(area[i][f])] += p.area(f as u32);
            }
        }
        let pedida: f64 = mm.values().map(|m| m[1]).sum();
        let mut minhas = BTreeSet::new();
        let mut cortes = BTreeMap::new();
        let mut nova = None;
        for (c, [fora, dentro]) in mm {
            let sobra = |mm2: f64| mm2 <= (fora + dentro).min(pedida) * SOBRA;
            if c == NOVA {
                // Ela não tem código para dividir: o que a área pega ganha um.
                if !sobra(dentro) {
                    minhas.insert(self.proximo);
                    nova = Some(self.proximo);
                    self.proximo += 1;
                }
            } else if sobra(fora) && dentro > 0.0 {
                minhas.insert(c);
            } else if !sobra(dentro) {
                let novas = [self.proximo, self.proximo + 1];
                self.proximo += 2;
                minhas.insert(novas[0]);
                cortes.insert(c, novas);
            }
        }
        if !cortes.is_empty() || nova.is_some() {
            for (i, r) in achadas.rotulos.iter_mut().enumerate() {
                for (f, c) in r.iter_mut().enumerate() {
                    if let Some([dentro, fora]) = cortes.get(c) {
                        *c = if area[i][f] { *dentro } else { *fora };
                    } else if let Some(n) = nova.filter(|_| *c == NOVA && area[i][f]) {
                        *c = n;
                    }
                }
            }
            let trocas = cortes.into_iter().map(|(c, n)| (c, n.to_vec())).collect();
            self.trocar(t, achadas, &trocas, nova)?;
        }
        Ok(minhas)
    }

    /// Junta partes numa só, com código novo.
    pub fn juntar(
        &mut self,
        t: &Terreno,
        achadas: &mut Achadas,
        quais: &BTreeSet<u32>,
    ) -> Result<u32, String> {
        if quais.len() < 2 {
            return Err("para juntar, diga duas partes ou mais".into());
        }
        for &c in quais {
            self.existe(c)?;
        }
        let nomes: BTreeSet<Option<&str>> = quais.iter().map(|&c| self.nome_de(c)).collect();
        if nomes.len() > 1 {
            let l: Vec<String> = quais.iter().map(|&c| self.chamar(c)).collect();
            return Err(format!(
                "essas partes são de nomes diferentes ({}): acerte os nomes antes",
                l.join(", ")
            ));
        }
        let nova = self.proximo;
        self.proximo += 1;
        let l = achadas.rotulos.iter_mut().flatten();
        l.filter(|c| quais.contains(c)).for_each(|c| *c = nova);
        self.trocar(
            t,
            achadas,
            &quais.iter().map(|&c| (c, vec![nova])).collect(),
            None,
        )?;
        Ok(nova)
    }

    /// Divide uma parte pelo que `area` pega dela. Devolve os códigos.
    pub fn dividir_em(
        &mut self,
        t: &Terreno,
        achadas: &mut Achadas,
        parte: u32,
        area: &Area,
    ) -> Result<Vec<u32>, String> {
        self.existe(parte)?;
        let l = area.iter().zip(&achadas.rotulos);
        let so = l.map(|(a, r)| a.iter().zip(r).map(|(&a, &c)| a && c == parte).collect());
        let so: Area = so.collect();
        self.separar(t, achadas, &so)?;
        self.aposentadas
            .get(&parte)
            .cloned()
            .ok_or_else(|| format!("esse pedido não corta a parte {parte} em duas"))
    }

    /// Divide uma parte em pedaços menores, só com conta. Devolve os códigos.
    pub fn dividir(
        &mut self,
        t: &Terreno,
        achadas: &mut Achadas,
        parte: u32,
    ) -> Result<Vec<u32>, String> {
        self.existe(parte)?;
        let l = achadas.rotulos.iter();
        let onde: Area = l.map(|r| r.iter().map(|&c| c == parte).collect()).collect();
        let mm2 = t
            .medir(&onde)
            .ok_or(format!("a parte {parte} não está nesta versão"))?;
        // Aperta até aparecer uma divisão: a que serviu para a figura não serve aqui.
        for rigor in [4.0, 16.0, 64.0] {
            let mut novas = BTreeMap::new();
            let mut cortes = Vec::new();
            for i in (0..onde.len()).filter(|&i| onde[i].contains(&true)) {
                let r = cortar(t, i, &onde[i], mm2.area_mm2 * 8.0, rigor)?;
                for (f, c) in r.into_iter().enumerate().filter(|x| x.1 != u32::MAX) {
                    let n = novas.len() as u32;
                    let n = *novas.entry((i, c)).or_insert(self.proximo + n);
                    cortes.push((i, f, n));
                }
            }
            if novas.len() < 2 {
                continue;
            }
            self.proximo += novas.len() as u32;
            for (i, f, n) in cortes {
                achadas.rotulos[i][f] = n;
            }
            let novas: Vec<u32> = novas.into_values().collect();
            self.trocar(t, achadas, &[(parte, novas.clone())].into(), None)?;
            return Ok(novas);
        }
        Err(format!(
            "não achei borda natural dentro da parte {parte}: divida com uma descrição"
        ))
    }

    /// Aposenta códigos e põe os novos no lugar, com medida, nome e amostras. `nova` é o
    /// código que uma superfície sem dono ganhou.
    fn trocar(
        &mut self,
        t: &Terreno,
        achadas: &mut Achadas,
        trocas: &BTreeMap<u32, Vec<u32>>,
        nova: Option<u32>,
    ) -> Result<(), String> {
        for n in self.nomes.values_mut() {
            for (velha, novas) in trocas {
                if n.partes.remove(velha) {
                    n.partes.extend(novas);
                }
            }
        }
        self.aposentadas.extend(trocas.clone());
        let novas: BTreeSet<u32> = trocas.values().flatten().copied().chain(nova).collect();
        let mexe = |c: u32| novas.contains(&c) || trocas.contains_key(&c);
        if achadas.escala.is_some() {
            // A figura mudou de tamanho: misturar medida velha com nova daria errado.
            self.confirmar(t, achadas)
        } else {
            self.amostras
                .trocar(t.cena, &t.peles, &achadas.rotulos, &mexe);
            self.partes.retain(|c, _| !trocas.contains_key(c));
            self.medir(t, &achadas.rotulos)
        }
    }

    /// Mede de novo as partes novas e as vizinhas delas.
    fn medir(&mut self, t: &Terreno, rotulos: &Rotulos) -> Result<(), String> {
        let velhas: BTreeSet<u32> = self.partes.keys().copied().collect();
        let todas = medir_partes(t, rotulos, &|c| !velhas.contains(&c))?;
        for (c, p) in todas {
            match self.partes.get_mut(&c) {
                Some(velha) => velha.vizinhas = p.vizinhas,
                None => drop(self.partes.insert(c, p)),
            }
        }
        Ok(())
    }

    /// Aceita a figura de agora como a certa: as partes passam a valer como estão nela.
    /// A superfície nova passa a ser uma parte em cada peça, sem nome.
    pub fn confirmar(&mut self, t: &Terreno, achadas: &mut Achadas) -> Result<(), String> {
        let l = achadas.rotulos.iter_mut().zip(&t.cena.objetos);
        for (r, _) in l.filter(|(r, o)| r.contains(&NOVA) && !o.e_real()) {
            let n = self.proximo;
            self.proximo += 1;
            r.iter_mut().filter(|c| **c == NOVA).for_each(|c| *c = n);
        }
        self.partes = medir_partes(t, &achadas.rotulos, &|_| true)?;
        self.amostras = Amostras::tirar(t.cena, &t.peles, &achadas.rotulos);
        let existe: BTreeSet<u32> = self.partes.keys().copied().collect();
        for n in self.nomes.values_mut() {
            n.partes.retain(|c| existe.contains(c));
        }
        self.enxugar();
        achadas.escala = None;
        achadas.saiu.iter_mut().flatten().for_each(|s| *s = false);
        Ok(())
    }

    /// Avisa quando a superfície da área não é mais a que ganhou nome.
    pub fn mudou(&self, t: &Terreno, achadas: &Achadas, area: &Area) -> Option<String> {
        self.mudou_sem(t, achadas, area, &[])
    }

    /// Como [`Mapa::mudou`], para a área de um pedido. A peça chamada pelo nome, e que não
    /// existia quando a figura foi dividida, não tem superfície antiga de que sair.
    pub fn mudou_no(&self, t: &Terreno, a: &Achadas, area: &Area, no: &No) -> Option<String> {
        let mut novas = no.pecas_ditas();
        // Com uma peça antiga faltando, a de nome novo pode ser ela, só com o nome trocado.
        if no.diz_tudo() && !self.amostras.falta_alguma(t.cena) {
            novas.extend(t.cena.objetos.iter().map(|o| o.nome.as_str()));
        }
        novas.retain(|n| !self.amostras.conhece(n));
        self.mudou_sem(t, a, area, &novas)
    }

    fn mudou_sem(
        &self,
        t: &Terreno,
        achadas: &Achadas,
        area: &Area,
        sem: &[&str],
    ) -> Option<String> {
        let (mut total, mut fora) = (0.0, 0.0);
        let mut agora: BTreeMap<u32, [f64; 2]> = BTreeMap::new();
        let conta = |i: &usize| {
            let o = &t.cena.objetos[*i];
            !o.e_real() && !sem.contains(&o.nome.as_str())
        };
        for i in (0..t.peles.len()).filter(conta) {
            let p = &t.peles[i];
            for f in 0..area[i].len() {
                let mm = p.area(f as u32);
                let c = agora.entry(achadas.rotulos[i][f]).or_default();
                c[1] += mm;
                if area[i][f] {
                    c[0] += mm;
                    total += mm;
                    fora += if achadas.saiu[i][f] { mm } else { 0.0 };
                }
            }
        }
        let [x, y, z] = achadas.escala.unwrap_or([1.0; 3]);
        let cresceu = ((x * y).powi(2) + (y * z).powi(2) + (z * x).powi(2)).sqrt() / 3_f64.sqrt();
        // Só as partes que a área pega inteiras dizem se o tamanho mudou.
        let (mut antes, mut depois) = (0.0, 0.0);
        for (c, [dentro, todo]) in agora {
            if dentro >= todo * 0.9
                && let Some(p) = self.partes.get(&c)
            {
                antes += p.area_mm2 * cresceu;
                depois += todo;
            }
        }
        let pct = 100.0 * fora / f64::max(total, 1e-9);
        let razao = if antes > 0.0 { depois / antes } else { 1.0 };
        if pct <= MUDOU && (0.8..=1.25).contains(&razao) {
            return None;
        }
        let mut l = Vec::new();
        if pct > MUDOU {
            l.push(format!("{pct:.0}% dela saiu do lugar"));
        }
        if !(0.8..=1.25).contains(&razao) {
            l.push(format!("tinha {antes:.0} mm² e agora tem {depois:.0} mm²"));
        }
        Some(format!(
            "a superfície mudou demais desde que ganhou nome: {}",
            l.join(", ")
        ))
    }
}

/// Parte menor do que isto se junta com a vizinha, em mm².
fn menor(total: f64, rigor: f64) -> f64 {
    total * 0.0002 / rigor
}

fn cortar(
    t: &Terreno,
    peca: usize,
    onde: &[bool],
    total: f64,
    rigor: f64,
) -> Result<Vec<u32>, String> {
    let a = Ajuste {
        menor: menor(total, rigor),
        total,
        corte: 0.02 / rigor.sqrt(),
    };
    let lado = t.retalho() / rigor.sqrt().min(3.0);
    Ok(dividir(
        &t.peles[peca],
        &t.arvores()[peca],
        onde,
        t.tinta(peca)?,
        lado,
        a,
    ))
}

/// Medidas de cada parte; a superfície nova fica de fora. A parede, que custa caro, só das que `vale` escolhe.
fn medir_partes(
    t: &Terreno,
    rotulos: &Rotulos,
    vale: &dyn Fn(u32) -> bool,
) -> Result<BTreeMap<u32, Parte>, String> {
    /// Quantas medidas de parede bastam para uma parte.
    const PROVAS: usize = 60;
    let mut partes: BTreeMap<u32, Parte> = BTreeMap::new();
    for (i, r) in rotulos.iter().enumerate() {
        let (pele, cores) = (&t.peles[i], &t.cores()?[i]);
        let mut soma: BTreeMap<u32, (DVec3, DVec3, Vec<u32>)> = BTreeMap::new();
        for f in 0..r.len() as u32 {
            let c = r[f as usize];
            if c == NOVA {
                continue;
            }
            let (mm, centro) = (pele.area(f), pele.centro(f));
            let p = partes.entry(c).or_insert_with(|| Parte {
                peca: t.cena.objetos[i].nome.clone(),
                area_mm2: 0.0,
                centro: [0.0; 3],
                minimo: [f64::INFINITY; 3],
                maximo: [f64::NEG_INFINITY; 3],
                cor: None,
                parede_mm: 0.0,
                lados: [0.0; 2],
                vizinhas: BTreeMap::new(),
            });
            p.area_mm2 += mm;
            p.lados[usize::from(centro.x > t.meio)] += mm;
            for q in pele.cantos(f) {
                p.minimo = DVec3::from(p.minimo).min(q).to_array();
                p.maximo = DVec3::from(p.maximo).max(q).to_array();
            }
            for (g, lado) in pele.vizinhas(f) {
                if r[g as usize] != c && r[g as usize] != NOVA {
                    *p.vizinhas.entry(r[g as usize]).or_default() += lado;
                }
            }
            let s = soma.entry(c).or_default();
            s.0 += centro * mm;
            s.1 += cores.get(f as usize).copied().unwrap_or_default() * mm;
            s.2.push(f);
        }
        for (c, (centro, cor, faces)) in soma {
            let Some(p) = partes.get_mut(&c) else {
                continue;
            };
            let mm = p.area_mm2.max(1e-12);
            p.centro = if p.area_mm2 > 0.0 {
                (centro / mm).to_array()
            } else {
                ((DVec3::from(p.minimo) + DVec3::from(p.maximo)) / 2.0).to_array()
            };
            p.cor = (!cores.is_empty()).then(|| em_rgb(cor / mm));
            if vale(c) {
                let provas = faces.iter().step_by(faces.len().div_ceil(PROVAS));
                let mut l: Vec<f64> = provas
                    .filter_map(|&f| {
                        let n = pele.normal(f);
                        let b = t.arvores()[i].raio(pele.centro(f) - n * 1e-3, -n, 60.0)?;
                        Some(b.distancia)
                    })
                    .collect();
                let meio = crate::superficie::percentil(&mut l, 50.0).unwrap_or(0.0);
                p.parede_mm = (meio * 100.0).round() / 100.0;
            }
        }
    }
    Ok(partes)
}
