//! Atender um pedido simples do começo ao fim: montar o plano, ensaiar, conferir o encaixe,
//! consertar e, quando não dá, dizer por quê e o que dá.

use crate::{
    Cena,
    analise::Relatorio,
    arquivos::SEM_PECA,
    conjunto::{self, Conjunto},
    consertar::{Conserto, Medidor, Quais, consertar},
    contrato::{Registro, Uso},
    esforco::Cargas,
    formula::apelidos::Ditos,
    guia::Guia,
    imprimir::Achado,
    linha::{Condicao, DO_PROBLEMA, Nomes},
    plano::Plano,
    plugin::{Meio, Plugin, Tipo},
    problemas::Lista,
    propor::{Proposta, propor},
    sessao::{Resultado, Sessao},
    verbos::{COM, Mesa, Montado, Recusa},
    zona::Zona,
};
use serde_json::{Map, Value, json};

/// Quantos cortes o motor propõe de uma vez.
const CORTES: usize = 6;

/// O que um pedido deu.
#[derive(Clone, Debug, Default)]
pub struct Atendido {
    pub nome: String,
    /// Cada valor que valeu e de onde ele veio.
    pub valores: Vec<String>,
    /// O que cada passo mudou.
    pub passos: Vec<Resultado>,
    pub conjunto: Option<Conjunto>,
    pub conserto: Option<Conserto>,
    /// Onde dá para cortar, quando o pedido não disse a área.
    pub cortes: Vec<Proposta>,
    /// Por que não fez. A figura continua como estava.
    pub recusa: Option<Recusa>,
    /// Só ao simular: o que mudaria na lista de problemas.
    pub riscos: Vec<String>,
    /// Só ao simular: o mesmo pedido mais fraco, e o que ele daria.
    pub alternativas: Vec<String>,
    /// A figura antes e depois, quando se pede imagem.
    pub cenas: Option<[Cena; 2]>,
    /// A medição da figura como ficou, se alguém a fez.
    pub medida: Option<(Relatorio, Lista)>,
}

/// Quem atende: a figura, quem a mede e a medição de antes, feita só se alguém precisar.
pub struct Atendente<'a> {
    pub medidor: &'a dyn Medidor,
    pub antes: &'a dyn Fn() -> Result<(Relatorio, Lista), String>,
    /// Não ficar com nada: só mostrar o que daria.
    pub simular: bool,
    /// Guardar a figura de antes e a de depois, para desenhar.
    pub imagem: bool,
    /// No fim nada fica, mesmo que este passo valha até lá: não é preciso perguntar.
    pub ensaio: bool,
    /// O que mais vai no plano de cada pedido: perfil, aceite, motivo. Vazio, só o pedido.
    pub finais: Map<String, Value>,
}

/// O nome, os campos já conferidos e o plug-in escolhido.
struct Lido {
    nome: String,
    campos: Value,
    com: Option<String>,
}

fn ler(registro: &Registro, pedido: &Value) -> Result<Lido, String> {
    let mut o = pedido
        .as_object()
        .cloned()
        .ok_or("o pedido é um grupo de campos")?;
    let nome = o.remove("pedido");
    let nome = nome.as_ref().and_then(Value::as_str);
    let nome = nome
        .ok_or("falta o campo pedido, com o nome dele")?
        .to_owned();
    let mut campos = registro.verbo(&nome)?.conferir(&Value::Object(o))?;
    let com = campos.as_object_mut().and_then(|o| o.remove(COM));
    Ok(Lido {
        nome,
        campos,
        com: com.and_then(|c| c.as_str().map(str::to_owned)),
    })
}

