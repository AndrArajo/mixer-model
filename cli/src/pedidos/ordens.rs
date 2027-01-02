//! O que as ordens da linha fazem, como `comparar v01 com v03` e `aceitar P3 porque "..."`. Cada
//! uma chama o comando que já existe, na figura que está aberta.

use super::{arquivo, linha::pergunta};
use crate::{
    area::nomear,
    combinado::proteger,
    entrega::{Quer, entregue, preparar},
    julgar::comparar,
    pecas::{conferir_pecas, cupom, montagem, nao_serviu, serviu},
    pedir::Partida,
    saida::Falha,
    trabalho::curto,
    ver::render,
};
use motor::{
    buscas::Busca,
    conferencia::Origem,
    contrato::Uso,
    linha::{Area, Condicao, Lugar, Nomes, Ordem},
    livre::Livre,
    refeitos::refazer_passos,
    sessao::Sessao,
    zona::Zona,
};
use serde_json::{Value, json};

/// A área em palavras ou em números de uma ordem.
fn zona(o: &Ordem) -> Result<&Zona, String> {
    match o.lugar.as_ref().map(|l| &l.area) {
        Some(Area::Zona(z)) => Ok(z),
        _ => Err("aqui vai uma área entre aspas, uma bola, uma caixa ou `tudo`".into()),
    }
}

/// O código curto de uma área em palavras, para não ter de descrevê-la de novo.
pub(super) fn codigo(s: &Sessao, z: &Zona) -> Result<Option<String>, String> {
    if dita(z).is_none() {
        return Ok(None);
    }
    let n = s
        .trabalho
        .encurtar(z, &s.lugar(), &s.cena().toda_no_lugar())?;
    Ok(Some(format!(
        "daqui em diante, A{n} é esta área: `em A{n}: ...`"
    )))
}

/// A área como se escreve entre aspas.
fn dita(z: &Zona) -> Option<&str> {
    match z {
        Zona::Area(t) | Zona::Nome(t) => Some(t),
        _ => None,
    }
}

fn condicao(o: &Ordem) -> Option<&Condicao> {
    let l: Option<&Lugar> = o.lugar.as_ref();
    l.and_then(|l| l.onde.as_ref())
}

/// O que se faz numa figura aberta.
struct Mao<'a> {
    o: &'a Ordem,
    s: &'a mut Sessao,
}

