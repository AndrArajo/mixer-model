//! Motor do Mixer Model: geometria em milímetros, Z para cima, só triângulos.

#[cfg(target_endian = "big")]
compile_error!("os arquivos são lidos direto da memória, em little-endian");

pub mod arquivos;
pub mod caso;
mod cena;
pub mod formas;
mod malha;
mod solda;
mod vizinhanca;

pub use cena::{Cena, Imagem, Material, Objeto};
pub use malha::{Malha, Medidas, SEM_REGIAO};
pub use solda::soldar;
pub use vizinhanca::{Aresta, SEM_ARESTA, Vizinhanca};
