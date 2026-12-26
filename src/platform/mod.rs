//! A única fronteira com o sistema. `real/` fala com ele; `fake.rs` o simula.

use std::fs::File;
use std::path::Path;

pub use crate::domain::frame::Bitmap;
pub use crate::domain::keys::Chord;
pub use crate::domain::outline::Node;
pub use crate::domain::view::{Point, Rect, Size};
use crate::error::{Code, Error};

pub mod fake;
pub mod real;

/// Quantos candidatos um erro `ambiguous` lista.
pub const MAX_CANDIDATES: usize = 8;

#[derive(Debug, Clone, PartialEq)]
pub struct Monitor {
    pub index: usize,
    pub name: String,
    pub area: Rect,
    pub primary: bool,
    /// Pixels da captura por unidade do desktop.
    pub capture_scale: f64,
    /// Escala da interface do sistema. Só informa: não entra em conta nenhuma.
    pub ui_scale: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Macos,
    Windows,
    Linux,
}

impl Os {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::Macos
        } else if cfg!(windows) {
            Self::Windows
        } else {
            Self::Linux
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    Macos,
    Windows,
    X11,
    Wayland,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Support {
    Ok,
    Partial,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Permission {
    pub name: String,
    pub granted: bool,
    /// O caminho para liberar.
    pub how: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capability {
    pub tool: &'static str,
    pub support: Support,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub os: Os,
    pub display: Display,
    pub locked: bool,
    /// Pedido de senha do sistema na frente, quando dá para ver.
    pub blocker: Option<String>,
    pub permissions: Vec<Permission>,
    pub capabilities: Vec<Capability>,
}

/// Onde procurar um elemento. Vazio: a janela em foco.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scope {
    pub app: Option<String>,
    pub window: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub role: String,
    pub name: String,
    pub bounds: Option<Rect>,
    pub is_offscreen: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
}

impl Button {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Middle => "middle",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ElementAction {
    Press,
    Focus,
    SetValue(String),
    Toggle,
    Expand,
    Collapse,
    Select,
    ShowMenu,
    ScrollIntoView,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WindowAction {
    Focus,
    Move(Point),
    Resize(Size),
    Minimize,
    Maximize,
    Restore,
    Close,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindowInfo {
    pub id: String,
    pub app: String,
    pub pid: u32,
    pub title: String,
    /// `None` quando não dá para saber onde ela está.
    pub bounds: Option<Rect>,
    pub focused: bool,
    pub minimized: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppInfo {
    pub name: String,
    pub pid: u32,
    pub foreground: bool,
}

/// O desktop. Nenhuma chamada é longa nem conhece a parada: quem divide o
/// trabalho e confere a parada é `tools/`.
pub trait Desktop: Send {
    fn session(&mut self) -> Session;
    fn monitors(&mut self) -> Result<Vec<Monitor>, Error>;
    fn capture(&mut self, area: Rect) -> Result<Bitmap, Error>;

    /// Lida do sistema; no Wayland, a última enviada.
    fn pointer(&mut self) -> Result<Point, Error>;
    fn move_pointer(&mut self, to: Point) -> Result<(), Error>;
    fn click(&mut self, at: Point, button: Button, count: u8, held: &[String])
    -> Result<(), Error>;
    /// Aperta no ponto em que o ponteiro está.
    fn button_down(&mut self, button: Button) -> Result<(), Error>;
    fn button_up(&mut self, button: Button) -> Result<(), Error>;
    fn scroll(&mut self, at: Point, dx: f64, dy: f64) -> Result<(), Error>;
    /// Um pedaço do texto por chamada.
    fn type_text(&mut self, text: &str) -> Result<(), Error>;
    fn key(&mut self, chord: &Chord) -> Result<(), Error>;
    /// Solta botões e modificadoras.
    fn release_all(&mut self);

    /// A janela ou o aplicativo do escopo; com seletor, cada elemento que serve.
    fn tree(
        &mut self,
        scope: &Scope,
        selector: Option<&str>,
        depth: usize,
        max_nodes: usize,
    ) -> Result<Vec<Node>, Error>;
    fn locate(&mut self, scope: &Scope, selector: &str) -> Result<Vec<Found>, Error>;
    fn perform(
        &mut self,
        scope: &Scope,
        selector: &str,
        action: ElementAction,
    ) -> Result<(), Error>;

    fn windows(&mut self) -> Result<Vec<WindowInfo>, Error>;
    fn window(&mut self, id_or_title: &str, action: WindowAction) -> Result<(), Error>;
    fn apps(&mut self) -> Result<Vec<AppInfo>, Error>;
    fn open_app(&mut self, name_or_path: &str, args: &[String]) -> Result<AppInfo, Error>;
    /// Pede para sair; quem espera é a ferramenta.
    fn quit_app(&mut self, app: &AppInfo) -> Result<(), Error>;

    fn clipboard_text(&mut self) -> Result<String, Error>;
    fn set_clipboard_text(&mut self, text: &str) -> Result<(), Error>;
}

/// A posição da janela com este id ou título; sem igual, com este trecho no título.
pub fn find_window(windows: &[WindowInfo], wanted: &str) -> Result<usize, Error> {
    let lower = wanted.to_lowercase();
    let matching = |test: &dyn Fn(&WindowInfo) -> bool| -> Vec<usize> {
        (0..windows.len())
            .filter(|index| test(&windows[*index]))
            .collect()
    };
    let mut found = matching(&|window| window.id == wanted || window.title == wanted);
    if found.is_empty() {
        found = matching(&|window| window.title.to_lowercase().contains(&lower));
    }
    match found.as_slice() {
        [] => Err(Error::new(
            Code::NotFound,
            format!("não achei a janela `{wanted}`"),
        )),
        [index] => Ok(*index),
        several => Err(Error::new(
            Code::Ambiguous,
            format!(
                "`{wanted}` serve a {} janelas: {}",
                several.len(),
                several
                    .iter()
                    .take(MAX_CANDIDATES)
                    .map(|index| format!("{} \"{}\"", windows[*index].id, windows[*index].title))
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
        )),
    }
}

/// A posição do aplicativo com este PID ou nome; sem igual, com este trecho no nome.
pub fn find_app(apps: &[AppInfo], wanted: &str) -> Result<usize, Error> {
    let lower = wanted.to_lowercase();
    let matching = |test: &dyn Fn(&AppInfo) -> bool| -> Vec<usize> {
        (0..apps.len())
            .filter(|index| test(&apps[*index]))
            .collect()
    };
    let mut found = matching(&|app| app.pid.to_string() == wanted);
    if found.is_empty() {
        found = matching(&|app| app.name.to_lowercase() == lower);
    }
    if found.is_empty() {
        found = matching(&|app| app.name.to_lowercase().contains(&lower));
    }
    match found.as_slice() {
        [] => Err(Error::new(
            Code::NotFound,
            format!("não achei o aplicativo `{wanted}` aberto"),
        )),
        [index] => Ok(*index),
        several => Err(Error::new(
            Code::Ambiguous,
            format!(
                "`{wanted}` serve a {} aplicativos: {}",
                several.len(),
                several
                    .iter()
                    .take(MAX_CANDIDATES)
                    .map(|index| format!("{} ({})", apps[*index].name, apps[*index].pid))
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
        )),
    }
}

/// Abre o desktop real, ou o simulado com `DESKGRIP_PLATFORM=fake`.
pub fn open(home: &Path) -> Result<Box<dyn Desktop>, Error> {
    match std::env::var("DESKGRIP_PLATFORM").as_deref() {
        Err(_) | Ok("") => Ok(Box::new(real::RealDesktop::new())),
        Ok("fake") => {
            let events = File::create(home.join("fake-events.log")).map_err(|error| {
                Error::new(Code::Platform, format!("eventos do simulado: {error}"))
            })?;
            let scenarios = std::env::var("DESKGRIP_FAKE").unwrap_or_default();
            Ok(Box::new(fake::FakeDesktop::new(
                &scenarios,
                Box::new(events),
            )?))
        }
        Ok(other) => Err(Error::invalid(format!(
            "DESKGRIP_PLATFORM só aceita `fake`, veio `{other}`"
        ))),
    }
}
