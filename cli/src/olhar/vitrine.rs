//! Comando `vitrine`: a peça de cima, de baixo e o corte montado com a contraparte, numa imagem
//! só, para mostrar a quem vai aprovar.

use super::{
    itens::{CONTRAPARTES, Item, PECAS, cena, legenda, lista},
    ver::{com_legenda, corte, enquadrar, gravar_quadro, rotulo},
};
use crate::{config::config_de, opcoes::Opcoes, trabalho::uso};
use glam::{DAffine3, DVec3};
use motor::{
    Camera, Cena, Corte,
    camada::levar,
    desenho::{Desenhista, Miolo, Pedido, Pintura},
    entre::Pronta,
    fase::{Busca, achar},
    projeto::{Malhas, Projeto},
    tela::{Cor, Tela, montar},
};
use std::{fs, path::Path};

const USO: &str = "vitrine SAIDA.png (--pecas \"NOME=ARQ[:#RRGGBB];...\" [--com \"NOME=ARQ[:#RRGGBB];...\"] \
                   | --projeto ARQ.json) [--corte \"X,Y,Z;NX,NY,NZ\"] [--sem-rotulo] \
                   [--quadros PASTA] [--lado PONTOS]";

/// De onde se olha: quanto acima e quanto para o lado da frente, em graus.
const CIMA: [f64; 2] = [38.0, 30.0];
const BAIXO: [f64; 2] = [-32.0, 30.0];
const CORTE: [f64; 2] = [12.0, 12.0];

pub fn vitrine(args: &[&str]) -> Result<String, String> {
    let valores = ["pecas", "com", "projeto", "corte", "quadros", "lado"];
    let o = Opcoes::ler(args, &valores, &["sem-rotulo"])?;
    let &[saida] = &o.livres[..] else {
        return uso(USO);
    };
    let (pecas, outras) = match (o.valor("pecas"), o.valor("projeto")) {
        (Some(p), None) => (
            lista(p, "--pecas", &PECAS)?,
            o.valor("com")
                .map_or(Ok(vec![]), |l| lista(l, "--com", &CONTRAPARTES))?,
        ),
        (None, Some(arq)) if o.valor("com").is_none() => do_projeto(arq)?,
        _ => return uso(USO),
    };
    let nomes: Vec<&str> = pecas
        .iter()
        .chain(&outras)
        .map(|i| i.nome.as_str())
        .collect();
    if let Some(n) = nomes
        .iter()
        .enumerate()
        .find(|(i, n)| nomes[..*i].contains(n))
    {
        return Err(format!(
            "{} aparece duas vezes: cada peça tem o seu nome",
            n.1
        ));
    }
    let lado: usize = o.numero("lado")?.unwrap_or(super::lado_padrao(800));
    if !(64..=4000).contains(&lado) {
        return Err("--lado precisa ficar entre 64 e 4000 pontos".into());
    }
    let so_pecas = cena(&pecas);
    let mut todas = so_pecas.clone();
    for mut x in cena(&outras).objetos {
        x.malha
            .material
            .iter_mut()
            .for_each(|m| *m += pecas.len() as u16);
        todas.objetos.push(x);
    }
    todas.materiais.extend(cena(&outras).materiais);
    let plano = o
        .valor("corte")
        .map_or_else(|| Ok(ao_meio(&so_pecas)), corte)?;
    if !passa_por_dentro(&todas, &plano) {
        return Err("--corte não passa por peça nenhuma: nada apareceria cortado".into());
    }

    let quadros = [
        ("cima", "DE CIMA", &so_pecas, CIMA, None),
        ("baixo", "DE BAIXO", &so_pecas, BAIXO, None),
        ("corte", "CORTE, MONTADO", &todas, CORTE, Some(plano)),
    ];
    let mut l = Vec::new();
    for (nome, titulo, cena, de, corte) in quadros {
        let mut c = [Camera::nova(nome, olhar(de), DVec3::ZERO)?];
        enquadrar(&mut c, cena, None, None, lado);
        // Todos do mesmo tamanho, para ficarem lado a lado.
        (c[0].largura, c[0].altura) = (lado, lado);
        let pedido = Pedido {
            pintura: Pintura::Textura,
            corte,
            grade: false,
            miolo: Miolo::DaPeca,
            ..Pedido::default()
        };
        let mut t = Desenhista::novo(cena, &pedido)?.desenhar(&c[0], &pedido, "")?;
        if !o.tem("sem-rotulo") {
            rotulo(&mut t, titulo);
        }
        gravar_quadro(&t, o.valor("quadros"), nome)?;
        l.push(t);
    }
    let mut t: Tela = montar(&l, 3)?;
    if !o.tem("sem-rotulo") {
        t = com_legenda(t, &legenda(pecas.iter().chain(&outras)));
    }
    t.gravar(Path::new(saida))?;
    Ok(format!(
        "{} peça(s) e {} contraparte(s), de cima, de baixo e em corte, em {saida}",
        pecas.len(),
        outras.len()
    ))
}

