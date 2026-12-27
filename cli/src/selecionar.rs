//! Comando `selecionar`: escolher vértices, arestas ou faces à mão e guardar o grupo.

use crate::{
    area::{Aberta, gravar_vistas},
    figura::arquivo_de_regioes,
    opcoes::Opcoes,
    trabalho::uso,
    ver::cameras,
};
use motor::{
    busca::Busca,
    etiquetas::destacar,
    regiao::{Forma, gravar_regioes},
    selecao::{Fora, Mesa, Modo, PASSOS},
    tela::Tela,
    terreno::{Area, Terreno},
};
use std::{fmt::Write as _, path::Path};

pub fn selecionar(args: &[&str]) -> Result<String, String> {
    let o = Opcoes::ler(
        args,
        &["modo", "na", "guardar", "peso", "imagem", "vistas", "lado"],
        &["atravessar", "trocar", "somar"],
    )?;
    let [alvo, passos @ ..] = &o.livres[..] else {
        return uso(&format!(
            "selecionar ALVO PASSO... [--modo vertice|aresta|face] [--na IMAGEM.png] [--atravessar] \
             [--guardar GRUPO [--peso 0..1] [--somar | --trocar]] [--imagem ARQ.png]\n     \
             passos: {PASSOS}"
        ));
    };
    if passos.is_empty() {
        return Err(format!("diga o que selecionar: {PASSOS}"));
    }
    let modo = o.valor("modo").map_or(Ok(Modo::Face), Modo::ler)?;
    let peso: f64 = o.numero("peso")?.unwrap_or(1.0);
    if !(0.0..=1.0).contains(&peso) {
        return Err("--peso vai de 0 a 1".into());
    }
    let tela = o.valor("na").map(|a| Tela::ler(Path::new(a))).transpose()?;
    let f = Aberta::abrir(alvo)?;
    let cena = &f.figura.cena;
    let por_palavras = |pedido: &str| -> Result<Vec<Vec<bool>>, String> {
        let t = Terreno::novo(cena);
        let (m, a) = f.mapa(&t, false)?;
        let b = Busca {
            t: &t,
            mapa: Some((&m, &a)),
            regioes: &f.regioes,
        };
        let (area, _) = b.pedir(pedido).map_err(String::from)?;
        Ok(dos_cantos(cena, &area))
    };
    let mesa = Mesa::nova(cena, modo);
    let fora = Fora {
        tela: tela.as_ref(),
        atravessar: o.tem("atravessar"),
        regioes: &f.regioes,
        area: &por_palavras,
    };
    let mut e = mesa.nada();
    for p in passos {
        e = mesa.passo(&e, p, &fora)?;
    }
    let que = match modo {
        Modo::Vertice => "vértice(s)",
        Modo::Aresta => "aresta(s)",
        Modo::Face => "face(s)",
    };
    let n = mesa.quantas(&e);
    if n == 0 {
        return Err("nada foi escolhido".into());
    }
    let mut s = format!("{n} {que}");
    for (o, l) in cena.objetos.iter().zip(&e) {
        let n = l.iter().filter(|x| **x).count();
        if n > 0 && cena.objetos.len() > 1 {
            let _ = write!(s, ", {n} em {}", o.nome);
        }
    }
    if let Some(saida) = o.valor("imagem") {
        // A face aparece quando encosta no que foi escolhido: uma aresta não tem área.
        let v = mesa.vertices(&e);
        let area: Area = (cena.malhas().zip(&v).zip(&e))
            .map(|((m, v), e)| match modo {
                Modo::Face => e.clone(),
                _ => {
                    let encosta = |t: &[u32; 3]| t.iter().any(|&i| v[i as usize]);
                    m.triangulos.iter().map(encosta).collect()
                }
            })
            .collect();
        let l = destacar(cena, &area, &cameras(&o, &f.figura)?, &f.figura.arquivo)?;
        let _ = write!(s, "\n{}", gravar_vistas(&l, 3, saida)?);
    }
    if let Some(nome) = o.valor("guardar") {
        let mut r = mesa.guardar(&e, peso)?;
        let mut todas = f.regioes.clone();
        match todas.get(nome) {
            Some(velha) if o.tem("somar") => {
                let (
                    Forma::Grupo { modo: a, grupo: g },
                    Forma::Grupo {
                        modo: b,
                        grupo: novo,
                    },
                ) = (&velha.forma, &mut r.forma)
                else {
                    return Err(format!("{nome} é uma área, e não um grupo: use outro nome"));
                };
                if a != b || velha.peca != r.peca {
                    return Err(format!("{nome} é de outro modo ou de outra peça"));
                }
                let mut junto = g.clone();
                junto.juntar(*a, novo);
                *novo = junto;
                r.criada_com = Some(r.achar(cena)?.tamanho);
            }
            Some(_) if !o.tem("trocar") => {
                return Err(format!(
                    "{nome} já existe: use --somar para juntar ou --trocar para refazer"
                ));
            }
            _ => {}
        }
        todas.insert(nome.into(), r);
        let onde = arquivo_de_regioes(&f.figura.arquivo, None);
        gravar_regioes(&onde, &todas)?;
        let _ = write!(
            s,
            "\ngrupo {nome} guardado, peso {peso}: use em \"zona\" ou --area"
        );
    }
    Ok(s)
}

/// Os vértices das faces de uma área, por peça.
fn dos_cantos(cena: &motor::Cena, area: &Area) -> Vec<Vec<bool>> {
    let l = cena.malhas().zip(area).map(|(m, faces)| {
        let mut v = vec![false; m.posicoes.len()];
        for (t, _) in m.triangulos.iter().zip(faces).filter(|x| *x.1) {
            t.iter().for_each(|&i| v[i as usize] = true);
        }
        v
    });
    l.collect()
}
