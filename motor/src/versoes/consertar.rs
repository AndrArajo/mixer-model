//! Consertar problemas da lista, medir de novo e repetir. Conserto que cria problema novo, ou
//! que não resolve, volta sozinho; o que pede decisão de gente fica na lista.

use crate::{
    Cena,
    analise::Relatorio,
    imprimir::{Achado, plano},
    plano::Plano,
    problemas::{Lista, Problema},
    sessao::{Resultado, Sessao},
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Depois de tantas medições da figura inteira, para e diz o que ficou sem tentar.
const CONTAS: usize = 16;

/// O que consertar.
#[derive(Clone, Debug, PartialEq)]
pub enum Quais {
    /// Todos os que o motor pode consertar sem mudar o que se vê.
    Seguros,
    Codigos(Vec<String>),
}

/// Mede a figura do jeito que quem chama mede: com as regras e os detectores dele.
pub trait Medidor {
    /// `antes` é a figura e a medição de onde se partiu: peça igual não precisa de conta nova.
    fn medir(&self, antes: (&Cena, &Relatorio), cena: &Cena) -> Result<Relatorio, String>;
    /// Os problemas do que se mediu.
    fn achados(&self, r: &Relatorio) -> Result<Vec<Achado>, String>;
}

/// O que um pedido de conserto deu.
#[derive(Clone, Debug)]
pub struct Conserto {
    /// Sumiram, com o que resolveu cada um.
    pub feitos: Vec<Problema>,
    /// Diminuíram, mas continuam na lista.
    pub parte: Vec<Problema>,
    /// Não deu, e por quê.
    pub recusados: Vec<(Problema, String)>,
    /// Aviso que apareceu no lugar de um problema que impedia.
    pub novos: Vec<Problema>,
    /// Ficaram sem tentar: a conta passaria do limite.
    pub faltou_tentar: Vec<Problema>,
    /// Como a figura ficou.
    pub lista: Lista,
    pub relatorio: Relatorio,
    /// Quantas vezes a figura foi medida.
    pub medidas: usize,
    /// O último passo, para mostrar o que mudou.
    pub passos: Vec<Resultado>,
}

/// Onde o conserto está: a figura é a da sessão.
struct Estado {
    lista: Lista,
    relatorio: Relatorio,
}

/// Um conserto que passou na conferência e na medição.
struct Certo {
    resultado: Resultado,
    plano: Plano,
    estado: Estado,
}

/// A operação de um conserto feita por um plug-in, no lugar da do motor.
pub type Troca<'a> = &'a dyn Fn(&Achado) -> Result<Option<Value>, String>;

/// Conserta e deixa os passos na sessão, sem gravar versão.
pub fn consertar(
    s: &mut Sessao,
    m: &dyn Medidor,
    (relatorio, lista): (Relatorio, Lista),
    quais: &Quais,
    troca: Troca,
) -> Result<Conserto, String> {
    let comeco = lista.clone();
    if let Quais::Codigos(l) = quais {
        for c in l {
            let p = lista.achar(c)?;
            if operacao(&p.achado, troca)?.is_none() {
                return Err(format!(
                    "{} não tem conserto automático: {}",
                    p.codigo, p.achado.como
                ));
            }
        }
    }
    let mut agora = Estado { lista, relatorio };
    let mut recusados: BTreeMap<String, String> = BTreeMap::new();
    let (mut medidas, mut passos, mut novos) = (0, Vec::new(), BTreeSet::new());
    let quer = |lista: &Lista, recusados: &BTreeMap<String, String>| -> Vec<String> {
        let pedido = |p: &&Problema| match quais {
            Quais::Seguros => p.achado.seguro,
            Quais::Codigos(l) => l.iter().any(|c| c.trim().to_uppercase() == p.codigo),
        };
        let l = lista.itens.iter().filter(pedido);
        let l = l.filter(|p| !recusados.contains_key(&p.codigo));
        l.map(|p| p.codigo.clone()).collect()
    };
    let mut faltou = Vec::new();
    'voltas: loop {
        let todos = quer(&agora.lista, &recusados);
        if todos.is_empty() {
            break;
        }
        // Todos juntos, que é uma medição só. Se não passa, cada metade por sua vez: quem está
        // atrapalhando se acha sem tentar um por um.
        let (mut grupos, mut andou) = (vec![todos], false);
        while let Some(g) = grupos.pop() {
            let da_vez: Vec<Problema> = (agora.lista.itens.iter())
                .filter(|p| g.contains(&p.codigo))
                .cloned()
                .collect();
            if da_vez.is_empty() {
                continue;
            }
            if medidas >= CONTAS {
                faltou = quer(&agora.lista, &recusados);
                break 'voltas;
            }
            match tentar(s, m, &agora, &da_vez, troca, &mut medidas) {
                Ok(c) => {
                    let l = c.estado.lista.novos(&agora.lista).into_iter();
                    novos.extend(l.map(|p| p.codigo.clone()));
                    passos.push(s.ficar(c.resultado, &c.plano)?);
                    agora = c.estado;
                    andou = true;
                }
                Err(e) if da_vez.len() == 1 => {
                    recusados.insert(da_vez[0].codigo.clone(), e);
                }
                Err(_) => {
                    let (a, b) = g.split_at(g.len() / 2);
                    grupos.extend([b.to_vec(), a.to_vec()]);
                }
            }
        }
        if !andou {
            break;
        }
    }
    let fim = &agora.lista;
    let ha = |c: &String| fim.itens.iter().any(|p| p.codigo == *c);
    let (mut feitos, mut parte) = (Vec::new(), Vec::new());
    for p in &comeco.itens {
        if !ha(&p.codigo) {
            feitos.push(p.clone());
        } else if fim.melhorou(p) {
            parte.push(p.clone());
        }
    }
    let da_lista = |c: &String| fim.itens.iter().find(|p| p.codigo == *c).cloned();
    Ok(Conserto {
        feitos,
        parte,
        novos: novos.iter().filter_map(da_lista).collect(),
        faltou_tentar: faltou.iter().filter_map(da_lista).collect(),
        recusados: (recusados.into_iter())
            .filter_map(|(c, e)| Some((da_lista(&c)?, e)))
            .collect(),
        lista: agora.lista,
        relatorio: agora.relatorio,
        medidas,
        passos,
    })
}