/// Para onde a câmera olha, estando `acima` graus do chão e `lado` graus à esquerda da frente.
fn olhar([acima, lado]: [f64; 2]) -> DVec3 {
    let (a, l) = (acima.to_radians(), lado.to_radians());
    -DVec3::new(l.sin() * a.cos(), -l.cos() * a.cos(), a.sin())
}

/// As peças e as contrapartes de um projeto. A de uma rosca entra na fase certa: fora dela o
/// corte mostraria os filetes atravessados.
fn do_projeto(arquivo: &str) -> Result<(Vec<Item>, Vec<Item>), String> {
    let texto = fs::read_to_string(arquivo).map_err(|e| format!("{arquivo}: {e}"))?;
    let p = Projeto::ler(&texto).map_err(|e| format!("{arquivo}: {e}"))?;
    let mut malhas = Malhas::abrir(&p, Path::new(arquivo).parent().unwrap_or(Path::new("")))?;
    let maximo = config_de(arquivo)?.encaixes()?.conferir.cruza_max_mm3;
    for e in &p.encaixes {
        let (Some(passo), Some(eixo)) = (e.passo, e.eixo.map(DVec3::from)) else {
            continue;
        };
        if !p.contrapartes.contains_key(&e.contraparte) {
            continue;
        }
        let (a, b) = (malhas.pegar(&e.peca)?, malhas.pegar(&e.contraparte)?);
        let par = [Pronta::nova(&e.peca, a), Pronta::nova(&e.contraparte, b)];
        if let Busca::Cabe(f) = achar(par.each_ref(), eixo, passo, maximo)? {
            let anda = DAffine3::from_translation(eixo.normalize_or_zero() * f.mm);
            let nova = levar(b, &anda);
            malhas.trocar(&e.contraparte, nova);
        }
    }
    let itens = |l: Vec<&String>, cores: &[Cor]| -> Result<Vec<Item>, String> {
        let l = l.into_iter().enumerate().map(|(i, n)| {
            Ok(Item {
                nome: n.clone(),
                malha: malhas.pegar(n)?.clone(),
                cor: cores[i % cores.len()],
            })
        });
        l.collect()
    };
    Ok((
        itens(p.pecas.keys().collect(), &PECAS)?,
        itens(p.contrapartes.keys().collect(), &CONTRAPARTES)?,
    ))
}

/// O corte de quem não diz nenhum: pelo meio das peças, abrindo a frente.
fn ao_meio(c: &Cena) -> Corte {
    let mut caixa = [DVec3::INFINITY, DVec3::NEG_INFINITY];
    for o in &c.objetos {
        let t = o.malha.medir();
        caixa = [caixa[0].min(t.minimo.into()), caixa[1].max(t.maximo.into())];
    }
    Corte {
        ponto: caixa[0].midpoint(caixa[1]).to_array(),
        normal: [0.0, -1.0, 0.0],
    }
}

/// Se há peça dos dois lados do plano.
fn passa_por_dentro(c: &Cena, k: &Corte) -> bool {
    let (p, n) = (DVec3::from(k.ponto), DVec3::from(k.normal));
    c.objetos.iter().any(|o| {
        let mut l = o.malha.posicoes.iter();
        let lado = |q: &[f32; 3]| (DVec3::from(q.map(f64::from)) - p).dot(n);
        l.clone().any(|q| lado(q) > 1e-6) && l.any(|q| lado(q) < -1e-6)
    })
}
