//! O desktop de verdade, sobre a `xa11y`. Só esta pasta a conhece.

use super::{
    AppInfo, Bitmap, Button, Chord, Desktop, ElementAction, Found, Monitor, Node, Point, Rect,
    Scope, Session, WindowAction, WindowInfo,
};
use crate::error::{Code, Error};

mod apps;
mod capture;
mod clipboard;
mod element;
mod input;
mod monitors;
#[cfg(target_os = "linux")]
mod place;
mod session;
mod tree;
#[cfg(target_os = "linux")]
mod wayland;
#[cfg(windows)]
mod win32;
mod windows;

pub use session::is_composited;

#[derive(Default)]
pub struct RealDesktop {
    input: Option<xa11y::InputSim>,
    /// A última posição enviada: é a única que há no Wayland.
    last_sent: Option<Point>,
    /// O botão apertado por `button_down`.
    down: Option<Button>,
    /// Um clique ou atalho com modificadoras começou e não terminou bem.
    holding: bool,
    /// A tela inteira no Wayland, lida uma vez.
    #[cfg_attr(
        not(target_os = "linux"),
        expect(dead_code, reason = "só o Wayland usa")
    )]
    wayland_area: Option<Rect>,
    clipboard: Option<arboard::Clipboard>,
    /// Onde cada janela estava antes de `maximize`, que no macOS é nosso.
    #[cfg(target_os = "macos")]
    before_maximize: std::collections::HashMap<String, Rect>,
    /// Cada monitor sem a barra de menus e o Dock, que o sistema não deixa a janela
    /// cobrir.
    #[cfg(target_os = "macos")]
    free_areas: Vec<Rect>,
}

impl RealDesktop {
    pub fn new() -> Self {
        monitors::prepare();
        Self {
            #[cfg(target_os = "macos")]
            free_areas: monitors::free_areas(),
            ..Self::default()
        }
    }
}

impl Desktop for RealDesktop {
    fn session(&mut self) -> Session {
        session::read()
    }

    fn monitors(&mut self) -> Result<Vec<Monitor>, Error> {
        monitors::list(self)
    }

    fn capture(&mut self, area: Rect) -> Result<Bitmap, Error> {
        capture::area(area)
    }

    fn pointer(&mut self) -> Result<Point, Error> {
        input::pointer(self.last_sent)
    }

    fn move_pointer(&mut self, to: Point) -> Result<(), Error> {
        input::move_pointer(self, to)
    }

    fn click(
        &mut self,
        at: Point,
        button: Button,
        count: u8,
        held: &[String],
    ) -> Result<(), Error> {
        input::click(self, at, button, count, held)
    }

    fn button_down(&mut self, button: Button) -> Result<(), Error> {
        input::button_down(self, button)
    }

    fn button_up(&mut self, button: Button) -> Result<(), Error> {
        input::button_up(self, button)
    }

    fn scroll(&mut self, at: Point, dx: f64, dy: f64) -> Result<(), Error> {
        input::scroll(self, at, dx, dy)
    }

    fn type_text(&mut self, text: &str) -> Result<(), Error> {
        input::type_text(self, text)
    }

    fn key(&mut self, chord: &Chord) -> Result<(), Error> {
        input::key(self, chord)
    }

    fn release_all(&mut self) {
        input::release_all(self);
    }

    fn tree(
        &mut self,
        scope: &Scope,
        selector: Option<&str>,
        depth: usize,
        max_nodes: usize,
    ) -> Result<Vec<Node>, Error> {
        tree::read(scope, selector, depth, max_nodes)
    }

    fn locate(&mut self, scope: &Scope, selector: &str) -> Result<Vec<Found>, Error> {
        element::locate(scope, selector)
    }

    fn perform(
        &mut self,
        scope: &Scope,
        selector: &str,
        action: ElementAction,
    ) -> Result<(), Error> {
        element::perform(scope, selector, action)
    }

    fn windows(&mut self) -> Result<Vec<WindowInfo>, Error> {
        windows::list()
    }

    fn window(&mut self, id_or_title: &str, action: WindowAction) -> Result<(), Error> {
        windows::act(self, id_or_title, action)
    }

    fn apps(&mut self) -> Result<Vec<AppInfo>, Error> {
        apps::list()
    }

    fn open_app(&mut self, name_or_path: &str, args: &[String]) -> Result<AppInfo, Error> {
        apps::open(name_or_path, args)
    }

    fn quit_app(&mut self, app: &AppInfo) -> Result<(), Error> {
        apps::quit(app)
    }

    fn clipboard_text(&mut self) -> Result<String, Error> {
        clipboard::read(self)
    }

    fn set_clipboard_text(&mut self, text: &str) -> Result<(), Error> {
        clipboard::write(self, text)
    }
}

/// Fora do Linux o programa já responde na unidade da tela.
#[cfg(not(target_os = "linux"))]
mod place {
    use xa11y::Element;

    use crate::platform::Rect;

    pub struct Placer;

    #[derive(Clone, Copy)]
    pub enum Spot {}

    impl Placer {
        pub fn new() -> Self {
            Self
        }

        pub fn spot(&self, _element: &Element) -> Option<Spot> {
            None
        }

        pub fn bounds(&self, element: &Element, _spot: Option<Spot>) -> Option<Rect> {
            element.bounds.map(super::rect)
        }
    }

    pub fn is_window(_element: &Element) -> bool {
        false
    }
}

fn rect(bounds: xa11y::Rect) -> Rect {
    Rect::new(
        f64::from(bounds.x),
        f64::from(bounds.y),
        f64::from(bounds.width),
        f64::from(bounds.height),
    )
}

/// O erro da biblioteca no código do contrato, com o texto dela na mensagem.
fn translate(error: xa11y::Error) -> Error {
    use xa11y::Error as Native;
    let code = match &error {
        // No Windows a xa11y usa este erro para janela com privilégio maior.
        Native::PermissionDenied { .. } if cfg!(windows) => Code::BlockedBySystem,
        Native::PermissionDenied { .. } => Code::PermissionDenied,
        Native::SelectorNotMatched { .. } | Native::ElementStale { .. } => Code::NotFound,
        Native::Timeout { .. } => Code::Timeout,
        Native::InvalidSelector { .. } | Native::InvalidActionData { .. } => Code::InvalidArgument,
        Native::Unsupported { .. }
        | Native::ActionNotSupported { .. }
        | Native::TextValueNotSupported
        | Native::NoElementBounds
        | Native::AccessibilityNotEnabled { .. } => Code::Unsupported,
        _ => Code::Platform,
    };
    Error::new(code, error.to_string())
}
