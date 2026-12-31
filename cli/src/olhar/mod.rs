//! Comandos que medem e mostram a figura, sem mudar nada.

mod itens;
pub mod lado;
pub mod medir;
pub mod ver;
pub mod vitrine;

/// O lado de uma vista, em pontos, quando ninguém diz. Nos testes daqui de dentro é um quarto:
/// eles conferem o que a imagem mostra, e quem prova o tamanho de verdade é o `comando.rs`.
pub const fn lado_padrao(pontos: usize) -> usize {
    if cfg!(test) { pontos / 4 } else { pontos }
}
