//! Onde cada elemento está na tela.
//!
//! No X11 o programa já responde na unidade da tela. No Wayland ele não sabe onde a
//! própria janela está, e a maioria conta a partir dela; o que roda no XWayland, não.
//! No Sway nada disso é presumido: o lugar que o programa diz da janela inteira é
//! comparado com o que o Sway informa, e a diferença vale para tudo o que há nela.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Duration;

use xa11y::{Element, Role};
use zbus::blocking::{Connection, connection::Builder};

use super::wayland::{SwayWindow, sway_windows};
use super::{rect, session};
use crate::domain::view::Point;
use crate::platform::{Display, Rect};

const ANSWER: Duration = Duration::from_secs(1);

/// A janela de um elemento, e quanto somar ao retângulo do que há nela. Sem `shift`,
/// não dá para saber.
#[derive(Clone, Copy)]
pub struct Spot {
    window: usize,
    shift: Option<Point>,
}

/// Vale por uma leitura: as janelas do Sway são as do momento em que ele nasce.
pub struct Placer {
    /// `None` fora do Sway, onde o retângulo sai como o programa deu.
    sway: Option<Sway>,
}

struct Sway {
    windows: Vec<SwayWindow>,
    bus: Option<Connection>,
    /// Pelo nome do programa no barramento e pelo caminho do elemento.
    known: RefCell<HashMap<(String, String), Option<Spot>>>,
}

impl Placer {
    pub fn new() -> Self {
        let is_sway = session::display() == Display::Wayland && session::has_sway();
        Self {
            sway: is_sway.then(|| Sway {
                // Sem a lista, os elementos ficam sem retângulo, e não com um errado.
                windows: sway_windows().unwrap_or_default(),
                bus: connect().ok(),
                known: RefCell::default(),
            }),
        }
    }

    pub fn spot(&self, element: &Element) -> Option<Spot> {
        let sway = self.sway.as_ref()?;
        let key = (
            element.raw.get("bus_name")?.as_str()?.to_owned(),
            element.raw.get("object_path")?.as_str()?.to_owned(),
        );
        if let Some(known) = sway.known.borrow().get(&key) {
            return *known;
        }
        // Se os pais de um programa com defeito derem a volta, a busca para aqui.
        sway.known.borrow_mut().insert(key.clone(), None);
        let parent = if is_window(element) {
            None
        } else {
            element.parent().ok()?
        };
        let spot = match parent.filter(|parent| parent.role != Role::Application) {
            Some(parent) => self.spot(&parent),
            None => sway.measure(element, &key),
        };
        sway.known.borrow_mut().insert(key, spot);
        spot
    }

    /// O retângulo na tela. `None` se o elemento não tem, ou se não dá para saber.
    pub fn bounds(&self, element: &Element, spot: Option<Spot>) -> Option<Rect> {
        let Some(sway) = &self.sway else {
            return element.bounds.map(rect);
        };
        let spot = spot?;
        if is_window(element) {
            return Some(sway.windows[spot.window].frame);
        }
        let (bounds, shift) = (rect(element.bounds?), spot.shift?);
        Some(Rect {
            x: bounds.x + shift.x,
            y: bounds.y + shift.y,
            ..bounds
        })
    }

    /// O título que o Sway dá a cada janela. Duas que caem na mesma ficam sem.
    pub fn titles(&self, spots: &[Option<Spot>]) -> Vec<Option<&str>> {
        let windows = self.sway.as_ref().map_or(&[][..], |sway| &sway.windows);
        let found: Vec<_> = spots
            .iter()
            .map(|spot| Some(spot.as_ref()?.window))
            .collect();
        unshared(&found)
            .into_iter()
            .map(|window| Some(windows[window?].title.as_str()))
            .collect()
    }
}

impl Sway {
    fn measure(&self, window: &Element, (bus_name, path): &(String, String)) -> Option<Spot> {
        let frame = self.frame(bus_name, path);
        let name = window.name.as_deref().unwrap_or_default();
        let index = find(&self.windows, window.pid?, name, frame)?;
        Some(Spot {
            window: index,
            shift: frame.and_then(|frame| shift(self.windows[index].content, frame)),
        })
    }

    /// O retângulo da janela como o programa o conta. O da `xa11y` já vem trocado
    /// pelo do Sway.
    fn frame(&self, bus_name: &str, path: &str) -> Option<Rect> {
        const SCREEN: u32 = 0;
        let reply = self
            .bus
            .as_ref()?
            .call_method(
                Some(bus_name),
                path,
                Some("org.a11y.atspi.Component"),
                "GetExtents",
                &(SCREEN,),
            )
            .ok()?;
        let (x, y, width, height): (i32, i32, i32, i32) = reply.body().deserialize().ok()?;
        Some(Rect::new(x.into(), y.into(), width.into(), height.into()))
    }
}

