//! O pacote `fisica` dos insumos, o que o pedido prende, empurra ou derruba, e a resposta
//! com um valor por vértice. A conta de esforço é do plug-in.

use crate::{
    Camera, Cena, arquivos,
    desenho::{Desenhista, Pedido, Pintura},
    encaixe::Conferir,
    fisica::fisica,
    guia::Guia,
    mapas::cores_de_valores,
    perfil::Perfil,
    trabalho::gravar_json,
    zona::Zona,
};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::{collections::BTreeMap, fs, path::Path};

/// O que prende a figura e o que age nela, sempre por área com nome.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Cargas {
    /// Áreas que não se mexem.
    pub fixas: Vec<String>,
    pub forcas: Vec<Forca>,
    pub queda: Option<Queda>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Forca {
    pub area: String,
    /// A força inteira na área, nos eixos da cena.
    pub newtons: [f64; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Queda {
    /// A área que bate no chão.
    pub area: String,
    pub altura_mm: f64,
}

/// O lugar em que o plug-in achou o pior valor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pior {
    pub peca: String,
    pub ponto: [f64; 3],
    pub valor: f64,
}

impl Cargas {
    pub fn vazias(&self) -> bool {
        *self == Self::default()
    }

    fn conferir(&self) -> Result<(), String> {
        let l = self.forcas.iter().flat_map(|f| f.newtons);
        if l.chain(self.queda.iter().map(|q| q.altura_mm))
            .any(|x| !x.is_finite())
        {
            return Err("força e altura precisam ser números".into());
        }
        if let Some(q) = self.queda.as_ref().filter(|q| q.altura_mm <= 0.0) {
            return Err(format!(
                "queda de {} mm: a altura é maior que zero",
                q.altura_mm
            ));
        }
        Ok(())
    }

    /// As áreas viram vértices de cada peça, com os números do PLY dela.
    fn em_vertices(&self, cena: &Cena, guia: &Guia) -> Result<Value, String> {
        self.conferir()?;
        let area = |nome: &str| -> Result<Value, String> {
            if nome.trim().is_empty() || nome.trim_start().starts_with('{') {
                return Err("a área fixa, da força ou da queda vai pelo nome".into());
            }
            let z = guia.trocar(&Zona::Area(nome.into()), cena)?;
            let s = z.marcar(cena, &guia.regioes)?;
            let mut l = Map::new();
            for (o, v) in cena.objetos.iter().zip(&s.vertices) {
                let n: Vec<usize> = (0..v.len()).filter(|&i| v[i]).collect();
                if !n.is_empty() {
                    l.insert(o.nome.clone(), json!(n));
                }
            }
            Ok(json!({"area": nome, "vertices": l}))
        };
        let fixas: Result<Vec<Value>, String> = self.fixas.iter().map(|n| area(n)).collect();
        let forcas = self.forcas.iter().map(|f| {
            let mut v = area(&f.area)?;
            v["newtons"] = json!(f.newtons);
            Ok(v)
        });
        let forcas: Result<Vec<Value>, String> = forcas.collect();
        let queda = self.queda.as_ref().map(|q| {
            let mut v = area(&q.area)?;
            v["altura_mm"] = json!(q.altura_mm);
            Ok::<_, String>(v)
        });
        Ok(json!({"fixas": fixas?, "forcas": forcas?, "queda": queda.transpose()?}))
    }
}

/// Escreve `fisica.json`, um PLY por peça e, se houver, `cargas.json`. Devolve os nomes.
pub fn empacotar_fisica(
    cena: &Cena,
    perfil: &Perfil,
    c: &Conferir,
    cargas: Option<(&Cargas, &Guia)>,
    pasta: &Path,
) -> Result<Vec<String>, String> {
    let vista = cena.clone().no_lugar();
    let f = fisica(&vista, perfil, c)?;
    // Área errada não deixa pacote pela metade.
    let cargas = cargas.filter(|c| !c.0.vazias());
    let cargas = cargas.map(|(c, g)| c.em_vertices(&vista, g)).transpose()?;
    fs::create_dir_all(pasta).map_err(|e| format!("{}: {e}", pasta.display()))?;
    let mut feitos = Vec::new();
    let mut v = json!(f);
    for (i, o) in vista.objetos.iter().enumerate() {
        let nome = format!("fisica_{i:02}.ply");
        arquivos::gravar(&Cena::de(&*o.nome, o.malha.clone()), &pasta.join(&nome))?;
        v["pecas"][i]["arquivo"] = json!(nome);
        feitos.push(nome);
    }
    let m = &perfil.material;
    v["unidades"] = json!({
        "comprimento": "mm", "area": "mm²", "volume": "mm³", "massa": "g", "forca": "N",
        "inercia": "g·mm²", "resistencia": "MPa",
    });
    v["material"] = json!({
        "nome": m.nome,
        "densidade_g_cm3": perfil.com_fonte("densidade_g_cm3", perfil.densidade_g_cm3),
        "preenchimento": perfil.com_fonte("infill", perfil.infill),
        "resistencia_mpa": perfil.com_fonte("resistencia_mpa", m.resistencia_mpa),
        "resistencia_entre_camadas_mpa":
            perfil.com_fonte("resistencia_entre_camadas_mpa", m.resistencia_entre_camadas_mpa),
        "rigidez_mpa": perfil.com_fonte("rigidez_mpa", m.rigidez_mpa),
    });
    v["nota"] = json!("a massa conta parede e preenchimento, e vai espalhada por igual no volume");
    gravar_json(&pasta.join("fisica.json"), &v)?;
    feitos.push("fisica.json".into());
    if let Some(l) = cargas {
        gravar_json(&pasta.join("cargas.json"), &l)?;
        feitos.push("cargas.json".into());
    }
    Ok(feitos)
}

/// Confere os valores por vértice que o plug-in deixou e os pinta na figura, de frente e de
/// costas. Devolve os nomes das imagens.
pub fn pintar_valores(
    cena: &Cena,
    arquivo: &Path,
    unidade: &str,
    pasta: &Path,
) -> Result<Vec<String>, String> {
    let vista = cena.clone().no_lugar();
    let erro = |e: String| format!("valores: {e}");
    let b = fs::read(arquivo).map_err(|e| erro(e.to_string()))?;
    let l: BTreeMap<String, Vec<Option<f32>>> =
        serde_json::from_slice(&b).map_err(|e| erro(e.to_string()))?;
    if let Some(n) = l
        .keys()
        .find(|n| !vista.objetos.iter().any(|o| o.nome == **n))
    {
        return Err(erro(format!("não há a peça {n}")));
    }
    let mut valores: Vec<Vec<f32>> = Vec::new();
    for o in &vista.objetos {
        let n = o.malha.posicoes.len();
        let v = l.get(&o.nome).cloned().unwrap_or_else(|| vec![None; n]);
        if v.len() != n {
            return Err(erro(format!(
                "{} tem {n} vértices, e vieram {} valores",
                o.nome,
                v.len()
            )));
        }
        valores.push(v.into_iter().map(|x| x.unwrap_or(f32::NAN)).collect());
    }
    let certos = || valores.iter().flatten().filter(|v| v.is_finite());
    let de = certos().fold(f32::INFINITY, |a, b| a.min(*b));
    let ate = certos().fold(f32::NEG_INFINITY, |a, b| a.max(*b));
    if de > ate {
        return Err(erro("nenhum número".into()));
    }
    let cores = valores.iter().map(|v| cores_de_valores(v, de, ate));
    let pedido = Pedido {
        pintura: Pintura::Mapa(cores.collect()),
        grade: false,
        ..Pedido::default()
    };
    let d = Desenhista::novo(&vista, &pedido)?;
    let mut feitos = Vec::new();
    for nome in ["frente", "costas"] {
        let mut camera = Camera::da_vista(nome, DVec3::ZERO)?;
        camera.enquadrar(&vista, 700, 700, None);
        let titulo = format!("azul {de:.3} a vermelho {ate:.3} {unidade}");
        let t = d.desenhar(&camera, &pedido, &titulo)?;
        let nome = format!("mapa_{nome}.png");
        t.gravar(&pasta.join(&nome))?;
        feitos.push(nome);
    }
    Ok(feitos)
}
