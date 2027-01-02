//! Comandos do que atrapalha a impressão: o diagnóstico, o logo e a primeira camada.

use crate::{
    config::{config_de, perfil_de},
    figura::{Figura, analise_autorizada},
    opcoes::Opcoes,
    pecas::{CABEM, arquivo_de, cortar, uso_de},
    plugin::autorizacao,
    saida::Falha,
    trabalho::{curto, uso},
};
use motor::{
    arquivos::npz,
    imprimir::{diagnosticar, plano},
    logo::{Medidas, largura_que_serve, refazer},
    primeira::{Ponto, desenhar},
    tela::Tela,
    trabalho::gravar_json,
};
use serde_json::json;
use std::path::Path;

pub fn imprimir(args: &[&str]) -> Result<String, String> {
    let o = Opcoes::ler(args, &["perfil", "plano", "autorizar"], &["tudo"])?;
    let [alvo] = o.livres[..] else {
        return uso("imprimir NOME[/vNN] | ARQUIVO [--perfil P] [--plano ARQ.json] [--tudo]");
    };
    let arquivo = arquivo_de(alvo)?;
    let config = config_de(&arquivo)?;
    let nome = perfil_de(&arquivo, o.valor("perfil"), &config);
    let autorizado = autorizacao(o.valor("autorizar"))?;
    let r = analise_autorizada(&arquivo, &nome, &config, autorizado)?.relatorio;
    let perfil = config.perfil(&nome)?;
    let l = diagnosticar(&r, &perfil, if o.tem("tudo") { usize::MAX } else { 3 });
    let impede = l.iter().filter(|a| a.impede).count();
    let mut t = vec![if l.is_empty() {
        format!("pronta para imprimir com o perfil {nome}")
    } else {
        format!(
            "{impede} problema(s) impedem a impressão e {} avisam (perfil {nome})",
            l.len() - impede
        )
    }];
    let linhas: Vec<String> = l.iter().map(|a| curto(&a.em_texto(), 200)).collect();
    if !linhas.is_empty() {
        let cabem = if o.tem("tudo") { usize::MAX } else { CABEM - 1 };
        t.push(cortar(linhas, cabem));
    }
    if let Some(f) = r.pecas.iter().find_map(|p| p.fora_da_camada.first()) {
        t.push(format!("sugestão: {}", f.em_texto()));
    }
    match (plano(&l), o.valor("plano")) {
        (Some(p), Some(a)) => {
            gravar_json(Path::new(a), &p)?;
            t.push(format!("plano em {a}: mixer corrigir NOME {a}"));
        }
        (Some(_), None) => t.push("--plano ARQ.json grava o conserto pronto".into()),
        (None, Some(_)) => t.push("não há o que o motor conserte sozinho: nenhum plano".into()),
        (None, None) => {}
    }
    Ok(t.join("\n"))
}

pub fn logo(args: &[&str]) -> Result<String, Falha> {
    let o = Opcoes::ler(args, &["largura", "perfil", "saida"], &["inverter"])?;
    let [imagem] = o.livres[..] else {
        return uso(
            "logo IMAGEM.png --largura MM [--inverter] [--perfil P] [--saida ARQ.png|ARQ.npz]",
        );
    };
    let u = uso_de("", o.valor("perfil"))?;
    let largura: f64 = o.numero("largura")?.ok_or("diga --largura, em mm")?;
    if !(2.0..=1000.0).contains(&largura) {
        return Err(Falha::Erro("--largura vai de 2 a 1000 mm".into()));
    }
    let m = Medidas::do_perfil(&u.perfil, largura, o.tem("inverter"));
    let l = refazer(Path::new(imagem), &m)?;
    let ruim = l.problemas(&m);
    let mut t = vec![format!(
        "{} pedaço(s), traço de {:.2} mm, {:.0}% dos vãos menores que {:.2} mm",
        l.pedacos[1], m.traco_mm, l.vao_ruim_pct, m.vao_mm
    )];
    if let Some(a) = o.valor("saida") {
        let a = Path::new(a);
        if a.extension().is_some_and(|e| e == "npz") {
            let s = l.solido(0.0, u.perfil.logo.profundidade_mm)?;
            npz::gravar(a, &npz::da_malha(&s, "V", "F"))?;
        } else {
            let (w, h) = (l.tinta.largura, l.tinta.altura);
            let mut i = Tela::nova(w, h, [255; 3]);
            for (k, _) in l.tinta.cheio.iter().enumerate().filter(|x| *x.1) {
                i.por((k % w) as i64, (h - 1 - k / w) as i64, [30; 3]);
            }
            i.gravar(a)?;
        }
        t.push(a.display().to_string());
    }
    if ruim.is_empty() {
        t.push("serve: grave com a operação gravar_logo".into());
        return Ok(t.join("\n"));
    }
    t.extend(ruim);
    if let Some(w) = largura_que_serve(Path::new(imagem), &m, largura * 3.0) {
        t.push(format!("com {w:.0} mm de largura ele sai"));
    }
    Err(Falha::Nao(t.join("\n")))
}

