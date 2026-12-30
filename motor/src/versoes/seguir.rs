//! Faz o que uma linha pede: um passo depois do outro, na figura da sessão. Ou passa tudo ou
//! nada muda.

use super::uma::{com_medidas, medida};
use crate::{
    Cena,
    busca::Busca,
    buscas,
    contrato::Uso,
    curtas,
    escolher::escolher,
    esquecida::esquecida,
    frase::limpo,
    guia::Guia,
    imprimir::Achado,
    linha::{Area, De, Linha, Lugar, Nomes, Passo, Qual},
    pedir::{Atendente, Atendido, FINA_MESMO, ensaiar_menores},
    plano::Plano,
    recibo::Expectativa,
    sessao::Sessao,
    terreno::Terreno,
    verbos::Recusa,
    zona::Zona,
};
use serde_json::{Map, Value, json};

/// O que uma linha deu.
#[derive(Clone, Debug, Default)]
pub struct Seguida {
    /// As contas feitas e as partes que cada condição pegou.
    pub notas: Vec<String>,
    pub passos: Vec<Atendido>,
    /// Por que não fez. A figura continua como estava.
    pub recusa: Option<Recusa>,
    /// Só ao simular: o que mudaria na lista de problemas.
    pub riscos: Vec<String>,
    /// A figura antes e depois, quando a linha pede imagem.
    pub cenas: Option<[Cena; 2]>,
    /// O que ficou ao lado da área e parece dela.
    pub de_fora: Option<DeFora>,
}

/// O pedaço esquecido, em palavras, e as linhas prontas de quem quer incluir.
#[derive(Clone, Debug, PartialEq)]
pub struct DeFora {
    pub diz: String,
    pub linhas: Vec<String>,
}

/// Procura o pedaço esquecido na primeira área com nome da linha, antes de mexer nela.
fn de_fora(s: &Sessao, l: &Linha) -> Result<Option<DeFora>, String> {
    let em_palavras = |p: &Passo| match p.lugar.as_ref() {
        Some(Lugar {
            area: Area::Zona(Zona::Area(t)),
            onde: None,
            ..
        }) => Some(t.clone()),
        _ => None,
    };
    let Some((p, t)) = l.passos.iter().find_map(|p| Some((p, em_palavras(p)?))) else {
        return Ok(None);
    };
    let Some(m) = s.trabalho.mapa()? else {
        return Ok(None);
    };
    let posta = s.cena().toda_no_lugar();
    let terreno = Terreno::novo(&posta);
    let achadas = m.achar(&terreno);
    let regioes = s.trabalho.regioes()?;
    let b = Busca {
        t: &terreno,
        mapa: Some((&m, &achadas)),
        regioes: &regioes,
    };
    // Área em dúvida ou busca com nome: quem segue a linha é que responde.
    let Ok((area, _)) = b.pedir(&t) else {
        return Ok(None);
    };
    let Some(e) = esquecida(&terreno, &m, &achadas, &area) else {
        return Ok(None);
    };
    let [x, y, z] = e.centro;
    let porque = if e.mesma_cor {
        "com a mesma cor"
    } else {
        "quase todo cercado por ela"
    };
    let toda = format!("{t} + parte {}", e.parte);
    let com = |area: String, simular: bool| {
        let mut p = p.clone();
        if let Some(l) = &mut p.lugar {
            l.area = Area::Zona(Zona::Area(area));
        }
        let l = Linha {
            simular,
            passos: vec![p],
            ..l.clone()
        };
        l.escrever(&s.registro)
    };
    let mut linhas = vec![match l.simular {
        true => com(toda.clone(), true),
        // O resto da área já foi feito: falta só o pedaço.
        false => com(format!("parte {}", e.parte), false),
    }];
    if m.nomes.contains_key(&t) {
        linhas.push(format!("nomear {} = {}", json!(t), json!(toda)));
    }
    Ok(Some(DeFora {
        diz: format!(
            "ficou de fora, ao lado de \"{t}\": {:.0} mm² em {x:.1},{y:.1},{z:.1}, {porque}",
            e.area_mm2
        ),
        linhas,
    }))
}

/// O erro de um passo só começa a contar o número dele quando há mais de um.
fn no_passo(mut r: Recusa, i: usize, l: &Linha) -> Recusa {
    if l.passos.len() > 1 {
        r.motivo = format!("passo {} ({}): {}", i + 1, l.passos[i].nome, r.motivo);
    }
    r
}

