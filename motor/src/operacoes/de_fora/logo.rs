//! A imagem do logo gravada direto na peça, com o traço que o bico consegue.

use crate::operacoes::{entrada::uma, registro::operacao, solidos::com_nome};
use crate::{
    Arvore, Cena,
    contrato::{Dado, Operacao, Uso},
    logo::{Medidas, largura_que_serve, refazer},
    obra::Obra,
    solidos::{Conta, combinar},
    zona::Zona,
};
use glam::DVec3;
use schemars::JsonSchema;
use serde::Deserialize;
use std::path::Path;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GravarLogo {
    /// PNG com o desenho escuro no claro, ou com o fundo transparente.
    pub imagem: String,
    /// Quanto o logo mede de um lado ao outro.
    #[schemars(range(min = 2.0, max = 1000.0))]
    pub largura_mm: f64,
    /// O meio do logo, em cima da face da peça.
    pub centro: [f64; 3],
    /// Para fora da face. Sem dizer, para baixo: o fundo da base.
    #[serde(default = "para_baixo")]
    pub normal: [f64; 3],
    /// Giro do desenho na face, visto de fora, em sentido anti-horário.
    #[serde(default)]
    #[schemars(range(min = -360.0, max = 360.0))]
    pub giro_graus: f64,
    /// O desenho é claro num fundo escuro.
    #[serde(default)]
    pub inverter: bool,
    /// Sem dizer, a do perfil.
    #[schemars(range(min = 0.01, max = 50.0))]
    pub profundidade_mm: Option<f64>,
    /// Deixar o logo para fora da face, e não para dentro.
    #[serde(default)]
    pub relevo: bool,
    #[serde(skip)]
    #[schemars(skip)]
    medidas: Option<(Medidas, f64)>,
}

fn para_baixo() -> [f64; 3] {
    [0.0, 0.0, -1.0]
}

operacao! {
    GravarLogo: "gravar_logo",
    "grava na peça o logo de uma imagem, com o traço refeito na largura que o bico consegue",
    ["logo", "marca", "imagem", "gravar logo", "assinatura", "fundo da base"],
    altera [Dado::Forma, Dado::Triangulos], exige [], ate 50.0;

    fn configurar(&mut self, uso: &Uso) -> Result<(), String> {
        let l = &uso.perfil.logo;
        self.profundidade_mm.get_or_insert(l.profundidade_mm);
        let m = Medidas::do_perfil(&uso.perfil, self.largura_mm, self.inverter);
        self.medidas = Some((m, l.sobra_min_mm));
        Ok(())
    }

    const JA_DIZ_ONDE: bool = true;

    fn zona(&self) -> Option<Zona> {
        let raio = self.largura_mm + self.profundidade_mm.unwrap_or(0.0);
        Some(Zona::Forma(crate::regiao::Forma::Esfera { centro: self.centro, raio }))
    }

    fn aplicar(&self, cena: &mut Cena, alvo: &[usize]) -> Result<(), String> {
        let i = uma(alvo)?;
        let (m, sobra) = self.medidas.as_ref().ok_or("o logo ficou sem a configuração")?;
        let fundo = self.profundidade_mm.unwrap_or_default();
        let n = DVec3::from(self.normal).try_normalize().ok_or("a normal do logo é nula")?;
        let arquivo = Path::new(&self.imagem);
        let logo = refazer(arquivo, m)?;
        let ruim = logo.problemas(m);
        if !ruim.is_empty() {
            let serve = largura_que_serve(arquivo, m, self.largura_mm * 3.0);
            let serve = serve.map_or(String::new(), |w| format!(". Com {w:.0} mm ele sai"));
            return Err(format!("o logo não sai com {} mm: {}{serve}", self.largura_mm, ruim.join("; ")));
        }
        // De pé: para cima na figura, ou para as costas quando a face é deitada.
        let alto = if n.z.abs() > 0.9 { DVec3::Y } else { DVec3::Z };
        let alto = (alto - n * alto.dot(n)).normalize();
        let (s, c) = self.giro_graus.to_radians().sin_cos();
        let y = alto * c + n.cross(alto) * s;
        let x = y.cross(n);
        let centro = DVec3::from(self.centro);
        let em = |p: DVec3| centro + x * p.x + y * p.y + n * p.z;

        let obra = Obra::abrir(cena, i);
        let malha = obra.malha();
        let arvore = Arvore::nova(&malha);
        // Todo o contorno precisa cair na mesma face plana.
        for p in logo.contornos.iter().flatten() {
            let p = em(DVec3::new(p[0], p[1], 0.0));
            let b = arvore.raio(p + n, -n, 2.0);
            if !b.is_some_and(|b| (b.distancia - 1.0).abs() < 0.02 && b.normal.dot(n) > 0.999) {
                return Err(format!(
                    "o logo sai da face plana em {:.1},{:.1},{:.1}: mude o centro ou a largura",
                    p.x, p.y, p.z
                ));
            }
        }
        // Passa um nada da face, para o corte não ficar rente a ela.
        const PASSA: f64 = 0.05;
        let (de, ate) = if self.relevo { (-PASSA, fundo) } else { (-fundo, PASSA) };
        let mut o = Obra::de(&logo.solido(de, ate)?);
        o.p.iter_mut().for_each(|p| *p = em(*p));
        o.mexida();
        if !self.relevo {
            // O logo afundado mais a sobra: o que cai fora da peça é um furo de pino, ou o
            // outro lado da chapa.
            let mut fundo_e_sobra = Obra::de(&logo.solido(-fundo - sobra, -fundo)?);
            fundo_e_sobra.p.iter_mut().for_each(|p| *p = em(*p));
            fundo_e_sobra.mexida();
            let mut vazio = combinar(&fundo_e_sobra, &obra, Conta::Subtrair)?.obra;
            vazio.compactar();
            let fora = |p: &DVec3| -(*p - centro).dot(n) - fundo;
            let perto = vazio.p.iter().map(|p| (fora(p), *p));
            let perto = perto.min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((d, p)) = perto.filter(|m| m.0 < sobra - 0.01) {
                return Err(format!(
                    "sobrariam só {:.2} mm entre o logo e o que há atrás dele, em \
                     {:.1},{:.1},{:.1}; o mínimo é {sobra}. Grave mais raso ou mude o lugar",
                    d.max(0.0), p.x, p.y, p.z
                ));
            }
        }
        let conta = if self.relevo { Conta::Unir } else { Conta::Subtrair };
        let f = com_nome(cena, i, combinar(&obra, &o, conta))?;
        f.obra.fechar(cena, i);
        Ok(())
    }
}
