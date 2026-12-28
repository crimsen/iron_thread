//! QR-Codes für die Kopplung: erzeugen (PNG) und aus einem Bild dekodieren.

use std::path::Path;

use qrcode::Color;

use crate::error::MyError;

/// Rand in Modulen (Quiet Zone), damit Scanner den Code sicher finden.
const QUIET: usize = 4;
/// Kleinste Modulkante in Pixeln.
const SCALE_MIN: usize = 6;
/// Zielgröße des Bildes in Pixeln; `scale` wird darauf aufgerundet.
const TARGET_PX: usize = 384;
/// Eckenradius als Anteil der Modulkante. Klein genug, dass der Modulkern
/// quadratisch bleibt und Scanner zuverlässig lesen.
const RADIUS: f32 = 0.28;
/// Farbe dunkler Module.
const DARK: u8 = 0x11;

/// Erzeugt aus dem QR-Inhalt ein PNG als Data-URL.
///
/// EC-Level H (viel Redundanz) und 4 Module Quiet Zone lassen später ein
/// zentriertes Logo zu, ohne die Lesbarkeit zu verlieren.
pub fn png_data_url(payload: &str) -> Result<String, MyError> {
    let code = qrcode::QrCode::with_error_correction_level(
        payload.as_bytes(),
        qrcode::EcLevel::H,
    )
    .map_err(|e| MyError::Validation(format!("qr: {e}")))?;
    let width = code.width();
    let scale = TARGET_PX.div_ceil(width + 2 * QUIET).max(SCALE_MIN);
    let side = ((width + 2 * QUIET) * scale) as u32;
    let mut image =
        image::GrayImage::from_pixel(side, side, image::Luma([0xFF]));
    draw_modules(&mut image, &code.to_colors(), width, scale);

    let mut png = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut png);
    image::DynamicImage::ImageLuma8(image)
        .write_to(&mut cursor, image::ImageFormat::Png)
        .map_err(|e| MyError::Validation(format!("png: {e}")))?;
    use base64::Engine as _;
    Ok(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&png)
    ))
}

/// Zeichnet nur dunkle Module als abgerundete Quadrate mit 1px-Kantenglättung.
fn draw_modules(
    image: &mut image::GrayImage,
    colors: &[Color],
    width: usize,
    scale: usize,
) {
    let radius = scale as f32 * RADIUS;
    let half = scale as f32 / 2.0;
    let inner = half - radius;
    for (index, color) in colors.iter().enumerate() {
        if *color != Color::Dark {
            continue;
        }
        let x0 = (index % width + QUIET) * scale;
        let y0 = (index / width + QUIET) * scale;
        for y in 0..scale {
            for x in 0..scale {
                // Abstand zum abgerundeten Quadrat (negativ = innen).
                let dx = ((x as f32 + 0.5) - half).abs() - inner;
                let dy = ((y as f32 + 0.5) - half).abs() - inner;
                let dist = dx.max(0.0).hypot(dy.max(0.0)) - radius;
                let coverage = (0.5 - dist).clamp(0.0, 1.0);
                if coverage <= 0.0 {
                    continue;
                }
                let value = 0xFF - ((0xFF - DARK) as f32 * coverage) as u8;
                image.put_pixel(
                    (x0 + x) as u32,
                    (y0 + y) as u32,
                    image::Luma([value]),
                );
            }
        }
    }
}

/// Dekodiert einen QR-Code aus einer Bilddatei.
pub fn decode_file(path: &Path) -> Result<Option<String>, MyError> {
    let image = image::open(path)
        .map_err(|e| MyError::Validation(format!("image: {e}")))?
        .to_luma8();
    let mut prepared = rqrr::PreparedImage::prepare(image);
    for grid in prepared.detect_grids() {
        if let Ok((_meta, content)) = grid.decode() {
            return Ok(Some(content));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    use base64::Engine as _;

    fn png_bytes(data_url: &str) -> Vec<u8> {
        let b64 = data_url
            .strip_prefix("data:image/png;base64,")
            .expect("png data url");
        base64::engine::general_purpose::STANDARD
            .decode(b64)
            .expect("base64")
    }

    /// Erzeugen und wieder Dekodieren ergibt denselben Inhalt.
    #[test]
    fn qr_round_trip() {
        let payload = "ironthread://pair?v=1&did=x&fp=abc&tok=t&addr=1.2.3.4:5";
        let data_url = png_data_url(payload).unwrap();
        let bytes = png_bytes(&data_url);

        let path = std::env::temp_dir()
            .join(format!("it-qr-{}.png", uuid::Uuid::new_v4()));
        std::fs::write(&path, &bytes).unwrap();
        assert_eq!(decode_file(&path).unwrap().as_deref(), Some(payload));
        std::fs::remove_file(&path).ok();
    }

    /// Data-URL-Präfix, Mindestgröße und weißer Rand (Quiet Zone).
    #[test]
    fn qr_png_has_quiet_zone_and_minimum_size() {
        let data_url = png_data_url("ironthread://pair?v=1&did=x").unwrap();
        assert!(data_url.starts_with("data:image/png;base64,"));

        let image = image::load_from_memory(&png_bytes(&data_url))
            .unwrap()
            .to_luma8();
        assert!(image.width() >= 320 && image.height() >= 320);
        assert_eq!(image.width(), image.height());

        let (w, h) = (image.width() - 1, image.height() - 1);
        for (x, y) in [(0, 0), (w, 0), (0, h), (w, h)] {
            assert_eq!(image.get_pixel(x, y).0[0], 0xFF, "corner {x},{y}");
        }
    }
}
