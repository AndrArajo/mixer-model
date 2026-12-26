//! Cor como o olho vê, e o nome dela em português.

use crate::textura::em_srgb;
use glam::DVec3;

/// Cor em que distância igual parece diferença igual para o olho (Oklab).
pub fn oklab(c: [f32; 3]) -> DVec3 {
    let l = c.map(|c| {
        let c = f64::from(c);
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    });
    let m = |a: f64, b: f64, c: f64| (a * l[0] + b * l[1] + c * l[2]).cbrt();
    let (x, y, z) = (
        m(0.412_221_470_8, 0.536_332_536_3, 0.051_445_994_5),
        m(0.211_903_498_2, 0.680_699_545_1, 0.107_396_956_6),
        m(0.088_302_461_9, 0.281_718_837_6, 0.629_978_700_5),
    );
    DVec3::new(
        0.210_454_255_3 * x + 0.793_617_785 * y - 0.004_072_046_8 * z,
        1.977_998_495_1 * x - 2.428_592_205 * y + 0.450_593_709_9 * z,
        0.025_904_037_1 * x + 0.782_771_766_2 * y - 0.808_675_766 * z,
    )
}

/// Nomes que o pedido pode usar, já sem acento.
const NOMES: [&str; 11] = [
    "preto", "cinza", "branco", "vermelho", "rosa", "laranja", "marrom", "bege", "amarelo",
    "verde", "azul",
];

/// Nome da cor, dada em Oklab.
pub fn nome(cor: DVec3) -> &'static str {
    let (claro, a, b) = (cor.x, cor.y, cor.z);
    let forte = a.hypot(b);
    let giro = b.atan2(a).to_degrees().rem_euclid(360.0);
    // Cor escura engana: perto do preto, um tom forte é só ruído.
    if forte < 0.03 || (claro < 0.28 && forte < 0.06) {
        return match claro {
            c if c < 0.4 => "preto",
            c if c < 0.88 => "cinza",
            _ => "branco",
        };
    }
    match giro {
        g if !(25.0..345.0).contains(&g) && claro > 0.7 => "rosa",
        g if (290.0..345.0).contains(&g) => "roxo",
        g if !(42.0..345.0).contains(&g) && forte > 0.1 => "vermelho",
        g if !(100.0..345.0).contains(&g) => match (claro, forte) {
            (c, f) if c > 0.72 && f < 0.11 => "bege",
            (c, f) if c > 0.6 && f >= 0.12 && g > 80.0 => "amarelo",
            (c, f) if c > 0.6 && f >= 0.12 => "laranja",
            _ => "marrom",
        },
        g if g < 115.0 && claro > 0.6 => "amarelo",
        g if g < 175.0 => "verde",
        _ => "azul",
    }
}

/// A cor que a palavra diz, em qualquer gênero e número: "vermelhas" é "vermelho".
pub fn da_palavra(p: &str) -> Option<&'static str> {
    let um = p.strip_suffix('s').unwrap_or(p);
    let um = if um == "marron" { "marrom" } else { um };
    let todos = || NOMES.into_iter().chain(["roxo"]);
    let mesmo = |n: &&str| *n == um || n.strip_suffix('o').is_some_and(|r| um == format!("{r}a"));
    let azuis = (p == "azuis").then_some("azul");
    todos().find(mesmo).or(azuis)
}

/// Volta de Oklab para sRGB, de 0 a 255.
pub fn em_rgb(cor: DVec3) -> [u8; 3] {
    let (l, a, b) = (cor.x, cor.y, cor.z);
    let c = [
        l + 0.396_337_777_4 * a + 0.215_803_757_3 * b,
        l - 0.105_561_345_8 * a - 0.063_854_172_8 * b,
        l - 0.089_484_177_5 * a - 1.291_485_548_0 * b,
    ]
    .map(|c| c * c * c);
    [
        4.076_741_662_1 * c[0] - 3.307_711_591_3 * c[1] + 0.230_969_929_2 * c[2],
        -1.268_438_004_6 * c[0] + 2.609_757_401_1 * c[1] - 0.341_319_396_5 * c[2],
        -0.004_196_086_3 * c[0] - 0.703_418_614_7 * c[1] + 1.707_614_701_0 * c[2],
    ]
    .map(|c| (f64::from(em_srgb(c.max(0.0) as f32)) * 255.0).round() as u8)
}
