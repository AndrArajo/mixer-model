//! Comando `pedir`: o nível de cima, com um verbo, a área e os números. O que falta vem do
//! perfil, e o que não dá para fazer volta com o que dá.

use crate::{
    figura::{analise_autorizada, guardar_analise, paredes_de_antes, resolver_paredes},
    olhar::lado,
    opcoes::Opcoes,
    plugin::autorizacao,
    problemas::contar,
    saida::Falha,
    trabalho::{abrir, curto, json_de, mudou, uso},
};
use motor::{
    Cena,
    aceitos::resolver_parede,
    analise::{Relatorio, VERSAO},
    arquivos::SEM_PECA,
    camadas::Config,
    contrato::Uso,
    cumprir::Cumprida,
    exame::Exame,
    falta::Item,
    figura::Figura,
    guia::Guia,
    imprimir::diagnosticar,
    linha::{Condicao, Linha, Nomes, Pergunta},
    medida::Medidas,
    pedir::{Atendente, Atendido},
    plugin::Autorizacao,
    problemas::Lista,
    seguir::Seguida,
    sessao::Sessao,
    trabalho::Trabalho,
    verbos::{COM, Recusa, Verbo},
};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

/// Tudo o que é preciso para medir a versão de onde um pedido parte.
pub struct Partida {
    pasta: PathBuf,
    arquivo: String,
    versao: String,
    perfil: String,
    /// O do trabalho: só nele a parede aceita por escrito vira problema aceito.
    perfil_dele: String,
    /// As versões de antes que têm parede aceita e ainda não foram medidas.
    de_antes: Vec<(String, String)>,
    config: Config,
    guia: Guia,
    autorizado: Autorizacao,
}

impl Partida {
    pub fn de(
        t: &Trabalho,
        versao: &str,
        perfil: Option<&str>,
        autorizado: Autorizacao,
    ) -> Result<Self, String> {
        Ok(Self {
            pasta: t.pasta.clone(),
            arquivo: t.arquivo(versao)?.to_string_lossy().into(),
            versao: versao.into(),
            perfil: perfil.unwrap_or(&t.ficha.perfil).into(),
            perfil_dele: t.ficha.perfil.clone(),
            de_antes: paredes_de_antes(t, versao)?,
            config: t.config.clone(),
            guia: t.guia()?,
            autorizado,
        })
    }

    /// A análise da versão e a lista dela, com os códigos que o trabalho já deu.
    pub fn lista(&self) -> Result<(Relatorio, Lista), String> {
        let (perfil, config) = (&self.perfil, &self.config);
        if *perfil == self.perfil_dele {
            resolver_paredes(&self.pasta, &self.de_antes, perfil, config, self.autorizado)?;
        }
        let r = analise_autorizada(&self.arquivo, perfil, config, self.autorizado)?.relatorio;
        let achados = diagnosticar(&r, &config.perfil(perfil)?, usize::MAX);
        let l = Lista::ler(&self.pasta)?.seguinte(&self.versao, perfil, achados);
        l.gravar(&self.pasta)?;
        self.resolver(&l, &r)?;
        Ok((r, l))
    }

    fn resolver(&self, l: &Lista, r: &Relatorio) -> Result<(), String> {
        if self.perfil == self.perfil_dele {
            resolver_parede(&self.pasta, l, r)?;
        }
        Ok(())
    }

    /// A mesma, e a de nenhuma peça no trabalho que começou do zero.
    fn lista_ou_vazia(&self, exame: &Exame) -> Result<(Relatorio, Lista), String> {
        match self.lista() {
            Err(e) if e.ends_with(SEM_PECA) => {
                let l = Lista::ler(&self.pasta)?.seguinte(&self.versao, &self.perfil, vec![]);
                // Sem peça não há o que medir, e tudo o que a primeira trouxer é novo.
                let r = Relatorio {
                    versao: VERSAO,
                    perfil: exame.perfil.into(),
                    ..Relatorio::default()
                };
                Ok((r, l))
            }
            r => r,
        }
    }

