//! Image fields (DCS-1 `FieldType::Image`): the stored value is the base64 of
//! the original file (`DataShield-TUI/src/image_field.rs`). Decoded only on
//! request, into a `data:` URL; never part of the item payload.

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use datashield_core::model::{FieldType, ItemField};
use zeroize::{Zeroize, Zeroizing};

/// Decode cap per side (the TUI's `image_field::MAX_DIM`).
const MAX_DIM: u32 = 4096;
/// Longest side handed to the webview.
pub const MAX_SIDE: u32 = 1600;

/// The picture of `field` as a data URL: PNG/JPEG within [`MAX_SIDE`] pass
/// through untouched, anything else (GIF, larger) is re-encoded as PNG.
pub fn data_url(field: &ItemField) -> Option<String> {
    if field.ftype != FieldType::Image || field.value.is_empty() {
        return None;
    }
    let bytes = Zeroizing::new(B64.decode(field.value.as_str().trim()).ok()?);
    let format = image::guess_format(&bytes).ok()?;
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(&bytes[..]), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_DIM);
    limits.max_image_height = Some(MAX_DIM);
    reader.limits(limits);
    let img = reader.decode().ok()?;
    let fits = img.width() <= MAX_SIDE && img.height() <= MAX_SIDE;
    let passthrough = match format {
        image::ImageFormat::Png => Some("image/png"),
        image::ImageFormat::Jpeg => Some("image/jpeg"),
        _ => None,
    };
    if let (true, Some(mime)) = (fits, passthrough) {
        wipe(img);
        return Some(format!("data:{mime};base64,{}", B64.encode(&bytes[..])));
    }
    // `thumbnail` (box filter) is several times faster than a Triangle
    // resize and looks the same at this reduction
    let small = if fits { img.to_rgba8() } else { img.thumbnail(MAX_SIDE, MAX_SIDE).to_rgba8() };
    wipe(img);
    let mut out = Zeroizing::new(Vec::new());
    // a photo stays a JPEG (an RGBA PNG of a large photo is slow to encode)
    let (fmt, mime) = if format == image::ImageFormat::Jpeg { (image::ImageFormat::Jpeg, "image/jpeg") } else { (image::ImageFormat::Png, "image/png") };
    let ok = if fmt == image::ImageFormat::Jpeg {
        let rgb = image::DynamicImage::ImageRgba8(small.clone()).to_rgb8();
        let r = rgb.write_to(&mut std::io::Cursor::new(&mut *out), fmt).is_ok();
        rgb.into_raw().zeroize();
        r
    } else {
        small.write_to(&mut std::io::Cursor::new(&mut *out), fmt).is_ok()
    };
    small.into_raw().zeroize();
    ok.then(|| format!("data:{mime};base64,{}", B64.encode(&out[..])))
}

/// Overwrites a decoded pixel buffer before it is freed.
fn wipe(img: image::DynamicImage) {
    img.into_bytes().zeroize();
}

#[cfg(test)]
mod tests {
    use super::*;
    use datashield_core::model::SecretString;

    fn field(bytes: &[u8], ftype: FieldType) -> ItemField {
        ItemField { key: "photo".into(), ftype, label: None, value: SecretString::new(&B64.encode(bytes)), secret: false, extra: Default::default() }
    }

    fn encode(w: u32, h: u32, fmt: image::ImageFormat) -> Vec<u8> {
        let img = image::RgbImage::from_pixel(w, h, image::Rgb([200, 30, 30]));
        let mut out = Vec::new();
        image::DynamicImage::ImageRgb8(img).write_to(&mut std::io::Cursor::new(&mut out), fmt).unwrap();
        out
    }

    #[test]
    fn small_png_and_jpeg_pass_through() {
        let png = encode(40, 20, image::ImageFormat::Png);
        assert_eq!(data_url(&field(&png, FieldType::Image)).unwrap(), format!("data:image/png;base64,{}", B64.encode(&png)));
        let jpg = encode(40, 20, image::ImageFormat::Jpeg);
        assert!(data_url(&field(&jpg, FieldType::Image)).unwrap().starts_with("data:image/jpeg;base64,"));
    }

    #[test]
    fn large_and_gif_become_capped_png() {
        let big = encode(2000, 500, image::ImageFormat::Png);
        let url = data_url(&field(&big, FieldType::Image)).unwrap();
        let png = B64.decode(url.strip_prefix("data:image/png;base64,").unwrap()).unwrap();
        let out = image::load_from_memory(&png).unwrap();
        assert_eq!((out.width(), out.height()), (1600, 400));
        let gif = encode(10, 10, image::ImageFormat::Gif);
        assert!(data_url(&field(&gif, FieldType::Image)).unwrap().starts_with("data:image/png;base64,"));
    }

    #[test]
    fn garbage_and_non_images_are_none() {
        assert!(data_url(&field(b"not an image", FieldType::Image)).is_none());
        let png = encode(4, 4, image::ImageFormat::Png);
        assert!(data_url(&field(&png, FieldType::Text)).is_none());
        let mut bad = field(&png, FieldType::Image);
        bad.value = SecretString::new("@@@not base64");
        assert!(data_url(&bad).is_none());
    }
}
