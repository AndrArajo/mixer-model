//! 3MF: um zip com um XML dentro. Cada peça sai separada e com a cor do material.

use super::{byte, para_srgb};
use crate::{Cena, Material, perfil::Perfil};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Seek, Write},
};
use zip::{ZipWriter, write::SimpleFileOptions};

/// O que vai dentro do 3MF além das peças.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extras {
    /// Caminho lá dentro e conteúdo, sem mexer em nada.
    pub arquivos: BTreeMap<String, String>,
    /// Um texto para quem abre o arquivo.
    pub descricao: String,
}

/// O bloco `extra` do perfil, para quem lê o 3MF depois.
pub const EXTRA: &str = "Metadata/mixer_extra.json";

impl Extras {
    /// A configuração do fatiador inteira e o bloco `extra`, como estão no perfil.
    pub fn do_perfil(p: &Perfil, cuidados: &[String]) -> Self {
        let texto = |v: &Value| match v {
            Value::String(t) => t.clone(),
            v => serde_json::to_string_pretty(v).unwrap_or_default(),
        };
        let l = p.fatiador.iter().map(|(n, v)| (n.clone(), texto(v)));
        let mut arquivos: BTreeMap<String, String> = l.collect();
        if !p.extra.is_empty() {
            let v = Value::Object(p.extra.clone());
            arquivos.insert(EXTRA.into(), texto(&v));
        }
        Self {
            arquivos,
            descricao: cuidados.join("\n"),
        }
    }

    /// O nome serve dentro do zip e não toma o lugar de uma parte do 3MF?
    fn conferir(&self) -> Result<(), String> {
        for n in self.arquivos.keys() {
            let ruim = n.is_empty()
                || n.starts_with('/')
                || n.contains(['\\', '"', '<', '&'])
                || n.split('/').any(|p| p.is_empty() || p == "..")
                || !n.contains('.')
                || ["[Content_Types].xml", "_rels/.rels", "3D/3dmodel.model"].contains(&n.as_str());
            if ruim {
                return Err(format!(
                    "fatiador: {n:?} não serve de nome dentro do 3MF. Exemplo: \
                     Metadata/Slic3r_PE.config"
                ));
            }
        }
        Ok(())
    }
}

const TIPOS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/>"#;
const LIGACOES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel0" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>"#;
/// Número da lista de cores. As peças vêm depois dele.
const CORES: usize = 1;

pub fn gravar(cena: &Cena, w: &mut (impl Write + Seek), x: &Extras) -> io::Result<()> {
    x.conferir().map_err(io::Error::other)?;
    let mut zip = ZipWriter::new(w);
    let opcoes = SimpleFileOptions::default();
    let fim = |n: &String| n.rsplit('.').next().unwrap_or_default().to_lowercase();
    let extensoes: BTreeSet<String> = x.arquivos.keys().map(fim).collect();
    let mut tipos = TIPOS.to_owned();
    for e in extensoes
        .iter()
        .filter(|e| !["rels", "model"].contains(&e.as_str()))
    {
        let tipo = match e.as_str() {
            "json" => "application/json",
            "xml" => "text/xml",
            _ => "text/plain",
        };
        tipos += &format!(r#"<Default Extension="{e}" ContentType="{tipo}"/>"#);
    }
    tipos += "</Types>";
    let extras = x.arquivos.iter().map(|(n, t)| (n.as_str(), t.as_str()));
    let partes = [
        ("[Content_Types].xml", tipos.as_str()),
        ("_rels/.rels", LIGACOES),
    ];
    for (nome, texto) in partes.into_iter().chain(extras) {
        zip.start_file(nome, opcoes)?;
        zip.write_all(texto.as_bytes())?;
    }
    zip.start_file("3D/3dmodel.model", opcoes)?;
    let mut xml = io::BufWriter::with_capacity(1 << 20, &mut zip);
    modelo(cena, &mut xml, &x.descricao)?;
    xml.flush()?;
    drop(xml);
    zip.finish()?;
    Ok(())
}

fn modelo(cena: &Cena, w: &mut impl Write, descricao: &str) -> io::Result<()> {
    w.write_all(
        br#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
<metadata name="Application">Mixer Model</metadata>
"#,
    )?;
    if !descricao.is_empty() {
        let l: Vec<String> = descricao.lines().map(limpo).collect();
        writeln!(
            w,
            r#"<metadata name="Description">{}</metadata>"#,
            l.join("\n")
        )?;
    }
    writeln!(w, "<resources>")?;
    if !cena.materiais.is_empty() {
        writeln!(w, r#"<basematerials id="{CORES}">"#)?;
        for m in &cena.materiais {
            writeln!(
                w,
                r#"<base name="{}" displaycolor="{}"/>"#,
                limpo(&m.nome),
                cor(m)
            )?;
        }
        writeln!(w, "</basematerials>")?;
    }
    let mut itens = Vec::new();
    for (i, o) in cena.objetos.iter().enumerate() {
        let m = cena.malha_no_lugar(i);
        if m.triangulos.is_empty() {
            continue;
        }
        let id = CORES + 1 + i;
        itens.push(id);
        // A cor da peça é a do primeiro triângulo; só os diferentes repetem a sua.
        let principal = m.material.first().copied().unwrap_or(0);
        write!(
            w,
            r#"<object id="{id}" type="model" name="{}""#,
            limpo(&o.nome)
        )?;
        if !cena.materiais.is_empty() {
            write!(w, r#" pid="{CORES}" pindex="{principal}""#)?;
        }
        writeln!(w, "><mesh><vertices>")?;
        for [x, y, z] in &m.posicoes {
            writeln!(w, r#"<vertex x="{x}" y="{y}" z="{z}"/>"#)?;
        }
        writeln!(w, "</vertices><triangles>")?;
        for (f, [a, b, c]) in m.triangulos.iter().enumerate() {
            write!(w, r#"<triangle v1="{a}" v2="{b}" v3="{c}""#)?;
            match m.material.get(f) {
                Some(&p) if p != principal => writeln!(w, r#" pid="{CORES}" p1="{p}"/>"#)?,
                _ => writeln!(w, "/>")?,
            }
        }
        writeln!(w, "</triangles></mesh></object>")?;
    }
    writeln!(w, "</resources>\n<build>")?;
    for id in itens {
        writeln!(w, r#"<item objectid="{id}"/>"#)?;
    }
    writeln!(w, "</build>\n</model>")
}

fn cor(m: &Material) -> String {
    let [r, g, b, a] = m.cor.map(f64::from);
    let [r, g, b] = [r, g, b].map(|c| byte(para_srgb(c)));
    format!("#{r:02X}{g:02X}{b:02X}{:02X}", byte(a))
}

/// Nome seguro para ir dentro de um atributo XML.
fn limpo(nome: &str) -> String {
    nome.chars()
        .filter(|c| !c.is_control())
        .map(|c| match c {
            '&' => "&amp;".into(),
            '<' => "&lt;".into(),
            '>' => "&gt;".into(),
            '"' => "&quot;".into(),
            c => c.to_string(),
        })
        .collect()
}