    /// Atende o pedido na figura da sessão, sem gravar versão.
    pub fn atender(
        &self,
        s: &mut Sessao,
        pedido: &Value,
        simular: bool,
    ) -> Result<Atendido, String> {
        self.com(simular, |a| a.atender(s, pedido))
    }

    /// O mesmo, com o que a linha de comando pediu: só simular, e a figura de antes e a de
    /// depois, se for para desenhar.
    pub(super) fn atender_como(
        &self,
        s: &mut Sessao,
        pedido: &Value,
        o: &Opcoes,
    ) -> Result<Atendido, String> {
        self.com(o.tem("simular"), |a| {
            let a = Atendente {
                imagem: o.valor("imagem").is_some(),
                finais: Map::new(),
                ..*a
            };
            a.atender(s, pedido)
        })
    }

    /// Segue uma linha na figura da sessão, sem gravar versão.
    pub fn seguir(&self, s: &mut Sessao, l: &Linha, simular: bool) -> Result<Seguida, String> {
        let uso = Uso::novo(&self.config, &self.perfil)?;
        let nomes = Nomes::novos(&uso, &s.trabalho.medidas()?);
        self.com(simular, |a| a.seguir(s, l, &nomes))
    }

    /// Responde a uma pergunta sobre a figura da sessão. Não muda nada.
    pub fn mostrar(&self, s: &Sessao, p: &Pergunta) -> Result<String, String> {
        let uso = Uso::novo(&self.config, &self.perfil)?;
        let nomes = Nomes::novos(&uso, &s.trabalho.medidas()?);
        self.com(true, |a| a.mostrar(s, p, &nomes))
            .map(|r| r.texto())
    }

    /// A lista da figura como a sessão está, com o que ela ainda não gravou.
    pub fn problemas(&self, s: &Sessao) -> Result<Lista, String> {
        self.com(true, |a| a.problemas(s))
    }

    pub fn problemas_onde(&self, s: &Sessao, c: &Condicao) -> Result<Vec<String>, String> {
        let uso = Uso::novo(&self.config, &self.perfil)?;
        let nomes = Nomes::novos(&uso, &s.trabalho.medidas()?);
        self.com(true, |a| a.problemas_onde(s, c, &nomes))
    }

    /// Se a figura desta partida já tinha o problema `codigo` da `lista`. Nada é anotado.
    pub fn tinha(&self, lista: &Lista, codigo: &str) -> Result<bool, String> {
        let (perfil, config) = (&self.perfil, &self.config);
        let r = analise_autorizada(&self.arquivo, perfil, config, self.autorizado)?.relatorio;
        let achados = diagnosticar(&r, &config.perfil(perfil)?, usize::MAX);
        let l = lista.seguinte(&self.versao, perfil, achados);
        Ok(l.itens.iter().any(|p| p.codigo == codigo))
    }

    /// Com o perfil, o bico e a camada que o arquivo da figura pede.
    pub(crate) fn com_figura(mut self, f: &Figura) -> Result<Self, String> {
        let e = &f.entrega;
        if let Some(p) = &e.perfil {
            self.perfil.clone_from(p);
        }
        let mut o = Map::new();
        for (k, v) in [("bico_mm", e.bico_mm), ("camada_mm", e.camada_mm)] {
            o.extend(v.map(|v| (k.to_owned(), json!(v))));
        }
        if !o.is_empty() {
            let v = json!({"perfis": {&self.perfil: o}});
            self.config = self.config.com("figura", &v)?;
        }
        Ok(self)
    }

    /// O que as contas podem usar: os números do perfil e estas medidas.
    pub(super) fn nomes(&self, medidas: &Medidas) -> Result<Nomes, String> {
        Ok(Nomes::novos(
            &Uso::novo(&self.config, &self.perfil)?,
            medidas,
        ))
    }

