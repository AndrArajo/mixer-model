//! A sessão: o modelo fica na memória e recebe um pedido atrás do outro. Todo
//! pedido passa pela conferência; o que não passa volta sozinho.

use crate::{
    Cena, Objeto,
    aceitos::{ParedeAceita, mexidas},
    arquivos::SEM_PECA,
    camadas::Config,
    conferencia::{
        Conferencia, Copias, Lisas, Regras, Trava, conferir_arranjo, conferir_com, conferir_copias,
        travadas,
    },
    contrato::{Chamada, Contrato, Dado, Registro, Uso},
    esforco::Cargas,
    formula::{
        guarda::{Guarda, cuida},
        real::acompanhar,
    },
    guia::{Achada, Guia},
    livre::invadiu,
    medida::Medidas,
    operacoes::{com_modificadores, copias},
    plano::Plano,
    plugin::{Autorizacao, Meio, Tipo},
    regiao::Forma,
    trabalho::{Evento, Fim, Nova, Passo, Rascunho, Tentativa, Trabalho},
    zona::{MARGEM, Zona},
};
use glam::DAffine3;
use rayon::prelude::*;
use serde_json::Value;
use std::{collections::BTreeMap, path::Path, time::Instant};

/// As operações que fazem peça sem precisar de outra: uma delas começa o trabalho vazio.
const DO_ZERO: [&str; 3] = ["peca_formula", "criar", "trazer"];

/// O que um pedido deu.
#[derive(Clone, Debug)]
pub struct Resultado {
    pub nome: String,
    /// Cada operação e o que ela mudou.
    pub medidas: Vec<(String, Conferencia)>,
    /// Por que voltou. Vazio quando passou.
    pub motivos: Vec<String>,
    pub avisos: Vec<String>,
    /// A figura nova, só quando passou.
    pub cena: Option<Cena>,
    pub segundos: f64,
    /// Número no histórico.
    pub tentativa: usize,
    /// As peças que mudaram com a parede fina aceita por escrito.
    pub parede_em: Vec<String>,
}

/// Mudança feita fora do motor: por um plug-in ou à mão em outro programa.
pub struct Proposta {
    pub nome: String,
    pub cena: Cena,
    pub zona: Zona,
    pub margem: f64,
    pub altera: Vec<Dado>,
    pub mudanca_max_mm: f64,
    /// O pedido que gerou a proposta, para o histórico.
    pub pedido: Value,
    pub plugin: Option<Value>,
}

/// Os programas de fora que participaram de uma tentativa, para o histórico.
#[derive(Default)]
struct Fora {
    /// Quem propôs a mudança inteira.
    plugin: Option<Value>,
    /// Quem fez uma operação do plano.
    plugins: Vec<Value>,
}

impl Fora {
    fn de(plugin: Option<Value>) -> Self {
        Self {
            plugin,
            plugins: vec![],
        }
    }
}

/// Onde a sessão estava, para voltar.
pub struct Marca {
    passos: usize,
    cena: Option<Cena>,
}

pub struct Sessao {
    pub trabalho: Trabalho,
    pub registro: Registro,
    /// O que o dono da figura deixa os plug-ins fazerem. Nunca vem de dentro de um plano.
    pub autorizado: Autorizacao,
    /// A figura já mudou nesta mesma linha: superfície diferente vira aviso, e não recusa.
    pub(super) seguindo: bool,
    /// Ainda há plano B: na recusa, não vale procurar um valor menor.
    pub(super) com_plano_b: bool,
    cena: Cena,
    /// Guardar cada passo no disco, para recuperar se o programa cair.
    salvar_sempre: bool,
}

/// O que vale para todos os pedidos de uma sessão.
struct Contexto<'a> {
    registro: &'a Registro,
    guia: Guia,
    travas: BTreeMap<String, Trava>,
    perfil: &'a str,
    config: &'a Config,
    /// As medidas anotadas no trabalho, para as peças por fórmula.
    medidas: Medidas,
    /// Para o que roda fora do motor.
    pasta: &'a Path,
    lugar: String,
    autorizado: Autorizacao,
    seguindo: bool,
}