impl Mao<'_> {
    fn texto(&self, k: &str) -> &str {
        let v = self.o.campos.get(k);
        v.and_then(Value::as_str).unwrap_or_default()
    }

    /// Um campo como se escreve na linha de comando: `1,2,3`.
    fn escrito(&self, k: &str) -> Option<String> {
        let um = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_owned);
        Some(match self.o.campos.get(k)? {
            Value::Array(l) => l.iter().map(um).collect::<Vec<_>>().join(","),
            v => um(v),
        })
    }

    fn lista(&self, k: &str) -> Vec<String> {
        let l = self.escrito(k).unwrap_or_default();
        let l = l.split(',').map(|t| t.trim().to_owned());
        l.filter(|t| !t.is_empty()).collect()
    }

    fn numero(&self, k: &str) -> Result<Option<f64>, String> {
        let Some(v) = self.o.campos.get(k) else {
            return Ok(None);
        };
        let n = v.as_f64();
        n.map(Some)
            .ok_or_else(|| format!("{k} é um número, e veio {v}"))
    }

    fn porque(&self) -> &str {
        self.o.porque.as_deref().unwrap_or_default()
    }

    /// O arquivo da figura de agora, com o que ainda não virou versão.
    fn arquivo(&self) -> String {
        let a = self.s.trabalho.pasta.join(self.s.arquivo());
        a.display().to_string()
    }

    fn partida(&self) -> Result<Partida, String> {
        let t = &self.s.trabalho;
        Partida::de(
            t,
            &t.estado.atual,
            self.o.perfil.as_deref(),
            self.s.autorizado,
        )
    }

    fn nomes(&self) -> Result<Nomes, String> {
        let t = &self.s.trabalho;
        let uso = Uso::novo(&t.config, &t.ficha.perfil)?;
        Ok(Nomes::novos(&uso, &t.medidas()?))
    }

    /// Os comandos que leem do disco recebem os argumentos como se alguém os escrevesse.
    fn com_campos<'b>(&self, soltos: &[&'b str], campos: &[&'b str]) -> Vec<String> {
        let mut l: Vec<String> = soltos.iter().map(|t| (*t).to_owned()).collect();
        for k in campos {
            if let Some(v) = self.escrito(k) {
                l.push(format!("--{k}={v}"));
            }
        }
        if let Some(p) = &self.o.perfil {
            l.push(format!("--perfil={p}"));
        }
        l
    }

    fn chamar(&self) -> Result<String, Falha> {
        let nome = self.texto("nome").to_owned();
        let b = match condicao(self.o) {
            Some(c) => Busca::Partes(c.to_string()),
            None => {
                let t = dita(zona(self.o)?);
                Busca::Area(t.ok_or("guarde com nome uma área em palavras")?.into())
            }
        };
        let t = &self.s.trabalho;
        t.chamar(&nome, b)?;
        // Já diz o que ela pega agora: nome que não acha nada é quase sempre engano.
        let posta = self.s.cena().toda_no_lugar();
        let diz = match t.guia_com(std::slice::from_ref(&nome), &posta, &self.nomes()?)? {
            Ok((g, notas)) if notas.is_empty() => {
                format!("agora é {}", g.buscas.get(&nome).map_or("", String::as_str))
            }
            Ok((_, notas)) => notas.join("; "),
            Err(e) => format!("nesta figura ainda não acha nada: {}", e.motivo),
        };
        Ok(format!("\"{nome}\" guardada. {}", curto(&diz, 300)))
    }

    /// O nome passa a valer para esta área em todas as versões.
    fn nomear(&self) -> Result<String, Falha> {
        let area = dita(zona(self.o)?).ok_or("o nome é de uma área em palavras")?;
        Ok(nomear(&[
            &self.arquivo(),
            self.texto("nome"),
            area,
            "--trocar",
        ])?)
    }

    fn conferir_encaixe(&self) -> Result<String, Falha> {
        let a = self.arquivo();
        let l = self.com_campos(&[&a, self.texto("a"), self.texto("b")], &["tipo", "eixo"]);
        conferir_pecas(&l.iter().map(String::as_str).collect::<Vec<_>>())
    }

    fn conferir_montagem(&self) -> Result<String, Falha> {
        let l = self.com_campos(&[&self.arquivo()], &["ordem", "eixo"]);
        montagem(&l.iter().map(String::as_str).collect::<Vec<_>>())
    }

    /// Problemas, encaixe e montagem, um depois do outro.
    fn conferir_tudo(&self) -> Result<String, Falha> {
        let q = pergunta("mostrar codigo, texto, lugar de problemas onde impede = \"sim\" até 5")?;
        let q = q.ok_or("não li a pergunta dos problemas")?;
        let l = self.partida()?.problemas(self.s)?;
        let impedem = l.contar().0;
        let mut diz = vec![match impedem {
            0 => "impressão: nada impede".to_owned(),
            _ => format!("impressão: {}", self.partida()?.mostrar(self.s, &q)?),
        }];
        let mut certo = impedem == 0;
        let quantas = self.s.cena().objetos.iter();
        let quantas = quantas.filter(|o| !o.soltas && !o.e_real()).count();
        if quantas > 1 {
            let a = self.arquivo();
            for (nome, r) in [
                ("encaixe", conferir_pecas(&[&a])),
                ("montagem", montagem(&[&a])),
            ] {
                let t = match r {
                    Ok(t) => t,
                    Err(Falha::Nao(t)) => {
                        certo = false;
                        t
                    }
                    Err(e) => return Err(e),
                };
                diz.push(format!("{nome}: {t}"));
            }
        }
        let t = diz.join("\n");
        if certo { Ok(t) } else { Err(Falha::Nao(t)) }
    }

    fn aceitar(&self) -> Result<String, Falha> {
        let p = self.partida()?;
        let lista = p.problemas(self.s)?;
        let quais = match condicao(self.o) {
            Some(c) => p.problemas_onde(self.s, c)?,
            None => self.lista("quais"),
        };
        if quais.is_empty() {
            return Err(Falha::Nao("nenhum problema passa nessa condição".into()));
        }
        let t = &self.s.trabalho;
        let l = t.aceitar_problemas(&lista, &quais, self.porque())?;
        Ok(format!(
            "aceito: {}. Volta a perguntar se piorar ou mudar de lugar",
            curto(&l.join(", "), 200)
        ))
    }

    fn travar(&mut self) -> Result<String, Falha> {
        let z = zona(self.o)?;
        let nome = match self.texto("nome") {
            "" => dita(z).ok_or("dê um nome à trava: nome=\"rosto\"")?,
            n => n,
        };
        let nome = nome.to_owned();
        let guia = self.s.trabalho.guia()?;
        let area = guia.trocar(z, self.s.cena())?.area(&guia.regioes)?;
        let area = area.ok_or("para travar uma peça inteira, use a caixa dela")?;
        let motivo = self.porque().to_owned();
        proteger(&mut self.s.trabalho, &nome, area, Origem::Aprovada, &motivo)?;
        Ok(format!("\"{nome}\" travada: só muda depois de `destravar`"))
    }

    fn zona_livre(&self) -> Result<String, Falha> {
        let nome = self.texto("nome");
        let l = Livre {
            de: zona(self.o)?.clone(),
            formula: None,
            distancia_mm: self.numero("distancia")?.unwrap_or(0.0),
            pecas: self.lista("pecas"),
            motivo: self.porque().into(),
        };
        let t = &self.s.trabalho;
        if !matches!(l.de, Zona::Forma(_)) {
            t.guia()?
                .seguir(&l.de, &[], &self.s.cena().toda_no_lugar())?;
        }
        t.deixar_livre(nome, Some(l))?;
        Ok(format!(
            "\"{nome}\" é zona livre: nenhuma operação entra nela"
        ))
    }

    fn cupom(&self) -> Result<String, Falha> {
        let tipo = self.texto("tipo");
        let sai = self.escrito("saida").unwrap_or_else(|| {
            // O cupom de antes já pode ter sido impresso: ele fica.
            let nome = |n: u32| match n {
                1 => format!("cupom_{tipo}.3mf"),
                n => format!("cupom_{tipo}_{n}.3mf"),
            };
            let l = (1..).map(|n| self.s.trabalho.pasta.join(nome(n)));
            let livre = l.into_iter().find(|a| !a.exists());
            livre.map_or_else(String::new, |a| a.display().to_string())
        });
        let mut l = vec![sai, format!("--tipo={tipo}")];
        l.extend(self.escrito("folga").map(|f| format!("--folgas={f}")));
        // O macho sai da própria figura quando se diz a peça e o lugar do contato.
        if self.o.campos.contains_key("peca") {
            l.push(format!("--de={}", self.arquivo()));
            for k in ["peca", "centro", "eixo", "lado"] {
                l.extend(self.escrito(k).map(|v| format!("--{k}={v}")));
            }
        }
        l.extend(self.o.perfil.as_ref().map(|p| format!("--perfil={p}")));
        Ok(cupom(&l.iter().map(String::as_str).collect::<Vec<_>>())?)
    }

    fn serviu(&self, sim: bool) -> Result<String, Falha> {
        let folga = self.numero("folga")?.ok_or("diga a folga: folga=0.20")?;
        let tipo = self.texto("tipo");
        let perfil = self.o.perfil.as_deref();
        let perfil = Some(perfil.unwrap_or(&self.s.trabalho.ficha.perfil));
        Ok(if sim {
            serviu(tipo, folga, perfil)?
        } else {
            nao_serviu(tipo, folga, perfil)?
        })
    }

    fn ver(&self) -> Result<String, Falha> {
        let z = zona(self.o)?;
        let t = &self.s.trabalho;
        let destino = self.escrito("saida").unwrap_or_else(|| {
            let a = t.pasta.join("ver.png");
            a.display().to_string()
        });
        let vista = match self.texto("vista") {
            "" | "todas" => "frente,direita,costas,esquerda",
            "cima" => "topo",
            v => v,
        };
        let mut l = vec![self.arquivo(), destino, format!("--vistas={vista}")];
        if *z != Zona::Tudo {
            let (meio, raio) = t.meio(z, &self.s.cena().toda_no_lugar())?;
            let [x, y, z] = meio.to_array();
            l.push(format!("--close={x:.2},{y:.2},{z:.2},{raio:.2}"));
        }
        if self.o.campos.get("sem_sombra") == Some(&json!(true)) {
            l.push("--sem-sombra".into());
        }
        let mut diz = render(&l.iter().map(String::as_str).collect::<Vec<_>>())?;
        if let Some(c) = codigo(self.s, z)? {
            diz = format!("{diz}\n{c}");
        }
        Ok(diz)
    }

    fn comparar(&self) -> Result<String, Falha> {
        let t = &self.s.trabalho;
        let em = |v: &str| t.pasta.join(v).display().to_string();
        let mut l = Vec::new();
        for k in ["a", "b"] {
            let v = self.texto(k).to_lowercase();
            if !v.is_empty() {
                t.versao(&v)?;
                l.push(em(&v));
            }
        }
        if self.o.imagem {
            let nome = self.lista("a").into_iter().chain(self.lista("b"));
            let nome: Vec<String> = nome.collect();
            l.push(format!(
                "--imagem={}",
                em(&format!("comparar_{}.png", nome.join("_")))
            ));
            if self.o.campos.get("sem_sombra") == Some(&json!(true)) {
                l.push("--sem-sombra".into());
            }
        }
        Ok(comparar(&l.iter().map(String::as_str).collect::<Vec<_>>())?)
    }

    fn onde_nasceu(&self) -> Result<String, Falha> {
        let codigo = self.texto_de_um("codigo")?;
        let t = &self.s.trabalho;
        let atual = &t.estado.atual;
        let lista = self.partida()?.lista()?.1;
        let p = lista.achar(&codigo)?.clone();
        let (mut nasceu, mut v) = (atual.clone(), atual.clone());
        while let Some(base) = t.versao(&v)?.base.clone() {
            let p = Partida::de(t, &base, self.o.perfil.as_deref(), self.s.autorizado)?;
            if !p.tinha(&lista, &codigo)? {
                let r = t.versao(&nasceu)?;
                return Ok(format!(
                    "{codigo} nasceu na {nasceu} ({}): na {base} ele não estava",
                    curto(&r.rotulo, 80)
                ));
            }
            nasceu.clone_from(&base);
            v = base;
        }
        Ok(format!(
            "{codigo} já estava na {nasceu}, a primeira: {}",
            curto(&p.achado.em_texto(), 200)
        ))
    }

    fn texto_de_um(&self, k: &str) -> Result<String, String> {
        match &self.lista(k)[..] {
            [um] => Ok(um.to_uppercase()),
            _ => Err("diga um só, como P7".into()),
        }
    }

    fn refazer_passos(&mut self) -> Result<String, Falha> {
        let [de, ate, sobre] = ["de", "ate", "sobre"].map(|k| self.texto(k).to_lowercase());
        match refazer_passos(self.s, [&de, &ate, &sobre])? {
            Ok(l) => Ok(format!(
                "{} passo(s) refeitos sobre a {sobre}: {}",
                l.len(),
                curto(&l.join("; "), 300)
            )),
            Err(e) => Err(Falha::Nao(super::pedir::recusado(&e, &self.s.lugar()))),
        }
    }

    fn exportar(&mut self) -> Result<String, Falha> {
        if !self.s.passos().is_empty() {
            return Err(Falha::Nao(
                "há passos sem gravar: `gravar` antes, porque só versão se exporta".into(),
            ));
        }
        let formatos = self.lista("formatos");
        let forcar = self.escrito("forcar");
        let ate = self.numero("ate")?;
        let q = Quer {
            formatos: formatos.iter().map(String::as_str).collect(),
            forcar: forcar.as_deref(),
            separadas: self.o.campos.get("separadas") == Some(&json!(true)),
            ate: ate.map(|n| n as usize),
            autorizado: self.s.autorizado,
            ..Quer::default()
        };
        let versao = self.s.trabalho.estado.atual.clone();
        let p = preparar(&self.s.trabalho, &versao, &q)?;
        entregue(&mut self.s.trabalho, &versao, &q, &p)
    }
}

