//! A análise completa de uma figura, peça por peça.

use crate::{
    Arvore, Cena, Malha, Mancha, Material, Objeto, Vizinhanca,
    camada::{
        Escada, ForaDaCamada, PinoFraco, apoio_errado, escadas, fora_da_camada, levar, para_a_mesa,
        pinos_em_pe,
    },
    camadas::Config,
    defeitos::{Casca, Cascas, Defeitos, Grupos, Papel, cruzamentos},
    grade::manchas,
    guia::Guia,
    impressao::{
        Apoio, Balanco, Chao, DeRosca, Espessura, ForaDaRosca, NaFace, Parede, Perfil,
        balanco_e_apoio_no, menor_na_area,
    },
    imprimir::{Achado, diagnosticar},
    primeira::Primeira,
    regra::{Forca, Regra},
    regras::{Avaliada, NaArea, SO_COM_A_ROSCA, avaliar, medida, unidade},
    zona::{Alcance, MARGEM, Zona},
};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Muda quando a conta muda, para a análise guardada não valer mais.
pub const VERSAO: u32 = 7;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Relatorio {
    pub versao: u32,
    pub perfil: String,
    pub pecas: Vec<Peca>,
    /// O que impede de imprimir.
    pub impede: Vec<String>,
    pub avisos: Vec<String>,
    /// As regras que valeram nesta conta.
    pub regras: BTreeMap<String, Regra>,
    /// Cada regra em cada peça.
    pub avaliadas: Vec<Avaliada>,
    /// O que os plug-ins escolhidos na configuração acharam.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub achados: Vec<Achado>,
    /// O que `impede` e o que `avisos` dizem, na ordem em que apareceram, cada um com código,
    /// valor, limite e lugar: para programa ler.
    #[serde(default)]
    pub problemas: Vec<Achado>,
}

/// As contrapartes de rosca de uma peça, pelo nome dela.
pub type Roscas<'a> = BTreeMap<String, Vec<DeRosca<'a>>>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Peca {
    pub nome: String,
    pub vertices: usize,
    pub triangulos: usize,
    pub minimo: [f64; 3],
    pub maximo: [f64; 3],
    pub area_mm2: f64,
    pub defeitos: Defeitos,
    pub cascas: usize,
    /// As doze maiores.
    pub maiores_cascas: Vec<Casca>,
    /// Cascas que não encostam no resto da peça nem estão dentro dela.
    pub cascas_no_ar: usize,
    /// Cascas soltas pequenas demais para imprimir.
    pub farelos: usize,
    pub faces_que_se_cruzam: usize,
    pub cruzamentos: Vec<Mancha>,
    pub parede: Parede,
    pub balanco: Balanco,
    pub apoio: Apoio,
    /// Partes avulsas de propósito, como pinos soltos.
    #[serde(default)]
    pub soltas: bool,
    /// Tamanho da peça deitada na mesa dela.
    pub deitada_mm: [f64; 3],
    /// Por que o lado da mesa guardado na peça não serve. Vazio quando serve.
    pub mesa_errada: String,
    /// Faces quase deitadas que saem em degraus.
    pub degraus: Vec<Escada>,
    pub pinos_fracos: Vec<PinoFraco>,
    /// Topos planos em altura que não é de camada inteira. Só sugestão.
    #[serde(default)]
    pub fora_da_camada: Vec<ForaDaCamada>,
    /// A camada que encosta na mesa.
    pub primeira: Primeira,
}

/// O que a imagem de problemas precisa e o relatório não guarda, por peça.
#[derive(Clone, Debug)]
pub struct Detalhe {
    /// Em cada vértice, em mm.
    pub espessura: Vec<f32>,
    /// E dentro das faces.
    pub nas_faces: Vec<NaFace>,
    /// Faces que se cruzam.
    pub cruzam: Vec<u32>,
}

impl Detalhe {
    pub fn medir(m: &crate::Malha) -> Self {
        Self::medir_ate(m, 0.0)
    }