impl Atendente<'_> {
    /// Segue a linha e deixa os passos na sessão, sem gravar versão. `Err` é linha errada, que
    /// nem começou; o que começou e não deu vem em `recusa`.
    pub fn seguir(&self, s: &mut Sessao, linha: &Linha, nomes: &Nomes) -> Result<Seguida, String> {
        let medidas = linha.medidas();
        de_si_mesma(linha, &medidas)?;
        let todas: Vec<De> = medidas.iter().flatten().map(|m| m.1.clone()).collect();
        let (nomes, lidas) = if todas.is_empty() {
            (nomes.clone(), Vec::new())
        } else {
            let posta = s.cena().toda_no_lugar();
            let ditos: Vec<String> = todas.iter().map(|d| d.area.clone()).collect();
            let guia = s.trabalho.guia_com(&ditos, &posta, nomes)?;
            let (guia, _) = guia.map_err(|e| e.motivo)?;
            com_medidas(nomes, &todas, &posta, &guia)?
        };
        let nomes = &nomes;
        let (mut l, contas) = linha.ajustar(&s.registro, nomes)?;
        conferir(s, &l)?;
        // O plano guarda o número pronto; a conta que o deu fica na nota.
        if !contas.is_empty() && !l.resto.contains_key("nota") {
            l.resto.insert("nota".into(), json!(contas.join("; ")));
        }
        l.simular |= self.simular;
        let marca = s.marcar();
        let antes = l.imagem.then(|| s.cena().clone());
        let mut r = Seguida {
            notas: lidas.into_iter().chain(contas).collect(),
            ..Seguida::default()
        };
        let de_fora = de_fora(s, &l)?;
        let feito = self.passos(s, &l, &medidas, nomes, &mut r);
        if feito.is_ok() && r.recusa.is_none() {
            r.de_fora = de_fora;
            r.cenas = antes.map(|a| [a, s.cena().clone()]);
        }
        s.seguindo = false;
        s.com_plano_b = false;
        if l.simular || feito.is_err() || r.recusa.is_some() {
            s.voltar_a(marca)?;
        }
        feito.map(|()| r)
    }

    fn passos(
        &self,
        s: &mut Sessao,
        l: &Linha,
        medidas: &[Vec<(String, De)>],
        nomes: &Nomes,
        r: &mut Seguida,
    ) -> Result<(), String> {
        let so_um = l.passos.len() == 1 && !l.passos[0].operacao && !l.imagem;
        let dentro = Atendente {
            simular: l.simular && so_um,
            // A imagem da linha é do começo ao fim dela, e não de cada passo.
            imagem: false,
            ensaio: l.simular,
            finais: l.finais(),
            ..*self
        };
        let partida = if l.simular && !so_um {
            Some((s.cena().clone(), self.agora(s)?))
        } else {
            None
        };
        let plano = Linha {
            simular: false,
            imagem: false,
            ..l.clone()
        };
        if plano.e_plano() {
            for (p, m) in l.passos.iter().zip(medidas) {
                if let Some(l) = &p.lugar {
                    r.notas.extend(recibo(s, p, l, m)?.unwrap_or_default());
                }
            }
            // É o plano de sempre: roda inteiro, como no `corrigir`.
            match operar(s, &plano.em_json())? {
                Ok(a) => r.passos.push(a),
                Err(e) => r.recusa = Some(e),
            }
        } else {
            for (i, p) in l.passos.iter().enumerate() {
                s.seguindo = i > 0;
                match dentro.tentar_passo(s, p, &medidas[i], nomes, r)? {
                    Ok(a) if a.recusa.is_some() => {
                        r.recusa = a.recusa.map(|e| no_passo(e, i, l));
                    }
                    Ok(a) if a.passos.is_empty() && !so_um && a.conserto.is_none() => {
                        r.recusa = Some(no_passo(
                            "sem a área, ele só mostra onde dá para cortar: peça sozinho".into(),
                            i,
                            l,
                        ));
                    }
                    Ok(a) => r.passos.push(a),
                    Err(e) => r.recusa = Some(no_passo(e, i, l)),
                }
                if r.recusa.is_some() {
                    break;
                }
            }
        }
        if partida.is_some() && r.recusa.is_none() {
            let mut a = Atendido::default();
            self.arriscar(s, partida, &mut a)?;
            r.riscos = a.riscos;
        }
        Ok(())
    }

    /// O passo ou, se ele não passar, cada plano B, na ordem. Diz qual valeu e por que os
    /// de antes não.
    fn tentar_passo(
        &self,
        s: &mut Sessao,
        p: &Passo,
        medidas: &[(String, De)],
        nomes: &Nomes,
        r: &mut Seguida,
    ) -> Result<Result<Atendido, Recusa>, String> {
        let l = p.tentativas();
        let mut nao = Vec::new();
        for (k, q) in l.iter().enumerate() {
            s.com_plano_b = k + 1 < l.len();
            // O que uma tentativa anotou só interessa se ela valer.
            let notas = r.notas.len();
            let feito = self.passo(s, q, medidas, nomes, r)?;
            let motivo = match &feito {
                Ok(a) => a.recusa.as_ref().map(|e| e.motivo.clone()),
                Err(e) => Some(e.motivo.clone()),
            };
            let Some(motivo) = motivo else {
                if k > 0 {
                    r.notas
                        .push(format!("valeu {}: {}", q.dito(), nao.join("; ")));
                }
                return Ok(feito);
            };
            if !s.com_plano_b {
                nao.push(format!("{}: {motivo}", q.dito()));
                let com = |mut e: Recusa| {
                    if nao.len() > 1 {
                        e.motivo = format!("nenhum passou. {}", nao.join("; "));
                    }
                    e
                };
                return Ok(match feito {
                    Ok(mut a) => {
                        a.recusa = a.recusa.map(com);
                        Ok(a)
                    }
                    Err(e) => Err(com(e)),
                });
            }
            nao.push(format!("{} não passou, {motivo}", q.dito()));
            r.notas.truncate(notas);
        }
        Err("o passo não tem nenhuma ação".into())
    }

    /// O erro de dentro é a recusa.
    fn passo(
        &self,
        s: &mut Sessao,
        p: &Passo,
        medidas: &[(String, De)],
        nomes: &Nomes,
        r: &mut Seguida,
    ) -> Result<Result<Atendido, Recusa>, String> {
        let mut p = p.clone();
        let guia = match &mut p.lugar {
            Some(l) => match entender(s, l, nomes)? {
                Ok((guia, notas)) => {
                    r.notas.extend(notas);
                    guia
                }
                Err(e) => return Ok(Err(e)),
            },
            None => Guia::default(),
        };
        if let Some(l) = &mut p.lugar
            && let Some(c) = l.onde.take()
        {
            match escolher(l, &c, &s.cena().toda_no_lugar(), &guia, nomes) {
                Ok(e) => {
                    l.area = Area::Zona(e.zona);
                    r.notas.push(e.nota);
                }
                Err(e) => return Ok(Err(e)),
            }
        }
        if let Some(l) = &p.lugar {
            match recibo(s, &p, l, medidas)? {
                Ok(n) => r.notas.extend(n),
                Err(e) => return Ok(Err(e)),
            }
        }
        if p.operacao {
            let mut plano = self.finais.clone();
            plano.insert("operacoes".into(), json!([p.em_json(true)]));
            return operar(s, &Value::Object(plano));
        }
        // O pedido simples não tem campo para a espera: confere antes.
        if let Some(l) = &mut p.lugar
            && let Some(e) = l.espera.take()
            && let Area::Zona(z) = &l.area
        {
            let (guia, posta) = (s.trabalho.guia()?, s.cena().toda_no_lugar());
            let e = [Expectativa::ler(&e)?];
            let r = if s.seguindo {
                guia.seguir(z, &e, &posta)
            } else {
                guia.achar(z, &e, &posta)
            };
            if let Err(motivo) = r {
                let saidas = vec!["ver a área: `area NOME \"ÁREA\"`".into()];
                return Ok(Err(Recusa { motivo, saidas }));
            }
        }
        if p.nome == "consertar"
            && let Some(l) = p.lugar.take()
            && let Err(e) = self.da_area(s, &l, &mut p.campos)?
        {
            return Ok(Err(e));
        }
        self.atender(s, &p.em_json(true)).map(Ok)
    }

    /// Troca os problemas pedidos pelos que ficam na área.
    fn da_area(
        &self,
        s: &Sessao,
        l: &Lugar,
        campos: &mut Map<String, Value>,
    ) -> Result<Result<(), Recusa>, String> {
        let Area::Zona(z) = &l.area else {
            return Err("para consertar as partes, diga a condição".into());
        };
        if *z == Zona::Tudo && campos.contains_key("quais") {
            return Ok(Ok(()));
        }
        let (guia, posta) = (s.trabalho.guia()?, s.cena().toda_no_lugar());
        let faces = match guia.faces(z, &posta) {
            Ok(f) => f,
            Err(e) => return Ok(Err(e.into())),
        };
        let t = Terreno::novo(&posta);
        let pedidos = campos.get("quais").and_then(Value::as_array).cloned();
        let quer = |codigo: &str, seguro: bool| {
            pedidos.as_ref().is_none_or(|l| {
                let mut l = l
                    .iter()
                    .filter_map(Value::as_str)
                    .map(|c| c.trim().to_lowercase());
                l.any(|c| c == codigo.to_lowercase() || seguro && c == "seguros")
            })
        };
        let lista = self.agora(s)?.1;
        let itens = lista.itens.iter().filter(|p| {
            let a = &p.achado;
            quer(&p.codigo, a.seguro) && (*z == Zona::Tudo || fica(a, &t, &faces))
        });
        let l: Vec<&str> = itens.map(|p| p.codigo.as_str()).collect();
        if l.is_empty() {
            return Ok(Err(Recusa {
                motivo: "nenhum dos problemas pedidos fica nessa área".into(),
                saidas: vec!["ver a lista e o lugar de cada um: `problemas NOME`".into()],
            }));
        }
        campos.insert("quais".into(), json!(l));
        Ok(Ok(()))
    }
}

