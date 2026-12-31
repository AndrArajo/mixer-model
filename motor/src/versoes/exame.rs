//! O exame de uma figura: a análise com as regras de quem configurou, o que os plug-ins
//! escolhidos por ele acham, e a lista de problemas que sai disso. É o que o `problemas`
//! mostra, o que o `consertar` refaz a cada volta e o que trava o `exportar`.

use crate::{
    Cena,
    analise::{Detalhe, Relatorio, Roscas, analisar_com_roscas, analisar_de_novo},
    camadas::{Config, EXAMINADORES},
    consertar::Medidor,
    contrato::Registro,
    guia::Guia,
    imprimir::{Achado, diagnosticar},
    plugin::{Autorizacao, Olhar, Plugin, Tipo},
    regra::Examinador,
};
use std::path::Path;

pub struct Exame<'a> {
    pub config: &'a Config,
    pub perfil: &'a str,
    /// Acha as áreas que as regras pedem.
    pub guia: &'a Guia,
    /// Onde os plug-ins trabalham.
    pub pasta: &'a Path,
    pub autorizado: Autorizacao,
}

/// Os plug-ins que a configuração manda olhar a figura. Um que falte é erro: sem ele não se
/// sabe se a figura passou.
pub fn examinadores(config: &Config) -> Result<Vec<(Plugin, Examinador)>, String> {
    let mut l = Vec::new();
    let pedidos = EXAMINADORES.map(|k| Ok::<_, String>((k, config.examinadores(k)?)));
    for x in pedidos {
        let (grupo, pedidos) = x?;
        if pedidos.is_empty() {
            continue;
        }
        let tipo = match grupo {
            "validadores" => Tipo::Validador,
            _ => Tipo::Detector,
        };
        let registro = Registro::de(config);
        for x in pedidos {
            let p = registro.oferta(tipo, &x.nome);
            let p = p.map_err(|e| sem_ele(&x.nome, grupo, &e))?;
            l.push((p.clone(), x));
        }
    }
    Ok(l)
}

/// O erro de um plug-in que devia ter olhado a figura e não olhou.
fn sem_ele(nome: &str, grupo: &str, e: &str) -> String {
    format!(
        "{e}. Sem {nome} não dá para dizer se a figura passa: conserte o plug-in, ou tire o nome \
         dele de {grupo}, em regras.json"
    )
}

impl Exame<'_> {
    /// A primeira medição, da figura inteira.
    pub fn fazer(&self, cena: &Cena) -> Result<Relatorio, String> {
        Ok(self.com_detalhes(&cena.clone().no_lugar())?.0)
    }

    /// O mesmo para quem já tem só as peças visíveis, no lugar, e quer os detalhes.
    pub fn com_detalhes(&self, vista: &Cena) -> Result<(Relatorio, Vec<Detalhe>), String> {
        self.com_roscas(vista, &Roscas::new())
    }

    /// O mesmo, sabendo onde ficam as roscas de cada peça.
    pub fn com_roscas(
        &self,
        vista: &Cena,
        roscas: &Roscas,
    ) -> Result<(Relatorio, Vec<Detalhe>), String> {
        let (mut r, d) = analisar_com_roscas(vista, self.perfil, self.config, self.guia, roscas)?;
        self.de_fora(vista, &mut r)?;
        Ok((r, d))
    }

    /// Soma o que os plug-ins escolhidos acham.
    fn de_fora(&self, vista: &Cena, r: &mut Relatorio) -> Result<(), String> {
        let l = examinadores(self.config)?;
        if l.is_empty() {
            return Ok(());
        }
        let olhar = Olhar {
            pasta: self.pasta,
            perfil: &self.config.perfil(self.perfil)?,
            regras: &self.config.regras()?,
            autorizado: self.autorizado,
        };
        for (p, pedido) in l {
            let grupo = match p.ficha.tipo {
                Tipo::Validador => EXAMINADORES[1],
                _ => EXAMINADORES[0],
            };
            let achados = p.examinar(vista, &pedido, &olhar);
            let achados = achados.map_err(|e| sem_ele(&p.nome(), grupo, &e))?;
            r.juntar(&p.composto(), achados);
        }
        Ok(())
    }
}

impl Medidor for Exame<'_> {
    fn medir(&self, antes: (&Cena, &Relatorio), cena: &Cena) -> Result<Relatorio, String> {
        let era = antes.0.clone().no_lugar();
        let vista = cena.clone().no_lugar();
        let antes = (&era, antes.1);
        let mut r = analisar_de_novo(antes, &vista, self.perfil, self.config, self.guia)?;
        self.de_fora(&vista, &mut r)?;
        Ok(r)
    }

    fn achados(&self, r: &Relatorio) -> Result<Vec<Achado>, String> {
        let perfil = self.config.perfil(self.perfil)?;
        Ok(diagnosticar(r, &perfil, usize::MAX))
    }
}
