//! O cursor do agente na tela, numa janela pequena, e a tecla de emergência. As
//! duas dependem do laço de janelas, que só roda na thread principal.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::domain::view::Point;
use crate::platform::Chord;
use crate::stop::Stop;

/// Os sistemas em que o `real_overlay` já provou que o clique atravessa a janela. A
/// execução de cada um está em `docs/decisoes.md`.
const CLICK_THROUGH: bool = cfg!(any(windows, target_os = "macos"));
/// Da janela chegar ao lugar até ela aparecer ali na tela.
const COMPOSE: Duration = Duration::from_millis(40);
/// Quanto esperar a janela além do tempo do deslize.
const PATIENCE: Duration = Duration::from_millis(500);

pub struct Setup {
    pub stop: Stop,
    pub stop_key: Chord,
    pub cursor_ms: u64,
    /// A do monitor principal; ver `desktop_to_egui`.
    pub capture_scale: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Place {
    tip: Option<Point>,
    hidden: bool,
}

struct State {
    /// O erro diz por que não há janela.
    window: Result<(), String>,
    /// O atalho registrado, ou por que não há.
    key: Result<String, String>,
    wanted: Place,
    drawn: Place,
    /// Desde quando `drawn` está assim.
    since: Option<Instant>,
    limit: Duration,
    quit: bool,
}

const NOWHERE: Place = Place {
    tip: None,
    hidden: false,
};

static STATE: Mutex<State> = Mutex::new(State {
    window: Err(String::new()),
    key: Err(String::new()),
    wanted: NOWHERE,
    drawn: NOWHERE,
    since: None,
    limit: PATIENCE,
    quit: false,
});
static CHANGED: Condvar = Condvar::new();

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn change(edit: impl FnOnce(&mut State)) {
    edit(&mut state());
    CHANGED.notify_all();
    #[cfg(feature = "overlay")]
    window::wake();
}

/// Ocupa a thread principal até `quit`. Sem janela, com o motivo, só espera.
pub fn run(setup: Result<Setup, String>) {
    let reason = setup.map_or_else(|reason| reason, open);
    change(|state| {
        state.window = Err(reason.clone());
        if state.key.is_ok() || state.key == Err(String::new()) {
            state.key = Err(reason);
        }
    });
    let mut state = state();
    while !state.quit {
        state = CHANGED.wait(state).unwrap_or_else(PoisonError::into_inner);
    }
}

#[cfg(feature = "overlay")]
fn open(setup: Setup) -> String {
    let reason = window::open(setup);
    if !state().quit {
        eprintln!("deskgrip: sem o cursor na tela: {reason}");
    }
    reason
}

#[cfg(not(feature = "overlay"))]
fn open(_setup: Setup) -> String {
    "esta compilação veio sem a janela do cursor".to_owned()
}

pub fn quit() {
    change(|state| state.quit = true);
}

pub fn move_to(tip: Point) {
    change(|state| state.wanted.tip = Some(tip));
}

/// Tira a janela da frente e só volta quando ela saiu.
pub fn hide() {
    change(|state| state.wanted.hidden = true);
    rest();
}

pub fn show() {
    change(|state| state.wanted.hidden = false);
}

/// Espera a janela parar e devolve o ponto que ela mostra. `None`: não há janela,
/// ela está escondida ou não respondeu a tempo.
pub fn rest() -> Option<Point> {
    let started = Instant::now();
    let mut state = state();
    loop {
        let left = state.limit.saturating_sub(started.elapsed());
        if state.window.is_err() || left.is_zero() {
            return None;
        }
        let mut pause = left;
        if let Some(since) = state.since.filter(|_| state.drawn == state.wanted) {
            pause = COMPOSE.saturating_sub(since.elapsed()).min(left);
            if pause.is_zero() {
                return state.drawn.tip.filter(|_| !state.drawn.hidden);
            }
        }
        state = CHANGED
            .wait_timeout(state, pause)
            .unwrap_or_else(PoisonError::into_inner)
            .0;
    }
}

/// Se há janela. O motivo de não haver sai em `report`.
pub fn available() -> bool {
    state().window.is_ok()
}

/// Com `false`, a janela sai da frente antes de cada clique e arrasto.
pub fn click_through() -> bool {
    CLICK_THROUGH || std::env::var_os("DESKGRIP_OVERLAY_TRUST").is_some_and(|value| value == "1")
}

/// As linhas de `status` sobre a janela e a tecla.
pub fn report() -> String {
    let state = state();
    let missing = |reason: &str| match reason {
        "" => "ainda abrindo".to_owned(),
        reason => reason.to_owned(),
    };
    let window = match &state.window {
        Ok(()) => "sim".to_owned(),
        Err(reason) => format!("não, só na imagem; {}", missing(reason)),
    };
    let key = match &state.key {
        Ok(combo) => combo.clone(),
        Err(reason) => format!("não há; {}; use `deskgrip stop`", missing(reason)),
    };
    format!("cursor na tela: {window}\ntecla de emergência: {key}")
}

/// Grava o primeiro quadro da janela em PNG e encerra o processo.
#[cfg(feature = "overlay")]
pub fn shoot(path: std::path::PathBuf) -> String {
    window::shoot(path)
}

#[cfg(feature = "overlay")]
mod window {
    use std::panic::AssertUnwindSafe;
    use std::path::{Path, PathBuf};
    use std::sync::OnceLock;