/// O plug-in que faz `verbo` no lugar do motor: o pedido na hora ou o do perfil. Um plug-in
/// instalado nunca entra sozinho.
fn jeito<'a>(s: &'a Sessao, uso: &Uso, l: &Lido) -> Result<Option<&'a Plugin>, String> {
    let nome = l.com.as_ref().or_else(|| uso.perfil.jeitos.get(&l.nome));
    let Some(nome) = nome else { return Ok(None) };
    if nome == "motor" {
        return Ok(None);
    }
    let p = s.registro.oferta(Tipo::Operacao, nome)?;
    if p.ficha.jeito_de != l.nome {
        return Err(match p.ficha.jeito_de.as_str() {
            "" => format!("{nome} é uma operação, e não diz que faz {}", l.nome),
            j => format!("{nome} é outro jeito de {j}, e não de {}", l.nome),
        });
    }
    Ok(Some(p))
}

/// Os campos do pedido que a operação do plug-in também tem.
fn que_ele_conhece(p: &Plugin, campos: &Value) -> Value {
    let tem = &p.ficha.parametros["properties"];
    let l = campos.as_object().into_iter().flatten();
    let l = l.filter(|(k, _)| !tem[k.as_str()].is_null());
    Value::Object(l.map(|(k, v)| (k.clone(), v.clone())).collect())
}

/// O mesmo pedido feito por um plug-in: a operação dele, na mesma área.
fn por_fora(p: &Plugin, campos: &Value) -> Result<Montado, Recusa> {
    let em = &campos["em"];
    if em.is_null() {
        return Err(format!("para {} fazer, diga a área em `em`", p.nome()).into());
    }
    let mut op = que_ele_conhece(p, campos);
    op["op"] = json!(p.composto());
    if !campos["peca"].is_null() {
        op["objeto"] = campos["peca"].clone();
    }
    Ok(Montado {
        plano: Some(json!({"zona": zona_de(em)?.em_json(), "operacoes": [op]})),
        valores: vec![format!("feito por {} {}", p.nome(), p.ficha.versao)],
        ..Montado::default()
    })
}

fn zona_de(em: &Value) -> Result<Zona, String> {
    let em: crate::verbos::Em =
        serde_json::from_value(em.clone()).map_err(|_| "não entendi a área".to_owned())?;
    em.zona()
}

/// A operação que conserta um problema com o plug-in, se ele sabe daquela regra.
fn remendo(p: &Plugin, a: &Achado) -> Option<Value> {
    let sabe = &p.ficha.resolve;
    if !sabe.is_empty() && !sabe.contains(&a.regra) {
        return None;
    }
    let mut op = que_ele_conhece(p, &json!({"problema": a}));
    op["op"] = json!(p.composto());
    op["objeto"] = json!(a.peca);
    op["zona"] = match (a.centro, a.raio_mm) {
        (Some(c), Some(r)) => json!({"centro": c, "raio": r}),
        _ => json!("tudo"),
    };
    Some(op)
}

