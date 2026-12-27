//! Motor do Mixer Model: geometria em milímetros, Z para cima, só triângulos.
//!
//! As pastas só organizam os arquivos por assunto. Quem usa o motor não as vê:
//! cada módulo sai daqui com o próprio nome, como `motor::analise`.

#[cfg(target_endian = "big")]
compile_error!("os arquivos são lidos direto da memória, em little-endian");

mod area;
pub mod arquivos;
mod externo;
mod geometria;
mod imagem;
mod medir;
pub mod operacoes;
mod pedido;
mod versoes;

pub use area::{
    amostras, busca, cor, frase, guia, lado, mapa, partes, pele, recibo, regiao, terreno, zona,
};
pub use arquivos::caso;
pub use externo::{insumos, plugin};
pub use geometria::formas;
pub use imagem::{desenho, etiquetas, mapas, olhar, tela};
pub use medir::{analise, defeitos, impressao, superficie};
pub use pedido::{conferencia, contrato, esquema, plano};
pub use versoes::{data, exportar, medida, revisao, sessao, trabalho};

pub use geometria::arvore::{Arvore, Batida, Perto, ponto_no_triangulo};
pub use geometria::cena::{Cena, Imagem, Material, Objeto};
pub use geometria::grade::Mancha;
pub use geometria::malha::{Malha, Medidas, SEM_REGIAO};
pub use geometria::solda::soldar;
pub use geometria::vizinhanca::{Aresta, SEM_ARESTA, Vizinhanca};
pub use imagem::camera::{Camera, VISTAS};
pub use imagem::raster::Corte;

pub(crate) use geometria::grade;
pub(crate) use imagem::{raster, textura};