    use eframe::egui_wgpu::WgpuSetup;
    use eframe::wgpu;
    use egui::{
        Color32, ColorImage, IconData, Pos2, Rect, TextureHandle, TextureOptions, ViewportBuilder,
        ViewportCommand, WindowLevel, X11WindowType, pos2, vec2,
    };
    use global_hotkey::hotkey::HotKey;
    use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

    use super::{Chord, Duration, Instant, PATIENCE, Place, Point, Setup, Stop, change, state};
    use crate::domain::cursor;
    use crate::domain::view::desktop_to_egui;
    use crate::platform::real;

    /// Lado da janela, em pontos.
    const SIDE: f32 = 32.0;
    /// Lado do marcador que entra no lugar da seta onde não há transparência.
    const MARKER: f32 = 12.0;
    const MARKER_BORDER: f32 = 2.0;
    /// Do ponteiro ao canto da janela, e do canto à ponta da seta, em pontos.
    const GAP: f64 = 1.0;
    /// Longe de qualquer monitor.
    const AWAY: Point = Point {
        x: -10_000.0,
        y: -10_000.0,
    };
    /// Do primeiro quadro até a janela existir para o gerenciador de janelas.
    const OPENING: Duration = Duration::from_millis(300);
    const SHOT_AT: Point = Point { x: 200.0, y: 200.0 };

    static CONTEXT: OnceLock<egui::Context> = OnceLock::new();

    pub fn wake() {
        if let Some(context) = CONTEXT.get() {
            context.request_repaint();
        }
    }

    /// Volta quando a janela fecha, com o motivo.
    pub fn open(setup: Setup) -> String {
        let limit = Duration::from_millis(setup.cursor_ms) + PATIENCE;
        run(
            Cursor::new(setup.capture_scale, setup.cursor_ms),
            move |cursor| {
                let key = register(&setup.stop_key, setup.stop);
                if let Err(reason) = &key {
                    eprintln!("deskgrip: sem a tecla de emergência: {reason}");
                }
                change(|state| {
                    state.key = key
                        .as_ref()
                        .map(|_| setup.stop_key.to_string())
                        .map_err(Clone::clone);
                    state.limit = limit;
                });
                cursor.hotkeys = key.ok();
            },
        )
    }

    pub fn shoot(path: PathBuf) -> String {
        let mut cursor = Cursor::new(1.0, 0);
        cursor.shot = Some(path);
        super::move_to(SHOT_AT);
        run(cursor, |_| {})
    }

    fn run(mut cursor: Cursor, opened: impl FnOnce(&mut Cursor)) -> String {
        let ended = std::panic::catch_unwind(AssertUnwindSafe(|| {
            eframe::run_native(
                "deskgrip",
                options(cursor.marker),
                Box::new(|creation| {
                    let _ = CONTEXT.set(creation.egui_ctx.clone());
                    #[cfg(windows)]
                    if let Some(window) = creation.winit_window() {
                        use winit::platform::windows::WindowExtWindows;

                        window.set_undecorated_shadow(false);
                        window.set_border_color(None);
                    }
                    opened(&mut cursor);
                    Ok(Box::new(cursor))
                }),
            )
        }));
        match ended {
            Ok(Ok(())) => "a janela fechou".to_owned(),
            Ok(Err(error)) => format!("a janela não abriu: {error}"),
            Err(_) => "a biblioteca de janelas falhou".to_owned(),
        }
    }

