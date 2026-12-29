//! O cupom de teste: só a fatia do encaixe, com uma folga em cada furo e o número dela em
//! relevo, para imprimir em minutos e descobrir qual serve.

use crate::{
    Arvore, Cena, Malha, Mesa, Objeto,
    campo::{BLOCOS_MAX, Campo, Faixa},
    contrato::Uso,
    defeitos::Grupos,
    formas,
    obra::Obra,
    operacoes::{pino_deitado, reduzir, torneada},
    poligono::eixos,
    prontas,
    recorte::caixa_de,
    solidos::{Conta, combinar, cortar},
};
use glam::DVec3;
use std::collections::BTreeSet;

/// De onde sai o macho do cupom.
pub enum De<'a> {
    /// O pino de `encaixes.json`.
    Pino,
    /// Uma saliência da figura: a peça, um ponto no contato, para onde ela sai e o tamanho
    /// do pedaço em volta do ponto.
    Peca {
        cena: &'a Cena,
        peca: usize,
        centro: DVec3,
        eixo: DVec3,
        lado_mm: f64,
    },
}

pub struct Cupom {
    pub cena: Cena,
    /// A folga de cada furo, na ordem dos números.
    pub folgas: Vec<f64>,
}

fn em(mut o: Obra, passo: DVec3) -> Obra {
    o.p.iter_mut().for_each(|p| *p += passo);
    o.mexida();
    o
}

fn caixa(min: DVec3, max: DVec3) -> Obra {
    let l = max - min;
    em(
        Obra::de(&formas::caixa(l.x, l.y, l.z)),
        DVec3::new(
            f64::midpoint(min.x, max.x),
            f64::midpoint(min.y, max.y),
            min.z,
        ),
    )
}

/// Tira as lascas da vizinhança que o recorte pegou: sem chegar até a altura `z`, sairiam
/// soltas no ar.
fn so_quem_desce(o: &mut Obra, z: f64) {
    let mut g = Grupos::novo(o.p.len());
    let vivas: Vec<usize> = (0..o.t.len()).filter(|&f| !o.mortas[f]).collect();
    for &f in &vivas {
        let [a, b, c] = o.t[f];
        g.unir(a, b);
        g.unir(b, c);
    }
    let mut tocam = BTreeSet::new();
    for v in vivas.iter().flat_map(|&f| o.t[f]) {
        if o.p[v as usize].z < z {
            tocam.insert(g.raiz(v));
        }
    }
    for f in vivas {
        if !tocam.contains(&g.raiz(o.t[f][0])) {
            o.matar(f as u32);
        }
    }
}

/// A saliência com o contato em Z = 0, subindo.
fn saliencia(
    cena: &Cena,
    peca: usize,
    centro: DVec3,
    eixo: DVec3,
    lado: f64,
) -> Result<Obra, String> {
    let n = eixo.try_normalize().ok_or("o eixo do encaixe é nulo")?;
    let [x, y] = eixos(n);
    let mut o = Obra::abrir(cena, peca);
    for p in &mut o.p {
        let d = *p - centro;
        *p = DVec3::new(d.dot(x), d.dot(y), d.dot(n));
    }
    o.mexida();
    let m = DVec3::new(lado / 2.0, lado / 2.0, 0.0);
    let pedaco = caixa(-m, m + DVec3::Z * lado);
    let mut r = combinar(&o, &pedaco, Conta::Intersectar)?.obra;
    so_quem_desce(&mut r, 1e-3);
    r.compactar();
    if r.t.is_empty() {
        return Err("não há nada da peça desse lado do contato: confira o centro e o eixo".into());
    }
    Ok(r)
}

/// O macho maior em `folga` mm para cada lado.
fn maior(m: &Malha, folga: f64) -> Result<Obra, String> {
    const PASSO: f64 = 0.1;
    let a = Arvore::nova(m);
    let faixa = Faixa {
        passo: PASSO,
        alcance: folga + PASSO * 2.0,
        caixa: None,
        blocos: BLOCOS_MAX,
    };
    let mut o = Obra::de(&Campo::novo(&a, faixa)?.superficie(folga));
    o.compactar();
    // Face lisa não precisa dos pontos da grade: o cupom fica leve e fácil de medir.
    let tudo = vec![true; o.t.len()];
    let mut o = reduzir(&o, &tudo, 4, 0.02).0;
    o.compactar();
    Ok(o)
}

