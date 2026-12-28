//! Conta de sólidos: unir, subtrair, intersectar e cortar por plano, com o Manifold. Quem
//! não é tocado pelo corte volta igual, e cada face nova sabe de que face ela saiu.

use crate::{
    Arvore, cruzar,
    defeitos::cruzamentos,
    lascas,
    obra::{Obra, baricentro},
    pintura::repintar,
    poligono::eixos,
    recorte::{Recorte, caixa_de, na_caixa, so_estas},
};
use glam::DVec3;
use manifold3d::{Manifold, MeshGL64, MeshGL64Options};
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// Até quantos mm duas faces estão no mesmo plano: é o que o arredondamento do arquivo faz
/// com peças que se encostam.
const RENTE: f64 = 5e-5;
/// Quanto a face encostada entra na outra peça, em mm, para não sobrar fenda nem película.
const ENCAIXE: f64 = 1e-4;
/// Quanto a outra peça se desvia quando um vértice cai quase em cima da superfície, em mm.
const DESVIO: f64 = 3e-4;
/// Mais pares atravessados do que isto não são um vértice mal colocado.
const MUITOS: usize = 40;
/// Triângulo mais fino do que isto na emenda, em mm, é lasca.
const LASCA: f64 = 5e-4;
/// Peça boa pode ter algumas dezenas de arestas com quatro faces; mais do que isto é defeito.
const DOBRADAS_MAX: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conta {
    Unir,
    Subtrair,
    Intersectar,
}

/// O resultado de uma conta.
pub struct Feita {
    pub obra: Obra,
    /// Vértices que não havia no primeiro sólido.
    pub vertices: Vec<u32>,
    /// Se alguma face do primeiro sólido foi cortada ou saiu.
    pub cortou: bool,
}

/// A mensagem de quem não é sólido. O nome da peça entra em quem chama.
pub const ABERTA: &str = "a malha não é um sólido fechado: há furo, aresta com três faces ou \
                          face virada. Use reparar_furos antes";

/// Recusa a peça aberta ou estragada. Uma ou outra aresta com quatro faces, longe do corte,
/// passa; muitas são sinal de faces dobradas uma em cima da outra.
fn inteiro(o: &Obra) -> Result<(), String> {
    let vivas = o.t.par_iter().zip(&o.mortas).filter(|x| !x.1);
    let mut l: Vec<u64> = vivas
        .flat_map_iter(|(t, _)| {
            [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])].map(|(a, b)| {
                let sobe = u64::from(a < b);
                u64::from(a.min(b)) << 33 | u64::from(a.max(b)) << 1 | sobe
            })
        })
        .collect();
    l.par_sort_unstable();
    let mut dobradas = 0;
    for e in l.chunk_by(|a, b| a >> 1 == b >> 1) {
        let sobem = e.iter().filter(|x| *x & 1 == 1).count();
        if sobem * 2 != e.len() {
            return Err(ABERTA.into());
        }
        dobradas += usize::from(e.len() > 2);
    }
    if dobradas > DOBRADAS_MAX {
        return Err(format!(
            "a malha tem {dobradas} arestas com quatro faces ou mais: há faces dobradas uma em \
             cima da outra. Volte à versão de antes do defeito, ou refaça com remesh_voxel"
        ));
    }
    Ok(())
}

/// A tampa do pedaço leva o número `id + 2`, e não volta para a peça.
fn em_solido(o: &Recorte, id: u32) -> Result<Manifold, String> {
    let p: Vec<f64> = o.p.iter().flat_map(|p| p.to_array()).collect();
    let t: Vec<u64> = o.t.iter().flat_map(|t| t.map(u64::from)).collect();
    let n = o.faces.len();
    let tampa = (n..o.t.len()).map(|f| f as u64);
    let faces: Vec<u64> = o.faces.iter().map(|&f| u64::from(f)).chain(tampa).collect();
    let corridas = [0, n as u64 * 3, t.len() as u64];
    let quantas = if o.t.len() > n { 2 } else { 1 };
    let ids = &[id, id + 2][..quantas];
    // Um número por face: o Manifold não mexe em nenhuma aresta longe do corte.
    let opcoes = MeshGL64Options::new()
        .runs(&corridas[..=quantas], ids)
        .face_id(&faces);
    let m = MeshGL64::new_with_options(&p, 3, &t, opcoes).map_err(|e| e.to_string())?;
    let m = Manifold::from_meshgl64(&m).map_err(|_| ABERTA.to_owned())?;
    m.status().map_err(|_| ABERTA.to_owned())?;
    Ok(m)
}

