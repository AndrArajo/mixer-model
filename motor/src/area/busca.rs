//! Acha na figura a área que o pedido descreve.

use crate::{
    Cena,
    area::{
        amostras::Achadas,
        cor::{nome, oklab},
        frase::{Ajuste, Filtro, No, Opcao, Para, Parada, Pergunta, Vocabulario, escolha, ler, mm},
        lado::Lado,
        mapa::{Mapa, NOVA},
        pele::Faces,
        terreno::{Area, Lugar, Terreno, misturar},
    },
    ponto_no_triangulo,
    regiao::{JUNTAS, Regioes, Tamanho},
};
use glam::DVec3;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Farelo de área menor do que isto, em mm², é ruído de cor ou de parede.
const FARELO: f64 = 0.6;

/// Onde procurar: a figura, o mapa dela e as regiões guardadas.
pub struct Busca<'a, 'c> {
    pub t: &'a Terreno<'c>,
    /// O mapa e de que parte é cada face da figura aberta.
    pub mapa: Option<(&'a Mapa, &'a Achadas)>,
    pub regioes: &'a Regioes,
}

/// "14,2 × 13 × 20,1 mm".
pub(crate) fn medidas(t: &Tamanho) -> String {
    let l = [0, 1, 2].map(|i| mm(((t.maximo[i] - t.minimo[i]) * 10.0).round() / 10.0));
    format!("{} mm", l.join(" × "))
}

