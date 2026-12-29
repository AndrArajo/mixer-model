//! O que não pode ser ligado nem mudado no fatiador, em até cinco linhas: vai ao lado do
//! arquivo entregue, para quem imprime não desfazer sem querer o que a peça precisa.

use crate::{analise::Relatorio, perfil::Perfil};

/// Quantas linhas cabem.
pub const LINHAS: usize = 5;

fn mm(v: f64) -> String {
    format!("{v}").replace('.', ",")
}

pub fn cuidados(r: &Relatorio, perfil: &Perfil, deitada: bool) -> Vec<String> {
    let p = perfil;
    let mut l = vec![format!(
        "Bico {}, camada {}, primeira camada {} e linha {} mm: a peça foi medida com isso.",
        mm(p.bico_mm),
        mm(p.camada_mm),
        mm(p.primeira_camada.altura_mm),
        mm(p.linha_mm)
    )];
    if deitada {
        l.push("As peças já saem deitadas na mesa: não gire nem use \"deitar na face\".".into());
    }
    let rebaixo = r.pecas.iter().any(|x| x.primeira.rebaixo_mm2 > 0.0);
    if rebaixo && !p.brim.lugar.entra() {
        l.push("Brim só por fora: por dentro ele tapa o rebaixo da primeira camada.".into());
    }
    if let Some(f) = r.pecas.iter().find_map(|x| x.fora_da_camada.first()) {
        let [a, b] = f.fecham_mm.map(|v| mm((v * 100.0).round() / 100.0));
        l.push(format!(
            "Não mude a altura da camada: a face a {} mm da mesa já não fecha (fecharia em {a} ou {b}).",
            mm((f.altura_mm * 100.0).round() / 100.0)
        ));
    }
    let c = p.compensacao;
    l.push(format!(
        "Compensação de contorno {} e de furo {} mm: a folga do encaixe já está no desenho.",
        mm(c.contorno_mm),
        mm(c.furo_mm)
    ));
    if r.pecas.iter().any(|x| x.balanco.area_mm2 > 0.0) {
        l.push(format!(
            "Suporte onde a peça passa de {}° da vertical.",
            mm(p.overhang_graus)
        ));
    }
    l.truncate(LINHAS);
    l
}