    /// Cada regra do arquivo da figura, medida na sessão.
    pub(crate) fn comparar(
        &self,
        s: &Sessao,
        f: &Figura,
        nomes: &Nomes,
    ) -> Result<Vec<Item>, String> {
        self.com(true, |a| a.comparar(s, f, nomes))
    }

    /// Faz o que falta para a figura ficar como o arquivo manda, sem gravar versão.
    pub(super) fn cumprir(
        &self,
        s: &mut Sessao,
        f: &Figura,
        nomes: &Nomes,
    ) -> Result<Cumprida, String> {
        self.com(false, |a| a.cumprir(s, f, nomes))
    }

    fn com<R>(&self, simular: bool, faz: impl FnOnce(&Atendente) -> R) -> R {
        let exame = Exame {
            config: &self.config,
            perfil: &self.perfil,
            guia: &self.guia,
            pasta: &self.pasta,
            autorizado: self.autorizado,
        };
        let a = Atendente {
            medidor: &exame,
            antes: &|| self.lista_ou_vazia(&exame),
            simular,
            imagem: false,
            ensaio: false,
            finais: Map::new(),
        };
        faz(&a)
    }

    /// Grava a versão e, se o pedido já a mediu, guarda a conta. Diz onde ficou.
    pub fn gravar(
        &self,
        s: &mut Sessao,
        rotulo: Option<&str>,
        medida: Option<&(Relatorio, Lista)>,
    ) -> Result<String, String> {
        let nova = s.gravar(rotulo)?;
        let arquivo = s.trabalho.arquivo(&nova)?;
        if let Some((r, l)) = medida {
            guardar_analise(&arquivo.to_string_lossy(), &self.perfil, &self.config, r)?;
            let l = Lista {
                versao: nova.clone(),
                ..l.clone()
            };
            l.gravar(&s.trabalho.pasta)?;
            self.resolver(&l, r)?;
        }
        Ok(format!(
            "{} → {nova}, em {}",
            self.versao,
            arquivo.display()
        ))
    }
}

const USO: &str = "pedir NOME VERBO [\"ÁREA\"] [campo=valor]... [--simular] [--rotulo R] \
                   [--imagem ARQ.png] [--sem-sombra] [--autorizar fora,dinheiro]\n     \
                   mixer pedir NOME '{\"pedido\": \"engrossar\", \"em\": \"indicador direito\", \
                   \"ate\": 1.6}' | PEDIDO.json\n     mixer ref VERBO   mostra os campos de cada um";

/// Junta o que veio solto num pedido: o verbo, a área e os campos.
fn ler(palavras: &[&str], verbo: impl Fn(&str) -> Result<Verbo, String>) -> Result<Value, String> {
    let [nome, resto @ ..] = palavras else {
        return uso(USO);
    };
    let json = nome.starts_with('{') || nome.ends_with(".json");
    if json && resto.is_empty() {
        return json_de(nome);
    }
    let campos = &verbo(nome)?.parametros["properties"];
    let mut o = Map::new();
    let mut soltos = Vec::new();
    for p in resto {
        let campo = p.split_once('=').filter(|(k, _)| {
            let letra = |c: char| c.is_ascii_lowercase() || c == '_' || c.is_ascii_digit();
            !k.is_empty() && k.chars().all(letra)
        });
        match campo {
            Some((k, v)) => {
                if o.insert(k.into(), valor(v)?).is_some() {
                    return Err(format!("{k} está duas vezes"));
                }
            }
            None => soltos.push(*p),
        }
    }
    // O que não tem nome é a área ou, em quem não tem área, a lista de códigos ou de peças.
    if !soltos.is_empty() {
        let lista = ["quais", "pecas"]
            .into_iter()
            .find(|k| !campos[*k].is_null());
        let (k, v) = match lista {
            _ if !campos["em"].is_null() => match soltos[..] {
                [um] => ("em", valor(um)?),
                _ => {
                    return Err(format!(
                        "não entendi {:?}: a área vai entre aspas, e o resto é campo=valor",
                        soltos[1]
                    ));
                }
            },
            Some(k) => (k, json!(soltos.join(","))),
            None => return Err(format!("não entendi {:?}: use campo=valor", soltos[0])),
        };
        if o.insert(k.into(), v).is_some() {
            return Err(format!("{k} está duas vezes"));
        }
    }
    o.insert("pedido".into(), json!(nome));
    Ok(Value::Object(o))
}