    /// Com o cuidado de achar o ponto mais fino de cada face que possa ter menos de `limite` mm.
    pub fn medir_ate(m: &crate::Malha, limite: f64) -> Self {
        let arvore = Arvore::nova(m);
        let mut cruzam = cruzamentos(&arvore).into_flattened();
        cruzam.sort_unstable();
        cruzam.dedup();
        let cascas = Cascas::nova(&arvore);
        let e = Espessura::nova(&arvore, &cascas);
        let espessura = e.em_todos();
        Self {
            nas_faces: e.nas_faces(&espessura, limite),
            espessura,
            cruzam,
        }
    }
}

/// Com a configuração de fábrica. `cena` precisa estar com as peças no lugar
/// ([`Cena::no_lugar`]).
pub fn analisar(cena: &Cena, perfil: &str) -> Result<(Relatorio, Vec<Detalhe>), String> {
    analisar_com(cena, perfil, &Config::padrao(), &Guia::default())
}

/// Com as regras de quem configurou. O `guia` acha as áreas que elas pedem.
pub fn analisar_com(
    cena: &Cena,
    perfil: &str,
    config: &Config,
    guia: &Guia,
) -> Result<(Relatorio, Vec<Detalhe>), String> {
    analisar_com_roscas(cena, perfil, config, guia, &Roscas::new())
}

/// O mesmo, sabendo onde ficam as roscas: a parede em volta delas também é medida à parte.
pub fn analisar_com_roscas(
    cena: &Cena,
    perfil: &str,
    config: &Config,
    guia: &Guia,
    roscas: &Roscas,
) -> Result<(Relatorio, Vec<Detalhe>), String> {
    let (r, d) = contar(cena, perfil, config, guia, roscas, &|_| None)?;
    Ok((r, d.into_iter().flatten().collect()))
}

/// A análise de uma figura que mudou, sem refazer a conta das peças que continuam iguais.
/// `antes` é a figura de que ela saiu e a análise dela, com o mesmo perfil e a mesma
/// configuração.
pub fn analisar_de_novo(
    antes: (&Cena, &Relatorio),
    cena: &Cena,
    perfil: &str,
    config: &Config,
    guia: &Guia,
) -> Result<Relatorio, String> {
    let pronta = |o: &Objeto| {
        let igual = |a: &&Objeto| {
            let pose = a.nome == o.nome && a.mesa == o.mesa && a.soltas == o.soltas;
            pose && a.com_fio.is_some() == o.com_fio.is_some() && a.malha == o.malha
        };
        antes.0.objetos.iter().find(igual)?;
        antes.1.pecas.iter().find(|p| p.nome == o.nome).cloned()
    };
    Ok(contar(cena, perfil, config, guia, &Roscas::new(), &pronta)?.0)
}

