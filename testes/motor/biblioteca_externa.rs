//! Prova curta de que as bibliotecas de sólidos, redução e equações rodam no contêiner.

use faer::{
    Side,
    prelude::Solve,
    sparse::{SparseColMat, Triplet},
};
use manifold3d::Manifold;
use meshopt::{SimplifyOptions, VertexDataAdapter};

#[test]
fn manifold_une_dois_cubos() {
    let a = Manifold::cube(10.0, 10.0, 10.0, false);
    let u = a.union(&a.translate(5.0, 0.0, 0.0));
    assert!(u.status().is_ok());
    assert!((u.volume() - 1500.0).abs() < 1e-9);
    assert_eq!(manifold3d::manifold_version(), [4, 0, 0]);
}

#[test]
fn meshopt_reduz_uma_chapa() {
    let n = 20_u32;
    let p: Vec<[f32; 3]> = (0..=n)
        .flat_map(|y| (0..=n).map(move |x| [x as f32, y as f32, 0.0]))
        .collect();
    let quadros = (0..n).flat_map(|y| (0..n).map(move |x| y * (n + 1) + x));
    let t: Vec<u32> = quadros
        .flat_map(|a| [a, a + 1, a + n + 2, a, a + n + 2, a + n + 1])
        .collect();
    let v = VertexDataAdapter::new(bytemuck::cast_slice(&p), 12, 0).unwrap();
    let r = meshopt::simplify(&t, &v, 6, 0.01, SimplifyOptions::None, None);
    assert_eq!(r.len(), 6);
}

#[test]
fn faer_resolve_uma_corrente() {
    // 2x - vizinhos = 0, com as pontas presas em 0 e 1: sai uma reta.
    let n = 99;
    let mut l = Vec::new();
    for i in 0..n {
        l.push(Triplet::new(i, i, 2.0_f64));
        if i > 0 {
            l.push(Triplet::new(i, i - 1, -1.0));
        }
    }
    let a = SparseColMat::<usize, f64>::try_new_from_triplets(n, n, &l).unwrap();
    let b = faer::Mat::from_fn(n, 1, |i, _| f64::from(u8::from(i == n - 1)));
    let x = a.sp_cholesky(Side::Lower).unwrap().solve(&b);
    for i in 0..n {
        assert!((x[(i, 0)] - (i + 1) as f64 / 100.0).abs() < 1e-9);
    }
}
