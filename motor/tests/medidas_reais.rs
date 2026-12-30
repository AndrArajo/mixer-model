//! Prova da etapa 2: as medidas do motor contra as do projeto antigo, nas figuras
//! reais. São modelos de cliente e ficam só na máquina do André: sem eles, os testes
//! daqui passam sem conferir nada.

use motor::{
    analise::{Peca, analisar},
    caso::abrir_versao,
    superficie::rugosidade,
};
use rayon::prelude::*;
use serde_json::Value;
use std::path::PathBuf;

fn casos() -> PathBuf {
    [env!("CARGO_MANIFEST_DIR"), "..", "casos"].iter().collect()
}

/// Dos pontos medidos nos mesmos triângulos, quantos % ficam a até 0,05 mm do
/// antigo, e quantos foram medidos.
fn espessura_igual(nome: &str, i: usize, nova: &[f32]) -> Option<(f64, usize)> {
    let arquivo = casos().join(format!("referencia/{nome}_{i}.mesmos_triangulos"));
    let b = std::fs::read(arquivo).ok()?;
    let (antiga, _) = b.as_chunks::<4>();
    assert_eq!(antiga.len(), nova.len());
    let (mut iguais, mut n) = (0, 0);
    for (a, b) in antiga.iter().map(|b| f32::from_le_bytes(*b)).zip(nova) {
        if a != -1.0 {
            n += 1;
            // Os dois sem medida (mais de 25 mm) também é igual.
            iguais += usize::from(a == *b || (a - b).abs() <= 0.05);
        }
    }
    Some((100.0 * iguais as f64 / n as f64, n))
}

/// O que ficou diferente do relatório antigo; `None` se não há o que comparar.
fn comparar(nome: &str) -> Option<Vec<String>> {
    let b = std::fs::read(casos().join(format!("referencia/{nome}.json"))).ok()?;
    let antigo: Value = serde_json::from_slice(&b).unwrap();
    let cena = abrir_versao(&casos().join("versoes").join(nome)).unwrap();
    // As peças do relatório antigo, visíveis ou não, sem mexer no lugar.
    let nomes: Vec<String> = cena.objetos.iter().map(|o| o.nome.clone()).collect();
    let (r, detalhes) = analisar(&cena, antigo["perfil"].as_str().unwrap()).unwrap();
    let mut erros = Vec::new();
    for a in antigo["objetos"].as_array().unwrap() {
        let i = nomes.iter().position(|n| a["objeto"] == **n).unwrap();
        let p: &Peca = &r.pecas[i];
        let d = &p.defeitos;
        let mut perto = |o_que: &str, novo: usize, velho: &Value, folga: u64| {
            if velho
                .as_u64()
                .is_none_or(|v| v.abs_diff(novo as u64) > folga)
            {
                erros.push(format!("{nome} {}: {o_que} {novo}, antes {velho}", p.nome));
            }
        };
        perto("furos", d.furos.len(), &a["buracos"], 0);
        perto("cascas", p.cascas, &a["cascas"], 0);
        // Três versões abertas do sololeving diferem em até 6, com os mesmos furos.
        perto(
            "arestas de borda",
            d.arestas_de_borda,
            &a["arestas_borda"],
            6,
        );
        perto(
            "arestas viradas",
            d.arestas_viradas,
            &a["arestas_orientacao_inconsistente"],
            0,
        );
        perto(
            "faces sem área",
            d.faces_sem_area,
            &a["faces_degeneradas"],
            0,
        );
        // O antigo só chamava de solta a casca fora da caixa em volta da maior, e não
        // via duas soltas que se tocam. O motor acha essas e mais algumas.
        let soltas = a["cascas_flutuantes"].as_u64().unwrap() as usize;
        if p.cascas_no_ar + p.farelos < soltas {
            erros.push(format!("{nome} {}: faltam cascas no ar", p.nome));
        }
        let e = &a["espessura"];
        // Acima de 300 mil vértices o antigo sorteava, e podia não ver a mais fina.
        let sorteou = p.vertices > 300_000;
        // Folha dobrada com centenas de arestas de 3 faces não tem dentro e fora: ali
        // os dois métodos chutam. É a base das v205 a v212 do sololeving.
        let quebrada = d.arestas_ramificadas > 100;
        let folga = if quebrada { 1.1 } else { 0.2 };
        for (o_que, novo, velho, folga) in [
            (
                "% fina",
                p.parede.abaixo_do_minimo_pct,
                &e["pct_abaixo_minimo"],
                folga,
            ),
            (
                "% abaixo do recomendado",
                p.parede.abaixo_do_recomendado_pct,
                &e["pct_abaixo_recomendado"],
                folga,
            ),
            (
                "menor parede",
                p.parede.minima_mm.unwrap_or(0.0),
                &e["minima_mm"],
                0.05,
            ),
        ] {
            let velho = velho.as_f64().unwrap_or(0.0);
            let menor_que_o_sorteado = sorteou && o_que == "menor parede" && novo < velho;
            if (novo - velho).abs() > folga && !menor_que_o_sorteado {
                erros.push(format!(
                    "{nome} {}: {o_que} {novo:.3}, antes {velho}",
                    p.nome
                ));
            }
        }
        match espessura_igual(nome, i, &detalhes[i].espessura) {
            Some((pct, n)) => {
                println!(
                    "{nome} {}: espessura igual em {pct:.2}% de {n} pontos",
                    p.nome
                );
                if pct < if quebrada { 95.0 } else { 99.4 } {
                    erros.push(format!(
                        "{nome} {}: espessura igual em só {pct:.2}%",
                        p.nome
                    ));
                }
            }
            None => println!("{nome} {}: sem espessura ponto a ponto", p.nome),
        }
    }
    // Rugosidade nas áreas em que o antigo achou triângulos.
    for (area, a) in antigo["rugosidade"].as_object().into_iter().flatten() {
        let n = a["triangulos"].as_u64().unwrap_or(0) as usize;
        if n == 0 {
            continue;
        }
        let numero = |v: &Value| v.as_f64().unwrap_or(f64::NAN);
        let c = [0, 1, 2].map(|i| numero(&a["area"]["centro"][i]));
        let raio = numero(&a["area"]["raio"]);
        let achada = cena
            .objetos
            .iter()
            .map(|o| rugosidade(&o.malha, c.into(), raio))
            .find(|r| r.triangulos.abs_diff(n) * 200 <= n);
        let Some(r) = achada else {
            erros.push(format!("{nome} {area}: nenhuma peça com {n} triângulos"));
            continue;
        };
        let altura = &a["listras_altura"];
        for (o_que, novo, velho, folga) in [
            (
                "aresta",
                r.aresta_mediana_mm,
                &a["aresta_mediana_mm"],
                0.002,
            ),
            ("listras p50", r.listras_p50, &a["listras_p50_graus"], 0.3),
            ("listras p95", r.listras_p95, &a["listras_p95_graus"], 1.5),
            (
                "relevo p95",
                r.altura_p95_mm,
                &altura["altura_p95_mm"],
                0.001,
            ),
        ] {
            let (novo, velho) = (novo.unwrap_or(f64::NAN), numero(velho));
            println!("{nome} {area}: {o_que} {novo:.4}, antes {velho}");
            let igual = (novo - velho).abs() <= folga; // falso também se faltar um dos dois
            if !igual {
                erros.push(format!("{nome} {area}: {o_que} {novo:.4}, antes {velho}"));
            }
        }
    }
    Some(erros)
}

