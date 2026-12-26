//! Testes unitários dos comandos, chamados direto, sem abrir outro programa.
//! `comando.rs` é à parte: ele roda o `mixer` de verdade.

#[path = "../comum.rs"]
mod comum;
mod figura;
mod medir;
mod opcoes;
mod principal;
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

/// O erro precisa dizer isto.
#[track_caller]
fn recusa<T>(r: Result<T, String>, diz: &str) {
    match r {
        Ok(_) => panic!("devia recusar com: {diz}"),
        Err(e) => assert!(e.contains(diz), "esperava \"{diz}\", veio \"{e}\""),
    }
}

#[track_caller]
fn diz(texto: &str, partes: &[&str]) {
    for p in partes {
        assert!(texto.contains(p), "falta \"{p}\" em:\n{texto}");
    }
}