/// `pronta` devolve a conta de uma peça quando ela já foi feita; essa não ganha detalhe.
fn contar(
    cena: &Cena,
    perfil: &str,
    config: &Config,
    guia: &Guia,
    roscas: &Roscas,
    pronta: &dyn Fn(&Objeto) -> Option<Peca>,
) -> Result<(Relatorio, Vec<Option<Detalhe>>), String> {
    let limites = config.perfil(perfil)?;
    let encaixes = config.encaixes()?;
    if cena.objetos.is_empty() {
        return Err("não há peça para analisar".into());
    }
    let regras = config.regras()?;
    let mut r = Relatorio {
        versao: VERSAO,
        perfil: perfil.into(),
        pecas: Vec::new(),
        impede: Vec::new(),
        avisos: Vec::new(),
        regras: regras.iter().cloned().collect(),
        avaliadas: Vec::new(),
        achados: Vec::new(),
        problemas: Vec::new(),
    };
    let mut areas = BTreeMap::new();
    for (nome, regra) in &regras {
        if regra.forca != Forca::Desligada && medida(&regra.medida)?.por_area {
            areas.insert(nome.as_str(), a_area(cena, regra, guia));
        }
    }
    for (nome, a) in &mut areas {
        // Regra que não se conseguiu medir não passa calada.
        if let Err(e) = a {
            let forca = r.regras[*nome].forca;
            let texto = format!("{nome}: não deu para medir: {e}");
            let p = Achado {
                regra: NAO_MEDIU.into(),
                problema: texto.clone(),
                ..Achado::default()
            };
            r.falar(forca, texto, p);
        }
    }
    // Medir a peça de novo sem o fio só vale a pena se alguma regra pergunta.
    let sem_fio = regras
        .iter()
        .any(|(_, r)| r.forca != Forca::Desligada && SO_COM_A_ROSCA.contains(&r.medida.as_str()));
    let mut detalhes = Vec::new();
    for o in &cena.objetos {
        let (p, mut d) = match pronta(o) {
            Some(p) => (p, None),
            None => {
                let roscas = roscas.get(&o.nome).map_or(&[][..], Vec::as_slice);
                let em_pe = encaixes.pino.em_pe_diametro_min_mm;
                let (mut p, d) = peca(o, &limites, em_pe, roscas);
                // Com a contraparte à mão vale ela, que diz também onde a rosca fica.
                if sem_fio && roscas.is_empty() {
                    p.parede.fora_da_rosca = na_lisa(o, &cena.materiais, &limites);
                }
                (p, Some(d))
            }
        };
        let varias = cena.objetos.len() > 1;
        let nome = if varias {
            format!("{}: ", p.nome)
        } else {
            String::new()
        };
        for (qual, regra) in em_ordem(&regras) {
            if regra.forca == Forca::Desligada || !vale_para(regra, &p.nome) {
                continue;
            }
            let na_area = match areas.get(qual.as_str()) {
                None => None,
                Some(Err(_)) => continue,
                Some(Ok(a)) => {
                    let d = d.get_or_insert_with(|| {
                        Detalhe::medir_ate(&o.malha, limites.parede_recomendada_mm)
                    });
                    match medir_na_area(o, d, regra, a, &limites) {
                        None => continue,
                        x => x,
                    }
                }
            };
            let a = avaliar(qual, regra, &p, &limites, na_area)?;
            for t in &a.diz {
                let onde = na_area.and_then(|x| x.onde);
                let achado = Achado {
                    peca: p.nome.clone(),
                    regra: a.regra.clone(),
                    problema: t.clone(),
                    valor: Some(a.valor),
                    limite: Some(a.limite),
                    unidade: unidade(&regra.medida).into(),
                    lugar: onde.map_or(String::new(), |c| lugar(c, p.minimo, p.maximo)),
                    centro: onde,
                    ..Achado::default()
                };
                r.falar(a.forca, format!("{nome}{t}"), achado);
            }
            r.avaliadas.push(a);
        }
        detalhes.push(d);
        r.pecas.push(p);
    }
    r.dar_lugar(&limites);
    Ok((r, detalhes))
}

/// O código da regra que não se conseguiu medir.
pub const NAO_MEDIU: &str = "nao_mediu";

/// Na ordem em que o motor conhece as medidas, para o relatório sair sempre igual.
fn em_ordem(regras: &[(String, Regra)]) -> Vec<&(String, Regra)> {
    let lugar = |r: &Regra| {
        let mut l = crate::regras::MEDIDAS.iter();
        l.position(|m| m.nome == r.medida)
    };
    let mut l: Vec<_> = regras.iter().collect();
    l.sort_by_key(|x| (lugar(&x.1), &x.0));
    l
}

fn vale_para(r: &Regra, peca: &str) -> bool {
    let serve = |n: &String| {
        peca == n
            || peca
                .strip_suffix(n.as_str())
                .is_some_and(|r| r.ends_with('.'))
    };
    r.pecas.is_empty() || r.pecas.iter().any(serve)
}

fn a_area(cena: &Cena, r: &Regra, guia: &Guia) -> Result<Alcance, String> {
    let Some(a) = &r.area else {
        return Ok(Alcance::tudo());
    };
    let achada = guia.seguir(&Zona::Area(a.clone()), &[], cena)?;
    achada.zona.achar(cena, &guia.regioes, MARGEM)
}

