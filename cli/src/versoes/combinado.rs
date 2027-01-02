//! O que fica combinado num trabalho: área travada, área liberada e medida com origem.

use crate::{
    opcoes::Opcoes,
    trabalho::{abrir, olhar, uso, zona},
};
use motor::{
    conferencia::{Origem, Trava},
    data::agora,
    medida::{Fonte, Medida},
    regiao::Regiao,
    trabalho::Trabalho,
};

pub fn proteger(
    t: &mut Trabalho,
    nome: &str,
    area: Regiao,
    por: Origem,
    motivo: &str,
) -> Result<(), String> {
    let versao = t.estado.atual.clone();
    t.travar(
        nome,
        Trava {
            area,
            por,
            motivo: motivo.into(),
            versao,
            em: agora(),
        },
    )
}

pub fn travar(args: &[&str]) -> Result<String, String> {
    let o = Opcoes::ler(args, &["zona", "regiao", "area"], &["mao"])?;
    let &[alvo, nome, motivo] = &o.livres[..] else {
        return uso(
            "travar NOME AREA \"motivo\" --zona JSON | --regiao R | --area \"PEDIDO\" [--mao]",
        );
    };
    let mut t = abrir(alvo)?;
    let zona = zona(&o)?.ok_or("diga a área com --zona, --regiao ou --area")?;
    let (guia, cena) = (t.guia()?, t.cena(&t.estado.atual)?);
    let area = guia.trocar(&zona, &cena)?.area(&guia.regioes)?;
    let area = area.ok_or("para travar uma peça inteira, use a caixa dela")?;
    let por = if o.tem("mao") {
        Origem::Mao
    } else {
        Origem::Aprovada
    };
    proteger(&mut t, nome, area, por, motivo)?;
    Ok(format!(
        "área {nome} travada: só muda depois de aceitar-zona"
    ))
}

pub fn aceitar_zona(args: &[&str]) -> Result<String, String> {
    let &[alvo, nome, motivo] = args else {
        return uso("aceitar-zona NOME AREA \"motivo\"");
    };
    abrir(alvo)?.aceitar_zona(nome, motivo)?;
    Ok(format!(
        "área {nome} liberada; trave de novo quando terminar"
    ))
}

pub fn medida(args: &[&str]) -> Result<String, String> {
    const USO: &str = "medida NOME [--todas]                lista, com as das peças por fórmula\n     \
         mixer medida NOME MEDIDA VALOR --fonte medida|foto|pesquisa|estimada [--encaixe] [--confirmada] [--nota T]\n     \
         mixer medida NOME MEDIDA confirmar\n     \
         mixer medida NOME MEDIDA calcular altura|largura|profundidade [--encaixe]";
    let o = Opcoes::ler(
        args,
        &["fonte", "nota"],
        &["encaixe", "confirmada", "todas"],
    )?;
    let linha = |n: &str, m: &Medida| {
        format!(
            "{n}: {} mm, {}, {}{}",
            m.valor_mm,
            m.fonte.em_texto(),
            if m.confirmada {
                "confirmada"
            } else {
                "sem confirmar"
            },
            if m.encaixe { ", de encaixe" } else { "" }
        )
    };
    let nova = |valor_mm: f64, fonte: Fonte| Medida {
        valor_mm,
        fonte,
        confirmada: o.tem("confirmada"),
        encaixe: o.tem("encaixe"),
        nota: o.valor("nota").unwrap_or_default().into(),
        em: agora(),
    };
    let (nome, m, t) = match o.livres[..] {
        [alvo] => {
            /// Quantas linhas a resposta curta tem, e quantas delas são sempre das peças.
            const CABEM: usize = 10;
            const DAS_PECAS: usize = 3;
            let (t, versao) = olhar(alvo)?;
            let anotadas = t.medidas()?;
            let mut l: Vec<String> = anotadas.iter().map(|(n, m)| linha(n, m)).collect();
            let pecas = t.cena_ou_vazia(&versao)?.medidas_das_pecas(&anotadas)?;
            let mut cabem = CABEM.saturating_sub(l.len()).max(DAS_PECAS);
            if o.tem("todas") || pecas.len() <= cabem {
                cabem = pecas.len();
            } else {
                // A última linha diz quantas faltam.
                cabem -= 1;
            }
            l.extend(pecas.iter().take(cabem).map(|m| m.em_texto()));
            if pecas.len() > cabem {
                let faltam = pecas.len() - cabem;
                l.push(format!("e mais {faltam} das peças por fórmula (--todas)"));
            }
            return Ok(if l.is_empty() {
                "nenhuma medida anotada".into()
            } else {
                l.join("\n")
            });
        }
        [alvo, nome, "confirmar"] => {
            let t = abrir(alvo)?;
            let mut anotadas = t.medidas()?;
            let Some(m) = anotadas.remove(nome) else {
                let pecas = t
                    .cena_ou_vazia(&t.estado.atual)?
                    .medidas_das_pecas(&anotadas)?;
                let dela = pecas.iter().find(|m| m.nome == nome);
                return Err(dela.map_or(format!("não há a medida {nome}"), |m| m.como_confirmar()));
            };
            (
                nome,
                Medida {
                    confirmada: true,
                    em: agora(),
                    ..m
                },
                t,
            )
        }
        [alvo, nome, "calcular", eixo] => {
            let i = ["largura", "profundidade", "altura"]
                .iter()
                .position(|e| *e == eixo);
            let i = i.ok_or("calculo altura, largura ou profundidade")?;
            let t = abrir(alvo)?;
            let cena = t.cena(&t.estado.atual)?.no_lugar();
            let (mut a, mut b) = (f64::INFINITY, f64::NEG_INFINITY);
            for m in cena.malhas().map(motor::Malha::medir) {
                (a, b) = (a.min(m.minimo[i]), b.max(m.maximo[i]));
            }
            (
                nome,
                nova(((b - a) * 1000.0).round() / 1000.0, Fonte::Calculada),
                t,
            )
        }
        [alvo, nome, valor] => {
            let valor = valor.replace(',', ".").parse().ok();
            let valor = valor.filter(|v: &f64| *v > 0.0 && v.is_finite());
            let valor = valor.ok_or("a medida precisa ser um número maior que zero, em mm")?;
            let fonte = o.valor("fonte").ok_or("diga de onde veio, com --fonte")?;
            let fonte = Fonte::ler(fonte)?;
            if fonte == Fonte::Calculada {
                return Err("calculada é só a que o motor mede: use `calcular`".into());
            }
            (nome, nova(valor, fonte), abrir(alvo)?)
        }
        _ => return uso(USO),
    };
    let s = linha(nome, &m);
    t.anotar_medida(nome, m)?;
    Ok(s)
}
