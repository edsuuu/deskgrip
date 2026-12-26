//! A imagem: pixels, redução e codificação.

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageBuffer, ImageEncoder, Rgba};

use crate::error::{Code, Error};

const JPEG_QUALITY: u8 = 80;

/// Maior lado da imagem reduzida em que duas telas são comparadas.
const THUMBNAIL_EDGE: u32 = 160;
/// Quanto um canal precisa mudar, de 255, para o ponto contar como diferente.
const CHANNEL_TOLERANCE: u8 = 16;
/// Até aqui é ruído: um cursor de texto piscando pega três pontos.
const NOISE_POINTS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Jpeg,
    Png,
}

impl Format {
    pub fn mime(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
        }
    }
}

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
        self.shrink(width, height)
    }

    fn shrink(&self, width: u32, height: u32) -> Result<Self, Error> {
        let source =
            ImageBuffer::<Rgba<u8>, &[u8]>::from_raw(self.width, self.height, self.rgba.as_slice())
                .ok_or_else(|| Error::new(Code::Platform, "a captura veio com tamanho errado"))?;
        Ok(Self {
            width,
            height,
            rgba: image::imageops::thumbnail(&source, width, height).into_raw(),
        })
    }

    /// Reduzida para comparar com outra da mesma vista.
    pub fn thumbnail(&self) -> Result<Self, Error> {
        let longest = self.width.max(self.height).max(THUMBNAIL_EDGE);
        let side = |length: u32| (length * THUMBNAIL_EDGE / longest).max(1);
        self.shrink(side(self.width), side(self.height))
    }

    /// Se a tela mudou de uma imagem reduzida para a outra.
    pub fn differs(&self, other: &Self) -> bool {
        if (self.width, self.height) != (other.width, other.height) {
            return true;
        }
        let changed = self
            .rgba
            .chunks_exact(4)
            .zip(other.rgba.chunks_exact(4))
            .filter(|(before, after)| {
                before
                    .iter()
                    .zip(*after)
                    .any(|(before, after)| before.abs_diff(*after) > CHANNEL_TOLERANCE)
            })
            .count();
        changed > NOISE_POINTS
    }

    pub fn encode(&self, format: Format) -> Result<Vec<u8>, Error> {
        match format {
            Format::Jpeg => self.to_jpeg(),
            Format::Png => self.to_png(),
        }
    }

    fn to_png(&self) -> Result<Vec<u8>, Error> {
        let mut encoded = Vec::new();
        PngEncoder::new(&mut encoded)
            .write_image(
                &self.rgba,
                self.width,
                self.height,
                ExtendedColorType::Rgba8,
            )
            .map_err(|error| Error::new(Code::Platform, format!("PNG: {error}")))?;
        Ok(encoded)
    }

    fn to_jpeg(&self) -> Result<Vec<u8>, Error> {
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
        for format in [Format::Jpeg, Format::Png] {
            let encoded = small.encode(format).unwrap();
            assert_eq!(
                image::guess_format(&encoded).unwrap().to_mime_type(),
                format.mime()
            );
            let decoded = image::load_from_memory(&encoded).unwrap().to_rgb8();
            assert_eq!(decoded.dimensions(), (50, 25));
            assert!(decoded.get_pixel(20, 10)[0] > 180);
        }
    }

    #[test]
    fn a_label_is_a_change_and_a_text_caret_is_not() {
        let screen = |width: u32, height: u32| {
            let mut rgba = [240, 240, 240, 255].repeat(1280 * 800);
            for row in 0..height {
                let start = ((400 + row) * 1280 + 300) as usize * 4;
                rgba[start..start + width as usize * 4].fill(40);
            }
            Bitmap {
                width: 1280,
                height: 800,
                rgba,
            }
            .thumbnail()
            .unwrap()
        };
        let empty = screen(0, 0);
        assert_eq!((empty.width, empty.height), (160, 100));
        assert!(!empty.differs(&empty.clone()));
        assert!(!empty.differs(&screen(2, 16)));
        assert!(empty.differs(&screen(60, 12)));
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
