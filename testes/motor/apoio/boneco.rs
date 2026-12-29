//! O boneco de cubinhos já dividido e com nomes, para os testes de área.
//!
//! As contas: a camisa tem 558 mm² com os 60 da gola, a calça 316, a cabeça 204 com os
//! 36 do cabelo, e cada mão 271. A direita da figura é o lado do -X.

use crate::comum::boneco_pintado;
use glam::DVec3;
use motor::{
    Cena,
    amostras::Achadas,
    busca::Busca,
    frase::{No, Parada, Pergunta},
    mapa::Mapa,
    regiao::Regioes,
    terreno::{Area, Terreno},
};
use std::sync::OnceLock;

pub struct Boneco {
    pub t: Terreno<'static>,
    pub mapa: Mapa,
    pub achadas: Achadas,
    pub regioes: Regioes,
}

pub fn cena() -> &'static Cena {
    static CENA: OnceLock<Cena> = OnceLock::new();
    CENA.get_or_init(boneco_pintado)
}

/// Dividido, mas sem nome nenhum.
pub fn sem_nomes() -> Boneco {
    let t = Terreno::novo(cena());
    let mapa = Mapa::novo(&t).unwrap();
    Boneco {
        achadas: mapa.achar(&t),
        t,
        mapa,
        regioes: Regioes::new(),
    }
}

/// O que é vermelho no boneco.
pub fn na_camisa(p: DVec3) -> bool {
    let no_pescoco = p.z == 20.0 && p.x.abs() < 3.0 && p.y.abs() < 3.0;
    p.x.abs() <= 6.0 && (8.0..=20.0).contains(&p.z) && !no_pescoco
}

pub fn boneco() -> Boneco {
    let mut b = sem_nomes();
    b.nomear("camisa > gola", |p| na_camisa(p) && p.z == 20.0);
    b.nomear("camisa", na_camisa);
    b.nomear("calça", |p| p.z < 8.0);
    b.nomear("cabeça > cabelo", |p| p.z == 27.0);
    b.nomear("cabeça", |p| p.z > 20.0);
    b.nomear("mão direita", |p| {
        p.x < -14.0 || (p.x == -14.0 && fora_do_braco(p))
    });
    b.nomear("mão esquerda", |p| {
        p.x > 14.0 || (p.x == 14.0 && fora_do_braco(p))
    });
    b.nomear("braço direito", |p| p.x < -6.0 && p.x > -14.0);
    b.nomear("braço esquerdo", |p| p.x > 6.0 && p.x < 14.0);
    b
}

fn fora_do_braco(p: DVec3) -> bool {
    !((-1.0..=2.0).contains(&p.y) && (15.0..=18.0).contains(&p.z))
}

impl Boneco {
    pub fn area(&self, vale: impl Fn(DVec3) -> bool + Sync) -> Area {
        self.t.onde(|i, f| vale(self.t.peles[i].centro(f)))
    }

    pub fn nomear(&mut self, nome: &str, vale: impl Fn(DVec3) -> bool + Sync) {
        let a = self.area(vale);
        let r = (self.mapa).nomear(&self.t, &mut self.achadas, nome, &a, "teste", false);
        r.unwrap_or_else(|e| panic!("{nome}: {e}"));
    }

    pub fn busca(&self) -> Busca<'_, 'static> {
        Busca {
            t: &self.t,
            mapa: Some((&self.mapa, &self.achadas)),
            regioes: &self.regioes,
        }
    }

    #[track_caller]
    pub fn pega(&self, pedido: &str) -> (Area, No) {
        let r = self.busca().pedir(pedido);
        r.unwrap_or_else(|e| panic!("{pedido}: {e}"))
    }

    pub fn mm2(&self, a: &Area) -> f64 {
        self.t.medir(a).map_or(0.0, |t| t.area_mm2)
    }

    /// Quantos mm² o pedido pega.
    #[track_caller]
    pub fn quanto(&self, pedido: &str) -> f64 {
        self.mm2(&self.pega(pedido).0)
    }

    /// Se a área tem a superfície que passa por este ponto.
    #[track_caller]
    pub fn tem(&self, a: &Area, p: [f64; 3]) -> bool {
        let l = self.t.lugar(p.into()).unwrap();
        a[l.peca][l.face as usize]
    }

    #[track_caller]
    pub fn pergunta(&self, pedido: &str) -> Pergunta {
        match self.busca().pedir(pedido) {
            Err(Parada::Pergunta(p)) => p,
            r => panic!("{pedido}: devia perguntar, e deu {:?}", r.map(|x| x.1)),
        }
    }

    #[track_caller]
    pub fn recusa(&self, pedido: &str, diz: &str) {
        match self.busca().pedir(pedido) {
            Err(Parada::Erro(e)) => assert!(e.contains(diz), "esperava \"{diz}\", veio \"{e}\""),
            r => panic!("{pedido}: devia recusar, e deu {:?}", r.map(|x| x.1)),
        }
    }
}