/// Área em JSON continua JSON; o resto é texto, e o verbo sabe o que ele é.
fn valor(t: &str) -> Result<Value, String> {
    if t.trim_start().starts_with('{') {
        return json_de(t);
    }
    Ok(json!(t))
}

/// "não fiz" e o que dá para fazer.
pub(super) fn recusado(r: &Recusa, ficou: &str) -> String {
    const CABEM: usize = 5;
    let mut l = vec![format!("não fiz: {}", curto(&r.motivo, 400))];
    if !r.saidas.is_empty() {
        l.push("opções:".into());
        l.extend(
            r.saidas
                .iter()
                .take(CABEM)
                .map(|s| format!("  - {}", curto(s, 200))),
        );
    }
    l.push(format!("a figura continua como estava: {ficou}"));
    l.join("\n")
}

/// Até 8 linhas: o que valeu, o que mudou, a montagem e o que sobrou.
pub(super) fn contado(a: &Atendido, alvo: &str) -> Vec<String> {
    const PASSOS: usize = 2;
    let mut l = Vec::new();
    if !a.valores.is_empty() {
        l.push(curto(
            &format!("{}: {}", a.nome, a.valores.join(" · ")),
            400,
        ));
    }
    if let Some(c) = &a.conserto {
        l.extend(contar(c, alvo).into_iter().take(6));
        return l;
    }
    let feitos: Vec<_> = a.passos.iter().flat_map(|r| &r.medidas).collect();
    l.extend(
        feitos
            .iter()
            .take(PASSOS)
            .map(|(op, c)| format!("{op}: {}", mudou(c))),
    );
    if feitos.len() > PASSOS {
        l.push(format!("e mais {} operação(ões)", feitos.len() - PASSOS));
    }
    let avisos: Vec<&str> = a
        .passos
        .iter()
        .flat_map(|r| &r.avisos)
        .map(String::as_str)
        .collect();
    if !avisos.is_empty() {
        l.push(format!("aviso: {}", curto(&avisos.join("; "), 250)));
    }
    if let Some(c) = &a.conjunto {
        l.push(format!("montagem: {}", c.em_texto()));
    }
    if !a.riscos.is_empty() {
        l.push(format!("risco: {}", curto(&a.riscos.join("; "), 300)));
    }
    if !a.alternativas.is_empty() {
        l.push(format!(
            "alternativas: {}",
            curto(&a.alternativas.join("; "), 300)
        ));
    }
    l
}

/// Onde dá para cortar.
pub(super) fn cortes(a: &Atendido, alvo: &str) -> String {
    let Some(p) = a.cortes.first() else {
        return "não achei corte que valha a pena: nenhuma parte do mapa tem cor, material ou \
                balanço que peça outra peça, com uma borda que dê para cortar. Para cortar assim \
                mesmo, diga a área"
            .into();
    };
    let mut l = vec![format!(
        "{} corte(s) que valem a pena, os melhores antes:",
        a.cortes.len()
    )];
    l.extend(a.cortes.iter().map(|c| curto(&c.em_texto(), 220)));
    let peca = format!("{} peca={}", json!(p.area), p.peca);
    l.push(format!(
        "nada foi cortado. Para cortar: pedir {alvo} separar {peca}"
    ));
    l.join("\n")
}