impl Contexto<'_> {
    /// As peças que a área diz, para a operação que só vale na peça inteira. `dito` são as do
    /// campo `objeto`. `None` quando a área não escolhe peça: é a figura toda, ou só limita a
    /// peça que o `objeto` já disse.
    fn pecas_da_area(
        &self,
        posta: &Cena,
        zona: &Zona,
        achada: &Achada,
        dito: Option<&[usize]>,
    ) -> Result<Option<Vec<usize>>, String> {
        if achada.zona == Zona::Tudo {
            return Ok(None);
        }
        let nomes = |l: &[usize]| {
            let l: Vec<&str> = l.iter().map(|&i| posta.objetos[i].nome.as_str()).collect();
            l.join(", ")
        };
        let area = match zona {
            Zona::Area(t) | Zona::Nome(t) => Some(format!("{t:?}")),
            _ => None,
        };
        let Some(dito) = dito else {
            if !achada.pecas.is_empty() {
                return Ok(Some(achada.pecas.clone()));
            }
            let todas: Vec<usize> = (0..posta.objetos.len()).collect();
            return Err(format!(
                "vale para a peça inteira, e {} não é o nome de uma peça. Diga qual em objeto ou \
                 na área: {}",
                area.as_deref().unwrap_or("a área"),
                nomes(&todas)
            ));
        };
        // Números na zona só limitam.
        let Some(area) = area else { return Ok(None) };
        let pega = if achada.pecas.is_empty() {
            let faces = self.guia.faces(&achada.zona, posta)?;
            let com = |i: &usize| faces[*i].contains(&true);
            (0..faces.len()).filter(com).collect()
        } else {
            achada.pecas.clone()
        };
        if !pega.iter().all(|i| dito.contains(i)) || !dito.iter().all(|i| pega.contains(i)) {
            return Err(format!(
                "o objeto diz {}, e a área {area} fica em {}: diga um só",
                nomes(dito),
                nomes(&pega)
            ));
        }
        Ok((!achada.pecas.is_empty()).then(|| dito.to_vec()))
    }

    /// Aplica o plano numa cópia. `Err` é pedido errado, que nem começou.
    fn executar(&self, cena: &Cena, plano: &Plano) -> Result<Resultado, String> {
        let inicio = Instant::now();
        let mut r = Resultado {
            nome: plano.nome(),
            medidas: vec![],
            motivos: vec![],
            avisos: plano.avisos.clone(),
            cena: None,
            segundos: 0.0,
            tentativa: 0,
            parede_em: vec![],
        };
        let config = plano.configurar(self.config)?;
        let mut uso = Uso::novo(&config, plano.perfil.as_deref().unwrap_or(self.perfil))?;
        uso.medidas.clone_from(&self.medidas);
        let aceita = plano.aceitar.contains_key("parede");
        let parede = (!aceita).then_some(uso.perfil.parede_min_mm);
        // Conferir todos os pedidos antes de começar: um erro no fim não gasta o começo.
        let chamadas = plano
            .operacoes
            .iter()
            .map(|p| self.registro.chamar_com(&p.op, &p.parametros, &uso))
            .collect::<Result<Vec<_>, _>>()?;
        plano.conferir_versoes(self.registro)?;
        let comeca = |c: &Chamada| DO_ZERO.contains(&c.contrato.nome.as_str());
        if cena.triangulos() == 0 && !chamadas.first().is_some_and(comeca) {
            return Err(SEM_PECA.into());
        }
        for (p, parametros) in chamadas.iter().filter_map(Chamada::de_fora) {
            p.liberar(Tipo::Operacao, parametros, self.autorizado)?;
        }
        let cargas = Cargas::default();
        let meio = Meio {
            pasta: self.pasta,
            versao: self.lugar.clone(),
            guia: &self.guia,
            config: &config,
            perfil: &uso.perfil,
            autorizado: self.autorizado,
            cargas: &cargas,
        };
        let mut atual = cena.clone();
        let mut posta = atual.toda_no_lugar();
        // Os avisos das travas vêm antes dos outros: quem mostra corta o fim da lista.
        let mut das_travas = Vec::new();
        for (p, chamada) in plano.operacoes.iter().zip(&chamadas) {
            let op = &p.op;
            let mut alvo = p.alvo(&atual)?;
            let zona = p.zona.clone().or_else(|| plano.zona.clone());
            let mut zona = zona.or_else(|| chamada.zona()).ok_or(format!(
                "{op}: falta dizer a zona. Para a figura inteira, use \"zona\": \"tudo\""
            ))?;
            let espera: Vec<_> = [&plano.espera, &p.espera]
                .into_iter()
                .flatten()
                .cloned()
                .collect();
            // Trazer a forma de volta serve justamente para a área que mudou demais.
            let mudar_pode = self.seguindo || op == "copiar_superficie";
            let achada = if r.medidas.is_empty() && !mudar_pode {
                self.guia.achar(&zona, &espera, &posta)
            } else {
                self.guia.seguir(&zona, &espera, &posta)
            };
            let mut achada = achada.map_err(|e| format!("{op}: {e}"))?;
            // A área de um plano com outras operações é delas, e não de quem já diz a peça.
            let dela = p.zona.is_some() || chamadas.iter().all(|c| c.contrato.peca_inteira);
            if chamada.contrato.peca_inteira && (dela || p.objetos.is_empty()) {
                let dito = (!p.objetos.is_empty()).then_some(&alvo[..]);
                let l = self.pecas_da_area(&posta, &zona, &achada, dito);
                if let Some(l) = l.map_err(|e| format!("{op}: {e}"))? {
                    alvo = l;
                    // Daqui em diante é o mesmo que ter dito só o objeto.
                    (zona, achada.zona) = (Zona::Tudo, Zona::Tudo);
                }
            }
            let real = achada.pecas.iter().map(|&i| &posta.objetos[i]);
            if let Some(o) = real
                .filter(|o| o.e_real())
                .find(|_| !chamada.contrato.peca_inteira)
            {
                return Err(format!(
                    "{op}: {} é um objeto real: ele acompanha a peça dele, e só muda trocando uma \
                     medida",
                    o.nome
                ));
            }
            com_a_pilha_livre(&atual, &alvo, chamada.contrato)?;
            chamada.contrato.exigir(&atual, &alvo, &achada.zona)?;
            r.avisos.extend(achada.avisos);
            // Quem deu o nome da área, ou escolheu vértice por vértice, já disse onde agir.
            // Números na zona só limitam.
            let dita = matches!(
                zona,
                Zona::Nome(_) | Zona::Area(_) | Zona::Forma(Forma::Grupo { .. })
            );
            let mut alcance = (achada.zona).achar(&posta, &self.guia.regioes, plano.margem)?;
            if dita {
                alcance.dar_folga(chamada.folga());
            }
            let modelo = chamada.modelo().map(|z| self.guia.faces(&z, &posta));
            let modelo = modelo.transpose().map_err(|e| format!("{op}: {e}"))?;
            let onde = alcance.onde(dita).com_modelo(modelo);
            // Na peça mista a operação age na casca; o encaixe exato volta por cima depois.
            let arranjo: Vec<_> = atual.objetos.iter().map(Objeto::sem_malha).collect();
            let mut guarda = Guarda::nova(&atual);
            let mut altera = chamada.contrato.altera.clone();
            let para = chamada.contrato.para_na_trava;
            let travas = |cena: &Cena| {
                if para {
                    travadas(cena, &self.travas)
                } else {
                    vec![]
                }
            };
            let onde = if !cuida(op) && guarda.abrir(&mut atual, &alvo) {
                let aberta = atual.toda_no_lugar();
                // O encontro com a parte exata ganha outros triângulos.
                altera.push(Dado::Triangulos);
                let mut na_casca =
                    (achada.zona).achar(&aberta, &self.guia.regioes, plano.margem)?;
                if dita {
                    na_casca.dar_folga(chamada.folga());
                }
                let modelo = chamada.modelo().map(|z| self.guia.faces(&z, &aberta));
                let modelo = modelo.transpose().map_err(|e| format!("{op}: {e}"))?;
                let onde = na_casca.onde(dita).com_modelo(modelo);
                onde.com_travas(travas(&aberta))
            } else {
                onde.com_travas(travas(&posta))
            };
            let feito = match chamada.de_fora() {
                Some((p, v)) => {
                    let feito = p.mudar(&mut atual, &alvo, (&zona, &achada.zona), v, &meio);
                    feito.map(|()| vec![])
                }
                None => chamada.aplicar_avisando(&mut atual, &alvo, &onde),
            };
            let mut lisas = Lisas::new();
            let feito = feito.and_then(|dela| {
                das_travas.extend(dela.into_iter().map(|a| format!("{op}: {a}")));
                let avisos = if cuida(op) {
                    acompanhar(&guarda, &mut atual, &uso)?;
                    if parede.is_some() {
                        lisas = guarda.lisas(&atual);
                    }
                    guarda.contar(&atual)
                } else {
                    let mut l = guarda.fechar(&mut atual)?;
                    l.extend(acompanhar(&guarda, &mut atual, &uso)?);
                    l
                };
                r.avisos.extend(avisos);
                Ok(())
            });
            if let Err(e) = feito {
                r.motivos.push(format!("{op}: {e}"));
                break;
            }
            let regras = Regras {
                zona: &alcance,
                travas: &self.travas,
                altera: &altera,
                mudanca_max_mm: chamada.contrato.mudanca_max_mm,
                // A forma de uma versão daqui já valeu antes: ela pode voltar como era.
                parede_min_mm: parede.filter(|_| !da_propria_pasta(op, &p.parametros, self.pasta)),
            };
            let copias = copias_feitas(&chamada.copias(), &atual, &alvo)
                .map_err(|e| format!("{op}: {e}"))?;
            let nova = julgar(
                &mut r,
                op,
                (&posta, &arranjo),
                (&atual, &copias, &lisas),
                &regras,
            );
            if r.motivos.is_empty() {
                let l = invadiu(&posta, &nova, &self.guia.livres, &self.guia)?;
                r.motivos
                    .extend(l.into_iter().map(|m| format!("{op}: {m}")));
            }
            if !r.motivos.is_empty() {
                break;
            }
            // A borda da área fica presa no resto: ela muda menos do que o fator pedido.
            let tamanhos = alcance.tamanho(&posta).zip(alcance.tamanho(&nova));
            if let Some((a, b)) =
                tamanhos.filter(|(a, b)| dita && (*b - *a).abs().max_element() >= 0.05)
            {
                let mm = |v: glam::DVec3| {
                    let l = v.to_array().map(|c| format!("{c:.1}").replace('.', ","));
                    l.join(" × ")
                };
                r.avisos
                    .push(format!("{op}: a área foi de {} para {} mm", mm(a), mm(b)));
            }
            if aceita {
                r.parede_em.extend(mexidas(&posta, &nova));
            }
            posta = nova;
        }
        r.parede_em.sort_unstable();
        r.parede_em.dedup();
        r.avisos.splice(0..0, das_travas);
        if let Some(m) = plano.aceitar.get("parede") {
            r.avisos.push(format!("parede fina aceita: {m}"));
        }
        if r.motivos.is_empty() {
            r.cena = Some(atual);
        }
        r.segundos = inicio.elapsed().as_secs_f64();
        Ok(r)
    }

    fn propor(&self, cena: &Cena, p: &Proposta) -> Result<Resultado, String> {
        let inicio = Instant::now();
        let posta = cena.toda_no_lugar();
        let zona = self.guia.achar(&p.zona, &[], &posta)?;
        let alcance = (zona.zona).achar(&posta, &self.guia.regioes, p.margem)?;
        let mut r = Resultado {
            nome: p.nome.clone(),
            medidas: vec![],
            motivos: vec![],
            avisos: zona.avisos,
            cena: None,
            segundos: 0.0,
            tentativa: 0,
            parede_em: vec![],
        };
        let regras = Regras {
            zona: &alcance,
            travas: &self.travas,
            altera: &p.altera,
            mudanca_max_mm: p.mudanca_max_mm,
            parede_min_mm: Some(self.config.perfil(self.perfil)?.parede_min_mm),
        };
        let arranjo: Vec<_> = cena.objetos.iter().map(Objeto::sem_malha).collect();
        let mut chega = p.cena.clone();
        let mut uso = Uso::novo(self.config, self.perfil)?;
        uso.medidas.clone_from(&self.medidas);
        let guarda = Guarda::nova(cena);
        let feito = guarda.fechar(&mut chega).and_then(|mut l| {
            l.extend(acompanhar(&guarda, &mut chega, &uso)?);
            Ok(l)
        });
        match feito {
            Ok(l) => r.avisos.extend(l),
            Err(e) => {
                r.motivos.push(format!("{}: {e}", p.nome));
                return Ok(r);
            }
        }
        let copias = copias_feitas(&[], &chega, &[])?;
        let nova = julgar(
            &mut r,
            &p.nome,
            (&posta, &arranjo),
            (&chega, &copias, &Lisas::new()),
            &regras,
        );
        if r.motivos.is_empty() {
            let l = invadiu(&posta, &nova, &self.guia.livres, &self.guia)?;
            r.motivos
                .extend(l.into_iter().map(|m| format!("{}: {m}", p.nome)));
        }
        if r.motivos.is_empty() {
            r.cena = Some(chega);
        }
        r.segundos = inicio.elapsed().as_secs_f64();
        Ok(r)
    }
}