impl<'a, 'c> Busca<'a, 'c> {
    pub fn cena(&self) -> &'c Cena {
        self.t.cena
    }

    pub fn vocabulario(&self) -> Vocabulario {
        let nomes = |m: &Mapa| {
            let l = m.nomes.keys();
            l.map(|n| (n.clone(), m.lado_do_nome(n))).collect()
        };
        Vocabulario {
            nomes: self.mapa.map_or(vec![], |m| nomes(m.0)),
            pecas: self.t.cena.objetos.iter().map(|o| o.nome.clone()).collect(),
            regioes: self.regioes.keys().cloned().collect(),
        }
    }

    /// A área que o pedido descreve, e como ele foi entendido.
    pub fn pedir(&self, texto: &str) -> Result<(Area, No), Parada> {
        let (texto, opcao) = escolha(texto);
        let feito = self.tentar(texto);
        match (feito, opcao) {
            (Ok(_), Some(n)) => {
                Err(format!("\"{texto}\" não deixou dúvida: tire a opção {n}").into())
            }
            (Err(Parada::Pergunta(p)), Some(n)) => {
                let quantas = p.opcoes.len();
                let o = n.checked_sub(1).and_then(|n| p.opcoes.get(n));
                let o = o.ok_or(format!("não há opção {n}: são {quantas}"))?;
                self.tentar(&o.pedido)
            }
            (Err(Parada::Pergunta(mut p)), None) => {
                for o in &mut p.opcoes {
                    o.nota = self.nota(&o.pedido);
                }
                Err(Parada::Pergunta(p))
            }
            (r, _) => r,
        }
    }

    /// A parte que o texto diz: o número dela ou uma descrição que pega exatamente uma.
    pub fn uma_parte(&self, texto: &str) -> Result<u32, Parada> {
        let (m, achadas) = self.com_mapa()?;
        if let Ok(n) = texto.trim().parse() {
            return Ok(m.existe(n)?);
        }
        let nao = |e: &str| format!("{texto} não é o número nem o nome de uma parte: {e}");
        let (area, no) = self.pedir(texto).map_err(|e| match e {
            Parada::Erro(e) => Parada::Erro(nao(&e)),
            p => p,
        })?;
        // Quantas faces a figura tem de cada parte e quantas delas o pedido pega.
        let mut faces: BTreeMap<u32, [usize; 2]> = BTreeMap::new();
        for (area, r) in area.iter().zip(&achadas.rotulos) {
            for (&dentro, &c) in area.iter().zip(r) {
                let n = faces.entry(c).or_default();
                n[0] += 1;
                n[1] += usize::from(dentro);
            }
        }
        faces.retain(|_, n| n[1] > 0);
        if faces.contains_key(&NOVA) {
            m.existe(NOVA).map_err(|e| nao(&e))?;
        }
        let l: Vec<u32> = faces.keys().copied().collect();
        match l[..] {
            [n] if faces[&n][0] == faces[&n][1] => Ok(n),
            [n] => Err(nao(&format!(
                "pega só um pedaço da parte {n}. Divida a parte {n} com esse pedido"
            ))
            .into()),
            _ => {
                let mm2 = |c: u32| self.t.medir(&self.das_partes(&[c].into()));
                let mut l: Vec<(u32, f64)> = l
                    .iter()
                    .map(|&c| (c, mm2(c).map_or(0.0, |t| t.area_mm2)))
                    .collect();
                l.sort_by(|a, b| b.1.total_cmp(&a.1));
                let quais: Vec<String> = l
                    .iter()
                    .take(8)
                    .map(|(c, a)| format!("{c} ({a:.0} mm²)"))
                    .collect();
                let resto = l.len().saturating_sub(8);
                let resto = if resto > 0 {
                    format!(" e mais {resto}")
                } else {
                    String::new()
                };
                Err(format!(
                    "\"{no}\" junta {} partes: {}{resto}. Diga o número de uma, ou junte todas \
                     antes com `mixer juntar`",
                    l.len(),
                    quais.join(", ")
                )
                .into())
            }
        }
    }

    /// Como [`Busca::pedir`], para um pedido sobre uma parte só.
    pub fn pedir_na_parte(&self, parte: u32, texto: &str) -> Result<(Area, No), Parada> {
        let no = ler(texto, &self.vocabulario())?.na_parte(parte);
        Ok((self.area(&no)?, no))
    }

    fn tentar(&self, texto: &str) -> Result<(Area, No), Parada> {
        let no = ler(texto, &self.vocabulario())?;
        let mut area = self.area(&no)?;
        // O objeto real só entra na área de quem o chama pelo nome.
        for (o, l) in self.t.cena.objetos.iter().zip(&mut area) {
            if o.e_real() && !no.cita(&o.nome) {
                l.fill(false);
            }
        }
        if !area.iter().flatten().any(|f| *f) {
            return Err(format!("não sobrou nada: {no}").into());
        }
        Ok((area, no))
    }

    /// O que muda de uma opção para a outra.
    fn nota(&self, pedido: &str) -> String {
        let (area, t) = match self.tentar(pedido) {
            Ok((a, _)) => match self.t.medir(&a) {
                Some(t) => (a, t),
                None => return "não pega nada".into(),
            },
            Err(Parada::Erro(_)) => return "não pega nada".into(),
            Err(Parada::Pergunta(_)) => return "ainda serve para mais de uma área".into(),
        };
        format!(
            "{}, {}, altura de {} a {} mm",
            self.t.lado(&area).nome(),
            medidas(&t),
            mm(t.minimo[2].round()),
            mm(t.maximo[2].round())
        )
    }

    /// As faces das partes pedidas.
    fn das_partes(&self, quais: &BTreeSet<u32>) -> Area {
        let Some((_, a)) = self.mapa else {
            return self.t.nada();
        };
        let l = a.rotulos.iter();
        l.map(|r| r.iter().map(|c| quais.contains(c)).collect())
            .collect()
    }

    pub(crate) fn com_mapa(&self) -> Result<(&'a Mapa, &'a Achadas), String> {
        let falta = "esta figura ainda não foi dividida em partes: rode `mixer partes`";
        self.mapa.ok_or_else(|| falta.into())
    }

    pub(crate) fn area(&self, no: &No) -> Result<Area, Parada> {
        let t = self.t;
        Ok(match no {
            No::Tudo => t.tudo(),
            No::Nome(n) => {
                let quais = self.com_mapa()?.0.do_nome(n);
                let a = self.das_partes(&quais);
                if !a.iter().flatten().any(|f| *f) {
                    return Err(format!("{n} não está mais nesta versão").into());
                }
                a
            }
            No::Parte(n) => {
                let c = self.com_mapa()?.0.existe(*n)?;
                self.das_partes(&[c].into())
            }
            No::Peca(n) => t.onde(|i, _| t.cena.objetos[i].nome == *n),
            No::Regiao(n) => {
                let r = self.regioes.get(n).ok_or(format!("não há região {n}"))?;
                let s = r.achar(t.cena)?;
                if let Some(a) = s.aviso {
                    return Err(format!("região {n}: {a}").into());
                }
                let m = |i: usize| &t.cena.objetos[i].malha.triangulos;
                t.onde(|i, f| m(i)[f as usize].iter().all(|&v| s.vertices[i][v as usize]))
            }
            No::Em(p) => {
                let achadas = self.com_mapa()?.1;
                let l = t.lugar(DVec3::from(*p))?;
                // Duas superfícies encostadas no mesmo ponto: não dá para saber qual.
                let perto = self.por_casca(DVec3::from(*p), l);
                let partes: BTreeSet<u32> = perto
                    .iter()
                    .map(|l| achadas.rotulos[l.peca][l.face as usize])
                    .collect();
                if partes.len() > 1 {
                    let l = partes.iter().map(|c| format!("parte {c}"));
                    return Err(duvida("duas superfícies se encostam neste ponto:", l));
                }
                if partes.contains(&NOVA) {
                    return Ok(self.nova_em(&perto));
                }
                self.das_partes(&partes)
            }
            No::Casca(p) => self.casca(DVec3::from(*p))?,
            No::PertoDoPonto(d, p) => {
                let l = t.lugar(DVec3::from(*p))?;
                let mut a = t.nada();
                a[l.peca] = t.peles[l.peca].em_volta(l.face, l.ponto, *d);
                a
            }
            No::PertoDe(d, n) => {
                let a = self.area(n)?;
                let maior = self.crescer(&a, *d, false)?;
                misturar(&maior, &a, |m, a| m && !a)
            }
            No::Filtra(n, f) => self.filtrar(&self.area(n)?, f)?,
            No::Soma(a, b) => misturar(&self.area(a)?, &self.area(b)?, |a, b| a || b),
            No::Tira(a, b) => misturar(&self.area(a)?, &self.area(b)?, |a, b| a && !b),
            No::Cruza(a, b) => misturar(&self.area(a)?, &self.area(b)?, |a, b| a && b),
            No::TiraFiltro(a, f) => {
                let a = self.area(a)?;
                misturar(&a, &self.filtrar(&a, f)?, |a, f| a && !f)
            }
            No::Ajusta(n, a) => self.ajustar(self.area(n)?, a)?,
        })
    }

    /// O pedaço ligado da superfície nova em cada um destes lugares.
    fn nova_em(&self, l: &[Lugar]) -> Area {
        let mut a = self.das_partes(&[NOVA].into());
        for (i, a) in a.iter_mut().enumerate() {
            let de = self.t.peles[i].pedacos(a).0;
            let l = l.iter().filter(|l| l.peca == i);
            let aqui: BTreeSet<u32> = l.map(|l| de[l.face as usize]).collect();
            a.iter_mut()
                .zip(de)
                .for_each(|(a, n)| *a = *a && aqui.contains(&n));
        }
        a
    }

    /// O ponto mais perto de `p` em cada casca que passa junto dele.
    fn por_casca(&self, p: DVec3, perto: Lugar) -> Vec<Lugar> {
        let alcance = perto.distancia + JUNTAS;
        let mut l: BTreeMap<(usize, u32), Lugar> = BTreeMap::new();
        for (peca, a) in self.t.arvores().iter().enumerate() {
            let r = DVec3::splat(alcance);
            for face in a.na_caixa(p - r, p + r) {
                let ponto = ponto_no_triangulo(p, a.cantos(face));
                let distancia = ponto.distance(p);
                let casca = self.t.cascas()[peca].0[face as usize];
                let melhor = l
                    .get(&(peca, casca))
                    .is_none_or(|x| distancia < x.distancia);
                if distancia <= alcance && melhor {
                    let novo = Lugar {
                        peca,
                        face,
                        distancia,
                        ponto,
                    };
                    l.insert((peca, casca), novo);
                }
            }
        }
        l.into_values().collect()
    }

    fn casca(&self, p: DVec3) -> Result<Area, Parada> {
        let t = self.t;
        let l = t.lugar(p)?;
        let perto = self.por_casca(p, l);
        let numero = |l: &Lugar| t.cascas()[l.peca].0[l.face as usize];
        if let [l] = perto[..] {
            let c = numero(&l);
            return Ok(t.onde(|i, f| i == l.peca && t.cascas()[i].0[f as usize] == c));
        }
        // Um ponto de cada casca em que só ela passa, para a resposta não repetir a dúvida.
        let sozinha = |l: &Lugar| -> Option<String> {
            const PROVAS: usize = 40;
            let c = numero(l);
            let da_casca = |f: &u32| t.cascas()[l.peca].0[*f as usize] == c;
            let faces: Vec<u32> = (0..t.peles[l.peca].faces() as u32)
                .filter(da_casca)
                .collect();
            let mut provas = faces.iter().step_by(faces.len().div_ceil(PROVAS));
            provas.find_map(|&f| {
                let q = t.peles[l.peca].centro(f);
                let aqui = Lugar {
                    face: f,
                    distancia: 0.0,
                    ponto: q,
                    ..*l
                };
                let texto = [q.x, q.y, q.z].map(|c| format!("{c:.3}")).join(", ");
                (self.por_casca(q, aqui).len() == 1).then(|| format!("casca em {texto}"))
            })
        };
        let opcoes: Vec<String> = perto.iter().filter_map(sozinha).collect();
        let quantas = perto.len();
        Err(duvida(
            &format!("{quantas} cascas passam a menos de 0,2 mm deste ponto:"),
            opcoes.into_iter(),
        ))
    }

    fn filtrar(&self, area: &Area, f: &Filtro) -> Result<Area, String> {
        let t = self.t;
        let mut a = match f {
            Filtro::Lado(l) => return Ok(self.do_lado(area, *l)),
            Filtro::Altura([de, ate]) => {
                let vale = |i: usize, f| (*de..*ate).contains(&t.peles[i].centro(f).z);
                return Ok(t.onde(|i, f| area[i][f as usize] && vale(i, f)));
            }
            Filtro::Fatia(n, para) => return Ok(self.fatia(area, *n, *para)),
            Filtro::Direcao(para) => {
                let v = DVec3::from(para.vetor());
                // De cima e de baixo é só o que olha mesmo para lá; frente e costas
                // dividem a figura inteira entre as duas.
                let minimo = if v.z == 0.0 { 0.0 } else { 0.5 };
                let n = t.lisas();
                let a = t.onde(|i, f| area[i][f as usize] && n[i][f as usize].dot(v) > minimo);
                let mm2 = t.medir(area).map_or(0.0, |t| t.area_mm2);
                return Ok(self.limpar(a, area, (mm2 * 0.01).max(FARELO)));
            }
            Filtro::Cor(quer) => {
                self.pintadas(&format!("achar {quer}"))?;
                let c = t.cores()?;
                let cor =
                    |i: usize, f: u32| c[i].get(f as usize).is_some_and(|c| nome(*c) == *quer);
                let a = t.onde(|i, f| area[i][f as usize] && cor(i, f));
                if !a.iter().flatten().any(|f| *f) {
                    let tem = self.cores_de(area)?.join(", ");
                    return Err(format!("não há {quer} aqui. As cores são: {tem}"));
                }
                a
            }
            Filtro::CorExata(c) => {
                self.pintadas("achar uma cor")?;
                self.da_cor(area, oklab(c.map(|c| f32::from(c) / 255.0)))?
            }
            Filtro::CorEm(p) => {
                self.pintadas("achar uma cor")?;
                let l = t.lugar(DVec3::from(*p))?;
                let c = t.cores()?[l.peca].get(l.face as usize);
                let c = c.ok_or(format!(
                    "a peça {} não tem cor",
                    t.cena.objetos[l.peca].nome
                ))?;
                self.da_cor(area, *c)?
            }
            Filtro::Parede([de, ate]) => {
                let e = t.paredes(area);
                t.onde(|i, f| area[i][f as usize] && (*de..*ate).contains(&e[i][f as usize]))
            }
            Filtro::Defeito(d) => {
                let a = t.defeito(*d);
                let a = misturar(area, &a, |a, d| a && d);
                if !a.iter().flatten().any(|f| *f) {
                    return Err(format!("não há {f} aqui: nada para pegar"));
                }
                return Ok(a);
            }
        };
        a = self.limpar(a, area, FARELO);
        Ok(a)
    }

    fn pintadas(&self, para: &str) -> Result<(), String> {
        if self.t.cores()?.iter().all(Vec::is_empty) {
            return Err(format!("não dá para {para}: esta figura não tem cor"));
        }
        Ok(())
    }

    /// Os nomes das cores da área, da que mais aparece para a que menos.
    fn cores_de(&self, area: &Area) -> Result<Vec<&'static str>, String> {
        let mut mm2: BTreeMap<&str, f64> = BTreeMap::new();
        for (i, c) in self.t.cores()?.iter().enumerate() {
            for (f, c) in c.iter().enumerate().filter(|x| area[i][x.0]) {
                *mm2.entry(nome(*c)).or_default() += self.t.peles[i].area(f as u32);
            }
        }
        let mut l: Vec<_> = mm2.into_iter().collect();
        l.sort_by(|a, b| b.1.total_cmp(&a.1));
        Ok(l.into_iter().map(|x| x.0).collect())
    }

    fn da_cor(&self, area: &Area, alvo: DVec3) -> Result<Area, String> {
        /// Diferença de tom aceita. Claro e escuro da mesma cor contam metade: a
        /// sombra pintada não vira outra cor.
        const PERTO: f64 = 0.055;
        let cores = self.t.cores()?;
        let perto = |c: &DVec3| {
            let d = *c - alvo;
            DVec3::new(d.x * 0.5, d.y, d.z).length() <= PERTO
        };
        let vale = |i: usize, f: u32| cores[i].get(f as usize).is_some_and(perto);
        Ok(self.t.onde(|i, f| area[i][f as usize] && vale(i, f)))
    }

    fn limpar(&self, mut a: Area, onde: &Area, minimo: f64) -> Area {
        for ((p, a), onde) in self.t.peles.iter().zip(&mut a).zip(onde) {
            p.limpar(a, onde, minimo);
        }
        a
    }

    /// O que está num lado da figura. Um pedaço que está quase todo dele fica
    /// inteiro; o que atravessa o meio é cortado ali.
    fn do_lado(&self, area: &Area, quer: Lado) -> Area {
        let l = self.t.peles.iter().zip(area);
        l.map(|(p, area)| {
            let (de, tamanho) = p.pedacos(area);
            let mut mm = vec![[0.0; 2]; tamanho.len()];
            let esquerda = |f: usize| p.centro(f as u32).x > self.t.meio;
            for f in (0..area.len()).filter(|&f| area[f]) {
                mm[de[f] as usize][usize::from(esquerda(f))] += p.area(f as u32);
            }
            let lados: Vec<Lado> = mm.into_iter().map(Lado::da_divisao).collect();
            let vale = |f: usize| match lados[de[f] as usize] {
                Lado::Meio => esquerda(f) == (quer == Lado::Esquerda),
                l => l == quer,
            };
            (0..area.len()).map(|f| area[f] && vale(f)).collect()
        })
        .collect()
    }

    /// Metade, terço ou quarto do tamanho da área, a partir de um lado dela.
    fn fatia(&self, area: &Area, n: u32, para: Para) -> Area {
        let v = DVec3::from(para.vetor());
        let Some(t) = self.t.medir(area) else {
            return area.clone();
        };
        let (a, b) = (DVec3::from(t.minimo).dot(v), DVec3::from(t.maximo).dot(v));
        let (menos, mais) = (a.min(b), a.max(b));
        let corte = mais - (mais - menos) / f64::from(n);
        let vale = |i: usize, f| self.t.peles[i].centro(f).dot(v) >= corte;
        self.t.onde(|i, f| area[i][f as usize] && vale(i, f))
    }

    /// Cresce pela superfície. Com `costura`, não passa da borda natural da parte
    /// em que está.
    fn crescer(&self, area: &Area, d: f64, costura: bool) -> Result<Area, String> {
        let donas = if costura {
            self.donas(area)?
        } else {
            BTreeSet::new()
        };
        let l = self.t.peles.iter().zip(area).enumerate();
        Ok(l.map(|(i, (p, area))| {
            let r = self.mapa.map(|m| &m.1.rotulos[i]);
            let pode = |f: u32| !costura || r.is_some_and(|r| donas.contains(&r[f as usize]));
            p.crescer(area, d, &pode)
        })
        .collect())
    }

    /// As partes de que a área é: as que têm boa parte dela, ou que ela quase cobre.
    fn donas(&self, area: &Area) -> Result<BTreeSet<u32>, String> {
        let mut mm: HashMap<u32, [f64; 2]> = HashMap::new();
        let mut total = 0.0;
        for (i, p) in self.t.peles.iter().enumerate() {
            for (f, &c) in self.com_mapa()?.1.rotulos[i].iter().enumerate() {
                let a = p.area(f as u32);
                let x = mm.entry(c).or_default();
                x[1] += a;
                if area[i][f] {
                    x[0] += a;
                    total += a;
                }
            }
        }
        let dona = |x: &[f64; 2]| x[0] >= total * 0.4 || (x[0] > 0.0 && x[0] >= x[1] * 0.5);
        Ok(mm.into_iter().filter(|x| dona(&x.1)).map(|x| x.0).collect())
    }

    fn ajustar(&self, area: Area, a: &Ajuste) -> Result<Area, String> {
        let em_cada = |f: &dyn Fn(&crate::area::pele::Pele, &Faces) -> Faces| {
            let l = self.t.peles.iter().zip(&area);
            l.map(|(p, a)| f(p, a)).collect::<Area>()
        };
        Ok(match a {
            Ajuste::Crescer { mm, ate_a_costura } => self.crescer(&area, *mm, *ate_a_costura)?,
            Ajuste::Encolher(mm) => em_cada(&|p, a| p.encolher(a, *mm)),
            Ajuste::Alisar(mm) => em_cada(&|p, a| p.alisar_borda(a, *mm)),
            Ajuste::Costura => {
                let donas = self.das_partes(&self.donas(&area)?);
                misturar(&area, &donas, |a, d| a && d)
            }
            Ajuste::MaiorPedaco => {
                let l: Vec<_> = self
                    .t
                    .peles
                    .iter()
                    .zip(&area)
                    .map(|(p, a)| p.pedacos(a))
                    .collect();
                let todos = l.iter().enumerate().flat_map(|(i, x)| {
                    let l = x.1.iter().enumerate();
                    l.map(move |(n, mm)| (i, n as u32, *mm))
                });
                let maior = todos.max_by(|a, b| a.2.total_cmp(&b.2).then(b.1.cmp(&a.1)));
                let (peca, n, _) = maior.ok_or("a área está vazia")?;
                self.t.onde(|i, f| i == peca && l[i].0[f as usize] == n)
            }
            Ajuste::Tapar => {
                // Buraco é o que fica cercado pela área e é menor do que ela.
                let mm2 = self.t.medir(&area).map_or(0.0, |t| t.area_mm2);
                let l = self.t.peles.iter().zip(&area);
                l.map(|(p, a)| {
                    let fora: Faces = a.iter().map(|a| !a).collect();
                    let (de, tamanho) = p.pedacos(&fora);
                    let mut cercado = vec![false; tamanho.len()];
                    for f in (0..a.len()).filter(|&f| fora[f]) {
                        let c = &mut cercado[de[f] as usize];
                        *c = *c || p.vizinhas(f as u32).any(|(g, _)| a[g as usize]);
                    }
                    let tapa = |f: usize| {
                        let n = de[f] as usize;
                        cercado[n] && tamanho[n] < mm2 * 0.25
                    };
                    (0..a.len()).map(|f| a[f] || tapa(f)).collect()
                })
                .collect()
            }
        })
    }
}

fn duvida(texto: &str, opcoes: impl Iterator<Item = String>) -> Parada {
    let opcao = |pedido| Opcao {
        pedido,
        nota: String::new(),
    };
    Parada::Pergunta(Pergunta {
        texto: texto.into(),
        opcoes: opcoes.map(opcao).collect(),
    })
}