/// Faz a conta entre dois sólidos. Faces no mesmo plano contam como encostadas.
pub fn combinar(a: &Obra, b: &Obra, conta: Conta) -> Result<Feita, String> {
    inteiro(a)?;
    inteiro(b)?;
    let ids = manifold3d::reserve_ids(3);
    let b = encaixar(a, b, conta);
    let (min, max) = caixa_de(b.p.iter().copied());
    let folga = DVec3::splat(DESVIO * 5.0);
    let perto = Recorte::novo(a, (min - folga, max + folga));
    let x = em_solido(&perto, ids)?;
    // Quem já se atravessava em cada uma, com os números que os vértices têm depois.
    let da_outra = b.malha();
    let l = cruzamentos(&Arvore::nova(&da_outra)).into_iter().flatten();
    let velhos = a.p.len() as u32;
    let mut ja: HashSet<u32> = l
        .flat_map(|f| b.t[f as usize])
        .map(|v| v + velhos)
        .collect();
    let l = cruzar::pares(a, &perto.faces.iter().copied().collect())
        .into_iter()
        .flatten();
    ja.extend(l.flat_map(|f| a.t[f as usize]));
    let mut melhor: Option<(usize, Feita)> = None;
    for tentativa in 0..5 {
        let mut b = b.clone();
        let desvio = DVec3::new(0.61, -0.47, 0.64) * f64::from(tentativa) * DESVIO;
        b.p.iter_mut().for_each(|p| *p += desvio);
        let y = em_solido(&Recorte::inteiro(&b), ids + 1)?;
        let r = match conta {
            Conta::Unir => x.union(&y),
            Conta::Subtrair => x.difference(&y),
            Conta::Intersectar => x.intersection(&y),
        };
        let (mut f, novas) = de_volta(a, Some(&b), ids, &r, &perto.faces)?;
        if conta == Conta::Intersectar && perto.faces.len() < a.t.len() {
            let mut fica = vec![false; a.t.len()];
            perto.faces.iter().for_each(|&f| fica[f as usize] = true);
            let longe = (0..a.t.len()).filter(|&t| !fica[t] && !a.mortas[t]);
            longe.for_each(|t| f.obra.matar(t as u32));
            f.cortou = true;
        }
        // Um vértice quase em cima da outra peça atravessa quando o arquivo arredonda. Um
        // desvio que não se vê tira os dois dessa posição. Se são muitos e ele não ajuda, as
        // duas superfícies correm juntas, e insistir só demora.
        let n = if f.cortou {
            atravessam(&f.obra, &novas, &ja)
        } else {
            0
        };
        let antes = melhor.as_ref().map_or(usize::MAX, |m| m.0);
        if n < antes {
            melhor = Some((n, f));
        }
        if n == 0 || (antes < usize::MAX && n > MUITOS && n * 2 > antes) {
            break;
        }
    }
    melhor
        .map(|m| m.1)
        .ok_or_else(|| "a conta de sólidos falhou".into())
}

/// Quantos pares de faces de peças diferentes se atravessam. Os que já se atravessavam numa
/// mesma peça não contam: `ja` são os vértices delas. `novas` diz de que peça cada face saiu.
fn atravessam(o: &Obra, novas: &Novas, ja: &HashSet<u32>) -> usize {
    let velhas = |f: u32| novas.get(&f).copied().unwrap_or(Some(true));
    let tocadas = novas.keys().copied().filter(|&f| !o.mortas[f as usize]);
    let l = cruzar::pares(o, &tocadas.collect());
    let nova = |f: u32| !o.t[f as usize].iter().any(|v| ja.contains(v));
    let conta = |x: &[u32; 2]| match x.map(velhas) {
        [Some(x), Some(y)] => x != y,
        _ => nova(x[0]) && nova(x[1]),
    };
    l.iter().filter(|x| conta(x)).count()
}

/// Fica com o lado de `a` para onde `normal` aponta, com tampa no corte.
pub fn cortar(a: &Obra, ponto: DVec3, normal: DVec3) -> Result<Feita, String> {
    inteiro(a)?;
    let ids = manifold3d::reserve_ids(3);
    let n = normal.normalize();
    let tudo = Recorte::inteiro(a);
    let r = em_solido(&tudo, ids)?.trim_by_plane(n.to_array(), n.dot(ponto));
    Ok(de_volta(a, None, ids, &r, &tudo.faces)?.0)
}

/// Dois triângulos no plano de normal `n` dividem área?
fn dividem_area(n: DVec3, a: [DVec3; 3], b: [DVec3; 3]) -> bool {
    let [x, y] = eixos(n);
    let plano = |p: DVec3| [p.dot(x), p.dot(y)];
    let (a, b) = (a.map(plano), b.map(plano));
    // Se alguma aresta separa os dois, eles não dividem área.
    let separa = |t: [[f64; 2]; 3], u: [[f64; 2]; 3]| {
        (0..3).any(|k| {
            let (p, q, r) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
            let mm = (q[0] - p[0]).hypot(q[1] - p[1]).max(1e-12);
            let d =
                |z: [f64; 2]| ((q[0] - p[0]) * (z[1] - p[1]) - (q[1] - p[1]) * (z[0] - p[0])) / mm;
            let s = d(r).signum();
            u.iter().all(|&z| d(z) * s < RENTE)
        })
    };
    !separa(a, b) && !separa(b, a)
}