/// `None` quando a área não pega nada desta peça.
fn medir_na_area(
    o: &Objeto,
    d: &Detalhe,
    r: &Regra,
    a: &Alcance,
    perfil: &Perfil,
) -> Option<NaArea> {
    let m = &o.malha;
    let ponto = |p: &[f32; 3]| DVec3::from(p.map(f64::from));
    let pontos: Vec<DVec3> = m.posicoes.iter().map(ponto).collect();
    let dentro = a.dentro(&o.nome, &pontos);
    let pontos: Vec<DVec3> = d.nas_faces.iter().map(|x| ponto(&x.ponto)).collect();
    let na_area = d.nas_faces.iter().zip(a.dentro(&o.nome, &pontos));
    let na_area: Vec<&NaFace> = na_area.filter(|x| x.1).map(|x| x.0).collect();
    // A área pode ficar no meio de uma face grande, sem vértice nenhum.
    if !dentro.contains(&true) && (r.medida != "parede_mm" || na_area.is_empty()) {
        return None;
    }
    if r.medida != "balanco_mm2" {
        let fio = (r.medida == "fio_mm").then_some(r.limite);
        return Some(menor_na_area(
            m,
            &d.espessura,
            &dentro,
            &na_area,
            perfil,
            fio,
        ));
    }
    let t = para_a_mesa(m, o.mesa.as_ref());
    let limite = -perfil.overhang_graus.to_radians().cos();
    let (mut soma, mut pior) = (0.0, (0.0, None));
    for (f, v) in m.triangulos.iter().enumerate() {
        let [a, b, c] = m.cantos(f).map(DVec3::from);
        let n = t.transform_vector3((b - a).cross(c - a));
        let meio = (a + b + c) / 3.0;
        let alto = t.transform_point3(meio).z > perfil.base_tolerancia_mm;
        if v.iter().all(|&i| dentro[i as usize]) && alto && n.normalize_or_zero().z < limite {
            let area = n.length() / 2.0;
            soma += area;
            if area > pior.0 {
                pior = (area, Some(meio.to_array()));
            }
        }
    }
    Some(NaArea {
        valor: soma,
        onde: pior.1,
    })
}

impl Relatorio {
    /// Soma o que um plug-in achou. Ele vira também uma regra do critério, que passa quando
    /// nada do que ele achou impede a impressão.
    pub fn juntar(&mut self, quem: &str, l: Vec<Achado>) {
        for p in &self.pecas {
            let dela = l.iter().filter(|a| a.peca == p.nome && a.impede);
            let diz: Vec<String> = dela.map(|a| a.problema.clone()).collect();
            self.avaliadas.push(Avaliada {
                regra: quem.into(),
                peca: p.nome.clone(),
                valor: diz.len() as f64,
                limite: 0.0,
                certo: diz.is_empty(),
                forca: Forca::Impede,
                diz,
            });
        }
        for a in &l {
            let forca = if a.impede {
                Forca::Impede
            } else {
                Forca::Avisa
            };
            let texto = format!("{}: {} ({quem})", a.peca, a.problema);
            self.falar(forca, texto, a.clone());
        }
        self.achados.extend(l);
    }

    fn falar(&mut self, forca: Forca, texto: String, achado: Achado) {
        let impede = forca == Forca::Impede;
        match forca {
            Forca::Impede => self.impede.push(texto),
            Forca::Avisa => self.avisos.push(texto),
            Forca::Desligada => return,
        }
        self.problemas.push(Achado { impede, ..achado });
    }

    /// Onde fica e como se resolve cada problema: o do pior lugar, que é o primeiro que o
    /// diagnóstico dá.
    fn dar_lugar(&mut self, perfil: &Perfil) {
        let l = diagnosticar(self, perfil, 1);
        for p in &mut self.problemas {
            let igual = |a: &&Achado| a.peca == p.peca && a.regra == p.regra;
            let Some(a) = l.iter().find(igual) else {
                continue;
            };
            if p.centro.is_none() {
                p.lugar.clone_from(&a.lugar);
                p.centro = a.centro;
                p.raio_mm = a.raio_mm;
                p.tamanho_mm = a.tamanho_mm;
            }
            p.causa.clone_from(&a.causa);
            p.como.clone_from(&a.como);
            p.conserto.clone_from(&a.conserto);
            p.seguro = a.seguro;
        }
    }
}

