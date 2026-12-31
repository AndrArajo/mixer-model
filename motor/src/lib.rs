//! Motor do Mixer Model: geometria em milímetros, Z para cima, só triângulos.
//!
//! As pastas só organizam os arquivos por assunto. Quem usa o motor não as vê:
//! cada módulo sai daqui com o próprio nome, como `motor::analise`.

#[cfg(target_endian = "big")]
compile_error!("os arquivos são lidos direto da memória, em little-endian");

mod area;
pub mod arquivos;
mod configuracao;
pub mod escultura;
mod externo;
pub mod formula;
mod geometria;
mod imagem;
mod medir;
mod montagem;
pub mod operacoes;
mod pedido;
mod versoes;

pub use area::{
    amostras, busca, cor, esquecida, frase, guia, lado, mapa, onde, partes, pele, recibo, regiao,
    selecao, terreno, travadas, zona,
};
pub use arquivos::caso;
pub use configuracao::{camadas, encaixe, perfil, regra};
pub use externo::{esforco, insumos, plugin};
pub use geometria::{
    alisamento, boneco, campo, cruzar, espelho, formas, lascas, obra, pintura, poligono, prontas,
    recorte, solidos, sombra,
};
pub use imagem::{desenho, etiquetas, mapas, olhar, tela};
pub use medir::{analise, camada, defeitos, fisica, impressao, primeira, regras, superficie};
pub use montagem::{
    caminho, conjunto, cortador, corte, cupom, entre, fase, livre, logo, projeto, propor,
};
pub use pedido::{conferencia, contrato, esquema, figura, linha, plano, verbos};
pub use versoes::{
    aceitos, biblioteca, buscas, consertar, cuidados, cumprir, curtas, data, escolher, exame,
    exportar, falta, imprimir, medida, mostrar, pedir, problemas, refeitos, revisao, seguir,
    sessao, trabalho,
};

pub use geometria::arvore::{Arvore, Batida, Perto, ponto_no_triangulo};
pub use geometria::cena::{Cena, Imagem, Material, Mesa, Modificador, Objeto, Sombra};
pub use geometria::grade::Mancha;
pub use geometria::malha::{Malha, Medidas, SEM_REGIAO};
pub use geometria::solda::soldar;
pub use geometria::vizinhanca::{Aresta, SEM_ARESTA, Vizinhanca};
pub use imagem::camera::{Camera, VISTAS};
pub use imagem::raster::Corte;

pub(crate) use geometria::grade;
pub(crate) use imagem::{camera, pincel, raster, textura};
