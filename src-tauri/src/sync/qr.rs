//! QR-Codes für die Kopplung: erzeugen (PNG) und aus einem Bild dekodieren.

use std::path::Path;

use crate::error::MyError;

/// Erzeugt aus dem QR-Inhalt ein PNG als Data-URL.
pub fn png_data_url(payload: &str) -> Result<String, MyError> {
    let code = qrcode::QrCode::new(payload.as_bytes())
        .map_err(|e| MyError::Validation(format!("qr: {e}")))?;
    let image = code
        .render::<image::Luma<u8>>()
        .min_dimensions(256, 256)
        .build();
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

    /// Erzeugen und wieder Dekodieren ergibt denselben Inhalt.
    #[test]
    fn qr_round_trip() {
        let payload = "ironthread://pair?v=1&did=x&fp=abc&tok=t&addr=1.2.3.4:5";
        let data_url = png_data_url(payload).unwrap();
        use base64::Engine as _;
        let b64 = data_url.strip_prefix("data:image/png;base64,").unwrap();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(b64)
            .unwrap();

        let path = std::env::temp_dir()
            .join(format!("it-qr-{}.png", uuid::Uuid::new_v4()));
        std::fs::write(&path, &bytes).unwrap();
        assert_eq!(decode_file(&path).unwrap().as_deref(), Some(payload));
        std::fs::remove_file(&path).ok();
    }
}
