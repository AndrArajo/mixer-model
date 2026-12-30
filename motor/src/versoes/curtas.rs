//! O código curto de uma área conferida (`A3`), e a troca do que só a figura de agora sabe
//! dizer (código, ponto, número ou clique) por uma zona comum.

use crate::{
    Arvore, Cena,
    busca::Busca,
    etiquetas::{Gesto, Olho},
    guia::Guia,
    linha::Direta,
    regiao::{Regiao, Tamanho, medir, mudou},
    selecao::{Mesa, Modo},
    sessao::Sessao,
    tela::Tela,
    terreno::Terreno,
    trabalho::{Trabalho, gravar_json, ler_json},
    verbos::Recusa,
    zona::Zona,
};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

const ARQUIVO: &str = "curtas.json";
/// Mais longe do que isto da figura, em mm, o ponto foi escrito errado.
const LONGE: f64 = 1.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Curta {
    pub zona: Zona,
    /// Onde ela foi conferida.
    pub versao: String,
    pub tamanho: Tamanho,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Curtas {
    /// Quantos códigos já foram dados: nenhum volta a ser usado.
    pub dados: u32,
    pub itens: BTreeMap<u32, Curta>,
}

/// O tamanho de uma área na figura de agora.
fn tamanho(zona: &Zona, posta: &Cena, guia: &Guia) -> Result<Tamanho, String> {
    let achada = guia.seguir(zona, &[], posta)?;
    let faces = guia.faces(&achada.zona, posta)?;
    let vertices: Vec<Vec<bool>> = (posta.objetos.iter().zip(&faces))
        .map(|(o, faces)| {
            let mut v = vec![false; o.malha.posicoes.len()];
            for (t, _) in o.malha.triangulos.iter().zip(faces).filter(|x| *x.1) {
                t.iter().for_each(|&i| v[i as usize] = true);
            }
            v
        })
        .collect();
    medir(posta, &vertices).ok_or_else(|| "a área está vazia".into())
}

impl Trabalho {
    pub fn curtas(&self) -> Result<Curtas, String> {
        ler_json(&self.pasta.join(ARQUIVO))
    }

    /// O meio de uma área e até onde ela vai a partir dele, em mm.
    pub fn meio(&self, zona: &Zona, posta: &Cena) -> Result<(DVec3, f64), String> {
        let t = tamanho(zona, posta, &self.guia()?)?;
        let (a, b) = (DVec3::from(t.minimo), DVec3::from(t.maximo));
        Ok(((a + b) / 2.0, (b - a).length() / 2.0))
    }

    /// O código de uma área conferida agora. A mesma área, no mesmo lugar, fica com o que tinha.
    pub fn encurtar(&self, zona: &Zona, versao: &str, posta: &Cena) -> Result<u32, String> {
        let mut l = self.curtas()?;
        let nova = Curta {
            zona: zona.clone(),
            versao: versao.into(),
            tamanho: tamanho(zona, posta, &self.guia()?)?,
        };
        let mesma = |c: &Curta| c.zona == *zona && mudou(&c.tamanho, &nova.tamanho).is_none();
        if let Some((n, _)) = l.itens.iter().find(|x| mesma(x.1)) {
            return Ok(*n);
        }
        l.dados += 1;
        l.itens.insert(l.dados, nova);
        gravar_json(&self.pasta.join(ARQUIVO), &l)?;
        Ok(l.dados)
    }
}

/// A zona que uma área direta é na figura de agora, e o que dizer dela. O erro de dentro é a
/// recusa.
pub(super) fn resolver(s: &Sessao, d: &Direta) -> Result<Result<(Zona, String), Recusa>, String> {
    let posta = s.cena().toda_no_lugar();
    let guia = s.trabalho.guia()?;
    Ok(match d {
        Direta::Curta(n) => codigo(&s.trabalho.curtas()?, *n, &posta, &guia),
        Direta::Ponto { modo, em } => no_ponto(&posta, &guia, *modo, *em),
        Direta::Numero { modo, qual, de } => match de {
            Some(v) if *v != s.lugar() => Err(Recusa {
                motivo: format!(
                    "o número {qual} foi lido na {v}, e a figura agora é {}: ele pode ser outro",
                    s.lugar()
                ),
                saidas: vec!["dizer o lugar dele: `em ponto x,y,z`".into()],
            }),
            _ => numero(&posta, &guia, *modo, *qual),
        },
        Direta::Clique { em, imagem } => clique(&posta, &guia, *em, imagem),
    })
}

fn codigo(l: &Curtas, n: u32, posta: &Cena, guia: &Guia) -> Result<(Zona, String), Recusa> {
    let Some(c) = l.itens.get(&n) else {
        let ha: Vec<String> = l.itens.keys().map(|n| format!("A{n}")).collect();
        return Err(match ha.is_empty() {
            true => "nenhuma área tem código ainda: confira uma com `area`".to_owned(),
            false => format!("não há A{n}. Existem: {}", ha.join(", ")),
        }
        .into());
    };
    let agora = tamanho(&c.zona, posta, guia)?;
    if let Some(m) = mudou(&c.tamanho, &agora) {
        return Err(Recusa {
            motivo: format!("A{n} foi conferida na {} e não vale mais: {m}", c.versao),
            saidas: vec!["conferir a área de novo e usar o código novo".into()],
        });
    }
    Ok((
        c.zona.clone(),
        format!("A{n} é a área conferida na {}", c.versao),
    ))
}

/// Em que parte com nome o ponto fica, para a resposta dizer o que vai mudar.
fn da_parte(posta: &Cena, guia: &Guia, p: DVec3) -> String {
    let Some(mapa) = &guia.mapa else {
        return String::new();
    };
    let perto = posta.objetos.iter().enumerate().filter_map(|(i, o)| {
        let a = Arvore::nova(&o.malha).mais_perto(p, LONGE)?;
        Some((i, a))
    });
    let Some((i, a)) = perto.min_by(|x, y| x.1.distancia.total_cmp(&y.1.distancia)) else {
        return String::new();
    };
    let rotulo = mapa.achar(&Terreno::novo(posta)).rotulos[i][a.face as usize];
    format!(
        "; muda a parte {}",
        mapa.chamar(rotulo).trim_start_matches("parte ")
    )
}

/// A zona de uma escolha feita por conta, sem dar nome a ela.
fn zona_de(r: Regiao) -> Zona {
    Zona::Forma(r.forma)
}

fn no_ponto(posta: &Cena, guia: &Guia, modo: Modo, em: [f64; 3]) -> Result<(Zona, String), Recusa> {
    let mesa = Mesa::nova(posta, modo);
    let e = mesa.no_ponto(em.into())?;
    let achado = mesa.meios(&e)[0];
    let longe = achado.distance(DVec3::from(em));
    let [x, y, z] = achado.to_array().map(|v| (v * 100.0).round() / 100.0);
    if longe > LONGE {
        return Err(Recusa {
            motivo: format!("não há nada nesse ponto: o mais perto fica a {longe:.1} mm dele"),
            saidas: vec![format!("usar o mais perto: `em ponto {x},{y},{z}`")],
        });
    }
    let nota = format!(
        "o ponto pegou o que fica em {x},{y},{z}, a {longe:.2} mm{}",
        da_parte(posta, guia, achado)
    );
    Ok((zona_de(mesa.guardar(&e, 1.0)?), nota))
}

fn numero(posta: &Cena, guia: &Guia, modo: Modo, qual: usize) -> Result<(Zona, String), Recusa> {
    let mesa = Mesa::nova(posta, modo);
    let mut e = mesa.nada();
    let com: Vec<usize> = (0..e.len()).filter(|&i| qual < e[i].len()).collect();
    for &i in &com {
        e[i][qual] = true;
    }
    let meios = mesa.meios(&e);
    let lugar = |k: usize| {
        let [x, y, z] = meios[k].to_array().map(|v| (v * 100.0).round() / 100.0);
        format!("{x},{y},{z}")
    };
    match com[..] {
        [] => Err(format!("não há o número {qual} nesta figura").into()),
        [_] => {
            let nota = format!(
                "o número {qual} fica em {}{}",
                lugar(0),
                da_parte(posta, guia, meios[0])
            );
            Ok((zona_de(mesa.guardar(&e, 1.0)?), nota))
        }
        // Cada peça conta do zero.
        _ => Err(Recusa {
            motivo: format!("{} peças têm o número {qual}", com.len()),
            saidas: (com.iter().enumerate())
                .map(|(k, &i)| {
                    let nome = &posta.objetos[i].nome;
                    format!("o de {nome}: `em ponto {}`", lugar(k))
                })
                .collect(),
        }),
    }
}

fn clique(
    posta: &Cena,
    guia: &Guia,
    [x, y]: [f64; 2],
    imagem: &str,
) -> Result<(Zona, String), Recusa> {
    let tela = Tela::ler(Path::new(imagem))?;
    let fora = || format!("{x},{y} não está em nenhuma vista de {imagem}");
    let (j, x, y) = tela.janela_em(x, y).ok_or_else(fora)?;
    let t = Terreno::novo(posta);
    let achadas = guia.mapa.as_ref().map(|m| m.achar(&t));
    let b = Busca {
        t: &t,
        mapa: guia.mapa.as_ref().zip(achadas.as_ref()),
        regioes: &guia.regioes,
    };
    let olho = Olho {
        camera: &j.camera,
        corte: j.corte.as_ref(),
        pecas: &j.pecas,
    };
    let p = Gesto::Clique([x, y]).pedido(&b, &olho);
    let p = p.map_err(|e| e.to_string())?;
    let nota = format!("o clique pegou {p}");
    Ok((Zona::Area(p), nota))
}
