//! O terminal da linha: `linha NOME` sem pedido. A figura fica na memória, cada linha vale na
//! hora, e a pergunta do motor se responde com o número da opção.

use super::{
    linha::{da_pergunta, e_json, em_json, ler, pergunta, repartir, saber, seguida},
    ordens,
    teclado::{Ajudante, Teclado},
    treino::Treino,
    variar,
};
use crate::{
    manual,
    olhar::lado,
    opcoes::Opcoes,
    pedir::Partida,
    plugin::autorizacao,
    saida::Falha,
    sessao::info,
    trabalho::{abrir as abrir_trabalho, avisar, curto},
};
use motor::{
    Cena,
    contrato::Registro,
    frase::REPITA,
    linha::{MOLDES, Ordem, Saber, areas, corrigir, pronta},
    sessao::Sessao,
    zona::Zona,
};
use std::io::{BufRead, Write};

const AJUDA: &str = "\
em \"ÁREA\" onde CONDIÇÃO: AÇÃO campo=valor; AÇÃO     muda a figura
  prontas: igual a \"OUTRA\" · aumentar 10% · como em v02 · separar · passar para=PEÇA
simular LINHA    só diz o que daria                  LINHA com imagem   desenha antes e depois
simular em \"ÁREA\": AÇÃO campo={1.2 | 1.6}           compara, e `escolher 2` fica com um
mostrar COLUNAS de partes onde CONDIÇÃO até N       só responde
ajuda ordens     comparar, ver, travar, aceitar, chamar, exportar...
desfazer · refazer                                  a última linha inteira
gravar [rótulo]  cria a versão                       imagem [sem sombra]   a versão e a de agora
json [LINHA]     a linha, ou a última, em JSON       nomes    as áreas com nome
ajuda AÇÃO       os campos dela                      onde · info · sair
Tab completa, seta para cima repete, e o número escolhe uma opção";

/// O que se pediu ao abrir o terminal.
#[derive(Debug, PartialEq)]
pub struct Pedido<'a> {
    pub alvo: Option<&'a str>,
    pub treino: bool,
    /// Onde o treino grava o que aconteceu.
    pub registro: Option<&'a str>,
    pub autorizar: Option<&'a str>,
}

/// Se os argumentos pedem o terminal, e não uma linha só.
pub fn pedido<'a>(args: &[&'a str]) -> Option<Pedido<'a>> {
    let o = Opcoes::ler(args, &["autorizar", "registro"], &["treino"]).ok()?;
    let alvo = match o.livres[..] {
        [] if o.tem("treino") => None,
        [a] => Some(a),
        _ => return None,
    };
    Some(Pedido {
        alvo,
        treino: o.tem("treino"),
        registro: o.valor("registro"),
        autorizar: o.valor("autorizar"),
    })
}

/// O que uma linha digitada deu.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Resposta {
    pub texto: String,
    /// O motor não soube ler o que foi digitado.
    pub nao_entendi: bool,
}

struct Mesa {
    s: Sessao,
    /// No treino, nada pode sair da cópia.
    treino: bool,
    saber: Saber,
    /// Quantos passos havia antes e depois de cada linha que valeu.
    feitas: Vec<[usize; 2]>,
    desfeitas: Vec<[usize; 2]>,
    /// As linhas prontas que os números da última resposta escolhem.
    opcoes: Vec<String>,
    ultima: String,
}

fn pecas(c: &Cena) -> Vec<String> {
    c.objetos.iter().map(|o| o.nome.clone()).collect()
}

impl Mesa {
    fn nova(s: Sessao, treino: bool) -> Result<Self, String> {
        let mut saber = saber(&s.trabalho)?;
        saber.pecas = pecas(s.cena());
        Ok(Self {
            s,
            treino,
            saber,
            feitas: vec![],
            desfeitas: vec![],
            opcoes: vec![],
            ultima: String::new(),
        })
    }

    /// Guarda a opção e diz o número dela.
    fn numerar(&mut self, linha: String) -> usize {
        self.opcoes.push(linha);
        self.opcoes.len()
    }