/// Se o problema fica nesta área.
pub(super) fn fica(a: &Achado, t: &Terreno, faces: &[Vec<bool>]) -> bool {
    let raio = a.raio_mm.unwrap_or(0.0).max(2.0);
    let perto = a.centro.and_then(|c| t.perto(c.into(), raio));
    perto.is_some_and(|l| faces[l.peca][l.face as usize])
}

/// Medida que sai da própria área em que entra não diz nada de novo.
fn de_si_mesma(l: &Linha, medidas: &[Vec<(String, De)>]) -> Result<(), String> {
    for (p, m) in l.passos.iter().zip(medidas) {
        let Some(Area::Zona(Zona::Area(a))) = p.lugar.as_ref().map(|l| &l.area) else {
            continue;
        };
        if let Some((k, d)) = m.iter().find(|m| limpo(&m.1.area) == limpo(a)) {
            return Err(format!(
                "{k} usa {d}, que é a própria área: diga o número ou outra área"
            ));
        }
    }
    Ok(())
}

/// Quanto a área tem hoje das medidas que vão ser aplicadas nela.
fn recibo(
    s: &Sessao,
    p: &Passo,
    l: &Lugar,
    medidas: &[(String, De)],
) -> Result<Result<Vec<String>, Recusa>, String> {
    let mut notas = Vec::new();
    let Area::Zona(z) = &l.area else {
        return Ok(Ok(notas));
    };
    let dos_campos: Vec<_> = medidas.iter().filter(|m| m.0 != "onde").collect();
    if dos_campos.is_empty() {
        return Ok(Ok(notas));
    }
    let (guia, posta) = (s.trabalho.guia()?, s.cena().toda_no_lugar());
    let t = Terreno::novo(&posta);
    for (k, d) in dos_campos {
        let quer = p.campos.get(k).and_then(Value::as_f64);
        // Medida que o destino não tem não atrapalha: só não há o que comparar.
        let (Some(quer), Ok(tem)) = (quer, medida(d, z, &t, &guia)) else {
            continue;
        };
        let nome = d.campo.nome;
        if p.nome == "engrossar" && nome == "parede" {
            let menor = De {
                qual: Some(Qual::Menor),
                ..d.clone()
            };
            let fina = medida(&menor, z, &t, &guia)?;
            if fina >= quer {
                return Ok(Err(Recusa {
                    motivo: format!(
                        "a área já passa da medida: a parede mais fina dela é {fina} mm, e a pedida \
                         é {quer} mm. Engrossar não afina"
                    ),
                    saidas: vec!["escrever um valor maior em ate".into()],
                }));
            }
        }
        notas.push(format!(
            "nesta área, {nome} é {tem} {}; {k}={quer}",
            d.campo.unidade
        ));
    }
    Ok(Ok(notas))
}

