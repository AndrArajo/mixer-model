//! 3MF: um zip com um XML dentro. Cada peça sai separada e com a cor do material.

use super::{byte, para_srgb};
use crate::{Cena, Material};
use std::io::{self, Seek, Write};
use zip::{ZipWriter, write::SimpleFileOptions};

const TIPOS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>"#;
const LIGACOES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel0" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>"#;
/// Número da lista de cores. As peças vêm depois dele.
const CORES: usize = 1;

pub fn gravar(cena: &Cena, w: &mut (impl Write + Seek)) -> io::Result<()> {
    let mut zip = ZipWriter::new(w);
    let opcoes = SimpleFileOptions::default();
    for (nome, texto) in [("[Content_Types].xml", TIPOS), ("_rels/.rels", LIGACOES)] {
        zip.start_file(nome, opcoes)?;
        zip.write_all(texto.as_bytes())?;
    }
    zip.start_file("3D/3dmodel.model", opcoes)?;
    let mut xml = io::BufWriter::with_capacity(1 << 20, &mut zip);
    modelo(cena, &mut xml)?;
    xml.flush()?;
    drop(xml);
    zip.finish()?;
    Ok(())
}

fn modelo(cena: &Cena, w: &mut impl Write) -> io::Result<()> {
    w.write_all(
        br#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
<metadata name="Application">Mixer Model</metadata>
<resources>
"#,
    )?;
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