/// Com um modificador ligado, a figura que se vê não é a malha guardada: a área achada
/// numa não serve na outra.
fn com_a_pilha_livre(cena: &Cena, alvo: &[usize], c: &Contrato) -> Result<(), String> {
    let na_malha = |d: &Dado| matches!(d, Dado::Forma | Dado::Triangulos | Dado::Cor);
    let presa = alvo.iter().find(|&&i| cena.objetos[i].tem_modificador());
    match presa {
        Some(&i) if c.nome != "modificar" && c.altera.iter().any(na_malha) => Err(format!(
            "{}: {} tem modificadores ligados. Antes, use modificar para aplicar ou desligar",
            c.nome, cena.objetos[i].nome
        )),
        _ => Ok(()),
    }
}

/// Se a forma volta de uma versão deste mesmo trabalho.
fn da_propria_pasta(op: &str, parametros: &Value, pasta: &Path) -> bool {
    let arquivo = parametros["arquivo"].as_str();
    op == "copiar_superficie" && arquivo.is_some_and(|a| Path::new(a).parent() == Some(pasta))
}

/// Confere e anota em `r`. Devolve `nova` com as peças no lugar. Do antes vão as peças
/// no lugar e o arranjo delas.
/// As cópias que a operação fez agora e as que a pilha de cada peça faz.
fn copias_feitas(feitas: &[DAffine3], cena: &Cena, alvo: &[usize]) -> Result<Copias, String> {
    let mut l = Copias::new();
    for (i, o) in cena.objetos.iter().enumerate() {
        let mut dela = copias(o)?;
        if alvo.contains(&i) {
            dela.extend(feitas);
        }
        if !dela.is_empty() {
            l.insert(o.nome.clone(), dela);
        }
    }
    Ok(l)
}