    fn responder(&mut self, digitado: &str) -> Resposta {
        let t = digitado.trim();
        // O número escolhe uma vez só: depois de outra linha, as opções são outras.
        let opcoes = std::mem::take(&mut self.opcoes);
        let numero = t.strip_prefix("escolher ").unwrap_or(t).trim();
        // Sem opção na tela, `escolher` pega as do último ensaio: isso é uma ordem.
        let da_tela = numero == t || !opcoes.is_empty();
        if let Some(n) = numero.parse::<usize>().ok().filter(|_| da_tela) {
            let Some(l) = n.checked_sub(1).and_then(|n| opcoes.get(n)).cloned() else {
                let quantas = opcoes.len();
                self.opcoes = opcoes;
                return certa(match quantas {
                    0 => "não há opção para escolher agora".into(),
                    q => format!("não há opção {n}: são {q}"),
                });
            };
            let mut r = self.linha(&l);
            r.texto = format!("{l}\n{}", r.texto);
            return r;
        }
        let (comando, resto) = t.split_once(' ').unwrap_or((t, ""));
        let resto = resto.trim();
        let r = match (comando, resto) {
            ("ajuda", "") => Ok(AJUDA.into()),
            ("ajuda", "ordens") => {
                let l: Vec<&str> = MOLDES.iter().map(|m| m.exemplo).collect();
                Ok(l.join("\n"))
            }
            ("ajuda", acao) => manual::referencia(&[acao]),
            ("onde", "") => Ok(self.s.lugar()),
            ("info", "") => Ok(info(self.s.cena())),
            ("nomes", "") => Ok(self.nomes()),
            ("desfazer", "") => self.desfazer(),
            ("refazer", "") => self.refazer(),
            ("imagem", "" | "sem sombra") => self.imagem(!resto.is_empty()),
            ("gravar", rotulo) => self.gravar(rotulo),
            ("json", "") if self.ultima.is_empty() => Err("ainda não há linha para mostrar".into()),
            ("json", "") => em_json(&self.ultima, &self.s.registro),
            ("json", l) => em_json(l, &self.s.registro),
            _ => return self.linha(t),
        };
        certa(r.unwrap_or_else(|e| format!("erro: {e}")))
    }

    fn nomes(&self) -> String {
        if self.saber.areas.is_empty() {
            return "nenhuma área tem nome: use `partes` e `nomear`, ou diga por cor, lado e altura"
                .into();
        }
        self.saber.areas.join(", ")
    }

    fn linha(&mut self, t: &str) -> Resposta {
        t.clone_into(&mut self.ultima);
        let (linha, ordens) = match repartir(t) {
            Ok(x) => x,
            Err(e) => return self.nao_li(t, &e),
        };
        if ordens.is_empty() {
            return self.uma(t).0;
        }
        let mut sai = Vec::new();
        if !linha.is_empty() {
            let (r, fez) = self.uma(&linha);
            // Sem a linha, as ordens olhariam para outra figura.
            if !fez {
                return r;
            }
            sai.push(r.texto);
        }
        for o in &ordens {
            match self.ordem(o) {
                Ok(t) | Err(Falha::Nao(t)) => sai.push(t),
                Err(Falha::Erro(e)) => {
                    sai.push(format!("erro: {e}"));
                    break;
                }
            }
        }
        certa(sai.join("\n"))
    }

    fn ordem(&mut self, o: &Ordem) -> Result<String, Falha> {
        let antes = (self.s.trabalho.estado.atual.clone(), self.s.passos().len());
        let r = match o.nome.as_str() {
            "desfazer" => self.desfazer()?,
            "refazer" => self.refazer()?,
            "escolher" => {
                let n = o.campos["opcao"].as_u64().unwrap_or_default();
                let l = variar::escolhida(&self.s, n as usize)?;
                format!("{l}\n{}", self.uma(&l).0.texto)
            }
            "serviu" | "nao serviu" if self.treino => {
                return Err(Falha::Erro(format!(
                    "no treino, `{}` mudaria a configuração de verdade: use fora dele",
                    o.nome
                )));
            }
            _ => {
                let r = ordens::fazer(o, &mut self.s)?;
                // Noutra versão, os passos de antes não são mais os desta figura.
                if antes != (self.s.trabalho.estado.atual.clone(), self.s.passos().len()) {
                    self.feitas.clear();
                    self.desfeitas.clear();
                }
                r
            }
        };
        // Um nome novo ou uma versão nova já servem na linha seguinte.
        self.saber = saber(&self.s.trabalho)?;
        self.saber.pecas = pecas(self.s.cena());
        Ok(r)
    }

    /// O erro de uma linha que não se leu, com a que se quis escrever, se ela for clara.
    fn nao_li(&mut self, t: &str, e: &str) -> Resposta {
        let mut texto = format!("erro: {}", curto(e, 600));
        if let Some(l) = corrigir(t, &self.s.registro, &self.saber) {
            let n = self.numerar(l.clone());
            texto += &format!("\nquis dizer:\n  {n}) {l}");
        }
        Resposta {
            texto,
            nao_entendi: true,
        }
    }