/// Monta o cupom com as folgas de `encaixes.json`, ou com as dadas.
pub fn montar(de: &De, folgas: Option<&[f64]>, uso: &Uso) -> Result<Cupom, String> {
    let (c, p) = (&uso.encaixes.cupom, &uso.encaixes.pino);
    let folgas = folgas.map_or_else(|| c.folgas_mm.clone(), <[f64]>::to_vec);
    if folgas.is_empty() || folgas.len() > 9 || folgas.iter().any(|f| !(0.0..=2.0).contains(f)) {
        return Err("o cupom leva de 1 a 9 folgas, de 0 a 2 mm".into());
    }
    let raio = p.diametro_mm / 2.0;
    let (macho, forma) = match de {
        De::Pino => {
            let mut m = pino_deitado(raio, p.entra_mm * 2.0, p)?;
            m.compactar();
            (m, None)
        }
        &De::Peca {
            cena,
            peca,
            centro,
            eixo,
            lado_mm,
        } => {
            let s = saliencia(cena, peca, centro, eixo, lado_mm)?;
            (s.clone(), Some(s))
        }
    };
    let (min, max, fundo) = match &forma {
        None => (
            DVec3::splat(-raio),
            DVec3::splat(raio),
            p.entra_mm + p.fundo_mm,
        ),
        Some(s) => {
            let (min, max) = caixa_de(s.p.iter().copied());
            (min, max, max.z + p.fundo_mm)
        }
    };
    let folgada = folgas.iter().copied().fold(0.0, f64::max);
    let margem = c.margem_mm + folgada;
    let largura = max.x - min.x + margem;
    let altura = c.altura_mm.max(fundo + c.margem_mm.min(2.0));
    // A plaqueta: os furos numa fila, abertos para cima, com os números na frente.
    let frente = min.y - margem - c.numero_mm - 1.0;
    let mut placa = caixa(
        DVec3::new(min.x - margem, frente, 0.0),
        DVec3::new(
            min.x + largura * folgas.len() as f64,
            max.y + margem,
            altura,
        ),
    );
    let malha = forma.as_ref().map(Obra::malha);
    for (k, &f) in folgas.iter().enumerate() {
        let x = DVec3::X * largura * k as f64;
        // O furo é o macho de cabeça para baixo, que entra por cima.
        let furo = match &malha {
            None => em(
                torneada(&[(raio + f, -fundo), (raio + f, 0.05)]),
                x + DVec3::Z * altura,
            ),
            Some(m) => {
                let mut o = maior(m, f)?;
                let meio = f64::midpoint(min.x, max.x);
                for q in &mut o.p {
                    // A boca segue reta para fora: nenhum ponto da grade fica rente à beira.
                    if q.z < 0.3 {
                        q.z -= 1.0;
                    }
                    // Meia volta em torno de Y: entra por cima, sem virar espelho.
                    *q = DVec3::new(2.0 * meio - q.x, q.y, altura - q.z);
                }
                em(o, x)
            }
        };
        placa = combinar(&placa, &furo, Conta::Subtrair)?.obra;
        let mut letra = Obra::de(&prontas::texto(
            &(k + 1).to_string(),
            c.numero_mm,
            c.relevo_mm + 0.2,
        )?);
        letra = em(
            letra,
            x + DVec3::new(
                f64::midpoint(min.x, max.x),
                frente + 0.5 + c.numero_mm / 2.0,
                altura - 0.2,
            ),
        );
        placa = combinar(&placa, &letra, Conta::Unir)?.obra;
    }
    let macho = match forma {
        // O pedaço da figura fica em pé numa base, para dar para segurar.
        Some(s) => {
            let b = caixa(
                DVec3::new(min.x - margem, min.y - margem, -2.0),
                DVec3::new(max.x + margem, max.y + margem, 0.0),
            );
            let mut s = combinar(&b, &s, Conta::Unir)?.obra;
            so_quem_desce(&mut s, -1.0);
            s.compactar();
            em(s, DVec3::Z * 2.0)
        }
        None => macho,
    };
    let (a, _) = caixa_de(macho.p.iter().copied());
    let ao_lado = DVec3::new(0.0, max.y + margem + uso.perfil.entre_pecas_mm - a.y, 0.0);
    let mut cena = Cena::default();
    for (nome, o) in [("Cupom.furos", placa), ("Cupom.macho", em(macho, ao_lado))] {
        let mesa = Some(Mesa {
            normal: [0.0, 0.0, -1.0],
        });
        // O pino deitado encosta pouco na mesa, e é assim mesmo.
        let soltas = nome == "Cupom.macho" && matches!(de, De::Pino);
        cena.objetos.push(Objeto {
            mesa,
            soltas,
            ..Objeto::novo(nome, Malha::default())
        });
        let k = cena.objetos.len() - 1;
        o.fechar(&mut cena, k);
    }
    Ok(Cupom { cena, folgas })
}

