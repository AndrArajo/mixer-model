//! Troca a área que uma pessoa descreveu pela superfície dela na figura de agora, e
//! confere o que se esperava. É o que um plano usa antes de começar.

use crate::{
    Cena,
    area::{
        busca::Busca,
        frase::{No, Parada},
        mapa::Mapa,
        recibo::{Expectativa, Recibo},
        terreno::{Area, Terreno},
    },
    livre::Livre,
    regiao::{Forma, Regioes},
    zona::Zona,
};
use std::collections::BTreeMap;

/// O que se sabe das áreas de um trabalho.
#[derive(Clone, Debug, Default)]
pub struct Guia {
    pub regioes: Regioes,
    /// As partes com nome. Sem ele, só se acha o que não precisa de parte.
    pub mapa: Option<Mapa>,
    /// O que nenhuma operação pode invadir.
    pub livres: BTreeMap<String, Livre>,
    /// O que cada busca com nome pega nesta figura, em palavras. Ver
    /// [`buscas`](crate::buscas).
    pub buscas: BTreeMap<String, String>,
}

/// Uma zona pronta para usar, sem palavras.
#[derive(Clone, Debug, PartialEq)]
pub struct Achada {
    pub zona: Zona,
    /// Como a descrição foi entendida e o que nela é estranho.
    pub avisos: Vec<String>,
    /// As peças da figura que a área pega, quando ela é o nome de uma ou uma soma delas.
    pub pecas: Vec<usize>,
}

impl Guia {
    /// `posta` vem de [`Cena::toda_no_lugar`]. Pedido que serve para mais de uma área,
    /// superfície que mudou demais e expectativa que não bate são erro: quem chama
    /// ainda não mexeu em nada.
    pub fn achar(
        &self,
        zona: &Zona,
        espera: &[Expectativa],
        posta: &Cena,
    ) -> Result<Achada, String> {
        self.procurar(zona, espera, posta, false)
    }

    /// Como [`Guia::achar`], para uma figura que se sabe que mudou, por um passo do
    /// mesmo plano ou por ser outra versão: superfície diferente vira só aviso.
    pub fn seguir(
        &self,
        zona: &Zona,
        espera: &[Expectativa],
        posta: &Cena,
    ) -> Result<Achada, String> {
        self.procurar(zona, espera, posta, true)
    }

    /// As faces da área em cada peça da cena. Peça de fora da área vem toda falsa.
    pub fn faces(&self, zona: &Zona, posta: &Cena) -> Result<Vec<Vec<bool>>, String> {
        let achada = self.seguir(zona, &[], posta)?;
        let onde = achada.zona.achar(posta, &self.regioes, 0.0)?.onde(true);
        let uma = |i: usize| {
            let n = posta.objetos[i].malha.triangulos.len();
            let l = onde.pedacos(posta, &[i]).ok();
            let l = l.and_then(|l| Some(l.into_iter().next()?.1.faces));
            match l {
                Some(l) if l.is_empty() => vec![true; n],
                Some(l) => l,
                None => vec![false; n],
            }
        };
        let mut l: Vec<Vec<bool>> = (0..posta.objetos.len()).map(uma).collect();
        // O objeto real só entra na área de quem o chamou pelo nome. Da superfície já achada o
        // nome sumiu: ela é dele se não pega nenhuma peça que se imprime.
        let real = |i: usize| posta.objetos[i].e_real();
        let das_outras = (l.iter().enumerate()).any(|(i, l)| !real(i) && l.contains(&true));
        let achado = matches!(zona, Zona::Forma(Forma::Superficie { .. })) && !das_outras;
        for (i, l) in l.iter_mut().enumerate() {
            if real(i) && !achado && !achada.pecas.contains(&i) {
                l.fill(false);
            }
        }
        Ok(l)
    }