/// Atende um pedido na sessão e diz o que deu, sem gravar. `Err` também é resposta.
pub fn na_sessao(s: &mut Sessao, palavras: &[&str]) -> Result<String, String> {
    let (simular, palavras): (Vec<&str>, Vec<&str>) =
        palavras.iter().partition(|p| **p == "--simular");
    let pedido = ler(&palavras, |n| s.registro.verbo(n))?;
    let versao = s.trabalho.estado.atual.clone();
    let p = Partida::de(&s.trabalho, &versao, None, s.autorizado)?;
    let a = p.atender(s, &pedido, !simular.is_empty())?;
    if let Some(r) = &a.recusa {
        return Err(recusado(r, &s.lugar()));
    }
    let nome = s.trabalho.ficha.nome.clone();
    if !a.cortes.is_empty() || pedido["em"].is_null() && a.passos.is_empty() && a.conserto.is_none()
    {
        return Ok(cortes(&a, &nome));
    }
    let mut l = contado(&a, &nome);
    l.push(s.lugar());
    Ok(l.join("\n"))
}

pub fn pedir(args: &[&str]) -> Result<String, Falha> {
    let o = Opcoes::ler(
        args,
        &["rotulo", "autorizar", "imagem"],
        &["simular", "sem-sombra"],
    )?;
    let [alvo, palavras @ ..] = &o.livres[..] else {
        return uso(USO);
    };
    if palavras.is_empty() {
        return uso(USO);
    }
    let t = abrir(alvo)?;
    let versao = t.estado.atual.clone();
    let p = Partida::de(&t, &versao, None, autorizacao(o.valor("autorizar"))?)?;
    let mut s = Sessao::abrir(t)?;
    s.autorizado = p.autorizado;
    let pedido = ler(palavras, |n| s.registro.verbo(n))?;
    let simular = o.tem("simular");
    let mut a = p.atender_como(&mut s, &pedido, &o)?;
    if let Some(r) = &a.recusa {
        return Err(Falha::Nao(recusado(r, &versao)));
    }
    if a.passos.is_empty() && a.conserto.is_none() {
        return Ok(cortes(&a, alvo));
    }
    let mut l = contado(&a, alvo);
    l.push(if a.passos.is_empty() {
        format!("nada mudou, segue a {versao}")
    } else if simular {
        format!("só simulei: nenhuma versão criada, segue a {versao}")
    } else {
        p.gravar(&mut s, o.valor("rotulo"), a.medida.as_ref())?
    });
    if !a.passos.is_empty() {
        l.extend(imagem(a.cenas.take(), &o)?);
    }
    Ok(l.join("\n"))
}

/// O antes e depois de um pedido feito, se `--imagem` veio.
pub(super) fn imagem(cenas: Option<[Cena; 2]>, o: &Opcoes) -> Result<Option<String>, String> {
    let (Some(c), Some(destino)) = (cenas, o.valor("imagem")) else {
        return Ok(None);
    };
    lado::antes_e_depois(c, Path::new(destino), o.tem("sem-sombra")).map(Some)
}

/// O pedido `consertar` com os códigos soltos e, se vier, `com=NOME`.
pub fn conserto(palavras: &[&str]) -> Value {
    let (com, quais): (Vec<&str>, Vec<&str>) = palavras.iter().partition(|p| p.starts_with("com="));
    let mut v = json!({"pedido": "consertar", "quais": quais});
    if let Some(c) = com.last() {
        v[COM] = json!(&c[4..]);
    }
    v
}

/// As palavras de uma linha da sessão, com o que está entre aspas junto.
pub fn palavras(linha: &str) -> Vec<String> {
    let (mut l, mut atual, mut aspas) = (Vec::new(), String::new(), None);
    let mut tem = false;
    for c in linha.chars() {
        match aspas {
            Some(a) if c == a => aspas = None,
            Some(_) => atual.push(c),
            None if c == '"' && !atual.starts_with('{') || c == '\'' => {
                (aspas, tem) = (Some(c), true)
            }
            None if c.is_whitespace() && !atual.starts_with('{') => {
                if tem || !atual.is_empty() {
                    l.push(std::mem::take(&mut atual));
                }
                tem = false;
            }
            None => atual.push(c),
        }
    }
    if tem || !atual.is_empty() {
        l.push(atual.trim_end().into());
    }
    l
}