fn julgar(
    r: &mut Resultado,
    op: &str,
    (posta, arranjo): (&Cena, &[Objeto]),
    (nova, copias, lisas): (&Cena, &Copias, &Lisas),
    regras: &Regras,
) -> Cena {
    // Cena estragada não tem como ser posta no lugar; a conferência diz o defeito.
    let certa = nova.verificar().is_ok();
    if certa && let Err(e) = com_modificadores(nova) {
        r.motivos.push(format!("{op}: {e}"));
        return posta.clone();
    }
    let guardada = nova;
    let nova = if certa {
        nova.toda_no_lugar()
    } else {
        nova.clone()
    };
    let mut c = conferir_com(posta, &nova, regras, (copias, lisas));
    conferir_arranjo(arranjo, &guardada.objetos, regras.altera, &mut c);
    if c.passou() && c.mudanca.nenhuma() {
        if op == "copiar_cor" && !r.medidas.is_empty() {
            c.avisos.push("a cor já era a mesma".into());
        } else {
            c.motivos.push("não mudou nada".into());
        }
    }
    r.motivos
        .extend(c.motivos.iter().map(|m| format!("{op}: {m}")));
    r.avisos.extend(c.avisos.iter().cloned());
    r.medidas.push((op.into(), c));
    nova
}