    fn options(marker: bool) -> eframe::NativeOptions {
        let side = if marker { MARKER } else { SIDE };
        let mut options = eframe::NativeOptions {
            viewport: ViewportBuilder::default()
                .with_title("deskgrip cursor")
                .with_icon(IconData::default())
                .with_inner_size([side, side])
                .with_position([AWAY.x as f32, AWAY.y as f32])
                .with_decorations(false)
                .with_resizable(false)
                .with_transparent(!marker)
                .with_has_shadow(false)
                .with_always_on_top()
                .with_mouse_passthrough(true)
                .with_active(false)
                .with_taskbar(false)
                .with_window_type(X11WindowType::Notification),
            ..Default::default()
        };
        // No Windows só o DirectComposition, que é do DX12, dá transparência.
        if cfg!(windows)
            && let WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup
        {
            setup.instance_descriptor.backends = wgpu::Backends::DX12;
            setup
                .instance_descriptor
                .backend_options
                .dx12
                .presentation_system = wgpu::Dx12SwapchainKind::DxgiFromVisual;
        }
        // Sem ícone no Dock, sem menu e sem tirar o foco de quem está na frente.
        #[cfg(target_os = "macos")]
        {
            use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};

            options.event_loop_builder = Some(Box::new(|builder| {
                builder
                    .with_activation_policy(ActivationPolicy::Accessory)
                    .with_default_menu(false)
                    .with_activate_ignoring_other_apps(false);
            }));
        }
        options
    }