/// Troca no lugar o que só esta figura sabe dizer: busca com nome, código, ponto e clique.
fn entender(
    s: &Sessao,
    l: &mut Lugar,
    nomes: &Nomes,
) -> Result<Result<(Guia, Vec<String>), Recusa>, String> {
    if let Area::Direta(d) = &l.area {
        let (zona, nota) = match curtas::resolver(s, d)? {
            Ok(x) => x,
            Err(e) => return Ok(Err(e)),
        };
        l.area = Area::Zona(zona);
        return Ok(Ok((s.trabalho.guia()?, vec![nota])));
    }
    let posta = s.cena().toda_no_lugar();
    let r = s.trabalho.guia_com(&buscas::do_lugar(l), &posta, nomes)?;
    Ok(r.map(|(guia, notas)| {
        if let Area::Zona(Zona::Area(t) | Zona::Nome(t)) = &l.area
            && let Some(t) = buscas::trocar(t, &guia.buscas)
        {
            l.area = Area::Zona(Zona::Area(t));
        }
        (guia, notas)
    }))
}

/// Todos os passos, antes do primeiro: um campo errado no fim não gasta o começo.
const TIRAR: &str = "Ela fura com uma bola ou caixa. Para tirar a área inteira: \
                     destacar nome=\"solta\" corte=curvo; depois, noutra linha, \
                     apagar_peca objeto=\"solta\"";