    /// Uma linha sem ordens, e se ela foi feita.
    fn uma(&mut self, t: &str) -> (Resposta, bool) {
        let antes = self.s.passos().len();
        let r = self.seguir(t);
        self.saber.pecas = pecas(self.s.cena());
        let depois = self.s.passos().len();
        if depois > antes {
            self.feitas.push([antes, depois]);
            self.desfeitas.clear();
        }
        match r {
            Ok((texto, fez)) => (certa(texto), fez),
            Err(e) if e.contains(REPITA) => (certa(self.duvida(t, &e)), false),
            Err(e) => (self.nao_li(t, &e), false),
        }
    }

    /// O que deu, e se foi feito. `Err` é linha que não se leu ou que nem começou.
    fn seguir(&mut self, t: &str) -> Result<(String, bool), String> {
        let versao = self.s.trabalho.estado.atual.clone();
        let quem = self.s.autorizado;
        if let Some(q) = pergunta(t)? {
            let p = Partida::de(&self.s.trabalho, &versao, None, quem)?;
            let mut diz = p.mostrar(&self.s, &q)?;
            if let Some(c) = da_pergunta(&self.s, &q)? {
                diz = format!("{diz}\n{c}");
            }
            return Ok((diz, true));
        }
        let l = variar::opcoes(t, &self.s.registro)?;
        if !l.is_empty() {
            let e = variar::ensaiar(&mut self.s, l, None)?;
            self.opcoes = e.linhas;
            return Ok((e.texto, false));
        }
        let l = ler(t, &self.s.registro)?;
        let p = Partida::de(&self.s.trabalho, &versao, l.perfil.as_deref(), quem)?;
        let r = p.seguir(&mut self.s, &l, false)?;
        if let Some(e) = &r.recusa {
            if e.motivo.contains(REPITA) {
                return Err(e.motivo.clone());
            }
            let mut sai = vec![format!("não fiz: {}", curto(&e.motivo, 400))];
            let (mut prontas, mut outras) = (Vec::new(), Vec::new());
            for o in &e.saidas {
                match pronta(&l, r.passos.len(), o, &self.s.registro) {
                    Some(nova) => {
                        let n = self.numerar(nova.escrever(&self.s.registro));
                        prontas.push(format!("  {n}) {}", curto(o, 200)));
                    }
                    None => outras.push(format!("  - {}", curto(o, 200))),
                }
            }
            if !prontas.is_empty() {
                sai.push("escolha pelo número:".into());
                sai.extend(prontas);
            }
            if !outras.is_empty() {
                sai.push("ou escreva outra linha com:".into());
                sai.extend(outras);
            }
            sai.push(format!("a figura continua como estava: {}", self.s.lugar()));
            return Ok((sai.join("\n"), false));
        }
        let mut sai = seguida(&r, &self.s.trabalho.ficha.nome);
        if l.simular {
            sai.push("só simulei: nada mudou".into());
        }
        if let Some(c) = r.cenas {
            sai.push(self.lado_a_lado(c, l.sem_sombra)?);
        }
        sai.push(self.s.lugar());
        if let Some(f) = r.de_fora {
            sai.push(format!("{}. Para incluir, escolha pelo número:", f.diz));
            for l in f.linhas {
                let n = self.numerar(l.clone());
                sai.push(format!("  {n}) {}", curto(&l, 200)));
            }
        }
        Ok((sai.join("\n"), !l.simular))
    }

    fn lado_a_lado(&self, cenas: [Cena; 2], sem_sombra: bool) -> Result<String, String> {
        let t = &self.s.trabalho;
        let destino = t.pasta.join(format!("linha_{}_agora.png", t.estado.atual));
        lado::antes_e_depois(cenas, &destino, sem_sombra)
    }

    fn imagem(&self, sem_sombra: bool) -> Result<String, String> {
        let t = &self.s.trabalho;
        let cenas = [t.cena(&t.estado.atual)?, self.s.cena().clone()];
        self.lado_a_lado(cenas, sem_sombra)
    }

