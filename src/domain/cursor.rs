//! O cursor do agente: uma seta só, a mesma na imagem, na janela e na página.

use crate::domain::frame::Bitmap;

/// Polígono numa caixa de 24 x 24, com a ponta em (0, 0).
pub const POLYGON: [(f64, f64); 7] = [
    (0.0, 0.0),
    (0.0, 17.0),
    (4.6, 13.1),
    (7.8, 20.4),
    (10.6, 19.2),
    (7.5, 12.0),
    (13.2, 12.0),
];
pub const FILL: [u8; 3] = [0xFF, 0x2B, 0xD6];
pub const OUTLINE: [u8; 3] = [0xFF, 0xFF, 0xFF];
pub const OUTLINE_WIDTH: f64 = 1.5;

/// Amostras por lado de cada pixel, para a borda sair lisa.
const SAMPLES: i32 = 4;

/// Desenha a seta com a ponta em (`x`, `y`), em pixels da imagem.
pub fn draw(bitmap: &mut Bitmap, x: f64, y: f64) {
    let (left, top) = (x.floor() as i64, y.floor() as i64);
    for row in (top - 2).max(0)..(top + 24).min(i64::from(bitmap.height)) {
        for column in (left - 2).max(0)..(left + 24).min(i64::from(bitmap.width)) {
            let (fill, outline) = coverage(column as f64 - x, row as f64 - y, 1.0);
            let start = (row as usize * bitmap.width as usize + column as usize) * 4;
            for (channel, value) in bitmap.rgba[start..start + 3].iter_mut().enumerate() {
                let mixed = f64::from(*value) * (1.0 - fill - outline)
                    + f64::from(FILL[channel]) * fill
                    + f64::from(OUTLINE[channel]) * outline;
                *value = mixed.round() as u8;
            }
        }
    }
}

/// A seta sozinha num quadrado transparente, com a ponta em (`tip`, `tip`) pontos
/// e `scale` pixels por ponto.
pub fn sprite(side: u32, tip: f64, scale: f64) -> Bitmap {
    let mut rgba = Vec::with_capacity(side as usize * side as usize * 4);
    for index in 0..side * side {
        let at = |pixel: u32| f64::from(pixel) / scale - tip;
        let (fill, outline) = coverage(at(index % side), at(index / side), 1.0 / scale);
        let alpha = fill + outline;
        for channel in 0..3 {
            let mixed = f64::from(FILL[channel]) * fill + f64::from(OUTLINE[channel]) * outline;
            rgba.push(if alpha > 0.0 { mixed / alpha } else { 0.0 }.round() as u8);
        }
        rgba.push((alpha * 255.0).round() as u8);
    }
    Bitmap {
        width: side,
        height: side,
        rgba,
    }
}

/// Quanto de um pixel deste tamanho é recheio e quanto é contorno, de 0 a 1.
fn coverage(x: f64, y: f64, size: f64) -> (f64, f64) {
    let (mut fill, mut outline) = (0, 0);
    for index in 0..SAMPLES * SAMPLES {
        let step = |position: i32| (f64::from(position) + 0.5) / f64::from(SAMPLES) * size;
        let sample = (x + step(index % SAMPLES), y + step(index / SAMPLES));
        if edges().any(|(from, to)| distance(sample, from, to) <= OUTLINE_WIDTH / 2.0) {
            outline += 1;
        } else if is_inside(sample) {
            fill += 1;
        }
    }
    let total = f64::from(SAMPLES * SAMPLES);
    (f64::from(fill) / total, f64::from(outline) / total)
}

fn edges() -> impl Iterator<Item = ((f64, f64), (f64, f64))> {
    (0..POLYGON.len()).map(|index| (POLYGON[index], POLYGON[(index + 1) % POLYGON.len()]))
}

fn is_inside((x, y): (f64, f64)) -> bool {
    let crossings = edges()
        .filter(|(from, to)| {
            (from.1 > y) != (to.1 > y)
                && x < (to.0 - from.0) * (y - from.1) / (to.1 - from.1) + from.0
        })
        .count();
    crossings % 2 == 1
}

fn distance(point: (f64, f64), from: (f64, f64), to: (f64, f64)) -> f64 {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let along = ((point.0 - from.0) * dx + (point.1 - from.1) * dy) / (dx * dx + dy * dy);
    let along = along.clamp(0.0, 1.0);
    (point.0 - from.0 - along * dx).hypot(point.1 - from.1 - along * dy)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn black() -> Bitmap {
        Bitmap {
            width: 60,
            height: 60,
            rgba: [0, 0, 0, 255].repeat(60 * 60),
        }
    }

    fn pixel(bitmap: &Bitmap, x: usize, y: usize) -> [u8; 3] {
        let start = (y * bitmap.width as usize + x) * 4;
        bitmap.rgba[start..start + 3].try_into().unwrap()
    }

    #[test]
    fn fills_with_magenta_inside_a_white_outline() {
        let mut bitmap = black();
        draw(&mut bitmap, 20.0, 20.0);
        assert_eq!(pixel(&bitmap, 23, 29), FILL);
        // O traço de 1,5 fica centrado na borda: cobre três quartos deste pixel.
        assert_eq!(
            pixel(&bitmap, 20, 28),
            [255, 202, 245],
            "contorno da esquerda"
        );
        assert_eq!(pixel(&bitmap, 10, 10), [0, 0, 0]);
        assert_eq!(pixel(&bitmap, 34, 20), [0, 0, 0], "fora da seta");
    }

    #[test]
    fn the_sprite_is_the_same_arrow_over_nothing() {
        for scale in [1, 2] {
            let sprite = sprite(32 * scale, 1.0, f64::from(scale));
            let alpha = |x: u32, y: u32| {
                sprite.rgba[((y * scale * sprite.width + x * scale) * 4 + 3) as usize]
            };
            assert_eq!(
                pixel(&sprite, 4 * scale as usize, 10 * scale as usize),
                FILL
            );
            assert_eq!((alpha(4, 10), alpha(20, 4), alpha(31, 31)), (255, 0, 0));
        }
    }

    #[test]
    fn stays_inside_the_image_at_the_edges() {
        for (x, y) in [(0.0, 0.0), (59.9, 59.9), (-30.0, -30.0), (500.0, 500.0)] {
            draw(&mut black(), x, y);
        }
    }
}