pub fn primeira(args: &[&str]) -> Result<String, Falha> {
    let o = Opcoes::ler(args, &["perfil", "peca", "json"], &[])?;
    let [alvo, saida] = o.livres[..] else {
        return uso("primeira ARQUIVO SAIDA.png [--peca P] [--perfil P] [--json ARQ.json]");
    };
    let arquivo = arquivo_de(alvo)?;
    let u = uso_de(&arquivo, o.valor("perfil"))?;
    let cena = Figura::abrir(&arquivo, o.valor("peca"))?.cena;
    if let Some(r) = cena.objetos.iter().find(|x| x.e_real()) {
        return Err(Falha::Erro(format!(
            "{} é um objeto real: não se imprime",
            r.nome
        )));
    }
    let (mut l, mut telas) = (Vec::new(), Vec::new());
    for ob in &cena.objetos {
        let m = motor::camada::deitar(&ob.malha, ob.mesa.as_ref());
        let p = motor::primeira::Primeira::medir(&m, &u.perfil);
        l.push(format!(
            "{}: {:.0} mm² na mesa, {:.0} mm² de rebaixo, {:.0}% aberto",
            ob.nome, p.cheia_mm2, p.rebaixo_mm2, p.aberto_pct
        ));
        let Some(d) = desenhar(&m, &u.perfil) else {
            continue;
        };
        if let Some(a) = o.valor("json") {
            if cena.objetos.len() > 1 {
                let t = "diga qual peça vai para o --json, com --peca";
                return Err(Falha::Erro(t.into()));
            }
            let letra = |q: &Ponto| match q {
                Ponto::Fora => '.',
                Ponto::Cheio => '#',
                Ponto::Aberto => 'o',
                Ponto::Tapado => 'x',
                Ponto::Brim => 'b',
            };
            let filas = d.pontos.chunks(d.largura);
            let filas: Vec<String> = filas.map(|f| f.iter().map(letra).collect()).collect();
            let v = json!({"lado_mm": d.lado_mm, "aberto_pct": p.aberto_pct, "pontos": filas});
            gravar_json(Path::new(a), &v)?;
        }
        let mut t = Tela::nova(d.largura, d.altura, [255; 3]);
        for (k, q) in d.pontos.iter().enumerate() {
            let cor = match q {
                Ponto::Fora => continue,
                Ponto::Cheio => [70, 90, 120],
                Ponto::Aberto => [150, 215, 160],
                Ponto::Tapado => [215, 60, 50],
                Ponto::Brim => [240, 190, 90],
            };
            // Vista de cima; na imagem, Y cresce para baixo.
            t.por(
                (k % d.largura) as i64,
                (d.altura - 1 - k / d.largura) as i64,
                cor,
            );
        }
        telas.push(t);
    }
    if telas.is_empty() {
        return Err(Falha::Nao("nenhuma peça encosta na mesa".into()));
    }
    motor::tela::montar(&telas, telas.len().min(3))?.gravar(Path::new(saida))?;
    l.push(format!(
        "{saida}: azul é plástico, verde rebaixo aberto, vermelho o que o brim tapa e laranja \
         o brim"
    ));
    Ok(cortar(l, CABEM + 1))
}