impl Sessao {
    /// Abre a versão atual, que não pode ter rascunho.
    pub fn abrir(trabalho: Trabalho) -> Result<Self, String> {
        trabalho.sem_rascunho()?;
        Self::com_rascunho(trabalho, false)
    }

    /// Abre de onde a última sessão parou e passa a salvar cada passo.
    pub fn continuar(trabalho: Trabalho) -> Result<Self, String> {
        Self::com_rascunho(trabalho, true)
    }

    fn com_rascunho(trabalho: Trabalho, salvar_sempre: bool) -> Result<Self, String> {
        let mut s = Self {
            registro: Registro::de(&trabalho.config),
            trabalho,
            autorizado: Autorizacao::default(),
            seguindo: false,
            com_plano_b: false,
            cena: Cena::default(),
            salvar_sempre,
        };
        s.carregar()?;
        Ok(s)
    }

    pub fn cena(&self) -> &Cena {
        &self.cena
    }

    /// Passos que valem e ainda não viraram versão.
    pub fn passos(&self) -> &[Passo] {
        let r = self.trabalho.estado.rascunho.as_ref();
        r.map_or(&[], |r| &r.passos[..r.feitos])
    }

    /// Passa para outra versão. Com passo sem gravar, recusa: eles se perderiam calados.
    pub fn ir(&mut self, versao: &str) -> Result<(), String> {
        if !self.passos().is_empty() {
            return Err(format!(
                "há {} passo(s) sem gravar sobre a {}: use `gravar` ou `desfazer` antes",
                self.passos().len(),
                self.trabalho.estado.atual
            ));
        }
        self.trabalho.apagar_rascunho()?;
        self.trabalho.ir(versao)?;
        self.carregar()
    }

    /// Esquece todos os passos sem gravar.
    pub(super) fn largar(&mut self) -> Result<(), String> {
        self.trabalho.apagar_rascunho()?;
        self.carregar()
    }

    /// Arquivo do ponto em que a sessão está.
    pub fn arquivo(&self) -> String {
        let atual = format!("{}.mixer", self.trabalho.estado.atual);
        self.passos().last().map_or(atual, |p| p.arquivo.clone())
    }