impl Atendente<'_> {
    /// Atende e deixa os passos na sessão, sem gravar versão. `Err` é pedido errado, que nem
    /// começou; o que começou e não deu vem em `recusa`.
    pub fn atender(&self, s: &mut Sessao, pedido: &Value) -> Result<Atendido, String> {
        let marca = s.marcar();
        let r = self.fazer(s, pedido);
        if self.simular || r.as_ref().map_or(true, |r| r.recusa.is_some()) {
            s.voltar_a(marca)?;
        }
        // O pedido já tem os nomes de sempre: o erro volta para os que a pessoa escreveu.
        let nome = pedido["pedido"].as_str().unwrap_or_default();
        let ditos = Ditos::trocar(nome, &mut pedido.clone()).unwrap_or_default();
        let mut r = r.map_err(|e| ditos.no_erro(e))?;
        if let Some(x) = &mut r.recusa {
            x.motivo = ditos.no_erro(std::mem::take(&mut x.motivo));
        }
        // Nenhuma recusa fica sem dizer o que fazer.
        if let Some(x) = r.recusa.as_mut().filter(|x| x.saidas.is_empty()) {
            x.saidas = vec![format!(
                "outra área ou outro valor: `ref {}` mostra os campos",
                r.nome
            )];
        }
        Ok(r)
    }

    fn fazer(&self, s: &mut Sessao, pedido: &Value) -> Result<Atendido, String> {
        let mut l = ler(&s.registro, pedido)?;
        if s.cena().triangulos() == 0 && l.nome != "construir" {
            return Err(SEM_PECA.into());
        }
        let marca = s.marcar();
        let antes = self.imagem.then(|| s.cena().clone());
        // Numa sessão com passos, o risco se compara com a figura de agora, não com a versão.
        let partida = if self.simular && !s.passos().is_empty() {
            Some((s.cena().clone(), self.agora(s)?))
        } else {
            None
        };
        let mut a = Atendido {
            nome: l.nome.clone(),
            ..Atendido::default()
        };
        let perfil = self.finais.get("perfil").and_then(Value::as_str);
        let config = match self.finais.get("config") {
            Some(v) => s.trabalho.config.com("pedido", v)?,
            None => s.trabalho.config.clone(),
        };
        let uso = Uso::novo(&config, perfil.unwrap_or(&s.trabalho.ficha.perfil))?;
        if let Some(onde) = l.campos.get("onde").and_then(Value::as_str)
            && l.nome == "consertar"
        {
            match self.quais_sao(s, onde, &l.campos["quais"], &uso)? {
                Ok(quais) => l.campos = json!({ "quais": quais }),
                Err(r) => {
                    a.recusa = Some(r);
                    return Ok(a);
                }
            }
        }
        let guia = s.trabalho.guia()?;
        let posta = s.cena().toda_no_lugar();
        let montado = match montar(s, &l, &posta, &guia, &uso) {
            Ok(m) => m,
            Err(r) => {
                a.recusa = Some(r);
                return Ok(a);
            }
        };
        a.valores.clone_from(&montado.valores);
        if montado.propor {
            let mapa = guia.mapa.as_ref();
            let mapa = mapa.ok_or("para propor cortes falta o mapa das partes: rode `partes`")?;
            a.cortes = propor(&posta, mapa, &uso.perfil, CORTES)?;
            return Ok(a);
        }
        if let Some(plano) = &montado.plano
            && let Err(r) = self.aplicar(s, &l, plano, &montado, &posta, &uso, &mut a)?
        {
            a.recusa = Some(r);
            return Ok(a);
        }
        if let Some(quais) = &montado.conserta {
            self.consertar(s, &l, quais, &uso, &mut a)?;
            a.cenas = antes.map(|x| [x, s.cena().clone()]);
        } else {
            a.cenas = antes.map(|x| [x, s.cena().clone()]);
            if !self.simular {
                return Ok(a);
            }
            self.arriscar(s, partida, &mut a)?;
            // As alternativas partem da mesma figura que o pedido, e não do que ele deu.
            s.voltar_a(marca)?;
            a.alternativas = tentar_menores(s, &l, &guia, &uso, &self.finais, false)?;
        }
        Ok(a)
    }

    /// Os problemas que passam na condição. Fora do ensaio, quem pediu precisa ver a lista
    /// antes: uma condição pega o que a pessoa não esperava.
    fn quais_sao(
        &self,
        s: &Sessao,
        onde: &str,
        ditos: &Value,
        uso: &Uso,
    ) -> Result<Result<Vec<String>, Recusa>, String> {
        let nomes = Nomes::novos(uso, &s.trabalho.medidas()?);
        let c = Condicao::ler_com(onde, &DO_PROBLEMA)?;
        let mut l = self.problemas_onde(s, &c, &nomes)?;
        let ditos: Vec<String> = (ditos.as_array().into_iter().flatten())
            .filter_map(|v| v.as_str().map(str::to_uppercase))
            .collect();
        if !ditos.is_empty() {
            l.retain(|p| ditos.contains(p));
        }
        if l.is_empty() {
            return Ok(Err(format!("nenhum problema passa em {onde}").into()));
        }
        if self.simular || self.ensaio || !ditos.is_empty() {
            return Ok(Ok(l));
        }
        const CABEM: usize = 8;
        let todos = self.problemas(s)?;
        let diz = |c: &String| {
            let p = todos.achar(c).ok()?;
            Some(format!("{c} {}", p.achado.em_texto()))
        };
        let mut lista: Vec<String> = l.iter().take(CABEM).filter_map(diz).collect();
        if l.len() > CABEM {
            lista.push(format!("e mais {}", l.len() - CABEM));
        }
        Ok(Err(Recusa {
            motivo: format!(
                "são {} problema(s): {}. É isso mesmo?",
                l.len(),
                lista.join("; ")
            ),
            saidas: vec![format!("quais={}", l.join(","))],
        }))
    }

    /// Ensaia o plano, confere o encaixe e fica com ele. O erro de dentro é a recusa.
    #[allow(clippy::too_many_arguments)]
    fn aplicar(
        &self,
        s: &mut Sessao,
        l: &Lido,
        plano: &Value,
        m: &Montado,
        posta: &Cena,
        uso: &Uso,
        a: &mut Atendido,
    ) -> Result<Result<(), Recusa>, String> {
        let plano = match completo(s, l, plano, &self.finais) {
            Ok(p) => p,
            Err(e) => return Ok(Err(e.into())),
        };
        let (r, nova) = match s.tentar(&plano) {
            Ok(r) if r.cena.is_some() => {
                let nova = r.cena.clone().unwrap_or_default();
                (r, nova)
            }
            // A conferência recusou, ou a operação nem conseguiu: o que dá, com o motivo.
            nao => {
                let motivo = nao.map_or_else(|e| e, |r| r.motivos.join("; "));
                let guia = s.trabalho.guia()?;
                let mut saidas = tentar_menores(s, l, &guia, uso, &self.finais, true)?;
                saidas.extend(pelo_motivo(&motivo, l, uso));
                return Ok(Err(Recusa { motivo, saidas }));
            }
        };
        let nova = &nova;
        let andou: f64 = r.medidas.iter().map(|m| m.1.mudanca.maior_mm).sum();
        if let Err(e) = fica_na_area(s, l, nova, andou)? {
            return Ok(Err(e));
        }
        if let Some(par) = &m.par {
            let c = conjunto::conferir(posta, &nova.toda_no_lugar(), par, uso)?;
            if !c.motivos.is_empty() {
                return Ok(Err(Recusa {
                    motivo: format!("a montagem não passou: {}", c.motivos.join("; ")),
                    saidas: vec!["outra área, corte=curvo ou outra folga".into()],
                }));
            }
            a.conjunto = Some(c);
        }
        a.passos.push(s.ficar(r, &plano)?);
        Ok(Ok(()))
    }

    fn consertar(
        &self,
        s: &mut Sessao,
        l: &Lido,
        quais: &Quais,
        uso: &Uso,
        a: &mut Atendido,
    ) -> Result<(), String> {
        let antes = self.agora(s)?;
        // Só quem pede `consertar` escolhe outro jeito: o `preparar` usa o do perfil.
        let quem = Lido {
            nome: "consertar".into(),
            campos: Value::Null,
            com: l.com.clone(),
        };
        let fora = jeito(s, uso, &quem)?.cloned();
        let pedido = l.com.is_some();
        let troca = |x: &Achado| match fora.as_ref().map(|p| (p, remendo(p, x))) {
            None => Ok(None),
            Some((_, Some(op))) => Ok(Some(op)),
            // O do perfil só faz o que sabe, e o resto é do motor. O pedido pelo nome, não.
            Some((p, None)) if pedido => Err(format!("{} não conserta {}", p.nome(), x.regra)),
            Some(_) => Ok(None),
        };
        let c = consertar(s, self.medidor, antes, quais, &troca)?;
        if c.passos.is_empty() && a.passos.is_empty() && !c.recusados.is_empty() {
            let l = c
                .recusados
                .iter()
                .map(|(p, e)| format!("{}: {e}", p.codigo));
            a.recusa = Some(Recusa {
                motivo: l.collect::<Vec<_>>().join("; "),
                saidas: vec![
                    "ver o lugar e a causa: `problemas NOME CÓDIGO`".into(),
                    "a operação sugerida ali, com outro valor ou numa área menor".into(),
                ],
            });
        }
        a.passos.extend(c.passos.iter().cloned());
        a.medida = Some((c.relatorio.clone(), c.lista.clone()));
        a.conserto = Some(c);
        Ok(())
    }

    /// A medição da figura como a sessão está agora.
    pub(super) fn agora(&self, s: &Sessao) -> Result<(Relatorio, Lista), String> {
        let antes = (self.antes)()?;
        if s.passos().is_empty() {
            return Ok(antes);
        }
        let velha = s.trabalho.cena_ou_vazia(&s.trabalho.estado.atual)?;
        self.depois(&velha, &antes, s.cena())
    }

    fn depois(
        &self,
        velha: &Cena,
        (relatorio, lista): &(Relatorio, Lista),
        nova: &Cena,
    ) -> Result<(Relatorio, Lista), String> {
        let r = self.medidor.medir((velha, relatorio), nova)?;
        let l = lista.seguinte(&lista.versao, &lista.perfil, self.medidor.achados(&r)?);
        Ok((r, l))
    }

    /// O que o pedido faria com a lista de problemas.
    pub(super) fn arriscar(
        &self,
        s: &Sessao,
        partida: Option<(Cena, (Relatorio, Lista))>,
        a: &mut Atendido,
    ) -> Result<(), String> {
        let (velha, antes) = match partida {
            Some(p) => p,
            None => (
                s.trabalho.cena_ou_vazia(&s.trabalho.estado.atual)?,
                (self.antes)()?,
            ),
        };
        let depois = self.depois(&velha, &antes, s.cena())?;
        let novos = depois.1.novos(&antes.1);
        for n in &novos {
            a.riscos.push(format!("criaria: {}", n.achado.em_texto()));
        }
        let sumiram = antes.1.itens.iter();
        let sumiram = sumiram.filter(|p| !depois.1.itens.iter().any(|q| q.codigo == p.codigo));
        let sumiram: Vec<&str> = sumiram.map(|p| p.codigo.as_str()).collect();
        if novos.is_empty() {
            a.riscos.push("nenhum problema novo".into());
        }
        if !sumiram.is_empty() {
            a.riscos.push(format!("resolveria {}", sumiram.join(", ")));
        }
        Ok(())
    }
}

