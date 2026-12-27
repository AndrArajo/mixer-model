//! Junta os vértices que estão exatamente no mesmo lugar.

/// Junta cantos que estão exatamente na mesma posição num vértice só.
///
/// Devolve os vértices, na ordem em que apareceram, e o vértice de cada canto.
///
/// # Panics
/// Com mais de 4 bilhões de cantos.
#[allow(clippy::cast_possible_truncation)]
pub fn soldar(cantos: &[[f32; 3]]) -> (Vec<[f32; 3]>, Vec<u32>) {
    const VAZIO: u32 = u32::MAX;
    assert!(cantos.len() < VAZIO as usize, "malha grande demais");

    // Tabela de espalhamento simples: cabe o dobro dos cantos esperados e cresce
    // se precisar. A ordem do resultado é a dos cantos, nunca a da tabela.
    let mut tabela = vec![VAZIO; (cantos.len() / 2).max(8).next_power_of_two()];
    let mut vertices: Vec<[f32; 3]> = Vec::with_capacity(cantos.len() / 5 + 8);
    let mut indices = Vec::with_capacity(cantos.len());
    for canto in cantos {
        if vertices.len() * 2 >= tabela.len() {
            tabela = vec![VAZIO; tabela.len() * 2];
            for (i, v) in vertices.iter().enumerate() {
                let mut casa = espalhar(v) as usize & (tabela.len() - 1);
                while tabela[casa] != VAZIO {
                    casa = (casa + 1) & (tabela.len() - 1);
                }
                tabela[casa] = i as u32;
            }
        }
        let mut casa = espalhar(canto) as usize & (tabela.len() - 1);
        let indice = loop {
            match tabela[casa] {
                VAZIO => {
                    let novo = vertices.len() as u32;
                    tabela[casa] = novo;
                    vertices.push(*canto);
                    break novo;
                }
                i if vertices[i as usize] == *canto => break i,
                _ => casa = (casa + 1) & (tabela.len() - 1),
            }
        };
        indices.push(indice);
    }
    (vertices, indices)
}

fn espalhar(p: &[f32; 3]) -> u64 {
    let mut h = 0_u64;
    for c in p {
        // Somar zero faz -0 virar 0: os dois são a mesma posição.
        h = (h ^ u64::from((c + 0.0).to_bits())).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        h ^= h >> 32;
    }
    h
}