    /// Registrada na thread do laço. A tecla para direto, sem passar pela fila.
    fn register(chord: &Chord, stop: Stop) -> Result<GlobalHotKeyManager, String> {
        let hotkey = hotkey(chord)?;
        let manager = GlobalHotKeyManager::new().map_err(|error| error.to_string())?;
        manager
            .register(hotkey)
            .map_err(|error| format!("`{chord}` não pôde ser registrado: {error}"))?;
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            if event.state == HotKeyState::Pressed {
                pressed(&stop);
            }
        }));
        Ok(manager)
    }

    fn hotkey(chord: &Chord) -> Result<HotKey, String> {
        chord
            .to_string()
            .replace("meta", "super")
            .parse()
            .map_err(|error| format!("`{chord}` não serve de atalho global: {error}"))
    }

    /// Só para: apertar de novo continua parado.
    fn pressed(stop: &Stop) {
        if let Err(error) = stop.trigger() {
            eprintln!("deskgrip: {error}");
        }
    }

    struct Cursor {
        capture_scale: f64,
        cursor_ms: u64,
        /// Sem transparência na tela, um quadrado no lugar da seta.
        marker: bool,
        /// Onde a ponta está agora; `None` longe da tela.
        tip: Option<Point>,
        from: Option<Point>,
        to: Option<Point>,
        started: Instant,
        corner: Option<Pos2>,
        /// O pedido de mudar de lugar saiu neste quadro: o sistema só o recebe no
        /// seguinte.
        moved: bool,
        wanted: Place,
        first_frame: Option<Instant>,
        arrow: Option<(f32, TextureHandle)>,
        /// O atalho some quando ele é solto da memória.
        hotkeys: Option<GlobalHotKeyManager>,
        shot: Option<PathBuf>,
    }

    impl Cursor {
        fn new(capture_scale: f64, cursor_ms: u64) -> Self {
            Self {
                capture_scale,
                cursor_ms,
                marker: !real::is_composited(),
                tip: None,
                from: None,
                to: None,
                started: Instant::now(),
                corner: None,
                moved: false,
                wanted: super::NOWHERE,
                first_frame: None,
                arrow: None,
                hotkeys: None,
                shot: None,
            }
        }

        fn follow(&mut self, wanted: Place) {
            let to = wanted.tip.filter(|_| !wanted.hidden);
            if to != self.to {
                (self.from, self.to, self.started) = (self.tip, to, Instant::now());
            }
            self.tip = match (self.from, self.to) {
                (Some(from), Some(to)) => {
                    Some(glide(from, to, self.started.elapsed(), self.cursor_ms))
                }
                (_, to) => to,
            };
        }

        /// Avisa quem espera que a janela parou onde pediram.
        fn settle(&self) {
            if self.moved || self.tip != self.to {
                return;
            }
            let mut state = state();
            if state.drawn != self.wanted || state.since.is_none() {
                state.drawn = self.wanted;
                state.since = Some(Instant::now());
                super::CHANGED.notify_all();
            }
        }

        /// Refeita só quando a escala do monitor muda.
        fn arrow(&mut self, context: &egui::Context) -> egui::TextureId {
            let scale = context.pixels_per_point();
            if let Some((made_at, arrow)) = &self.arrow
                && *made_at == scale
            {
                return arrow.id();
            }
            let side = (SIDE * scale).round() as u32;
            let sprite = cursor::sprite(side, GAP, f64::from(scale));
            let size = [side as usize, side as usize];
            let image = ColorImage::from_rgba_unmultiplied(size, &sprite.rgba);
            let arrow = context.load_texture("cursor", image, TextureOptions::NEAREST);
            let id = arrow.id();
            self.arrow = Some((scale, arrow));
            id
        }
    }

    impl eframe::App for Cursor {
        /// Também roda com a janela fora da tela.
        fn logic(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
            let (wanted, quit, is_open) = {
                let state = state();
                (state.wanted, state.quit, state.window.is_ok())
            };
            // Quem clica ainda não a esconde: até lá ela fica longe.
            let wanted = if is_open { wanted } else { super::NOWHERE };
            if quit {
                context.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
            self.follow(wanted);
            let pixels_per_point = f64::from(context.pixels_per_point());
            // No macOS o desktop já está em pontos, em qualquer monitor.
            let capture_scale = if cfg!(target_os = "macos") {
                pixels_per_point
            } else {
                self.capture_scale
            };
            let corner = corner(self.tip.unwrap_or(AWAY), pixels_per_point, capture_scale);
            self.moved = self.corner != Some(corner);
            if self.moved {
                self.corner = Some(corner);
                context.send_viewport_cmd(ViewportCommand::OuterPosition(corner));
            }
            if self.moved || self.tip != self.to {
                context.request_repaint();
            }
            self.wanted = wanted;
            // Fora da tela o sistema pode nem pedir desenho.
            if self.to.is_none() {
                self.settle();
            }
            if let Some(first) = self.first_frame.filter(|_| !is_open) {
                match OPENING.checked_sub(first.elapsed()) {
                    Some(left) => context.request_repaint_after(left),
                    None => {
                        // No X11 o pedido feito ao criar a janela se perde: o gerenciador
                        // ainda não a conhecia, e a próxima a abrir a cobriria.
                        if cfg!(target_os = "linux") {
                            let top = ViewportCommand::WindowLevel(WindowLevel::AlwaysOnTop);
                            context.send_viewport_cmd(top);
                        }
                        change(|state| state.window = Ok(()));
                    }
                }
            }
        }

        fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
            let side = if self.marker { MARKER } else { SIDE };
            let area = Rect::from_min_size(Pos2::ZERO, vec2(side, side));
            if self.marker {
                ui.painter().rect_filled(area, 0.0, color(cursor::OUTLINE));
                let inside = area.shrink(MARKER_BORDER);
                ui.painter().rect_filled(inside, 0.0, color(cursor::FILL));
            } else {
                let arrow = self.arrow(ui.ctx());
                let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
                ui.painter().image(arrow, area, whole, Color32::WHITE);
            }
            self.settle();
            if self.first_frame.is_none() {
                self.first_frame = Some(Instant::now());
                ui.ctx().request_repaint_after(OPENING);
            }
            if let Some(path) = self.shot.take() {
                ui.ctx().request_screenshot(move |image| {
                    let saved = save(&path, &image);
                    if let Err(error) = &saved {
                        eprintln!("deskgrip: quadro em {}: {error}", path.display());
                    }
                    std::process::exit(i32::from(saved.is_err()));
                });
            }
        }

        fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
            [0.0; 4]
        }
    }

    fn color([red, green, blue]: [u8; 3]) -> Color32 {
        Color32::from_rgb(red, green, blue)
    }

    /// Em linha reta, do ponto de partida ao alvo.
    fn glide(from: Point, to: Point, elapsed: Duration, cursor_ms: u64) -> Point {
        let total = Duration::from_millis(cursor_ms);
        if elapsed >= total {
            return to;
        }
        let done = elapsed.as_secs_f64() / total.as_secs_f64();
        Point {
            x: from.x + (to.x - from.x) * done,
            y: from.y + (to.y - from.y) * done,
        }
    }

    /// O canto da janela, em pontos do egui, um ponto além do ponteiro.
    fn corner(pointer: Point, pixels_per_point: f64, capture_scale: f64) -> Pos2 {
        let at = desktop_to_egui(pointer, pixels_per_point, capture_scale);
        pos2((at.x + GAP) as f32, (at.y + GAP) as f32)
    }

    fn save(path: &Path, image: &ColorImage) -> image::ImageResult<()> {
        let bytes: Vec<u8> = image
            .pixels()
            .iter()
            .flat_map(Color32::to_srgba_unmultiplied)
            .collect();
        let [width, height] = image.resolution().map(|side| side as u32);
        image::save_buffer_with_format(
            path,
            &bytes,
            width,
            height,
            image::ColorType::Rgba8,
            image::ImageFormat::Png,
        )
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::domain::keys;

        fn point(x: f64, y: f64) -> Point {
            Point { x, y }
        }

        #[test]
        fn glides_in_a_straight_line_and_stops_on_the_target() {
            let (from, to) = (point(100.0, 50.0), point(200.0, -50.0));
            let after = |ms| glide(from, to, Duration::from_millis(ms), 120);
            assert_eq!(after(0), from);
            assert_eq!(after(30), point(125.0, 25.0));
            assert_eq!(after(60), point(150.0, 0.0));
            assert_eq!(after(120), to);
            assert_eq!(after(900), to);
            assert_eq!(glide(from, to, Duration::ZERO, 0), to);
        }

        #[test]
        fn the_corner_is_one_point_past_the_pointer_in_every_scale() {
            // 100%, Windows a 150%, macOS a 2x e X11 a 2x.
            for (pointer, pixels_per_point, capture_scale, expected) in [
                (point(700.0, 400.0), 1.0, 1.0, pos2(701.0, 401.0)),
                (point(1500.0, 900.0), 1.5, 1.0, pos2(1001.0, 601.0)),
                (point(-1500.0, 900.0), 1.5, 1.0, pos2(-999.0, 601.0)),
                (point(700.0, 400.0), 2.0, 2.0, pos2(701.0, 401.0)),
            ] {
                assert_eq!(corner(pointer, pixels_per_point, capture_scale), expected);
            }
        }

        #[test]
        fn a_new_target_starts_from_where_the_arrow_is() {
            let mut cursor = Cursor::new(1.0, 60_000);
            let shown = |x| Place {
                tip: Some(point(x, 0.0)),
                hidden: false,
            };
            cursor.follow(shown(10.0));
            assert_eq!(cursor.tip, Some(point(10.0, 0.0)), "aparece no lugar");
            cursor.follow(shown(500.0));
            let tip = cursor.tip.unwrap();
            assert!((10.0..11.0).contains(&tip.x), "{tip:?}");
            cursor.follow(Place {
                hidden: true,
                ..shown(500.0)
            });
            assert_eq!(cursor.tip, None, "escondida na hora");
            cursor.follow(shown(500.0));
            assert_eq!(cursor.tip, Some(point(500.0, 0.0)), "volta no alvo");
        }

        #[test]
        fn reads_the_emergency_shortcut() {
            for combo in [
                keys::STOP_COMBO,
                "ctrl+alt+shift+f9",
                "cmd+pagedown",
                "f12",
                "alt+space",
            ] {
                let chord = keys::chord(combo).unwrap();
                assert!(hotkey(&chord).is_ok(), "{combo}");
            }
            assert!(hotkey(&keys::chord("ctrl+ç").unwrap()).is_err());
        }

        #[test]
        fn pressing_twice_stays_stopped() {
            let home = std::env::temp_dir().join(format!("deskgrip-{}", std::process::id()));
            std::fs::create_dir_all(&home).unwrap();
            let stop = Stop::new(&home);
            for _ in 0..2 {
                pressed(&stop);
                assert!(stop.is_set());
            }
            std::fs::remove_dir_all(&home).unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_window_nobody_waits_and_the_reason_is_told() {
        quit();
        run(Err("desligado".to_owned()));
        move_to(Point { x: 1.0, y: 1.0 });
        assert!(!available() && rest().is_none());
        let report = report();
        assert_eq!(report.matches("desligado").count(), 2, "{report}");
    }
}