/// O pedido vira operações, feitas pelo motor, por um jeito de fora ou por um pedido de fora.
fn montar(s: &Sessao, l: &Lido, posta: &Cena, guia: &Guia, uso: &Uso) -> Result<Montado, Recusa> {
    if l.nome != "consertar"
        && let Some(p) = jeito(s, uso, l)?
    {
        return por_fora(p, &l.campos);
    }
    if let Some(p) = s.registro.verbo_de_fora(&l.nome) {
        let meio = Meio {
            pasta: &s.trabalho.pasta,
            versao: s.lugar(),
            guia,
            config: &s.trabalho.config,
            perfil: &uso.perfil,
            autorizado: s.autorizado,
            cargas: &Cargas::default(),
        };
        let mut dele = l.campos.clone();
        for k in ["em", "peca"] {
            dele.as_object_mut().map(|o| o.remove(k));
        }
        let zona = zona_de(&l.campos["em"])?;
        let mut cena = s.cena().clone();
        if let Some(p) = l.campos["peca"].as_str() {
            let i = cena.peca(p)?;
            for (k, o) in cena.objetos.iter_mut().enumerate() {
                o.visivel &= k == i;
            }
        }
        let mut plano = p.planejar(&cena, &zona, &dele, &meio)?;
        if plano["zona"].is_null() {
            plano["zona"] = zona.em_json();
        }
        return Ok(Montado {
            plano: Some(plano),
            valores: vec![format!("montado por {} {}", p.nome(), p.ficha.versao)],
            ..Montado::default()
        });
    }
    let mesa = Mesa {
        cena: s.cena(),
        posta,
        guia,
        uso,
        versao: &|v| s.trabalho.arquivo(v),
    };
    s.registro.montar(&l.nome, &l.campos, &mesa)
}