fn conferir(s: &Sessao, l: &Linha) -> Result<(), String> {
    let mut uso = Uso::novo(&s.trabalho.config, &s.trabalho.ficha.perfil)?;
    uso.medidas = s.trabalho.medidas()?;
    for p in l.passos.iter().flat_map(Passo::tentativas) {
        if p.operacao {
            let mut campos = p.campos.clone();
            campos.remove("objeto");
            // Quem dá uma área e não diz a forma quer tirar a área, e não furar nela.
            let tirar =
                p.nome == "remover_forma" && p.lugar.is_some() && !campos.contains_key("centro");
            s.registro
                .chamar_com(&p.nome, &Value::Object(campos), &uso)
                .map_err(|e| if tirar { format!("{e}. {TIRAR}") } else { e })?;
            continue;
        }
        let mut campos = p.campos.clone();
        if p.nome != "consertar" && p.lugar.is_some() {
            campos.insert("em".into(), json!("a"));
        } else if p.lugar.is_some() && !campos.contains_key("quais") {
            // Sem dizer quais, são todos os da área.
            campos.insert("quais".into(), json!(["seguros"]));
        }
        s.registro
            .verbo(&p.nome)?
            .conferir(&Value::Object(campos))?;
    }
    Ok(())
}

/// Roda um plano de operações e fica com ele.
fn operar(s: &mut Sessao, plano: &Value) -> Result<Result<Atendido, Recusa>, String> {
    let pedido = plano;
    let plano = Plano::ler_com(plano, &s.trabalho.config)?;
    // A escrita já foi conferida: erro daqui em diante é da figura.
    let (r, motivo) = match s.corrigir(&plano) {
        Ok(r) => {
            let motivo = r.motivos.join("; ");
            (Some(r), motivo)
        }
        Err(e) => (None, e),
    };
    let recusou = r.is_some();
    let Some(r) = r.filter(|_| motivo.is_empty()) else {
        if let Some(saidas) = super::pedir::destravar(&motivo) {
            return Ok(Err(Recusa { motivo, saidas }));
        }
        // Só a conferência diz que foi forte demais; os outros erros não mudam com o valor.
        let mut saidas = if recusou && !s.com_plano_b {
            mais_fracas(s, pedido)?
        } else {
            vec![]
        };
        saidas.push("outra área ou outro valor: `ref OPERAÇÃO` mostra os campos".to_owned());
        if motivo.contains("afinou a parede") {
            saidas.push(FINA_MESMO.into());
        }
        return Ok(Err(Recusa { motivo, saidas }));
    };
    Ok(Ok(Atendido {
        nome: plano.nome(),
        passos: vec![r],
        ..Atendido::default()
    }))
}

/// A mesma operação com o maior valor que passa, quando ela sabe por onde afrouxar.
fn mais_fracas(s: &mut Sessao, plano: &Value) -> Result<Vec<String>, String> {
    let Some([op]) = plano["operacoes"].as_array().map(|l| &l[..]) else {
        return Ok(vec![]);
    };
    let nome = op["op"].as_str().unwrap_or_default();
    let mut campos = op.clone();
    for k in ["op", "objeto", "zona", "espera"] {
        campos.as_object_mut().map(|o| o.remove(k));
    }
    let mut uso = Uso::novo(&s.trabalho.config, &s.trabalho.ficha.perfil)?;
    uso.medidas = s.trabalho.medidas()?;
    let menores = s.registro.chamar_com(nome, &campos, &uso)?.menores();
    let mut planos = Vec::new();
    for troca in menores {
        let mut p = plano.clone();
        let mut dito = Vec::new();
        for (k, v) in troca.as_object().into_iter().flatten() {
            p["operacoes"][0][k] = v.clone();
            dito.push(format!("{k}={v}"));
        }
        planos.push((dito.join(" "), Plano::ler_com(&p, &s.trabalho.config)?));
    }
    ensaiar_menores(s, &planos, true)
}
