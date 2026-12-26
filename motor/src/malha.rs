/// Malha de triângulos. Posição guardada em `f32`; as contas são feitas em `f64`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Malha {
    pub posicoes: Vec<[f32; 3]>,
    pub triangulos: Vec<[u32; 3]>,
}

/// Medidas básicas, em mm, mm² e mm³.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Medidas {
    pub minimo: [f64; 3],
    pub maximo: [f64; 3],
    pub area: f64,
    pub volume: f64,
}

impl Malha {
    /// Os três cantos do triângulo `t`.
    ///
    /// # Panics
    /// Se `t` ou algum índice do triângulo não existir.
    pub fn cantos(&self, t: usize) -> [[f64; 3]; 3] {
        self.triangulos[t].map(|v| self.posicoes[v as usize].map(f64::from))
    }

    /// Diz o primeiro defeito que impede a malha de ser usada, se houver.
    pub fn verificar(&self) -> Result<(), String> {
        let n = self.posicoes.len();
        if let Some(v) = self
            .posicoes
            .iter()
            .position(|p| p.iter().any(|c| !c.is_finite()))
        {
            return Err(format!("vértice {v} tem posição inválida"));
        }
        match self
            .triangulos
            .iter()
            .position(|t| t.iter().any(|&v| v as usize >= n))
        {
            Some(t) => Err(format!("triângulo {t} usa vértice que não existe")),
            None => Ok(()),
        }
    }

    /// Caixa, área e volume. Malha sem vértices devolve tudo zero.
    pub fn medir(&self) -> Medidas {
        let mut m = Medidas {
            minimo: [f64::INFINITY; 3],
            maximo: [f64::NEG_INFINITY; 3],
            area: 0.0,
            volume: 0.0,
        };
        if self.posicoes.is_empty() {
            m.minimo = [0.0; 3];
            m.maximo = [0.0; 3];
        }
        for p in &self.posicoes {
            for (i, &c) in p.iter().enumerate() {
                m.minimo[i] = m.minimo[i].min(f64::from(c));
                m.maximo[i] = m.maximo[i].max(f64::from(c));
            }
        }
        for t in 0..self.triangulos.len() {
            let [a, b, c] = self.cantos(t);
            let n = vetorial(menos(b, a), menos(c, a));
            m.area += escalar(n, n).sqrt();
            m.volume += escalar(a, vetorial(b, c));
        }
        // Dividir só no fim perde menos casas.
        m.area /= 2.0;
        m.volume /= 6.0;
        m
    }
}

fn menos(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn escalar(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn vetorial(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