/// O plano com o pedido que lhe deu origem, para o histórico.
fn completo(
    s: &Sessao,
    l: &Lido,
    plano: &Value,
    finais: &Map<String, Value>,
) -> Result<Plano, String> {
    let mut v = plano.clone();
    let mut pedido = l.campos.clone();
    pedido["pedido"] = json!(l.nome);
    if let Some(c) = &l.com {
        pedido[COM] = json!(c);
    }
    if let Some(p) = s.registro.verbo_de_fora(&l.nome) {
        pedido["plugin"] = p.assinatura(&json!({}));
    }
    if v["rotulo"].is_null() {
        let em = pedido["em"].as_str().unwrap_or_default();
        v["rotulo"] = json!(format!("{} {em}", l.nome).trim());
    }
    v["pedido"] = pedido;
    for (k, x) in finais {
        if v[k].is_null() {
            v[k] = x.clone();
        }
    }
    Plano::ler_com(&v, &s.trabalho.config)
}

/// O plano de um plug-in pode ter operações com zona própria. No fim, nada pode ter mudado
/// fora da área que a pessoa pediu.
fn fica_na_area(
    s: &Sessao,
    l: &Lido,
    nova: &Cena,
    andou: f64,
) -> Result<Result<(), Recusa>, String> {
    if s.registro.verbo_de_fora(&l.nome).is_none() {
        return Ok(Ok(()));
    }
    let zona = zona_de(&l.campos["em"])?;
    let fora = s.mudou_fora(nova, &zona, andou)?;
    Ok(if fora.is_empty() {
        Ok(())
    } else {
        Err(Recusa {
            motivo: format!(
                "o plano de {} saiu da área pedida: {}",
                l.nome,
                fora.join("; ")
            ),
            saidas: vec!["uma área maior, se era para mudar ali".into()],
        })
    })
}