    fn procurar(
        &self,
        zona: &Zona,
        espera: &[Expectativa],
        posta: &Cena,
        mudar_pode: bool,
    ) -> Result<Achada, String> {
        if let Zona::Area(p) | Zona::Nome(p) = zona
            && !self.buscas.is_empty()
            && let Some(t) = crate::buscas::trocar(p, &self.buscas)
        {
            return self.procurar(&Zona::Area(t), espera, posta, mudar_pode);
        }
        // O grupo escolhido à mão vale inteiro, com o peso e os vértices soltos dele; em
        // palavras sobrariam só as faces.
        if let Zona::Area(p) = zona
            && let Some(r) = self.regioes.get(p.trim())
            && matches!(r.forma, Forma::Grupo { .. })
        {
            let nome = Zona::Nome(p.trim().into());
            return self.procurar(&nome, espera, posta, mudar_pode);
        }
        // Uma região guardada vale mais do que uma parte com o mesmo nome.
        let pedido = match zona {
            Zona::Area(p) => Some(p),
            Zona::Nome(n) if self.mapa.is_some() && !self.regioes.contains_key(n) => Some(n),
            _ => None,
        };
        if pedido.is_none() && espera.is_empty() {
            return Ok(Achada {
                zona: zona.clone(),
                avisos: vec![],
                pecas: vec![],
            });
        }
        let t = Terreno::novo(posta);
        let achadas = self.mapa.as_ref().map(|m| m.achar(&t));
        let b = Busca {
            t: &t,
            mapa: self.mapa.as_ref().zip(achadas.as_ref()),
            regioes: &self.regioes,
        };
        let (area, no) = match pedido {
            Some(p) => b.pedir(p).map_err(|e| match (zona, e) {
                // Quem deu um nome solto pode ter errado a região, e não a parte.
                (Zona::Nome(n), Parada::Erro(e)) => format!("zona: não há região {n}, e {e}"),
                (_, e) => format!("zona: {e}"),
            })?,
            None => (self.da_zona(zona, &t)?, No::Tudo),
        };
        // O recibo leva o mesmo aviso, para quem segue uma figura mudada. A região guardada
        // é um lugar, e não um pedaço da superfície: ela tem a conferência dela.
        if !mudar_pode
            && !matches!(no, No::Regiao(_))
            && let (Some(_), Some((m, a))) = (pedido, b.mapa)
            && let Some(mudou) = m.mudou_no(&t, a, &area, &no)
        {
            return Err(format!(
                "zona: {mudou}. Confira com `mixer area` e aceite com `mixer partes NOME --confirmar`"
            ));
        }
        let r = Recibo::novo(&b, &no, &area)?;
        for e in espera {
            let l = e.conferir(&b, &area, &r)?;
            if !l.is_empty() {
                return Err(format!(
                    "a área não é a que se esperava, e nada começou: {}",
                    l.join("; ")
                ));
            }
        }
        let Some(_) = pedido else {
            return Ok(Achada {
                zona: zona.clone(),
                avisos: vec![],
                pecas: vec![],
            });
        };
        let mut avisos = vec![format!("zona entendida como: {}", r.entendi)];
        avisos.extend(r.alertas.iter().map(|a| format!("zona: {a}")));
        // "tudo" é a figura inteira, e não uma casca em volta dela: lá não há borda
        // nenhuma, e o que cresce para fora continua sendo a figura.
        let zona = if no == No::Tudo {
            Zona::Tudo
        } else {
            Zona::Forma(Forma::da_area(&t, &area))
        };
        let ditas = no.so_pecas().unwrap_or_default();
        let pecas = (0..posta.objetos.len())
            .filter(|&i| ditas.contains(&posta.objetos[i].nome.as_str()))
            .collect();
        Ok(Achada {
            zona,
            avisos,
            pecas,
        })
    }

    /// A mesma coisa para uma figura ainda fora do lugar e sem nada esperado.
    pub fn trocar(&self, zona: &Zona, cena: &Cena) -> Result<Zona, String> {
        if matches!(zona, Zona::Tudo | Zona::Forma(_)) {
            return Ok(zona.clone());
        }
        Ok(self.achar(zona, &[], &cena.toda_no_lugar())?.zona)
    }

    /// As faces de uma zona que já não é descrição.
    fn da_zona(&self, zona: &Zona, t: &Terreno) -> Result<Area, String> {
        let s = zona.marcar(t.cena, &self.regioes)?;
        let faces = |i: usize| &t.cena.objetos[i].malha.triangulos;
        Ok(t.onde(|i, f| {
            let l = &faces(i)[f as usize];
            l.iter().all(|&v| s.vertices[i][v as usize])
        }))
    }
}