/// A parede da peça por fórmula medida sem o fio das roscas dela: a crista acaba em nada, e não é
/// a parede. `None` quando ela não tem rosca, ou não dá para refazer: aí vale a peça com o fio.
fn na_lisa(o: &Objeto, materiais: &[Material], perfil: &Perfil) -> Option<ForaDaRosca> {
    let m = o.com_fio.as_ref()?.lisa(materiais)?;
    let arvore = Arvore::nova(&m);
    let cascas = Cascas::nova(&arvore);
    let e = Espessura::nova(&arvore, &cascas);
    let nas_faces = e.nas_faces(&e.em_todos(), perfil.parede_recomendada_mm);
    Some(ForaDaRosca::medir(&nas_faces, &[], perfil))
}

fn peca(o: &Objeto, perfil: &Perfil, em_pe: f64, roscas: &[DeRosca]) -> (Peca, Detalhe) {
    let m = &o.malha;
    let arvore = Arvore::nova(m);
    let vizinhanca = Vizinhanca::nova(m);
    let cascas = Cascas::nova(&arvore);
    let pares = cruzamentos(&arvore);
    let cruzam: BTreeSet<u32> = pares.iter().flatten().copied().collect();
    let centros: Vec<DVec3> = cruzam
        .iter()
        .map(|&f| arvore.cantos(f).iter().sum::<DVec3>() / 3.0)
        .collect();
    let espessura = Espessura::nova(&arvore, &cascas);
    let em_todos = espessura.em_todos();
    let nas_faces = espessura.nas_faces(&em_todos, perfil.parede_recomendada_mm);
    let medidas = m.medir();
    // O apoio, o balanço e os degraus são da peça como ela vai para a mesa; os lugares
    // voltam para a figura.
    let t = para_a_mesa(m, o.mesa.as_ref());
    let deitada: Malha = match &o.mesa {
        Some(_) => levar(m, &t),
        None => m.clone(),
    };
    let na_mesa = deitada.medir();
    let volta = t.inverse();
    let na_figura = |p: [f64; 3]| volta.transform_point3(DVec3::from(p)).to_array();
    let chao = match &o.mesa {
        Some(_) => Chao::Guardado,
        None => Chao::Procurar,
    };
    let (mut balanco, mut apoio) = balanco_e_apoio_no(&deitada, &cascas, perfil, chao);
    let outra;
    let mut pinos_fracos = if o.mesa.is_some() {
        outra = Arvore::nova(&deitada);
        pinos_em_pe(&outra, &vizinhanca, em_pe)
    } else {
        pinos_em_pe(&arvore, &vizinhanca, em_pe)
    };
    if o.mesa.is_some() {
        apoio.centro_de_massa = na_figura(apoio.centro_de_massa);
        for r in &mut balanco.regioes {
            r.centro = na_figura(r.centro);
        }
        for p in &mut pinos_fracos {
            p.ponta = na_figura(p.ponta);
        }
    }
    let encosta = |c: u32| {
        // Parte solta de propósito precisa encostar na mesa por conta própria.
        let chao = na_mesa.minimo[2] + perfil.base_tolerancia_mm;
        let faces = cascas.da_face.iter().zip(&deitada.triangulos);
        let mut faces = faces.filter(|x| *x.0 == c).flat_map(|x| x.1);
        o.soltas && faces.any(|&v| f64::from(deitada.posicoes[v as usize][2]) <= chao)
    };
    let (cascas_no_ar, farelos) = no_ar(&arvore, &cascas, &pares, perfil.farelo_mm3, encosta);
    let mut parede = Parede::medir_com(&espessura, &em_todos, &nas_faces, &vizinhanca, perfil);
    if !roscas.is_empty() {
        parede.fora_da_rosca = Some(ForaDaRosca::medir(&nas_faces, roscas, perfil));
    }
    let peca = Peca {
        nome: o.nome.clone(),
        vertices: m.posicoes.len(),
        triangulos: m.triangulos.len(),
        minimo: medidas.minimo,
        maximo: medidas.maximo,
        area_mm2: medidas.area,
        defeitos: Defeitos::achar(m, &vizinhanca),
        cascas: cascas.lista.len(),
        maiores_cascas: cascas.lista.iter().take(12).cloned().collect(),
        cascas_no_ar,
        farelos,
        faces_que_se_cruzam: cruzam.len(),
        cruzamentos: manchas(&centros, &vec![0.0; centros.len()], 2.0, 1),
        parede,
        balanco,
        apoio,
        soltas: o.soltas,
        deitada_mm: [0, 1, 2].map(|i| na_mesa.maximo[i] - na_mesa.minimo[i]),
        mesa_errada: o
            .mesa
            .and_then(|_| apoio_errado(&deitada, perfil, o.soltas))
            .unwrap_or_default(),
        degraus: escadas(&deitada, &vizinhanca, perfil),
        pinos_fracos,
        fora_da_camada: fora_da_camada(&deitada, perfil),
        primeira: Primeira::medir(&deitada, perfil),
    };
    let detalhe = Detalhe {
        espessura: em_todos,
        nas_faces,
        cruzam: cruzam.into_iter().collect(),
    };
    (peca, detalhe)
}