/// Onde uma face de `b` está no mesmo plano de uma de `a`, ela entra ou recua um nada. Sem
/// isto, o arredondamento decide sozinho entre emendar, abrir fenda e deixar película.
fn encaixar(a: &Obra, b: &Obra, conta: Conta) -> Obra {
    let mut b = b.clone();
    b.compactar();
    let folga = DVec3::splat(RENTE * 2.0);
    let (min, max) = caixa_de(b.p.iter().copied());
    let perto = na_caixa(a, (min - folga, max + folga));
    if perto.is_empty() {
        return b;
    }
    let (m, _) = so_estas(a, &perto);
    let arvore = Arvore::nova(&m);
    // Para cada vértice, as normais das faces dele que andam, e para que lado.
    let mut anda: BTreeMap<u32, Vec<(DVec3, f64)>> = BTreeMap::new();
    for f in (0..b.t.len() as u32).filter(|&f| !b.mortas[f as usize]) {
        let (c, n) = (b.cantos(f), b.normal(f));
        let (min, max) = (c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]));
        let folga = DVec3::splat(RENTE);
        let rentes = arvore.na_caixa(min - folga, max + folga).filter_map(|g| {
            let (d, k) = (arvore.cantos(g), arvore.normal(g));
            let no_plano =
                |n: DVec3, o: DVec3, l: [DVec3; 3]| l.iter().all(|p| (*p - o).dot(n).abs() < RENTE);
            let junto = no_plano(n, c[0], d) || no_plano(k, d[0], c);
            (n.dot(k).abs() > 0.999 && junto && dividem_area(n, c, d)).then(|| n.dot(k) > 0.0)
        });
        let l: HashSet<bool> = rentes.collect();
        // Encostada de frente vale mais do que rente: é ela que decide se há contato.
        let para = match (conta, l.contains(&false), l.contains(&true)) {
            (_, false, false) => continue,
            (Conta::Unir, true, _) => 1.0,
            (Conta::Subtrair | Conta::Intersectar, true, _) => -1.0,
            (Conta::Unir, ..) => -1.0,
            (Conta::Subtrair | Conta::Intersectar, ..) => 1.0,
        };
        for v in b.t[f as usize] {
            let l = anda.entry(v).or_default();
            if !l.iter().any(|x| x.0.dot(n) > 0.999) {
                l.push((n, para));
            }
        }
    }
    for (v, l) in anda {
        b.p[v as usize] += l.iter().map(|(n, s)| *n * *s * ENCAIXE).sum::<DVec3>();
    }
    b
}

/// De que peça saiu cada face nova: `true` se da primeira, nada se não se sabe.
type Novas = BTreeMap<u32, Option<bool>>;

