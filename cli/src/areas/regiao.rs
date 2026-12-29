//! Comando `regiao`: criar, listar e apagar áreas com nome.

use crate::{
    figura::{Figura, arquivo_de_regioes, nao_existe},
    opcoes::Opcoes,
};
use motor::regiao::{Forma, Regiao, cor_em, gravar_regioes, ler_regioes};
use std::{fs, path::Path};

const USO_REGIAO: &str = "\
uso: mixer regiao ARQUIVO                       lista e confere todas
     mixer regiao ARQUIVO criar NOME FORMA      FORMA é uma destas:
       --esfera X,Y,Z,RAIO      --caixa X0,Y0,Z0,X1,Y1,Z1      --casca X,Y,Z
       --cor R,G,B | --cor-em X,Y,Z   [--tolerancia 0.06] [--limite X,Y,Z,RAIO]
       --pontos ARQUIVO.json          [--tolerancia MM]
     mixer regiao ARQUIVO apagar NOME";

pub fn regiao(args: &[&str]) -> Result<String, String> {
    let o = Opcoes::ler(
        args,
        &[
            "esfera",
            "caixa",
            "casca",
            "cor",
            "cor-em",
            "pontos",
            "tolerancia",
            "limite",
            "peca",
            "regioes",
        ],
        &["trocar"],
    )?;
    let Some(&arquivo) = o.livres.first() else {
        return Err(USO_REGIAO.into());
    };
    let onde = arquivo_de_regioes(arquivo, o.valor("regioes"));
    let mut todas = ler_regioes(&onde)?;
    match o.livres[1..] {
        [] => {
            if todas.is_empty() {
                return Ok(format!("nenhuma região em {}", onde.display()));
            }
            let f = Figura::abrir(arquivo, None)?;
            let l: Vec<String> = todas
                .iter()
                .map(|(nome, r)| match r.achar(&f.cena) {
                    Ok(s) => {
                        let aviso = s.aviso.map(|a| format!(" · {a}")).unwrap_or_default();
                        format!(
                            "{nome}: {} vértices, {:.1} mm²{aviso}",
                            s.tamanho.vertices, s.tamanho.area_mm2
                        )
                    }
                    Err(e) => format!("{nome}: {e}"),
                })
                .collect();
            Ok(l.join("\n"))
        }
        ["criar", nome] => {
            if todas.contains_key(nome) && !o.tem("trocar") {
                return Err(format!(
                    "a região {nome} já existe; use --trocar para refazer"
                ));
            }
            let f = Figura::abrir(arquivo, None)?;
            let mut r = Regiao::nova(forma(&o, &f)?);
            if let Some(p) = o.valor("peca") {
                let achada = Figura::abrir(arquivo, Some(p))?;
                r.peca = Some(achada.cena.objetos[0].nome.clone());
            }
            let t = r.achar(&f.cena)?.tamanho;
            r.criada_com = Some(t);
            todas.insert(nome.into(), r);
            gravar_regioes(&onde, &todas)?;
            let [x, y, z] = t.centro;
            Ok(format!(
                "região {nome}: {} vértices, {:.1} mm², centro {x:.1},{y:.1},{z:.1}, guardada em {}",
                t.vertices,
                t.area_mm2,
                onde.display()
            ))
        }
        ["apagar", nome] => {
            todas
                .remove(nome)
                .ok_or_else(|| nao_existe(nome, &todas, &onde))?;
            gravar_regioes(&onde, &todas)?;
            Ok(format!("região {nome} apagada; ficaram {}", todas.len()))
        }
        _ => Err(USO_REGIAO.into()),
    }
}

fn forma(o: &Opcoes, f: &Figura) -> Result<Forma, String> {
    let tolerancia = o.numero("tolerancia")?;
    let mut formas = Vec::new();
    if let Some([x, y, z, raio]) = o.numeros("esfera")? {
        formas.push(Forma::Esfera {
            centro: [x, y, z],
            raio,
        });
    }
    if let Some([a, b, c, d, e, f]) = o.numeros("caixa")? {
        formas.push(Forma::Caixa {
            min: [a, b, c],
            max: [d, e, f],
        });
    }
    if let Some(centro) = o.numeros("casca")? {
        formas.push(Forma::Casca { centro });
    }
    let cor = match (o.numeros::<3>("cor")?, o.numeros::<3>("cor-em")?) {
        (Some(c), None) if c.iter().all(|c| (0.0..=255.0).contains(c)) => Some(c.map(|c| c as u8)),
        (None, Some(p)) => Some(cor_em(&f.cena, p.into())?),
        (None, None) => None,
        _ => {
            return Err("diga a cor com --cor R,G,B (0 a 255) ou com --cor-em, não os dois".into());
        }
    };
    if let Some(cor) = cor {
        formas.push(Forma::Cor {
            cor,
            tolerancia: tolerancia.unwrap_or(0.06),
            limite: o.numeros("limite")?.map(|[x, y, z, r]| ([x, y, z], r)),
        });
    }
    if let Some(a) = o.valor("pontos") {
        let b = fs::read(Path::new(a)).map_err(|e| format!("{a}: {e}"))?;
        // Aceita a lista pura ou o arquivo do projeto antigo.
        #[derive(serde::Deserialize)]
        #[serde(untagged)]
        enum Lista {
            Pura(Vec<[f64; 3]>),
            Antiga { pontos: Vec<[f64; 3]> },
        }
        let (Lista::Pura(pontos) | Lista::Antiga { pontos }) =
            serde_json::from_slice(&b).map_err(|e| format!("{a}: {e}"))?;
        formas.push(Forma::Pontos {
            pontos,
            tolerancia: tolerancia.unwrap_or(0.6),
        });
    }
    match <[Forma; 1]>::try_from(formas) {
        Ok([f]) => Ok(f),
        Err(_) => Err(format!("diga uma forma, e só uma\n{USO_REGIAO}")),
    }
}
