//! Vista: que retângulo do desktop a imagem mostra, e as contas entre os dois.
//!
//! A unidade do desktop é a de cada sistema: ponto lógico no macOS, pixel
//! físico no Windows, e no X11 o que a escala inteira do `Xft.dpi` disser.

/// Posição no desktop, com a origem em cima à esquerda.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn center(self) -> Point {
        Point {
            x: self.x + self.width / 2.0,
            y: self.y + self.height / 2.0,
        }
    }

    pub fn contains(self, point: Point) -> bool {
        point.x >= self.x
            && point.y >= self.y
            && point.x < self.x + self.width
            && point.y < self.y + self.height
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub area: Rect,
    pub width: u32,
    pub height: u32,
}

impl View {
    /// Encaixa a área em `max_edge` pixels. Nunca amplia e preserva a proporção.
    pub fn fit(area: Rect, capture_scale: f64, max_edge: u32) -> Self {
        let longest = area.width.max(area.height) * capture_scale;
        let shrink = (f64::from(max_edge) / longest).min(1.0) * capture_scale;
        Self {
            area,
            width: (area.width * shrink).round().max(1.0) as u32,
            height: (area.height * shrink).round().max(1.0) as u32,
        }
    }

    /// O ponto do desktop no centro do pixel.
    pub fn to_desktop(&self, x: f64, y: f64) -> Point {
        Point {
            x: self.area.x + (x + 0.5) * self.area.width / f64::from(self.width),
            y: self.area.y + (y + 0.5) * self.area.height / f64::from(self.height),
        }
    }

    pub fn to_image(&self, point: Point) -> Option<(f64, f64)> {
        self.area.contains(point).then(|| self.scaled(point))
    }

    /// A parte do retângulo que aparece na imagem.
    pub fn rect_to_image(&self, rect: Rect) -> Option<Rect> {
        let (left, top) = self.scaled(Point {
            x: rect.x,
            y: rect.y,
        });
        let (right, bottom) = self.scaled(Point {
            x: rect.x + rect.width,
            y: rect.y + rect.height,
        });
        let (left, right) = (left.max(0.0), right.min(f64::from(self.width)));
        let (top, bottom) = (top.max(0.0), bottom.min(f64::from(self.height)));
        (left < right && top < bottom).then(|| Rect::new(left, top, right - left, bottom - top))
    }

    /// O ponto em pixels da vista, também fora dela.
    pub fn scaled(&self, point: Point) -> (f64, f64) {
        (
            (point.x - self.area.x) * f64::from(self.width) / self.area.width,
            (point.y - self.area.y) * f64::from(self.height) / self.area.height,
        )
    }
}

/// O egui multiplica a posição da janela por `pixels_per_point` antes de ir ao sistema.
pub fn desktop_to_egui(point: Point, pixels_per_point: f64, capture_scale: f64) -> Point {
    let factor = capture_scale / pixels_per_point;
    Point {
        x: point.x * factor,
        y: point.y * factor,
    }
}

pub fn egui_to_desktop(point: Point, pixels_per_point: f64, capture_scale: f64) -> Point {
    desktop_to_egui(point, capture_scale, pixels_per_point)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESKTOP: Rect = Rect {
        x: 0.0,
        y: 0.0,
        width: 1470.0,
        height: 956.0,
    };

    fn point(x: f64, y: f64) -> Point {
        Point { x, y }
    }

    #[test]
    fn fit_never_enlarges_and_keeps_the_ratio() {
        let small = View::fit(Rect::new(0.0, 0.0, 640.0, 480.0), 1.0, 1568);
        assert_eq!((small.width, small.height), (640, 480));

        let retina = View::fit(DESKTOP, 2.0, 1568);
        assert_eq!((retina.width, retina.height), (1568, 1020));

        let fractional = View::fit(Rect::new(0.0, 0.0, 1000.0, 600.0), 1.5, 4000);
        assert_eq!((fractional.width, fractional.height), (1500, 900));
    }

    #[test]
    fn pixel_goes_to_the_desktop_and_back_in_every_scale() {
        let left_monitor = Rect::new(-1920.0, -200.0, 1920.0, 1080.0);
        for view in [
            View::fit(DESKTOP, 1.0, 1568),
            View::fit(DESKTOP, 2.0, 4000),
            View::fit(DESKTOP, 1.5, 4000),
            View::fit(DESKTOP, 2.0, 700),
            View::fit(left_monitor, 1.0, 1568),
        ] {
            for (x, y) in [
                (0, 0),
                (view.width / 3, view.height / 2),
                (view.width - 1, view.height - 1),
            ] {
                let desktop = view.to_desktop(f64::from(x), f64::from(y));
                let (back_x, back_y) = view.to_image(desktop).expect("dentro da vista");
                assert_eq!((back_x as u32, back_y as u32), (x, y), "{view:?}");
            }
        }
    }

    #[test]
    fn to_desktop_uses_the_center_of_the_pixel() {
        let retina = View::fit(DESKTOP, 2.0, 4000);
        assert_eq!(retina.to_desktop(0.0, 0.0), point(0.25, 0.25));

        let left_monitor = View::fit(Rect::new(-1920.0, 0.0, 1920.0, 1080.0), 1.0, 960);
        assert_eq!(left_monitor.to_desktop(0.0, 0.0), point(-1919.0, 1.0));
    }

    #[test]
    fn outside_the_view_there_is_no_pixel() {
        let view = View::fit(DESKTOP, 1.0, 1568);
        assert_eq!(view.to_image(point(-1.0, 10.0)), None);
        assert_eq!(view.to_image(point(1470.0, 10.0)), None);
        assert_eq!(view.rect_to_image(Rect::new(2000.0, 0.0, 10.0, 10.0)), None);
        assert_eq!(
            view.rect_to_image(Rect::new(-10.0, 5.0, 30.0, 10.0)),
            Some(Rect::new(0.0, 5.0, 20.0, 10.0))
        );
    }

    #[test]
    fn egui_position_follows_each_system() {
        // Windows a 150%: desktop em pixel físico, captura 1,0.
        assert_eq!(
            desktop_to_egui(point(1500.0, 900.0), 1.5, 1.0),
            point(1000.0, 600.0)
        );
        assert_eq!(
            desktop_to_egui(point(-1500.0, 900.0), 1.5, 1.0),
            point(-1000.0, 600.0)
        );
        // macOS a 2x: desktop já em ponto lógico.
        assert_eq!(
            desktop_to_egui(point(700.0, 400.0), 2.0, 2.0),
            point(700.0, 400.0)
        );
        assert_eq!(
            egui_to_desktop(point(1000.0, 600.0), 1.5, 1.0),
            point(1500.0, 900.0)
        );
    }
}
