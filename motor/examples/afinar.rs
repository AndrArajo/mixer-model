use motor::{arquivos, terreno::Terreno, partes::*, desenho::*, Camera, tela::montar};
use std::{time::Instant, path::Path, collections::BTreeMap};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let t0 = Instant::now();
    let cena = arquivos::ler(Path::new(&a[1]), None).unwrap().cena.toda_no_lugar();
    eprintln!("ler {:.1}", t0.elapsed().as_secs_f64());
    let t = Terreno::novo(&cena);
    eprintln!("peles {:.1}", t0.elapsed().as_secs_f64());
    t.arvores(); eprintln!("arvores {:.1}", t0.elapsed().as_secs_f64());
    t.cores().unwrap(); eprintln!("cores {:.1}", t0.elapsed().as_secs_f64());
    let total = t.medir(&t.tudo()).unwrap().area_mm2;
    let lado = t.retalho() * a[3].parse::<f64>().unwrap();
    let prontos: Vec<_> = t.peles.iter().enumerate().map(|(i, p)| {
        let tinta = t.tinta(i).unwrap();
        let r = Retalhos::novos(p, &vec![true; p.faces()], tinta, lado);
        let e = r.espessuras(&t.arvores()[i]);
        (r, e, tinta)
    }).collect();
    eprintln!("retalhos {:.1}: {} lado {lado:.2}", t0.elapsed().as_secs_f64(), prontos.iter().map(|p| p.0.lista.len()).sum::<usize>());
    let vistas: Vec<Camera> = a[5].split(',').map(|v| { let mut c = Camera::da_vista(v, glam::DVec3::ZERO).unwrap(); c.enquadrar(&cena, 700, 700, None); c }).collect();
    for corte in a[4].split(',').map(|x| x.parse::<f64>().unwrap()) {
        let mut n = 0; let mut cores = vec![];
        for (i, (r, e, tinta)) in prontos.iter().enumerate() {
            let q = juntar(r, e, Ajuste { menor: total * 0.0002, total, corte });
            let mut l: Vec<u32> = r.da_face.iter().map(|&x| q[x as usize]).collect();
            acertar_bordas(&t.peles[i], *tinta, &mut l, lado);
            let mut m = BTreeMap::new();
            for c in &l { let k = m.len(); m.entry(*c).or_insert(k); }
            n += m.len();
            cores.push(l.iter().map(|c| { let h = (*c as u64 + 1).wrapping_mul(0x9E3779B97F4A7C15); [(h >> 20) as u8 | 64, (h >> 34) as u8 | 64, (h >> 50) as u8 | 64] }).collect::<Vec<_>>());
        }
        eprintln!("corte {corte}: {n} partes {:.1}", t0.elapsed().as_secs_f64());
        let p = Pedido { pintura: Pintura::Faces(cores), grade: false, ..Pedido::default() };
        let d = Desenhista::novo(&cena, &p).unwrap();
        let l: Vec<_> = vistas.iter().map(|c| d.desenhar(c, &p, "").unwrap()).collect();
        montar(&l, l.len()).unwrap().gravar(Path::new(&format!("{}_{corte}.png", a[2]))).unwrap();
        eprintln!("desenho {:.1}", t0.elapsed().as_secs_f64());
    }
}
