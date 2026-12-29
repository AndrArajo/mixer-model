//! Testes unitários dos comandos, chamados direto, sem abrir outro programa.
//! `comando.rs` é à parte: ele roda o `mixer` de verdade.

mod area;
#[path = "../comum.rs"]
mod comum;
mod config;
mod entrega;
mod fechar;
mod figura;
mod julgar;
mod medir;
mod opcoes;
mod pecas;
mod pedir;
mod plugin;
mod principal;
mod problemas;
mod saber;
mod saida;
mod selecionar;
mod trabalho;
mod ver;

use comum::Pasta;
use motor::{Cena, Malha, Objeto, arquivos, formas};

fn mover(mut m: Malha, d: [f32; 3]) -> Malha {
    for p in &mut m.posicoes {
        (0..3).for_each(|i| p[i] += d[i]);
    }
    m
}

fn virar(mut m: Malha) -> Malha {
    m.triangulos.iter_mut().for_each(|t| t.swap(1, 2));
    m
}

/// Grava a cena na pasta do teste e devolve o caminho em texto.
fn gravar(p: &Pasta, nome: &str, cena: &Cena) -> String {
    let a = p.em(nome);
    arquivos::gravar(cena, a.as_ref()).unwrap();
    a
}

fn bola(raio: f64) -> Cena {
    Cena::de("Figura", formas::esfera([0.0, 0.0, 10.0], raio, 4))
}

/// A mesma bola, estreita como uma agulha. Serve onde a imagem não tem tamanho para escolher:
/// a figura ocupa uma faixa dela, e não o quadro todo.
fn agulha(raio: f64) -> Cena {
    let mut c = bola(raio);
    for p in &mut c.objetos[0].malha.posicoes {
        (p[0], p[1]) = (p[0] * 0.2, p[1] * 0.2);
    }
    c
}

/// Um cubo de 20 mm, uma bola de raio 5 ao lado e uma peça escondida.
fn tres_pecas() -> Cena {
    let mut c = Cena::de("Figura.corpo", formas::cubo(20.0));
    let mut braco = Objeto::novo("Figura.braco", formas::esfera([0.0; 3], 5.0, 3));
    braco.posicao = [30.0, 0.0, 10.0];
    let mut guia = Objeto::novo("Figura.guia", formas::cubo(5.0));
    guia.visivel = false;
    c.objetos.extend([braco, guia]);
    c
}

/// A lista de problemas, só o texto.
fn problemas(args: &[&str]) -> Result<String, crate::saida::Falha> {
    crate::problemas::problemas(args).map(|r| r.0)
}

/// O erro precisa dizer isto.
#[track_caller]
fn recusa<T, E: std::fmt::Display>(r: Result<T, E>, diz: &str) {
    match r.map_err(|e| e.to_string()) {
        Ok(_) => panic!("devia recusar com: {diz}"),
        Err(e) => assert!(e.contains(diz), "esperava \"{diz}\", veio \"{e}\""),
    }
}

#[track_caller]
fn diz(texto: &(impl std::fmt::Display + ?Sized), partes: &[&str]) {
    let texto = texto.to_string();
    for p in partes {
        assert!(texto.contains(p), "falta \"{p}\" em:\n{texto}");
    }
}

/// Um trabalho chamado `boneco` com a bola em `v00`. Devolve o caminho dele.
fn boneco(p: &Pasta) -> String {
    boneco_de(p, &bola(10.0))
}

fn boneco_de(p: &Pasta, cena: &Cena) -> String {
    let (entrada, nome) = (gravar(p, "bola.mixer", cena), p.em("boneco"));
    crate::trabalho::novo(&[&entrada, "--nome", &nome], None).unwrap();
    nome
}

/// Aumenta a figura inteira, o que cria uma versão.
fn crescer(nome: &str, fator: f64) -> String {
    let op = format!(r#"{{"op": "escalar", "fator": {fator}}}"#);
    crate::trabalho::corrigir(&[nome, "--op", &op, "--zona", "tudo"]).unwrap()
}

/// Toda resposta padrão cabe em 10 linhas e é menor que a menor do projeto antigo,
/// que tinha 3.332 caracteres (medida em 0.11, no `PONTO_DE_PARTIDA.md`).
#[track_caller]
fn curta(t: &str) {
    assert!(t.chars().count() < 3332, "{} caracteres", t.chars().count());
    assert!(
        t.lines().count() <= 10,
        "{} linhas:\n{t}",
        t.lines().count()
    );
}