/// Ensaia o mesmo pedido mais fraco. Com `so_boas`, só os que passam, e basta o mais forte
/// deles.
fn tentar_menores(
    s: &mut Sessao,
    l: &Lido,
    guia: &Guia,
    uso: &Uso,
    finais: &Map<String, Value>,
    so_boas: bool,
) -> Result<Vec<String>, String> {
    if l.com.is_some() || s.registro.verbo_de_fora(&l.nome).is_some() || s.com_plano_b {
        return Ok(vec![]);
    }
    let posta = s.cena().toda_no_lugar();
    let mut planos = Vec::new();
    for troca in s.registro.menores(&l.nome, &l.campos, uso)? {
        let mut campos = l.campos.clone();
        let mut nome = Vec::new();
        for (k, v) in troca.as_object().into_iter().flatten() {
            campos[k] = v.clone();
            nome.push(format!("{k}={v}"));
        }
        let mesa = Mesa {
            cena: s.cena(),
            posta: &posta,
            guia,
            uso,
            versao: &|v| s.trabalho.arquivo(v),
        };
        let l = Lido {
            nome: l.nome.clone(),
            campos,
            com: None,
        };
        let Ok(m) = s.registro.montar(&l.nome, &l.campos, &mesa) else {
            continue;
        };
        if let Some(p) = m.plano {
            planos.push((nome.join(" "), completo(s, &l, &p, finais)?));
        }
    }
    ensaiar_menores(s, &planos, so_boas)
}

