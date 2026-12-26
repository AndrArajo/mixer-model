// uso: afinar2 MODELO mapa.json lista.json chave  -> codigo de cada ponto; e um ponto fundo de cada parte
use motor::{arquivos, terreno::Terreno, mapa::Mapa};
use std::{path::Path, collections::BTreeMap};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let cena = arquivos::ler(Path::new(&a[1]), None).unwrap().cena.toda_no_lugar();
    let t = Terreno::novo(&cena);
    let m = Mapa::ler(Path::new(&a[2])).unwrap().unwrap();
    let ac = m.achar(&t);
    println!("meio {:.2}", t.meio);
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&a[3]).unwrap()).unwrap();
    let mut l = vec![];
    for (n, p) in v["pontos"][&a[4]].as_object().unwrap() {
        let p: [f64; 3] = serde_json::from_value(p.clone()).unwrap();
        let q = t.perto(p.into(), 50.0).unwrap();
        l.push(format!("{n}={}({:.2})", ac.rotulos[q.peca][q.face as usize], q.distancia));
    }
    println!("{}", l.join(" "));
    // ponto fundo: a face mais longe da borda da parte
    let mut fundo: BTreeMap<u32, (f64, glam::DVec3)> = BTreeMap::new();
    for (i, p) in t.peles.iter().enumerate() {
        let r = &ac.rotulos[i];
        let borda: Vec<bool> = (0..r.len() as u32).map(|f| p.vizinhas(f).any(|(g, _)| r[g as usize] != r[f as usize])).collect();
        let o: Vec<(u32, f64)> = (0..r.len() as u32).filter(|&f| borda[f as usize]).flat_map(|f| p.vertices(f).map(|v| (v, 0.0))).collect();
        let d = p.andar(&o, 1e9, &|_| true);
        for f in 0..r.len() as u32 {
            let x = p.vertices(f).iter().map(|&v| d[v as usize]).fold(1e9, f64::min);
            let e = fundo.entry(r[f as usize]).or_insert((-1.0, p.centro(f)));
            if x > e.0 { *e = (x, p.centro(f)); }
        }
    }
    let l: Vec<String> = fundo.iter().map(|(c, (d, p))| format!("\"{c}\": [{:.3}, {:.3}, {:.3}, {:.2}]", p.x, p.y, p.z, d.min(99.0))).collect();
    std::fs::write(&a[5], format!("{{{}}}", l.join(",\n"))).unwrap();
}