    fn carregar(&mut self) -> Result<(), String> {
        let a = self.trabalho.pasta.join(self.arquivo());
        self.cena = crate::arquivos::ler_ou_vazia(&a, None)?.cena;
        Ok(())
    }

    fn contexto(&self) -> Result<Contexto<'_>, String> {
        Ok(Contexto {
            registro: &self.registro,
            guia: self.trabalho.guia()?,
            travas: self.trabalho.travas()?,
            perfil: &self.trabalho.ficha.perfil,
            config: &self.trabalho.config,
            medidas: self.trabalho.medidas()?,
            pasta: &self.trabalho.pasta,
            lugar: self.lugar(),
            autorizado: self.autorizado,
            seguindo: self.seguindo,
        })
    }

    /// Aplica o plano na figura da sessão. Se a conferência recusar, a figura
    /// continua como estava e o resultado diz por quê.
    pub fn corrigir(&mut self, plano: &Plano) -> Result<Resultado, String> {
        let r = self.contexto()?.executar(&self.cena, plano);
        let de_fora = self.de_fora(plano);
        let pedido = plano.guardado(&self.registro);
        let r = self.registrar(r, &plano.nome(), &pedido, de_fora, false)?;
        self.aceitar(r, Some(plano))
    }

    /// O mesmo caminho para o que veio de fora: ninguém escapa da conferência.
    pub fn propor(&mut self, p: Proposta) -> Result<Resultado, String> {
        let r = self.contexto()?.propor(&self.cena, &p);
        let r = self.registrar(r, &p.nome, &p.pedido, Fora::de(p.plugin), false)?;
        self.aceitar(r, None)
    }

    /// Anota um pedido de fora que não chegou a virar proposta. Devolve o erro.
    pub fn falhou(&mut self, nome: &str, erro: String, pedido: &Value, plugin: Value) -> String {
        let r = self.registrar(
            Err(erro.clone()),
            nome,
            pedido,
            Fora::de(Some(plugin)),
            false,
        );
        r.err().unwrap_or(erro)
    }

    /// Roda vários planos sobre a mesma figura, ao mesmo tempo, sem mudar nada.
    pub fn ensaiar(&mut self, planos: &[Plano]) -> Result<Vec<Result<Resultado, String>>, String> {
        // Cada ensaio precisa de umas três cópias da figura e das árvores de busca.
        const CABEM: usize = 4_000_000;
        // Programa de fora pode ocupar a máquina inteira: com ele, um ensaio por vez.
        let fora = |p: &Plano| !p.guardado(&self.registro)["usa"].is_null();
        let juntos = if planos.iter().any(fora) {
            1
        } else {
            (CABEM / self.cena.triangulos().max(1)).clamp(1, 4)
        };
        let contexto = self.contexto()?;
        let mut feitos = Vec::new();
        for lote in planos.chunks(juntos) {
            let l = lote.par_iter().map(|p| contexto.executar(&self.cena, p));
            feitos.extend(l.collect::<Vec<_>>());
        }
        Ok(planos
            .iter()
            .zip(feitos)
            .map(|(p, r)| {
                let (pedido, de_fora) = (p.guardado(&self.registro), self.de_fora(p));
                self.registrar(r, &p.nome(), &pedido, de_fora, true)
            })
            .collect())
    }

    /// Quem de fora um plano chama, com os parâmetros de cada um.
    fn de_fora(&self, plano: &Plano) -> Fora {
        let l = plano.operacoes.iter().filter_map(|o| {
            let p = self.registro.oferta(Tipo::Operacao, &o.op).ok()?;
            Some(p.assinatura(&o.parametros))
        });
        Fora {
            plugin: None,
            plugins: l.collect(),
        }
    }

    /// Aplica sem ficar com o resultado: quem chama olha a figura e decide. A tentativa vai
    /// para o histórico como ensaio.
    pub fn tentar(&mut self, plano: &Plano) -> Result<Resultado, String> {
        let l = self.ensaiar(std::slice::from_ref(plano))?;
        l.into_iter().next().ok_or("nenhum ensaio")?
    }

    /// Fica com um ensaio que passou, como mais um passo.
    pub fn ficar(&mut self, r: Resultado, plano: &Plano) -> Result<Resultado, String> {
        self.aceitar(r, Some(plano))
    }

    /// Anota a tentativa, tenha dado certo ou não.
    fn registrar(
        &mut self,
        r: Result<Resultado, String>,
        nome: &str,
        pedido: &Value,
        fora: Fora,
        ensaio: bool,
    ) -> Result<Resultado, String> {
        let numero = self.trabalho.tentativas().map(|t| t.numero).max();
        let numero = numero.map_or(1, |n| n + 1);
        let (resultado, motivos, medidas, segundos) = match &r {
            Ok(r) if r.motivos.is_empty() => (Fim::Aceita, vec![], r.medidas.clone(), r.segundos),
            Ok(r) => (
                Fim::Recusada,
                r.motivos.clone(),
                r.medidas.clone(),
                r.segundos,
            ),
            Err(e) => (Fim::Erro, vec![format!("{nome}: {e}")], vec![], 0.0),
        };
        self.trabalho.anotar(Evento::Tentativa(Box::new(Tentativa {
            numero,
            base: self.trabalho.estado.atual.clone(),
            pedido: pedido.clone(),
            plugin: fora.plugin,
            plugins: fora.plugins,
            ensaio,
            resultado,
            motivos,
            medidas,
            segundos,
        })))?;
        r.map(|r| Resultado {
            tentativa: numero,
            ..r
        })
    }

    fn aceitar(&mut self, mut r: Resultado, plano: Option<&Plano>) -> Result<Resultado, String> {
        let Some(nova) = r.cena.take() else {
            return Ok(r);
        };
        let base = self.arquivo();
        let mut rascunho = self.trabalho.estado.rascunho.clone().unwrap_or_default();
        let desfeitos = rascunho.passos.split_off(rascunho.feitos);
        let numero = rascunho.passos.len() + 1;
        let arquivo = format!("rascunho_{numero:02}.mixer");
        if self.salvar_sempre {
            for p in desfeitos {
                let a = self.trabalho.pasta.join(&p.arquivo);
                std::fs::remove_file(&a).map_err(|e| format!("{}: {e}", a.display()))?;
            }
            self.trabalho.guardar(&nova, &arquivo, Some(&base))?;
        }
        rascunho.passos.push(Passo {
            arquivo,
            nome: r.nome.clone(),
            descricao: plano.map_or_else(String::new, |p| p.descricao.clone()),
            tentativa: r.tentativa,
            config: plano.and_then(|p| p.config.clone()),
            forcada: plano.and_then(|p| p.aceitar.get("parede").cloned()),
            parede_em: r.parede_em.clone(),
        });
        rascunho.feitos = numero;
        self.trabalho.estado.rascunho = Some(rascunho);
        if self.salvar_sempre {
            self.trabalho.guardar_estado()?;
        }
        self.cena = nova;
        Ok(r)
    }

    /// Volta um passo ou, se não houver, uma versão. Diz onde ficou.
    pub fn desfazer(&mut self) -> Result<String, String> {
        if let Some(r) = self
            .trabalho
            .estado
            .rascunho
            .as_mut()
            .filter(|r| r.feitos > 0)
        {
            r.feitos -= 1;
            self.trabalho.guardar_estado()?;
        } else {
            self.trabalho.desfazer()?;
            self.trabalho.apagar_rascunho()?;
        }
        self.carregar()?;
        Ok(self.lugar())
    }

    /// Um ponto para voltar com [`Sessao::voltar_a`].
    pub fn marcar(&self) -> Marca {
        let passos = self.passos().len();
        // Sem rascunho no disco, só a memória tem a figura daquele ponto.
        let so_aqui = passos > 0 && !self.salvar_sempre;
        Marca {
            passos,
            cena: so_aqui.then(|| self.cena.clone()),
        }
    }

    /// Volta ao ponto marcado e esquece os passos dados depois dele.
    pub fn voltar_a(&mut self, marca: Marca) -> Result<(), String> {
        let Marca {
            passos: marca,
            cena,
        } = marca;
        if self.passos().len() <= marca {
            return Ok(());
        }
        let mut r = self.trabalho.estado.rascunho.clone().unwrap_or_default();
        let largados = r.passos.split_off(marca);
        r.feitos = marca;
        if marca == 0 {
            self.trabalho.apagar_rascunho()?;
        } else {
            self.trabalho.estado.rascunho = Some(r);
            self.trabalho.guardar_estado()?;
            // O próximo passo usa o mesmo nome de arquivo.
            for p in largados.iter().filter(|_| self.salvar_sempre) {
                let a = self.trabalho.pasta.join(&p.arquivo);
                std::fs::remove_file(&a).map_err(|e| format!("{}: {e}", a.display()))?;
            }
        }
        if let Some(c) = cena {
            self.cena = c;
            return Ok(());
        }
        self.carregar()
    }

    /// Aplica um plano numa figura que não é a da sessão, com toda a conferência. Nada é anotado.
    pub(super) fn provar(
        trabalho: &Trabalho,
        cena: &Cena,
        plano: &Plano,
    ) -> Result<Resultado, String> {
        let registro = Registro::de(&trabalho.config);
        Contexto {
            registro: &registro,
            guia: Guia::default(),
            travas: BTreeMap::new(),
            perfil: &trabalho.ficha.perfil,
            config: &trabalho.config,
            medidas: trabalho.medidas()?,
            pasta: &trabalho.pasta,
            lugar: String::new(),
            autorizado: Autorizacao::default(),
            seguindo: true,
        }
        .executar(cena, plano)
    }

    /// O que uma figura nova mudou fora de uma área, em palavras. `folga` é o quanto a
    /// superfície da área pode ter andado.
    pub fn mudou_fora(&self, nova: &Cena, zona: &Zona, folga: f64) -> Result<Vec<String>, String> {
        let c = self.contexto()?;
        let posta = self.cena.toda_no_lugar();
        let achada = c.guia.achar(zona, &[], &posta)?;
        let mut alcance = (achada.zona).achar(&posta, &c.guia.regioes, MARGEM)?;
        alcance.dar_folga(folga);
        let regras = Regras {
            zona: &alcance,
            travas: &BTreeMap::new(),
            altera: &[
                Dado::Forma,
                Dado::Triangulos,
                Dado::Cor,
                Dado::Pecas,
                Dado::Arranjo,
                Dado::Abertura,
            ],
            mudanca_max_mm: f64::INFINITY,
            parede_min_mm: None,
        };
        Ok(conferir_copias(&posta, &nova.toda_no_lugar(), &regras, &Copias::new()).motivos)
    }

    pub fn refazer(&mut self) -> Result<String, String> {
        match &mut self.trabalho.estado.rascunho {
            Some(r) if r.feitos < r.passos.len() => {
                r.feitos += 1;
                self.trabalho.guardar_estado()?;
            }
            Some(r) if r.feitos > 0 => return Err("não há o que refazer".into()),
            _ => {
                self.trabalho.refazer()?;
            }
        }
        self.carregar()?;
        Ok(self.lugar())
    }

    /// `v03` ou `v03 + 2 passo(s)`.
    pub fn lugar(&self) -> String {
        let atual = &self.trabalho.estado.atual;
        match self.passos().len() {
            0 => atual.clone(),
            n => format!("{atual} + {n} passo(s) sem gravar"),
        }
    }

    /// Transforma os passos numa versão nova.
    pub fn gravar(&mut self, rotulo: Option<&str>) -> Result<String, String> {
        let passos = self.passos().to_vec();
        if passos.is_empty() {
            return Err("não há nada novo para gravar".into());
        }
        let juntar = |f: fn(&Passo) -> &str| {
            let mut l: Vec<&str> = passos.iter().map(f).filter(|t| !t.is_empty()).collect();
            l.dedup();
            l.join(" + ")
        };
        let nomes = juntar(|p| &p.nome);
        let base = self.trabalho.estado.atual.clone();
        // A versão guarda os números com que foi feita, até os que valeram só num pedido.
        let mut config = self.trabalho.config.clone();
        for c in passos.iter().filter_map(|p| p.config.as_ref()) {
            config = config.com("pedido", c)?;
        }
        let rascunho: Option<Rascunho> = self.trabalho.estado.rascunho.take();
        let forcada = juntar(|p| p.forcada.as_deref().unwrap_or_default());
        let v = self.trabalho.gravar_com(
            &config,
            &self.cena,
            Nova {
                base: Some(&base),
                rotulo: rotulo.unwrap_or(&nomes),
                descricao: &juntar(|p| &p.descricao),
                tentativas: passos.iter().map(|p| p.tentativa).collect(),
                forcada: Some(forcada.clone()).filter(|f| !f.is_empty()),
            },
        );
        let nova = match v {
            Ok(n) => n,
            Err(e) => {
                // O rascunho continua valendo se a versão não saiu.
                self.trabalho.estado.rascunho = rascunho;
                return Err(e);
            }
        };
        let mut pecas: Vec<String> = passos.iter().flat_map(|p| p.parede_em.clone()).collect();
        pecas.sort_unstable();
        pecas.dedup();
        if !pecas.is_empty() {
            let motivo = forcada;
            (self.trabalho).anotar_parede(&nova, ParedeAceita { pecas, motivo })?;
        }
        self.trabalho.apagar_rascunho()?;
        Ok(nova)
    }
}
