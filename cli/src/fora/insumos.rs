//! Comando `insumos`: o pacote de uma área para um programa de fora.

use crate::{
    opcoes::Opcoes,
    plugin::pasta_nova,
    trabalho::{olhar, uso, zona},
};
use motor::{
    esforco::{Cargas, Forca, Queda, empacotar_fisica},
    insumos::{Escolha, Insumo, TODOS, empacotar},
};
use serde_json::json;
use std::path::Path;

pub fn insumos(args: &[&str]) -> Result<String, String> {
    let o = Opcoes::ler(
        args,
        &[
            "zona", "regiao", "area", "saida", "vistas", "lado", "partes", "fixa", "forca", "queda",
        ],
        &[],
    )?;
    let &[alvo] = &o.livres[..] else {
        return uso(
            "insumos NOME[/vNN] --regiao R | --zona JSON | --area \"PEDIDO\" [--saida PASTA] [--vistas frente,topo] [--lado PONTOS] [--partes recorte,textura,vistas,mapas,fisica,formula] [--fixa ÁREA] [--forca \"ÁREA=X,Y,Z\"] [--queda \"ÁREA=MM\"]",
        );
    };
    let partes: Vec<Insumo> = match o.valor("partes") {
        None => TODOS.to_vec(),
        Some(p) => p
            .split(',')
            .map(|p| serde_json::from_value(json!(p)))
            .collect::<Result<_, _>>()
            .map_err(|_| "--partes: recorte, textura, vistas, mapas, fisica e formula")?,
    };
    let cargas = cargas(&o)?;
    let fisica = partes.contains(&Insumo::Fisica);
    if !fisica && !cargas.vazias() {
        return Err("--fixa, --forca e --queda vão com --partes fisica".into());
    }
    let (t, versao) = olhar(alvo)?;
    let (guia, cena) = (t.guia()?, t.cena(&versao)?);
    let lado = o.numero("lado")?.unwrap_or(768);
    if !(64..=4000).contains(&lado) {
        return Err("--lado precisa ficar entre 64 e 4000 pontos".into());
    }
    let vistas: Vec<&str> = o
        .valor("vistas")
        .iter()
        .flat_map(|v| v.split(','))
        .collect();
    let pasta = match o.valor("saida") {
        Some(p) => p.into(),
        None => pasta_nova(&t.pasta.join("insumos"), &versao)?,
    };
    let corpo = |pasta: &Path| -> Result<usize, String> {
        let perfil = t.config.perfil(&t.ficha.perfil)?;
        let c = t.config.encaixes()?.conferir;
        let l = empacotar_fisica(&cena, &perfil, &c, Some((&cargas, &guia)), pasta)?;
        Ok(l.len())
    };
    if partes == [Insumo::Fisica] {
        let n = corpo(&pasta)?;
        return Ok(format!("{n} arquivos em {}", pasta.display()));
    }
    let zona = zona(&o)?.ok_or("diga a área com --regiao, --zona ou --area")?;
    let zona = guia.trocar(&zona, &cena)?;
    let escolha = Escolha {
        versao: &versao,
        zona: &zona,
        regioes: &guia.regioes,
        partes: &partes,
        vistas: &vistas,
        lado,
    };
    let p = empacotar(&cena, &escolha, &pasta)?;
    let mais = if fisica { corpo(&pasta)? } else { 0 };
    let m = &p.resumo["medidas"];
    let mm = |n: &str| {
        m[n].as_f64()
            .map_or("sem medida".into(), |v| format!("{v:.2} mm"))
    };
    Ok(format!(
        "{}: {} vértices, {} triângulos, {} na borda que não pode se mexer\n\
         parede mínima {}, aresta comum {}\n{} arquivos em {}",
        p.encaixe.peca,
        p.encaixe.vertices.len(),
        p.encaixe.triangulos.len(),
        p.encaixe.borda.len(),
        mm("parede_minima_mm"),
        mm("aresta_mediana_mm"),
        p.resumo["arquivos"].as_array().map_or(0, Vec::len) + 1 + mais,
        pasta.display()
    ))
}

/// O que prende e o que age na figura: `--fixa pes --forca "espada=0,0,-5" --queda "capa=800"`.
pub fn cargas(o: &Opcoes) -> Result<Cargas, String> {
    let lista = |nome: &str| -> Vec<&str> {
        let l = o.valor(nome).unwrap_or_default().split(';');
        l.map(str::trim).filter(|t| !t.is_empty()).collect()
    };
    let par = |nome: &str, t: &str, mostra: &str| {
        let (area, n) = t.rsplit_once('=').ok_or(format!("--{nome}: {mostra}"))?;
        let n: Result<Vec<f64>, _> = n.split(',').map(|n| n.trim().parse()).collect();
        let n = n.map_err(|_| format!("--{nome}: {mostra}"))?;
        Ok::<_, String>((area.trim().to_owned(), n))
    };
    let forcas = lista("forca").into_iter().map(|t| {
        const MOSTRA: &str = "\"ÁREA=X,Y,Z\", em newtons";
        let (area, n) = par("forca", t, MOSTRA)?;
        let newtons = n.try_into().map_err(|_| format!("--forca: {MOSTRA}"))?;
        Ok(Forca { area, newtons })
    });
    let queda = lista("queda").first().map(|t| {
        const MOSTRA: &str = "\"ÁREA=ALTURA\", em mm";
        let (area, n) = par("queda", t, MOSTRA)?;
        let [altura_mm] = n[..] else {
            return Err(format!("--queda: {MOSTRA}"));
        };
        Ok(Queda { area, altura_mm })
    });
    Ok(Cargas {
        fixas: lista("fixa").into_iter().map(str::to_owned).collect(),
        forcas: forcas.collect::<Result<_, String>>()?,
        queda: queda.transpose()?,
    })
}