fn conferir(nome: &str) {
    if let Some(erros) = comparar(nome) {
        assert!(erros.is_empty(), "\n{}", erros.join("\n"));
    }
}

#[test]
fn a_eudes47_v06_mede_como_no_projeto_antigo() {
    conferir("eudes47_v06");
}

#[test]
fn a_sololeving_v215_mede_como_no_projeto_antigo() {
    conferir("sololeving_v215");
}

/// Tem rosto e mãos medidos na rugosidade.
#[test]
fn a_sololeving_v182_mede_como_no_projeto_antigo() {
    conferir("sololeving_v182");
}

/// Todas as versões com relatório antigo. Demora uns minutos: roda só com
/// `cargo test --test medidas_reais -- --ignored --nocapture`.
#[test]
#[ignore = "demora uns minutos"]
fn todas_as_versoes() {
    let Ok(pasta) = std::fs::read_dir(casos().join("referencia")) else {
        return;
    };
    let mut nomes: Vec<String> = pasta
        .filter_map(|f| {
            Some(
                f.unwrap()
                    .file_name()
                    .to_str()?
                    .strip_suffix(".json")?
                    .to_string(),
            )
        })
        .collect();
    nomes.sort();
    // Duas ou três versões por vez: boa parte da conta de cada uma é em fila.
    let erros: Vec<Vec<String>> = nomes
        .par_iter()
        .with_max_len(1)
        .filter_map(|n| comparar(n))
        .collect();
    let erros = erros.concat();
    println!("{} versões, {} diferenças", nomes.len(), erros.len());
    assert!(erros.is_empty(), "\n{}", erros.join("\n"));
}