/// A `xa11y` só diz o que dá para fazer com a janela quando ela é do aplicativo, e
/// não um diálogo desenhado dentro de outra.
pub fn is_window(element: &Element) -> bool {
    element.raw.contains_key("window_capabilities")
}

/// O barramento da acessibilidade, cujo endereço está no da sessão.
fn connect() -> zbus::Result<Connection> {
    let session = Builder::session()?.method_timeout(ANSWER).build()?;
    let bus = "org.a11y.Bus";
    let reply = session.call_method(Some(bus), "/org/a11y/bus", Some(bus), "GetAddress", &())?;
    let address: String = reply.body().deserialize()?;
    Builder::address(address.as_str())?
        .method_timeout(ANSWER)
        .build()
}

/// A janela do Sway que é a do programa: a única do processo ou, entre várias, a
/// única com aquele título e aquele tamanho.
fn find(windows: &[SwayWindow], pid: u32, title: &str, frame: Option<Rect>) -> Option<usize> {
    let mut mine: Vec<usize> = (0..windows.len())
        .filter(|index| windows[*index].pid == pid)
        .collect();
    if mine.len() > 1 && !title.is_empty() {
        mine.retain(|index| windows[*index].title == title);
    }
    if mine.len() > 1 {
        mine.retain(|index| frame.is_some_and(|frame| same_size(windows[*index].content, frame)));
    }
    match mine[..] {
        [only] => Some(only),
        _ => None,
    }
}

/// Tamanho diferente quer dizer que o programa conta também a sombra que desenha em
/// volta, ou que usa outra escala. O Sway não diz de quanto é a diferença.
fn shift(content: Rect, frame: Rect) -> Option<Point> {
    same_size(content, frame).then_some(Point {
        x: content.x - frame.x,
        y: content.y - frame.y,
    })
}

fn same_size(one: Rect, other: Rect) -> bool {
    (one.width, one.height) == (other.width, other.height)
}

/// Só o que aparece uma vez.
fn unshared(found: &[Option<usize>]) -> Vec<Option<usize>> {
    let count = |window| found.iter().filter(|other| **other == window).count();
    found
        .iter()
        .map(|window| window.filter(|_| count(*window) == 1))
        .collect()
}

/// Os números são os que o Sway 1.9 e cada programa deram no GitHub Actions.
#[cfg(test)]
mod tests {
    use super::*;

    fn window(pid: u32, title: &str, content: Rect) -> SwayWindow {
        SwayWindow {
            pid,
            title: title.to_owned(),
            frame: content,
            content,
        }
    }

    #[test]
    fn adds_the_window_position_only_when_the_program_leaves_it_out() {
        let content = Rect::new(258.0, 25.0, 252.0, 693.0);
        let from_the_window = Rect::new(0.0, 0.0, 252.0, 693.0);
        assert_eq!(
            shift(content, from_the_window),
            Some(Point { x: 258.0, y: 25.0 })
        );
        // No XWayland o programa já conta da tela.
        assert_eq!(shift(content, content), Some(Point { x: 0.0, y: 0.0 }));
    }

    #[test]
    fn does_not_guess_the_shadow_a_program_draws() {
        let gtk = Rect::new(490.0, 236.0, 300.0, 247.0);
        assert_eq!(shift(gtk, Rect::new(0.0, 0.0, 352.0, 299.0)), None);
        let chrome = Rect::new(1026.0, 25.0, 252.0, 693.0);
        assert_eq!(shift(chrome, Rect::new(0.0, 0.0, 520.0, 713.0)), None);
    }

    #[test]
    fn finds_the_only_window_of_a_process_whatever_it_says() {
        let windows = [window(7, "Uma", Rect::new(2.0, 25.0, 636.0, 693.0))];
        assert_eq!(find(&windows, 7, "", None), Some(0));
        assert_eq!(find(&windows, 7, "Outro nome", None), Some(0));
        assert_eq!(find(&windows, 8, "Uma", None), None);
    }

    #[test]
    fn tells_windows_of_one_process_apart_by_title_or_size() {
        let left = Rect::new(2.0, 25.0, 636.0, 693.0);
        let right = Rect::new(642.0, 25.0, 636.0, 693.0);
        let small = Rect::new(400.0, 200.0, 300.0, 200.0);
        let windows = [
            window(7, "Uma", left),
            window(7, "Outra", right),
            window(7, "Menor", small),
        ];
        let frame = |area: Rect| Some(Rect::new(0.0, 0.0, area.width, area.height));
        assert_eq!(find(&windows, 7, "Outra", frame(right)), Some(1));
        assert_eq!(find(&windows, 7, "", frame(small)), Some(2));
        assert_eq!(find(&windows, 7, "", frame(left)), None);
        assert_eq!(find(&windows, 7, "", None), None);
    }

    #[test]
    fn gives_no_title_that_two_windows_would_share() {
        assert_eq!(
            unshared(&[Some(0), Some(0), Some(1), None]),
            [None, None, Some(1), None]
        );
    }
}