/// Pinos em pé de várias grossuras, com o número de cada um: o mais fino que não quebra na
/// mão diz a partir de quando o pino pode nascer na peça.
pub fn em_pe(uso: &Uso) -> Result<Cupom, String> {
    let (c, p) = (&uso.encaixes.cupom, &uso.encaixes.pino);
    let l = &c.em_pe_mm;
    if l.is_empty() || l.len() > 9 {
        return Err("em_pe_mm leva de 1 a 9 diâmetros".into());
    }
    let maior = l.iter().copied().fold(0.0, f64::max);
    let passo = maior + c.margem_mm;
    let frente = -maior / 2.0 - c.margem_mm - c.numero_mm;
    let mut o = caixa(
        DVec3::new(-passo / 2.0, frente, 0.0),
        DVec3::new(passo * (l.len() as f64 - 0.5), passo / 2.0, 2.0),
    );
    for (k, &d) in l.iter().enumerate() {
        let x = DVec3::X * passo * k as f64;
        let pino = em(torneada(&[(d / 2.0, 1.0), (d / 2.0, 2.0 + p.entra_mm)]), x);
        o = combinar(&o, &pino, Conta::Unir)?.obra;
        let letra = Obra::de(&prontas::texto(
            &(k + 1).to_string(),
            c.numero_mm,
            c.relevo_mm + 0.2,
        )?);
        let lugar = x + DVec3::new(0.0, frente + 0.5 + c.numero_mm / 2.0, 1.8);
        o = combinar(&o, &em(letra, lugar), Conta::Unir)?.obra;
    }
    let mut cena = Cena::default();
    cena.objetos
        .push(Objeto::novo("Cupom.em_pe", Malha::default()));
    o.fechar(&mut cena, 0);
    Ok(Cupom {
        cena,
        folgas: l.clone(),
    })
}

/// Só a parte de uma cena dentro de uma caixa, com tampas: a fatia do encaixe de verdade.
pub fn fatia(cena: &Cena, min: DVec3, max: DVec3) -> Result<Cena, String> {
    let mut c = Cena {
        objetos: vec![],
        materiais: cena.materiais.clone(),
        imagens: cena.imagens.clone(),
    };
    for (i, o) in cena.objetos.iter().enumerate() {
        let mut obra = Obra::abrir(cena, i);
        for (ponto, n) in [
            (min, DVec3::X),
            (min, DVec3::Y),
            (min, DVec3::Z),
            (max, DVec3::NEG_X),
            (max, DVec3::NEG_Y),
            (max, DVec3::NEG_Z),
        ] {
            if obra.t.is_empty() {
                break;
            }
            obra = cortar(&obra, ponto, n)
                .map_err(|e| format!("{}: {e}", o.nome))?
                .obra;
            obra.compactar();
        }
        if !obra.t.is_empty() {
            c.objetos
                .push(Objeto::novo(o.nome.clone(), Malha::default()));
            let k = c.objetos.len() - 1;
            obra.fechar(&mut c, k);
        }
    }
    if c.objetos.is_empty() {
        return Err("não há nada nessa caixa".into());
    }
    Ok(c)
}
