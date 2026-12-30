//! Os pedidos da peça por fórmula: construir, trocar uma medida, esculpir só a casca e
//! contornar uma área da figura.

use super::{
    simples::{Em, a_peca, simples},
    verbos::{Mesa, Montado, Recusa, Simples},
};
use crate::{
    camadas::parecido,
    formula::{Cota, Curva, Faz, Num, Passo, mudar::unidade, na_pele::assentar},
    zona::Zona,
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// A forma pronta de um pedido curto.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Molde {
    Caixa,
    Cilindro,
    Furo,
    Cone,
    Esfera,
    Anel,
    Rosca,
    Texto,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Construir {
    /// O nome da peça nova. Com `parte`, a peça que já existe e recebe a parte: serve a figura.
    pub peca: String,
    /// O nome da parte que entra numa peça que já existe, como pino ou furo.
    pub parte: Option<String>,
    /// O que a parte faz: une, tira ou cruza. Sem dizer, une; o furo tira.
    pub faz: Option<Faz>,
    /// A forma. Para mais de uma, ou para contorno, escreva `passos`.
    pub forma: Option<Molde>,
    /// Cada medida é um número em mm, ou uma conta com o nome de outra: "tubo + 2 * folga(pino)".
    pub diametro: Option<Num>,
    /// Altura, de baixo até em cima.
    pub altura: Option<Num>,
    /// Largura da caixa.
    pub largura: Option<Num>,
    /// O fundo da caixa. Sem dizer, igual à largura.
    pub fundo: Option<Num>,
    /// Diâmetro de um furo no meio do cilindro.
    pub furo: Option<Num>,
    /// Diâmetro de cima do cone. Sem dizer, faz ponta.
    pub topo: Option<Num>,
    /// Grossura do tubo do anel.
    pub tubo: Option<Num>,
    /// Raio das quinas em pé da caixa, ou da borda de cima das redondas.
    pub canto: Option<Num>,
    /// Chanfro da borda de cima; na rosca, a entrada.
    pub chanfro: Option<Num>,
    /// Rosca da tabela, como M10x1. Sem ela, diga diametro e passo.
    pub rosca: Option<String>,
    /// Passo da rosca, de um fio ao outro.
    pub passo: Option<Num>,
    /// Folga da rosca, por lado.
    pub folga: Option<Num>,
    /// O que se escreve, com a forma texto.
    pub texto: Option<String>,
    /// Quanto o texto tem de fundo.
    pub espessura: Option<Num>,
    /// Arquivo .ttf ou .otf do texto.
    pub fonte: Option<String>,
    /// Onde fica o meio da base da forma.
    pub x: Option<Num>,
    /// Quanto anda para trás a partir do 0,0,0; negativo vem para a frente.
    pub y: Option<Num>,
    /// Quanto sobe a partir do chão.
    pub z: Option<Num>,
    /// Quantas cópias em roda, em volta do 0,0. O x diz a que distância.
    pub vezes: Option<Num>,
    /// No lugar da forma pronta: medidas com nome, em JSON.
    #[serde(default)]
    pub medidas: BTreeMap<String, Cota>,
    /// No lugar da forma pronta: todos os passos, em JSON.
    #[serde(default)]
    pub passos: Vec<Passo>,
}

/// As medidas do pedido, cada uma com o nome que fica na peça.
struct Nomeadas {
    antes: String,
    l: BTreeMap<String, Cota>,
}

impl Nomeadas {
    /// Guarda a medida e devolve o nome dela, para a forma usar.
    fn por(&mut self, campo: &str, v: &Num) -> Value {
        let nome = format!("{}{campo}", self.antes);
        self.l.insert(nome.clone(), Cota::So(v.clone()));
        json!(nome)
    }
}

/// `pino de cima` vira `pino_de_cima_`.
fn prefixo(parte: &str) -> String {
    let t = crate::frase::limpo(parte);
    let l = t
        .split(|c: char| !c.is_alphanumeric())
        .filter(|p| !p.is_empty());
    let t = l.collect::<Vec<_>>().join("_");
    let t = if t.starts_with(|c: char| c.is_ascii_digit()) {
        format!("p{t}")
    } else {
        t
    };
    format!("{t}_")
}

impl Construir {
    /// Os campos de cada forma: o nome no pedido, o nome na forma e se não pode faltar.
    fn campos(molde: Molde) -> &'static [(&'static str, &'static str, bool)] {
        match molde {
            Molde::Caixa => &[
                ("canto", "canto", false),
                ("chanfro", "chanfro_topo", false),
            ],
            Molde::Cilindro => &[
                ("diametro", "diametro", true),
                ("altura", "altura", true),
                ("furo", "furo", false),
                ("canto", "canto_topo", false),
                ("chanfro", "chanfro_topo", false),
            ],
            Molde::Furo => &[
                ("diametro", "diametro", true),
                ("altura", "altura", true),
                ("canto", "canto_topo", false),
                ("chanfro", "chanfro_topo", false),
            ],
            Molde::Cone => &[
                ("diametro", "diametro", true),
                ("topo", "diametro_topo", false),
                ("altura", "altura", true),
            ],
            Molde::Esfera => &[("diametro", "diametro", true)],
            Molde::Anel => &[("diametro", "raio", true), ("tubo", "tubo", true)],
            Molde::Rosca => &[
                ("diametro", "diametro", false),
                ("passo", "passo", false),
                ("altura", "comprimento", true),
                ("folga", "folga", false),
                ("chanfro", "entrada_topo", false),
            ],
            Molde::Texto => &[("altura", "altura", true), ("espessura", "espessura", true)],
        }
    }

    fn numeros(&self) -> [(&'static str, &Option<Num>); 12] {
        [
            ("diametro", &self.diametro),
            ("altura", &self.altura),
            ("largura", &self.largura),
            ("fundo", &self.fundo),
            ("furo", &self.furo),
            ("topo", &self.topo),
            ("tubo", &self.tubo),
            ("canto", &self.canto),
            ("chanfro", &self.chanfro),
            ("passo", &self.passo),
            ("folga", &self.folga),
            ("espessura", &self.espessura),
        ]
    }

    /// O passo da forma pronta, com cada número virando medida com nome.
    fn passo_pronto(&self, molde: Molde, m: &mut Nomeadas) -> Result<Value, String> {
        let nome = json!(format!("{molde:?}").to_lowercase());
        let diz = nome.as_str().unwrap_or_default().to_owned();
        let mut forma = json!({"tipo": nome});
        let mut usados = vec![];
        let falta = |c: &str| format!("para {diz}, diga {c}");
        if molde == Molde::Caixa {
            let largura = self.largura.as_ref().ok_or_else(|| falta("largura"))?;
            let x = m.por("largura", largura);
            let y = self.fundo.as_ref().map_or(x.clone(), |v| m.por("fundo", v));
            let z = m.por(
                "altura",
                self.altura.as_ref().ok_or_else(|| falta("altura"))?,
            );
            forma["lados"] = json!([x, y, z]);
            usados.extend(["largura", "fundo", "altura"]);
        }
        let numeros = self.numeros();
        let valor = |c: &str| numeros.iter().find(|n| n.0 == c).and_then(|n| n.1.as_ref());
        for (campo, na_forma, precisa) in Self::campos(molde) {
            usados.push(campo);
            match valor(campo) {
                // O anel se diz pelo diâmetro, e a forma quer o raio.
                Some(v) if molde == Molde::Anel => {
                    let n = m.por(campo, v);
                    forma[na_forma] = json!(format!("{} / 2", n.as_str().unwrap_or_default()));
                }
                Some(v) => forma[na_forma] = m.por(campo, v),
                None if *precisa => return Err(falta(campo)),
                None => {}
            }
        }
        for (campo, v) in [
            ("rosca", &self.rosca),
            ("texto", &self.texto),
            ("fonte", &self.fonte),
        ] {
            let serve = match campo {
                "rosca" => molde == Molde::Rosca,
                _ => molde == Molde::Texto,
            };
            match v {
                Some(_) if !serve => return Err(format!("{campo} não serve para {diz}")),
                Some(v) if campo == "rosca" => forma["norma"] = json!(v),
                Some(v) => forma[campo] = json!(v),
                None if campo == "texto" && serve => return Err(falta(campo)),
                None => {}
            }
        }
        if let Some((n, _)) = numeros
            .iter()
            .find(|n| n.1.is_some() && !usados.contains(&n.0))
        {
            return Err(format!(
                "{n} não serve para {diz}. Use: {}",
                usados.join(", ")
            ));
        }
        let faz = match (self.faz, molde) {
            (Some(f), _) => json!(f),
            (None, Molde::Furo) => json!(Faz::Tirar),
            (None, _) => json!(Faz::Unir),
        };
        let mut lugar = |c: &str, v: &Option<Num>| v.as_ref().map_or(json!(0.0), |v| m.por(c, v));
        let posicao = [
            lugar("x", &self.x),
            lugar("y", &self.y),
            lugar("z", &self.z),
        ];
        let mut p = json!({
            "nome": self.parte.as_deref().unwrap_or("corpo"),
            "faz": faz, "forma": forma, "posicao": posicao,
        });
        if let Some(v) = &self.vezes {
            let v = m.por("vezes", v);
            let gira = format!("360 / {}", v.as_str().unwrap_or_default());
            p["repetir"] = json!({"vezes": v, "gira": gira});
        }
        Ok(p)
    }
}

/// O que a medida vale, para a resposta.
fn em_texto(nome: &str, n: &Num) -> String {
    match n {
        Num::Valor(v) => format!("{nome} {v}{}", unidade(nome)),
        Num::Conta(c) => format!("{nome} {c}"),
    }
}

simples! {
    Construir: "construir",
    "faz uma peça por fórmula, ou põe uma parte por fórmula numa peça que já existe, com \
     medidas que dá para trocar depois",
    ["construir", "fórmula", "base", "pino", "furo", "rosca", "suporte", "peça nova", "texto"],
    "construir peca=base forma=cilindro diametro=60 altura=4";

    fn montar(&self, m: &Mesa) -> Result<Montado, Recusa> {
        let mut nomes = Nomeadas {
            antes: self.parte.as_deref().map(prefixo).unwrap_or_default(),
            l: self.medidas.clone(),
        };
        let passos = match (self.forma, &self.passos[..]) {
            (Some(f), []) => vec![self.passo_pronto(f, &mut nomes)?],
            (None, l @ [_, ..]) => {
                if let Some((n, _)) = self.numeros().iter().find(|n| n.1.is_some()) {
                    return Err(format!("com passos, {n} vai dentro de medidas").into());
                }
                l.iter().map(|p| json!(p)).collect()
            }
            _ => return Err("diga a forma, ou os passos em JSON, um dos dois".into()),
        };
        let mut valores: Vec<String> = (nomes.l.iter())
            .map(|(n, c)| em_texto(n, c.num()))
            .collect();
        let ja = m.cena.peca(&self.peca);
        let op = if let Some(parte) = &self.parte {
            let o = &m.cena.objetos[ja?];
            // A conta pode usar as medidas que a peça já tem.
            if let Some(f) = &o.formula {
                for (n, c) in &f.medidas {
                    nomes.l.entry(n.clone()).or_insert_with(|| c.clone());
                }
            }
            valores.insert(0, format!("{parte} em {}", o.nome));
            json!({"op": "juntar_formula", "peca": o.nome, "medidas": nomes.l, "passos": passos})
        } else {
            if let Ok(i) = ja {
                return Err(Recusa {
                    motivo: format!("já há a peça {}", m.cena.objetos[i].nome),
                    saidas: vec![
                        "outro nome em peca".into(),
                        "parte=NOME, para juntar nela".into(),
                    ],
                });
            }
            json!({"op": "peca_formula", "nome": self.peca, "medidas": nomes.l, "passos": passos})
        };
        Ok(Montado {
            plano: Some(json!({"operacoes": [op]})),
            valores,
            ..Montado::default()
        })
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Trocar {
    /// Em que peça. Sem dizer, em todas as que têm a medida.
    pub peca: Option<String>,
    /// O nome da medida. Sem ela, só traz do perfil as folgas de agora.
    pub medida: Option<String>,
    /// Quanto passa a valer, em mm, ou uma conta com o nome de outra.
    pub valor: Option<Num>,
    /// Várias de uma vez, em JSON: {"diametro": 70, "altura": 5}.
    #[serde(default)]
    pub medidas: BTreeMap<String, Num>,
    /// Medidas de encaixe que você conferiu na peça de verdade.
    #[serde(default)]
    pub confirmar: Vec<String>,
}

simples! {
    Trocar: "trocar",
    "troca uma medida de uma peça por fórmula e refaz a peça, dizendo em mm o que mudou",
    ["trocar", "mudar a medida", "diâmetro", "refazer", "folga"],
    "trocar peca=base medida=diametro valor=70";

    fn montar(&self, m: &Mesa) -> Result<Montado, Recusa> {
        let mut l = self.medidas.clone();
        match (&self.medida, &self.valor) {
            (Some(n), Some(v)) => {
                l.insert(n.clone(), v.clone());
            }
            (None, None) => {}
            (Some(_), None) => return Err("diga o valor novo da medida".into()),
            (None, Some(_)) => return Err("diga qual medida passa a ter esse valor".into()),
        }
        let mut quais = Vec::new();
        for o in &m.cena.objetos {
            if let Some(f) = &o.formula {
                quais.push((o.nome.as_str(), f));
            }
        }
        if quais.is_empty() {
            return Err("não há peça por fórmula aqui: faça uma com construir".into());
        }
        if let Some(p) = &self.peca {
            let nome = &m.cena.objetos[m.cena.peca(p)?].nome;
            quais.retain(|q| q.0 == nome);
            if quais.is_empty() {
                return Err(format!("{nome} é malha: não tem medida para trocar").into());
            }
        }
        for n in l.keys().chain(&self.confirmar) {
            if !quais.iter().any(|q| q.1.medidas.contains_key(n)) {
                let tem = quais.iter().flat_map(|q| q.1.medidas.keys());
                let mut tem: Vec<&str> = tem.map(String::as_str).collect();
                tem.sort_unstable();
                tem.dedup();
                let perto = parecido(n, tem.into_iter());
                return Err(format!("não há a medida {n}. {perto}").into());
            }
        }
        let mut op = json!({"op": "trocar_medida", "medidas": l});
        if !self.confirmar.is_empty() {
            op["confirmar"] = json!(self.confirmar);
        }
        if let Some(p) = &self.peca {
            op["peca"] = json!(p);
        }
        let mut valores: Vec<String> = l.iter().map(|(n, v)| em_texto(n, v)).collect();
        valores.extend(self.confirmar.iter().map(|n| format!("{n} conferida")));
        if valores.is_empty() {
            valores.push("folgas de agora, do perfil".into());
        }
        Ok(Montado {
            plano: Some(json!({"operacoes": [op]})),
            valores,
            ..Montado::default()
        })
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Esculpir {
    /// A peça por fórmula.
    pub peca: String,
    /// As partes que continuam exatas, como pinos e furos; `apoio` é a face de baixo, e `nada`
    /// larga a fórmula inteira. Sem dizer, o motor propõe e pergunta.
    #[serde(default)]
    pub exato: Vec<String>,
    /// Quanto em volta da parte exata também não se mexe. Sem dizer, o da configuração.
    #[schemars(range(min = 0.0, max = 20.0), extend("unidade" = "mm"))]
    pub margem: Option<f64>,
}

simples! {
    Esculpir: "esculpir",
    "libera a casca de uma peça por fórmula para esculpir e alisar, com os encaixes exatos",
    ["esculpir", "casca", "alisar peça por fórmula", "virar malha", "encaixe exato"],
    "esculpir peca=base exato=pinos,furos";

    fn montar(&self, m: &Mesa) -> Result<Montado, Recusa> {
        let o = &m.cena.objetos[m.cena.peca(&self.peca)?];
        let Some(f) = &o.formula else {
            return Err(format!("{} já é malha: esculpa direto", o.nome).into());
        };
        if self.exato == ["nada"] {
            return Ok(Montado {
                plano: Some(json!({"operacoes": [{"op": "virar_malha", "peca": o.nome}]})),
                valores: vec![format!("{} larga a fórmula, que fica na versão anterior", o.nome)],
                ..Montado::default()
            });
        }
        if self.exato.is_empty() {
            let l = f.propor_exatos();
            let mut saidas = vec!["exato=nada, para esculpir tudo e largar a fórmula".to_owned()];
            if !l.is_empty() {
                saidas.insert(0, format!("exato={}", l.join(",")));
            }
            return Err(Recusa {
                motivo: format!("o que continua exato em {}?", o.nome),
                saidas,
            });
        }
        let margem = self.margem.unwrap_or(m.uso.encaixes.casca.margem_mm);
        let op = json!({
            "op": "esculpir_casca", "peca": o.nome, "exato": self.exato, "margem_mm": margem,
        });
        Ok(Montado {
            plano: Some(json!({"operacoes": [op]})),
            valores: vec![
                format!("exato: {}", self.exato.join(", ")),
                format!("margem {margem} mm"),
            ],
            ..Montado::default()
        })
    }
}

/// O que o contorno faz na pele.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Marca {
    Sulco,
    Relevo,
    Pintura,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Contornar {
    /// A área em que ele fica: palavras, nome ou centro e raio.
    pub em: Em,
    /// Só nesta peça.
    pub peca: Option<String>,
    /// O nome do contorno, para trocar a medida depois. Sem dizer, "contorno".
    pub nome: Option<String>,
    /// Sulco, relevo ou só pintura.
    pub marca: Marca,
    /// Largura da linha.
    pub largura: Num,
    /// Do fundo ou do alto até a pele, igual em toda a volta. Pintura não tem.
    pub profundidade: Option<Num>,
    /// Uma elipse feita de arcos, desta largura e desta altura.
    pub comprimento: Option<Num>,
    /// Altura da elipse.
    pub altura: Option<Num>,
    /// No lugar da elipse: a curva em JSON, com pontos, arcos e cantos.
    pub curva: Option<Curva>,
    /// A curva não fecha, como uma sobrancelha.
    #[serde(default)]
    pub aberta: bool,
    /// Medidas com nome que a curva usa, em JSON.
    #[serde(default)]
    pub medidas: BTreeMap<String, Cota>,
    /// Quanto anda na pele, para a direita de quem olha.
    pub x: Option<Num>,
    /// Quanto anda na pele, para cima.
    pub y: Option<Num>,
    /// Quanto gira, em graus, contra o relógio.
    pub giro: Option<Num>,
    /// Outra área que ganha o mesmo contorno, espelhado, com as mesmas medidas.
    pub espelhar: Option<String>,
    /// Vermelho, verde e azul da pintura, de 0 a 1.
    pub cor: Option<[f32; 3]>,
}

impl Contornar {
    /// A curva do pedido. A de comprimento e altura é feita de quatro arcos.
    fn curva(&self, m: &mut Nomeadas) -> Result<Curva, String> {
        match (&self.curva, &self.comprimento, &self.altura) {
            (Some(c), None, None) => Ok(c.clone()),
            (None, Some(l), Some(a)) => {
                if self.aberta {
                    return Err("aberta só vale com a curva em JSON".into());
                }
                let nome = |v: Value| v.as_str().unwrap_or_default().to_owned();
                let (l, a) = (nome(m.por("comprimento", l)), nome(m.por("altura", a)));
                // Dois arcos, um por cima e um por baixo, que se encontram nos cantos do olho.
                let ponto = |x: String, y: String| json!([x, y]);
                let (de, ate) = (format!("0 - {l} / 2"), format!("{l} / 2"));
                let curva = json!({"pontos": [
                    {"em": ponto(de, "0 * 1".into()), "por": ponto("0 * 1".into(), format!("{a} / 2"))},
                    {"em": ponto(ate, "0 * 1".into()), "por": ponto("0 * 1".into(), format!("0 - {a} / 2"))},
                ]});
                serde_json::from_value(curva).map_err(|e| e.to_string())
            }
            _ => Err("diga comprimento e altura, ou a curva em JSON, um dos dois".into()),
        }
    }
}

simples! {
    Contornar: "contornar",
    "deita um contorno por fórmula na pele da figura, como o do olho: sulco, relevo ou pintura, \
     com a mesma profundidade em toda a volta",
    ["contorno", "olho", "sobrancelha", "sulco", "relevo", "linha", "delinear"],
    "contornar \"olho direito\" marca=sulco comprimento=8 altura=4 largura=0.8 profundidade=0.4";

    fn montar(&self, m: &Mesa) -> Result<Montado, Recusa> {
        let nome = self.nome.clone().unwrap_or_else(|| "contorno".into());
        let mut nomes = Nomeadas { antes: prefixo(&nome), l: self.medidas.clone() };
        let curva = json!(self.curva(&mut nomes)?);
        let largura = nomes.por("largura", &self.largura);
        let fundo = match (self.marca, &self.profundidade) {
            (Marca::Pintura, Some(_)) => return Err("pintura não tem profundidade".into()),
            (Marca::Pintura, None) => Value::Null,
            (_, Some(p)) => nomes.por("profundidade", p),
            (_, None) => return Err("diga a profundidade".into()),
        };
        if self.cor.is_some() && self.marca != Marca::Pintura {
            return Err("a cor só vale na pintura".into());
        }
        let mut lugar = |c: &str, v: &Option<Num>| v.as_ref().map_or(json!(0.0), |v| nomes.por(c, v));
        let posicao = [lugar("x", &self.x), lugar("y", &self.y), json!(0.0)];
        let giro = [json!(0.0), json!(0.0), lugar("giro", &self.giro)];
        let mut areas = vec![(self.em.clone(), false)];
        areas.extend(self.espelhar.iter().map(|a| (Em::Palavras(a.clone()), true)));
        let (mut passos, mut dona, mut valores) = (Vec::new(), None, Vec::new());
        for (em, espelhada) in areas {
            let zona = em.zona()?;
            if zona == Zona::Tudo {
                return Err("diga a área em que o contorno fica, e não a figura inteira".into());
            }
            let (i, faces) = a_peca(m, &zona, self.peca.as_ref())?;
            if *dona.get_or_insert(i) != i {
                return Err("as duas áreas são de peças diferentes: contorne uma de cada vez".into());
            }
            let a = assentar(m.posta, i, &faces)?;
            let area = match &em {
                Em::Palavras(t) => t.clone(),
                Em::Forma(_) => String::new(),
            };
            let faz = if self.marca == Marca::Relevo { "unir" } else { "tirar" };
            let mut forma = json!({
                "tipo": "na_pele", "curva": curva, "aberta": self.aberta, "largura": largura,
                "centro": a.meio.to_array(), "normal": a.normal.to_array(),
                "espelhada": espelhada, "area": area, "cabe": a.cabe,
            });
            if self.marca == Marca::Pintura {
                let [r, g, b] = self.cor.unwrap_or([0.0; 3]);
                forma["cor"] = json!([r, g, b, 1.0]);
            } else {
                forma["profundidade"] = fundo.clone();
            }
            let nome = if espelhada { format!("{nome} espelhado") } else { nome.clone() };
            passos.push(json!({
                "nome": nome, "faz": faz, "forma": forma, "posicao": posicao, "giro": giro,
            }));
            valores.push(format!("{nome} em {:.1},{:.1},{:.1}", a.meio.x, a.meio.y, a.meio.z));
        }
        let o = &m.cena.objetos[dona.ok_or("a área está vazia")?];
        valores.extend(nomes.l.iter().map(|(n, c)| em_texto(n, c.num())));
        let op = json!({
            "op": "juntar_formula", "peca": o.nome, "medidas": nomes.l, "passos": passos,
        });
        Ok(Montado {
            plano: Some(json!({"operacoes": [op]})),
            valores,
            ..Montado::default()
        })
    }
}