/// Faz a ordem na figura aberta. `Err(Falha::Nao)` é recusa, e nada mudou.
pub(super) fn fazer(o: &Ordem, s: &mut Sessao) -> Result<String, Falha> {
    let mut m = Mao { o, s };
    match o.nome.as_str() {
        "chamar" => m.chamar(),
        "esquecer" => {
            let n = m.texto("nome");
            m.s.trabalho.esquecer_busca(n)?;
            Ok(format!("\"{n}\" esquecida"))
        }
        "nomear" => m.nomear(),
        "conferir encaixe" => m.conferir_encaixe(),
        "conferir montagem" => m.conferir_montagem(),
        "conferir tudo" => m.conferir_tudo(),
        "conferir figura" => arquivo::comparar(m.s, m.partida()?),
        "cumprir figura" => {
            let de_novo = m.o.campos.get("de_novo") == Some(&json!(true));
            let p = m.partida()?;
            arquivo::cumprir(m.s, p, (de_novo, None))
        }
        "aceitar" => m.aceitar(),
        "deixar de aceitar" => {
            let l = m.lista("quais");
            m.s.trabalho.deixar_de_aceitar(&l)?;
            Ok(format!("{} volta a contar", l.join(", ")))
        }
        "travar" => m.travar(),
        "destravar" => {
            let (n, porque) = (m.texto("nome").to_owned(), m.porque().to_owned());
            m.s.trabalho.aceitar_zona(&n, &porque)?;
            Ok(format!("\"{n}\" destravada; trave de novo quando terminar"))
        }
        "zona livre" => m.zona_livre(),
        "tirar zona livre" => {
            let n = m.texto("nome");
            m.s.trabalho.deixar_livre(n, None)?;
            Ok(format!("\"{n}\" não é mais zona livre"))
        }
        "cupom" => m.cupom(),
        "serviu" => m.serviu(true),
        "nao serviu" => m.serviu(false),
        "ver" => m.ver(),
        "comparar" => m.comparar(),
        "onde nasceu" => m.onde_nasceu(),
        "ir para" => {
            let v = m.texto("versao").to_lowercase();
            m.s.ir(&v)?;
            m.s.trabalho.guardar_estado()?;
            Ok(format!("agora na {v}"))
        }
        "desfazer" => Ok(format!("voltou para a {}", m.s.desfazer()?)),
        "refazer" => Ok(format!("foi para a {}", m.s.refazer()?)),
        "refazer passos" => m.refazer_passos(),
        "exportar" => m.exportar(),
        n => Err(Falha::Erro(format!(
            "{n}: não há opção guardada para escolher"
        ))),
    }
}
