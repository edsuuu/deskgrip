//! A imagem: pixels, redução e codificação.

use image::codecs::jpeg::JpegEncoder;
use image::{ExtendedColorType, RgbaImage};

use crate::error::{Code, Error};

const JPEG_QUALITY: u8 = 80;

/// Pixels físicos, em RGBA de 8 bits.
#[derive(Debug, Clone, PartialEq)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Bitmap {
    pub fn resize(self, width: u32, height: u32) -> Result<Self, Error> {
        if (self.width, self.height) == (width, height) {
            return Ok(self);
        }
        let source = RgbaImage::from_raw(self.width, self.height, self.rgba)
            .ok_or_else(|| Error::new(Code::Platform, "a captura veio com tamanho errado"))?;
        Ok(Self {
            width,
            height,
            rgba: image::imageops::thumbnail(&source, width, height).into_raw(),
        })
    }

    pub fn to_jpeg(&self) -> Result<Vec<u8>, Error> {
        let rgb: Vec<u8> = self
            .rgba
            .chunks_exact(4)
            .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]])
            .collect();
        let mut encoded = Vec::new();
        JpegEncoder::new_with_quality(&mut encoded, JPEG_QUALITY)
            .encode(&rgb, self.width, self.height, ExtendedColorType::Rgb8)
            .map_err(|error| Error::new(Code::Platform, format!("JPEG: {error}")))?;
        Ok(encoded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinks_and_encodes() {
        let red = Bitmap {
            width: 200,
            height: 100,
            rgba: [200, 10, 10, 255].repeat(200 * 100),
        };
        let small = red.resize(50, 25).unwrap();
        assert_eq!(small.rgba.len(), 50 * 25 * 4);
        let decoded = image::load_from_memory(&small.to_jpeg().unwrap())
            .unwrap()
            .to_rgb8();
        assert_eq!(decoded.dimensions(), (50, 25));
        assert!(decoded.get_pixel(20, 10)[0] > 180);
    }

    #[test]
    fn refuses_a_capture_with_missing_pixels() {
        let broken = Bitmap {
            width: 10,
            height: 10,
            rgba: vec![0; 8],
        };
        assert!(broken.resize(5, 5).is_err());
    }
}
