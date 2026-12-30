//! Escreve o arquivo da figura de volta. Lido de novo, dá o mesmo.

use super::{Exige, Figura, Forca, Pede, Valor};
use crate::{
    linha::{Lugar, escrever_lugar},
    medida::Fonte,
};
use serde_json::json;

/// `em "capa" onde parede < 1`, sem os dois-pontos.
pub(super) fn lugar(l: &Lugar) -> String {
    escrever_lugar(l).trim_end_matches(": ").into()
}

fn forca(f: Forca) -> &'static str {
    match f {
        Forca::Obrigatoria => "",
        Forca::Desejavel => " desejável",
    }
}

/// A área vai depois do primeiro valor.
fn valores(l: &[Exige], onde: &str) -> String {
    let um = |(i, e): (usize, &Exige)| {
        let onde = if i == 0 { onde } else { "" };
        format!("{} {}{onde}{}", e.sinal.escrito(), e.valor, forca(e.forca))
    };
    l.iter().enumerate().map(um).collect::<Vec<_>>().join(", ")
}

pub(super) fn pede(p: &Pede) -> String {
    let t = |a: &String| json!(a).to_string();
    match p {
        Pede::Medida {
            campo,
            lugar: l,
            exige,
        } => {
            let onde = format!(" {}", lugar(l));
            match &exige[..] {
                [] => format!("{}{onde}", campo.nome),
                l => format!("{} {}", campo.nome, valores(l, &onde)),
            }
        }
        Pede::Folga {
            entre: [a, b],
            exige,
        } => {
            let v = valores(exige, "");
            format!("folga entre {} e {} {v}", t(a), t(b))
                .trim_end()
                .into()
        }
        Pede::Encosta {
            areas: [a, b],
            forca: f,
        } => {
            format!("{} encosta em {}{}", t(a), t(b), forca(*f))
        }
        Pede::Igual {
            areas: [a, b],
            cor,
            forca: f,
        } => {
            let cor = if *cor { " com cor" } else { "" };
            format!("{} igual a {}{cor}{}", t(a), t(b), forca(*f))
        }
        Pede::Alinhado {
            areas: [a, b],
            eixo,
            forca: f,
        } => {
            format!("{} alinhado com {} em {eixo}{}", t(a), t(b), forca(*f))
        }
        Pede::NaoMexer(a) => format!("não mexer em {}", t(a)),
    }
}

fn nome(n: &str) -> String {
    let simples = n.chars().all(|c| c.is_alphanumeric() || c == '_')
        && n.starts_with(|c: char| c.is_alphabetic());
    if simples {
        n.into()
    } else {
        json!(n).to_string()
    }
}

fn valor(n: &str, v: &Valor) -> String {
    let fonte = match v.fonte {
        Fonte::Medida => "medida",
        Fonte::Foto => "foto",
        Fonte::Pesquisa => "pesquisa",
        Fonte::Estimada | Fonte::Calculada => "estimada",
    };
    let mut t = format!("{} = {} mm, {fonte}", nome(n), v.conta);
    for (tem, diz) in [(v.confirmada, ", confirmada"), (v.encaixe, ", encaixe")] {
        if tem {
            t += diz;
        }
    }
    if !v.nota.is_empty() {
        t += &format!(", {}", json!(v.nota));
    }
    t
}

pub(super) fn escrever(f: &Figura, origem: bool) -> String {
    let de = |t: String, de: &Option<String>| match de {
        Some(d) if origem => format!("{t}   # de {d}"),
        _ => t,
    };
    let lista = |l: &[String]| l.iter().map(|n| nome(n)).collect::<Vec<_>>().join(", ");
    let areas = |l: &[String]| {
        l.iter()
            .map(|a| json!(a).to_string())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut blocos: Vec<(&str, Vec<String>)> = Vec::new();
    let medidas = f.medidas.iter().map(|(n, v)| de(valor(n, v), &v.de));
    blocos.push(("medidas", medidas.collect()));
    let mut regras: Vec<String> = Vec::new();
    for r in &f.regras {
        let faz = r.faz.as_ref().map_or(String::new(), |a| format!(": {a}"));
        regras.push(de(format!("{}{faz}", pede(&r.pede)), &r.de));
    }
    if !origem {
        regras.extend(f.tirar.iter().map(|p| format!("tirar {}", pede(p))));
    }
    blocos.push(("regras", regras));
    let l = &f.limites;
    let mut t = Vec::new();
    t.extend(l.mover_mm.map(|n| format!("mover até {n} mm")));
    t.extend(l.volume_pct.map(|n| format!("volume até {n}%")));
    t.extend(l.triangulos_pct.map(|n| format!("triângulos até {n}%")));
    if !l.so_em.is_empty() {
        t.push(format!("só em {}", areas(&l.so_em)));
    }
    t.extend(l.tentativas.map(|n| format!("tentativas {n}")));
    t.extend(l.segundos.map(|n| format!("tempo {n} s")));
    t.extend(
        l.aceitar
            .iter()
            .map(|(k, v)| format!("aceitar {k} {}", json!(v))),
    );
    if !l.perguntar.is_empty() {
        t.push(format!("perguntar {}", lista(&l.perguntar)));
    }
    blocos.push(("limites", t));
    let e = &f.entrega;
    let mut t = Vec::new();
    if !e.arquivos.is_empty() {
        t.push(format!("arquivos {}", e.arquivos.join(", ")));
    }
    t.extend(e.separadas.map(|s| {
        if s {
            "separadas".into()
        } else {
            "juntas".into()
        }
    }));
    t.extend(e.perfil.as_ref().map(|p| format!("perfil {}", nome(p))));
    t.extend(e.bico_mm.map(|n| format!("bico {n} mm")));
    t.extend(e.camada_mm.map(|n| format!("camada {n} mm")));
    t.extend(e.altura_mm.map(|n| format!("altura {n} mm")));
    t.extend(e.pecas.map(|n| format!("peças {n}")));
    t.extend(e.triangulos.map(|n| format!("triângulos até {n}")));
    if !e.conferir.is_empty() {
        t.push(format!("conferir {}", lista(&e.conferir)));
    }
    blocos.push(("entrega", t));
    let mut s = String::new();
    if !f.usa.is_empty() && !origem {
        s += &format!("usa {}\n", lista(&f.usa));
    }
    for (nome, l) in blocos.iter().filter(|b| !b.1.is_empty()) {
        if !s.is_empty() {
            s.push('\n');
        }
        s += &format!("{nome}:\n");
        l.iter().for_each(|x| s += &format!("  {x}\n"));
    }
    s
}