fn operacao(a: &Achado, troca: Troca) -> Result<Option<Value>, String> {
    Ok(troca(a)?.or_else(|| a.conserto.clone()))
}

/// Aplica os consertos de uma vez e mede. `Err` diz por que não serviu, e nada mudou.
fn tentar(
    s: &mut Sessao,
    m: &dyn Medidor,
    agora: &Estado,
    da_vez: &[Problema],
    troca: Troca,
    medidas: &mut usize,
) -> Result<Certo, String> {
    let mut l = Vec::new();
    for p in da_vez {
        l.push(Achado {
            conserto: operacao(&p.achado, troca)?,
            ..p.achado.clone()
        });
    }
    let codigos: Vec<&str> = da_vez.iter().map(|p| p.codigo.as_str()).collect();
    let mut v = plano(&l).ok_or("não há operação para isto")?;
    v["rotulo"] = json!(format!("consertar {}", codigos.join(" ")));
    let plano = Plano::ler_com(&v, &s.trabalho.config)?;
    let r = s.tentar(&plano)?;
    let Some(nova) = &r.cena else {
        return Err(r.motivos.join("; "));
    };
    *medidas += 1;
    let relatorio = m.medir((s.cena(), &agora.relatorio), nova)?;
    let lista = &agora.lista;
    let lista = lista.seguinte(&lista.versao, &lista.perfil, m.achados(&relatorio)?);
    // Um aviso novo no lugar do que impedia de imprimir é troca boa; o contrário, nunca.
    let impedia = da_vez.iter().any(|p| p.achado.impede);
    let ruins = lista.novos(&agora.lista);
    if let Some(n) = ruins.iter().find(|n| n.achado.impede || !impedia) {
        return Err(format!("criaria outro problema: {}", n.achado.em_texto()));
    }
    if !da_vez.iter().any(|p| lista.melhorou(p)) {
        return Err("a operação passou, mas o problema continua igual".into());
    }
    Ok(Certo {
        resultado: r,
        plano,
        estado: Estado { lista, relatorio },
    })
}