/// Leva o resultado de volta para a peça `a`. Só as faces de `perto` entraram na conta.
fn de_volta(
    a: &Obra,
    b: Option<&Obra>,
    id: u32,
    r: &Manifold,
    perto: &[u32],
) -> Result<(Feita, Novas), String> {
    r.status()
        .map_err(|e| format!("a conta de sólidos falhou: {e}"))?;
    let m = r.to_meshgl64();
    let p: Vec<DVec3> = (m.vert_properties().chunks_exact(m.num_prop().max(3)))
        .map(|p| DVec3::new(p[0], p[1], p[2]))
        .collect();
    // Vértice repetido só porque a pintura muda ali é um só.
    let mut mesmo: Vec<usize> = (0..p.len()).collect();
    for (de, para) in m.merge_from_vert().into_iter().zip(m.merge_to_vert()) {
        mesmo[de as usize] = para as usize;
    }
    let mut t: Vec<[usize; 3]> = (m.tri_verts().as_chunks::<3>().0.iter())
        .map(|t| t.map(|v| mesmo[v as usize]))
        .collect();
    let mut o = a.clone();
    let faces_de_a = o.t.len() as u32;
    if let Some(b) = b {
        o.juntar(b);
    }
    // De que face cada triângulo saiu. A tampa de um corte por plano não sai de nenhuma.
    let mut fonte = vec![None; t.len()];
    let mut tampa = vec![false; t.len()];
    let (corridas, donos, faces) = (m.run_index(), m.run_original_id(), m.face_id());
    for (k, dono) in donos.into_iter().enumerate() {
        let quais = corridas[k] as usize / 3..corridas[k + 1] as usize / 3;
        let base = match dono.checked_sub(id) {
            Some(0) => 0,
            Some(1) if b.is_some() => faces_de_a,
            Some(2) => {
                tampa[quais].fill(true);
                continue;
            }
            _ => continue,
        };
        for f in quais {
            fonte[f] = Some(base + faces[f] as u32);
        }
    }
    let mut fora = tampa.iter();
    t.retain(|_| !fora.next().unwrap_or(&false));
    let mut fora = tampa.iter();
    fonte.retain(|_| !fora.next().unwrap_or(&false));
    let mut de = vec![None; p.len()];
    let mut usado = vec![false; o.p.len()];
    // Vértice de que uma face de fora do pedaço depende: ele é sempre o mesmo, ainda que o
    // Manifold o separe em dois. Sem isto a malha abriria na beira do pedaço.
    let mut dentro = vec![false; a.t.len()];
    perto.iter().for_each(|&f| dentro[f as usize] = true);
    let mut de_fora = vec![false; o.p.len()];
    let l = (0..a.t.len()).filter(|&f| !dentro[f] && !a.mortas[f]);
    l.flat_map(|f| a.t[f])
        .for_each(|v| de_fora[v as usize] = true);
    for (t, f) in t.iter().zip(&fonte) {
        let Some(f) = f else { continue };
        for &v in t.iter() {
            let livre = |w: usize| !usado[w] || de_fora[w];
            let igual = |w: &u32| o.p[*w as usize] == p[v] && livre(*w as usize);
            if de[v].is_none()
                && let Some(w) = o.t[*f as usize].into_iter().find(igual)
            {
                de[v] = Some(w);
                usado[w as usize] = true;
            }
        }
    }
    let velhos = a.p.len() as u32;
    let mut vertices: Vec<u32> = (velhos..o.p.len() as u32)
        .filter(|&v| usado[v as usize])
        .collect();
    let com_fonte = t.iter().zip(&fonte).filter(|x| x.1.is_some());
    let sem_fonte = t.iter().zip(&fonte).filter(|x| x.1.is_none());
    for (t, f) in com_fonte.chain(sem_fonte) {
        for &v in t.iter().filter(|&&v| de[v].is_none()).collect::<Vec<_>>() {
            let pesos = f.map_or(vec![], |f| {
                let w = baricentro(p[v], o.cantos(f));
                o.t[f as usize].into_iter().zip(w).collect()
            });
            let novo = o.novo(p[v], &pesos);
            de[v] = Some(novo);
            vertices.push(novo);
        }
    }
    let nt = o.t.len();
    let mut fica = vec![false; nt];
    let (mut do_outro, mut novas) = (vec![], vec![]);
    for (t, f) in t.iter().zip(&fonte) {
        let t = t.map(|v| de[v].unwrap_or(0));
        let g = match f {
            Some(f)
                if (0..3).any(|k| o.t[*f as usize] == [t[k], t[(k + 1) % 3], t[(k + 2) % 3]]) =>
            {
                fica[*f as usize] = true;
                *f
            }
            _ => {
                let g = o.por(t, *f);
                novas.push(g);
                g
            }
        };
        if f.is_none_or(|f| f >= faces_de_a) {
            do_outro.push(g);
        }
    }
    let entraram = perto.iter().copied().chain(faces_de_a..nt as u32);
    entraram
        .filter(|&f| !fica[f as usize])
        .for_each(|f| o.matar(f));
    let cortou = perto.iter().any(|&f| o.mortas[f as usize]);
    // Sólido sem pintura e tampa ganham a de quem está perto.
    if b.is_none_or(|b| b.uv.is_empty() && b.material.is_empty() && b.cor.is_empty()) {
        let deles: BTreeSet<u32> = (do_outro.iter())
            .flat_map(|&f| o.t[f as usize])
            .filter(|v| *v >= velhos)
            .collect();
        let deles: Vec<u32> = deles.into_iter().collect();
        repintar(&mut o, a, &deles, &do_outro);
    }
    // As lascas ficam na emenda. Os vértices que já eram da figura não andam.
    let mut donas: Novas = novas.iter().map(|&f| (f, Some(true))).collect();
    donas.extend(do_outro.iter().map(|&f| (f, Some(false))));
    novas.extend(&do_outro);
    let fim = o.t.len() as u32;
    lascas::tirar(&mut o, &novas, LASCA, &|v| v < velhos);
    donas.extend((fim..o.t.len() as u32).map(|f| (f, None)));
    vertices.retain(|&v| !o.em_volta(v).is_empty());
    let feita = Feita {
        obra: o,
        vertices,
        cortou,
    };
    Ok((feita, donas))
}
