//! Motor do Mixer Model: geometria em milímetros, Z para cima, só triângulos.

#[cfg(target_endian = "big")]
compile_error!("os arquivos são lidos direto da memória, em little-endian");

pub mod analise;
pub mod arquivos;
mod arvore;
mod camera;
pub mod caso;
mod cena;
pub mod conferencia;
pub mod contrato;
pub mod data;
pub mod defeitos;
pub mod desenho;
pub mod esquema;
pub mod exportar;
pub mod formas;
mod grade;
pub mod impressao;
pub mod insumos;
mod malha;
pub mod mapas;
pub mod medida;
pub mod olhar;
pub mod operacoes;
pub mod plano;
pub mod plugin;
mod raster;
pub mod regiao;
pub mod revisao;
pub mod sessao;
mod solda;
pub mod superficie;
pub mod tela;
mod textura;
pub mod trabalho;
mod vizinhanca;
pub mod zona;

pub use arvore::{Arvore, Batida, Perto, ponto_no_triangulo};
pub use camera::{Camera, VISTAS};
pub use cena::{Cena, Imagem, Material, Objeto};
pub use grade::Mancha;
pub use malha::{Malha, Medidas, SEM_REGIAO};
pub use raster::Corte;
pub use solda::soldar;
pub use vizinhanca::{Aresta, SEM_ARESTA, Vizinhanca};