    /// A área serve para mais de uma: cada número vira a mesma linha com a opção dita.
    fn duvida(&mut self, t: &str, e: &str) -> String {
        let (Ok(guia), posta) = (self.s.trabalho.guia(), self.s.cena().toda_no_lugar()) else {
            return format!("erro: {e}");
        };
        let em_duvida = |a: &String| {
            let r = guia.seguir(&Zona::Area(a.clone()), &[], &posta);
            r.is_err_and(|e| e.contains(REPITA))
        };
        let lugar = areas(t).into_iter().find(|(a, _)| em_duvida(a));
        let Some((_, lugar)) = lugar else {
            return format!("erro: {e}");
        };
        let quantas = (1..)
            .take_while(|n| e.contains(&format!("\n  {n}) ")))
            .count();
        for n in 1..=quantas {
            let l = format!("{}, opção {n}{}", &t[..lugar.end], &t[lugar.end..]);
            self.numerar(l);
        }
        e.replace(
            REPITA,
            "escolha pelo número, ou escreva a área de outro jeito",
        )
    }

    /// Volta a última linha inteira ou, sem linha, uma versão.
    fn desfazer(&mut self) -> Result<String, String> {
        let agora = self.s.passos().len();
        let linha = self.feitas.pop().filter(|l| l[1] == agora);
        let ate = linha.map_or(agora.saturating_sub(1), |l| l[0]);
        let onde = loop {
            let onde = self.s.desfazer()?;
            if self.s.passos().len() <= ate {
                break onde;
            }
        };
        self.desfeitas.extend(linha);
        Ok(onde)
    }

    fn refazer(&mut self) -> Result<String, String> {
        let agora = self.s.passos().len();
        let linha = self.desfeitas.pop().filter(|l| l[0] == agora);
        let onde = loop {
            let onde = self.s.refazer()?;
            if linha.is_none_or(|l| self.s.passos().len() >= l[1]) {
                break onde;
            }
        };
        self.feitas.extend(linha);
        Ok(onde)
    }

    fn gravar(&mut self, rotulo: &str) -> Result<String, String> {
        let v = self.s.gravar(Some(rotulo).filter(|r| !r.is_empty()))?;
        self.feitas.clear();
        self.desfeitas.clear();
        let onde = self.s.trabalho.arquivo(&v)?;
        Ok(format!("gravei a {v}, em {}", onde.display()))
    }
}

fn certa(texto: String) -> Resposta {
    Resposta {
        texto,
        nao_entendi: false,
    }
}

/// O terminal, até `sair` ou o fim da entrada.
pub fn abrir(p: &Pedido, mut entrada: impl BufRead, mut saida: impl Write) -> Result<(), String> {
    let mut diz = |t: &str| {
        let r = writeln!(saida, "{t}").and_then(|()| saida.flush());
        r.map_err(|e| e.to_string())
    };
    let mut treino = if p.treino {
        Some(Treino::novo(p.alvo, p.registro)?)
    } else {
        None
    };
    let alvo = match &treino {
        Some(t) => t.alvo(),
        None => p.alvo.unwrap_or_default().into(),
    };
    if p.alvo.is_some_and(e_json) && !p.treino {
        return Err("diga o nome do trabalho antes do pedido: linha NOME PEDIDO.json".into());
    }
    let t = abrir_trabalho(&alvo)?;
    let havia = t.estado.rascunho.is_some();
    avisar(&t);
    let mut s = Sessao::continuar(t)?;
    s.autorizado = autorizacao(p.autorizar)?;
    let ajudante = |m: &Mesa| Ajudante {
        registro: Registro::de(&m.s.trabalho.config),
        saber: m.saber.clone(),
    };
    let mut m = Mesa::nova(s, p.treino)?;
    let mut teclado = Teclado::novo(ajudante(&m), &mut entrada)?;
    if let Some(t) = &treino {
        diz(&t.aviso())?;
    }
    let recuperei = if havia { "recuperei o rascunho: " } else { "" };
    diz(&format!(
        "{recuperei}{}, {}\nescreva uma linha; `ajuda` mostra como, Tab completa, `sair` termina",
        m.s.lugar(),
        info(m.s.cena())
    ))?;
    while let Some(l) = teclado.linha()? {
        let l = l.trim();
        match l {
            "" => continue,
            "sair" => break,
            _ => {}
        }
        let r = m.responder(l);
        diz(&r.texto)?;
        if let Some(t) = &mut treino {
            t.anotar(l, &r)?;
        }
        teclado.saber(m.saber.clone());
    }
    if let Some(t) = treino {
        return diz(&t.fim());
    }
    if !m.s.passos().is_empty() {
        diz(&format!(
            "fica o rascunho: {}. Ele volta em `linha {alvo}`, e `gravar` cria a versão",
            m.s.lugar()
        ))?;
    }
    Ok(())
}