/// O que cada plano mais fraco daria, com o nome dele na frente. Com `so_boas`, para no
/// primeiro que passa: eles vêm do mais forte ao mais fraco.
pub(super) fn ensaiar_menores(
    s: &mut Sessao,
    planos: &[(String, Plano)],
    so_boas: bool,
) -> Result<Vec<String>, String> {
    /// De quantos em quantos se ensaia, para não gastar com o que já não importa.
    const JUNTOS: usize = 2;
    let mut sai = Vec::new();
    let lote = if so_boas { JUNTOS } else { planos.len().max(1) };
    for l in planos.chunks(lote) {
        let so: Vec<Plano> = l.iter().map(|p| p.1.clone()).collect();
        let feitos = s.ensaiar(&so)?;
        contar_menores(l, feitos, so_boas, &mut sai);
        if so_boas && !sai.is_empty() {
            break;
        }
    }
    Ok(sai)
}

fn contar_menores(
    planos: &[(String, Plano)],
    feitos: Vec<Result<Resultado, String>>,
    so_boas: bool,
    sai: &mut Vec<String>,
) {
    for ((nome, _), r) in planos.iter().zip(feitos) {
        let anda = |r: &Resultado| {
            let m = r.medidas.iter().map(|m| m.1.mudanca.maior_mm);
            m.fold(0.0, f64::max)
        };
        match r {
            Ok(r) if r.motivos.is_empty() => {
                sai.push(format!("{nome} passa (anda até {:.2} mm)", anda(&r)));
                if so_boas {
                    break;
                }
            }
            Ok(r) if !so_boas => sai.push(format!("{nome} não passa: {}", r.motivos.join("; "))),
            _ => {}
        }
    }
}

/// A saída de quem sabe que a parede vai ficar fina, e quer assim.
pub(super) const FINA_MESMO: &str =
    "ficar com a parede fina: `aceitando parede \"por quê\"` no fim";

/// A trava que a recusa cita, e a linha que a solta. Com ela no caminho, outra opção engana.
pub(super) fn destravar(motivo: &str) -> Option<Vec<String>> {
    let nome = motivo.split_once("área travada ")?.1.split_once(" (")?.0;
    Some(vec![
        format!("destravar \"{nome}\" porque \"...\", se é para mudar ali mesmo"),
        "uma área que não encoste nela".into(),
    ])
}

/// O que costuma resolver cada motivo da conferência.
fn pelo_motivo(motivo: &str, l: &Lido, uso: &Uso) -> Vec<String> {
    if let Some(l) = destravar(motivo) {
        return l;
    }
    let em = l.campos["em"].as_str().unwrap_or("ÁREA");
    let mut sai = Vec::new();
    let mut se = |tem: &str, saida: String| {
        if motivo.contains(tem) {
            sai.push(saida);
        }
    };
    let minimo = uso.perfil.parede_recomendada_mm;
    if l.nome == "separar" {
        se(
            "afinou a parede",
            "outra área, com a borda onde a figura é mais grossa".into(),
        );
    }
    if l.nome != "engrossar" && l.campos["em"].is_string() {
        se(
            "afinou a parede",
            format!("engrossar \"{em}\" ate={minimo} antes"),
        );
        se("afinou a parede", FINA_MESMO.into());
    }
    se(
        "fora da zona",
        format!("uma área maior, se era para mudar ali: `em \"{em} + PARTE VIZINHA\"`"),
    );
    se(
        "de parede ou mais",
        "nada a fazer ali, ou um ate maior".into(),
    );
    se(
        "não há para onde crescer",
        "uma área menor, que não encoste na superfície da frente".into(),
    );
    se(
        "não pegou nenhum vértice",
        "uma área maior, ou a operação subdividir antes: a malha ali tem poucos pontos".into(),
    );
    se("quebrou a malha", "consertar quais=seguros antes".into());
    se("ficou aberta", "consertar quais=seguros antes".into());
    se(
        "não se encostam",
        "mover uma até encostar na outra, ou deixar as duas separadas".into(),
    );
    sai
}