/// Cascas que ficam soltas: não se cruzam com o grupo da maior casca nem estão
/// dentro de outra. O segundo número é o das que não têm volume para imprimir.
/// `encosta` diz quais ficam soltas de propósito.
fn no_ar(
    arvore: &Arvore,
    cascas: &Cascas,
    pares: &[[u32; 2]],
    farelo: f64,
    encosta: impl Fn(u32) -> bool,
) -> (usize, usize) {
    let mut g = Grupos::novo(cascas.lista.len());
    for p in pares {
        let [a, b] = p.map(|f| cascas.da_face[f as usize]);
        g.unir(a, b);
    }
    let mut primeira = vec![None; cascas.lista.len()];
    for (f, &c) in cascas.da_face.iter().enumerate() {
        primeira[c as usize].get_or_insert(f as u32);
    }
    let principal = g.raiz(0);
    let mut solto = vec![true; cascas.lista.len()];
    for c in 0..cascas.lista.len() as u32 {
        let dentro = || {
            primeira[c as usize].is_some_and(|f| {
                let p = arvore.cantos(f)[0];
                arvore.voltas_de(p, |f| cascas.da_face[f as usize] != c) > 0
            })
        };
        let raiz = g.raiz(c);
        // Basta uma casca do grupo encostar para o grupo inteiro estar preso.
        if raiz == principal
            || cascas.lista[c as usize].papel == Papel::Vazio
            || dentro()
            || encosta(c)
        {
            solto[raiz as usize] = false;
        }
    }
    let soltas = (0..cascas.lista.len() as u32).filter(|&c| solto[g.raiz(c) as usize]);
    let (farelos, no_ar): (Vec<_>, Vec<_>) =
        soltas.partition(|&c| cascas.lista[c as usize].volume.abs() < farelo);
    (no_ar.len(), farelos.len())
}

/// Onde fica o ponto, em palavras. O lado é sempre o da figura.
pub fn lugar(p: [f64; 3], minimo: [f64; 3], maximo: [f64; 3]) -> String {
    let t = [0, 1, 2].map(|i| (p[i] - minimo[i]) / (maximo[i] - minimo[i]).max(1e-9));
    let lado = match t[0] {
        x if x < 0.38 => ", direita da figura",
        x if x > 0.62 => ", esquerda da figura",
        _ => "",
    };
    let frente = match t[1] {
        y if y < 0.38 => ", frente",
        y if y > 0.62 => ", costas",
        _ => "",
    };
    format!("{:.0}% da altura{lado}{frente}", t[2] * 100.0)
}
