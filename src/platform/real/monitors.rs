//! O monitor principal. A lista completa entra com a escolha de monitor.

use crate::error::{Code, Error};
use crate::platform::{Monitor, Rect};

pub fn failed(error: impl std::fmt::Display) -> Error {
    Error::new(Code::Platform, format!("monitores: {error}"))
}

/// Pede ao Windows coordenadas em pixel físico, antes de qualquer leitura.
#[cfg(windows)]
pub fn prepare() {
    use windows::Win32::UI::HiDpi::{
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
    };

    // SAFETY: só recebe uma constante. Falha se já estiver definido, e aí nada muda.
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

#[cfg(not(windows))]
pub fn prepare() {}

#[cfg(target_os = "macos")]
pub fn list() -> Result<Vec<Monitor>, Error> {
    use objc2_core_graphics::{
        CGDisplayBounds, CGDisplayCopyDisplayMode, CGDisplayMode, CGMainDisplayID,
    };

    let display = CGMainDisplayID();
    let bounds = CGDisplayBounds(display);
    if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 {
        return Err(failed("nenhum monitor ligado"));
    }
    let mode = CGDisplayCopyDisplayMode(display).ok_or_else(|| failed("sem modo de vídeo"))?;
    let pixels = CGDisplayMode::pixel_width(Some(&mode)) as f64;
    let points = CGDisplayMode::width(Some(&mode)) as f64;
    let scale = pixels / points.max(1.0);
    Ok(vec![Monitor {
        index: 0,
        name: "Principal".to_owned(),
        area: Rect::new(
            bounds.origin.x,
            bounds.origin.y,
            bounds.size.width,
            bounds.size.height,
        ),
        primary: true,
        capture_scale: scale,
        ui_scale: scale,
    }])
}

#[cfg(windows)]
pub fn list() -> Result<Vec<Monitor>, Error> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint,
    };
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};

    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let (mut dpi, mut dpi_y) = (96, 96);
    // SAFETY: as estruturas vivem até o fim das chamadas e `cbSize` diz o tamanho delas.
    unsafe {
        let monitor = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
        GetMonitorInfoW(monitor, &mut info).ok().map_err(failed)?;
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y).map_err(failed)?;
    }
    let area = info.rcMonitor;
    Ok(vec![Monitor {
        index: 0,
        name: "Principal".to_owned(),
        area: Rect::new(
            f64::from(area.left),
            f64::from(area.top),
            f64::from(area.right - area.left),
            f64::from(area.bottom - area.top),
        ),
        primary: true,
        capture_scale: 1.0,
        ui_scale: f64::from(dpi) / 96.0,
    }])
}

#[cfg(target_os = "linux")]
pub fn list() -> Result<Vec<Monitor>, Error> {
    use super::session;
    use crate::platform::Display;
    use x11rb::protocol::randr::ConnectionExt;

    match session::display() {
        Display::X11 => {}
        Display::Wayland => return Err(Error::not_implemented("o monitor no Wayland")),
        _ => return Err(Error::new(Code::Unsupported, "esta sessão não tem tela")),
    }
    let (connection, root) = connect()?;
    let monitors = connection
        .randr_get_monitors(root, true)
        .map_err(failed)?
        .reply()
        .map_err(failed)?
        .monitors;
    let main = monitors
        .iter()
        .find(|monitor| monitor.primary)
        .or_else(|| monitors.first())
        .ok_or_else(|| failed("nenhum monitor ligado"))?;
    let (scale, ui_scale) = scales(&connection);
    Ok(vec![Monitor {
        index: 0,
        name: "Principal".to_owned(),
        area: Rect::new(
            f64::from(main.x) / scale,
            f64::from(main.y) / scale,
            f64::from(main.width) / scale,
            f64::from(main.height) / scale,
        ),
        primary: true,
        capture_scale: scale,
        ui_scale,
    }])
}

#[cfg(target_os = "linux")]
pub fn connect() -> Result<(x11rb::rust_connection::RustConnection, u32), Error> {
    use x11rb::connection::Connection;

    let (connection, screen) = x11rb::connect(None).map_err(failed)?;
    let root = connection.setup().roots[screen].root;
    Ok((connection, root))
}

/// Escala das coordenadas e da interface, pelo `Xft.dpi`. A `xa11y` só converte
/// coordenada quando a escala é inteira, de 1 a 8, com folga de 0,05.
#[cfg(target_os = "linux")]
pub fn scales(connection: &impl x11rb::connection::Connection) -> (f64, f64) {
    let ui_scale = x11rb::resource_manager::new_from_resource_manager(connection)
        .ok()
        .flatten()
        .and_then(|resources| {
            resources
                .get_string("Xft.dpi", "")?
                .trim()
                .parse::<f64>()
                .ok()
        })
        .filter(|dpi| dpi.is_finite() && *dpi > 0.0)
        .map_or(1.0, |dpi| dpi / 96.0);
    let nearest = ui_scale.round();
    if (ui_scale - nearest).abs() <= 0.05 && (1.0..=8.0).contains(&nearest) {
        (nearest, ui_scale)
    } else {
        (1.0, ui_scale)
    }
}
