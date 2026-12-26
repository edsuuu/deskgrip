//! Os monitores ligados, na unidade do desktop de cada sistema.

use super::RealDesktop;
use crate::error::{Code, Error};
use crate::platform::{Monitor, Rect};

#[cfg(target_os = "macos")]
const MAX_DISPLAYS: usize = 16;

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
    // A automação do Windows falha se for aberta pela primeira vez em duas threads ao
    // mesmo tempo, e a janela do cursor também a abre. Aqui ainda não há janela. Noutra
    // thread porque a principal é do laço de janelas, que pede outro modo do COM. Se
    // falhar, a primeira `tree` tenta de novo e diz o erro.
    let _ = std::thread::spawn(|| xa11y::provider().is_ok()).join();
}

#[cfg(not(windows))]
pub fn prepare() {}

/// Cada monitor sem a barra de menus e o Dock, com o topo em zero como no resto do
/// desktop. Vazio fora da thread principal, que é a única que pode perguntar.
/// ponytail: lido ao abrir; mudar o Dock ou o monitor pede abrir o servidor de novo.
#[cfg(target_os = "macos")]
pub fn free_areas() -> Vec<Rect> {
    let Some(main) = objc2::MainThreadMarker::new() else {
        return Vec::new();
    };
    let screens = objc2_app_kit::NSScreen::screens(main);
    let Some(first) = screens.firstObject() else {
        return Vec::new();
    };
    // O AppKit conta de baixo para cima, a partir do pé do monitor principal.
    let height = first.frame().size.height;
    screens
        .iter()
        .map(|screen| {
            let free = screen.visibleFrame();
            Rect::new(
                free.origin.x,
                height - free.origin.y - free.size.height,
                free.size.width,
                free.size.height,
            )
        })
        .collect()
}

/// O principal primeiro, com o número que `screen` recebe em `monitor`.
pub fn list(desktop: &mut RealDesktop) -> Result<Vec<Monitor>, Error> {
    let mut monitors = read(desktop)?;
    if monitors.is_empty() {
        return Err(failed("nenhum monitor ligado"));
    }
    if !monitors.iter().any(|monitor| monitor.primary) {
        monitors[0].primary = true;
    }
    monitors.sort_by_key(|monitor| !monitor.primary);
    for (index, monitor) in monitors.iter_mut().enumerate() {
        monitor.index = index;
        monitor.name = if monitor.primary {
            "Principal".to_owned()
        } else {
            format!("Monitor {}", index + 1)
        };
    }
    Ok(monitors)
}

fn monitor(area: Rect, primary: bool, capture_scale: f64, ui_scale: f64) -> Monitor {
    Monitor {
        index: 0,
        name: String::new(),
        area,
        primary,
        capture_scale,
        ui_scale,
    }
}

#[cfg(target_os = "macos")]
fn read(_desktop: &mut RealDesktop) -> Result<Vec<Monitor>, Error> {
    use objc2_core_graphics::{
        CGDisplayBounds, CGDisplayCopyDisplayMode, CGDisplayMode, CGError, CGGetActiveDisplayList,
        CGMainDisplayID,
    };

    let mut displays = [0; MAX_DISPLAYS];
    let mut count = 0;
    // SAFETY: a lista tem o tamanho informado e os dois ponteiros vivem até o fim da chamada.
    let result =
        unsafe { CGGetActiveDisplayList(MAX_DISPLAYS as u32, displays.as_mut_ptr(), &mut count) };
    if result != CGError::Success {
        return Err(failed(format!("o sistema respondeu {}", result.0)));
    }
    let main = CGMainDisplayID();
    displays[..count as usize]
        .iter()
        .map(|display| {
            let bounds = CGDisplayBounds(*display);
            let mode =
                CGDisplayCopyDisplayMode(*display).ok_or_else(|| failed("sem modo de vídeo"))?;
            let pixels = CGDisplayMode::pixel_width(Some(&mode)) as f64;
            let points = CGDisplayMode::width(Some(&mode)) as f64;
            let scale = pixels / points.max(1.0);
            let area = Rect::new(
                bounds.origin.x,
                bounds.origin.y,
                bounds.size.width,
                bounds.size.height,
            );
            Ok(monitor(area, *display == main, scale, scale))
        })
        .collect()
}

#[cfg(windows)]
fn read(_desktop: &mut RealDesktop) -> Result<Vec<Monitor>, Error> {
    use windows::Win32::Foundation::{LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
    };
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;
    use windows::core::BOOL;

    /// SAFETY: `list` é o endereço do vetor abaixo, que vive durante a enumeração.
    unsafe extern "system" fn collect(
        handle: HMONITOR,
        _context: HDC,
        _area: *mut RECT,
        list: LPARAM,
    ) -> BOOL {
        let list = unsafe { &mut *(list.0 as *mut Vec<HMONITOR>) };
        list.push(handle);
        true.into()
    }

    let mut handles: Vec<HMONITOR> = Vec::new();
    let list = LPARAM(&raw mut handles as isize);
    // SAFETY: a chamada só volta depois de percorrer os monitores, com `handles` vivo.
    unsafe { EnumDisplayMonitors(None, None, Some(collect), list) }
        .ok()
        .map_err(failed)?;
    handles
        .into_iter()
        .map(|handle| {
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let (mut dpi, mut dpi_y) = (96, 96);
            // SAFETY: as estruturas vivem até o fim das chamadas e `cbSize` diz o tamanho delas.
            unsafe {
                GetMonitorInfoW(handle, &mut info).ok().map_err(failed)?;
                GetDpiForMonitor(handle, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y)
                    .map_err(failed)?;
            }
            let area = info.rcMonitor;
            Ok(monitor(
                Rect::new(
                    f64::from(area.left),
                    f64::from(area.top),
                    f64::from(area.right - area.left),
                    f64::from(area.bottom - area.top),
                ),
                info.dwFlags & MONITORINFOF_PRIMARY != 0,
                1.0,
                f64::from(dpi) / 96.0,
            ))
        })
        .collect()
}

#[cfg(target_os = "linux")]
fn read(desktop: &mut RealDesktop) -> Result<Vec<Monitor>, Error> {
    use super::session;
    use crate::platform::Display;
    use x11rb::protocol::randr::ConnectionExt;

    match session::display() {
        Display::X11 => {}
        Display::Wayland => return Ok(vec![monitor(wayland_area(desktop)?, true, 1.0, 1.0)]),
        _ => return Err(Error::new(Code::Unsupported, "esta sessão não tem tela")),
    }
    let (connection, root) = connect()?;
    let monitors = connection
        .randr_get_monitors(root, true)
        .map_err(failed)?
        .reply()
        .map_err(failed)?
        .monitors;
    let (scale, ui_scale) = scales(&connection);
    Ok(monitors
        .iter()
        .map(|found| {
            let area = Rect::new(
                f64::from(found.x) / scale,
                f64::from(found.y) / scale,
                f64::from(found.width) / scale,
                f64::from(found.height) / scale,
            );
            monitor(area, found.primary, scale, ui_scale)
        })
        .collect())
}

/// O tamanho da imagem que o portal entrega, que é a tela inteira. Com uma tela só o
/// compositor já diz, sem capturar nem perguntar à pessoa; com mais, só medindo.
/// ponytail: medida uma vez; trocar a resolução pede abrir o servidor de novo.
#[cfg(target_os = "linux")]
fn wayland_area(desktop: &mut RealDesktop) -> Result<Rect, Error> {
    if let Some(area) = desktop.wayland_area {
        return Ok(area);
    }
    let (width, height) = match super::wayland::only_output_size() {
        Some(size) => size,
        None => {
            let shot = xa11y::screenshot().map_err(super::translate)?;
            (shot.width, shot.height)
        }
    };
    let area = Rect::new(0.0, 0.0, f64::from(width), f64::from(height));
    desktop.wayland_area = Some(area);
    Ok(area)
}

#[cfg(target_os = "linux")]
pub fn connect() -> Result<(x11rb::rust_connection::RustConnection, u32), Error> {
    use x11rb::connection::Connection;

    let (connection, screen) = x11rb::connect(None).map_err(failed)?;
    let root = connection.setup().roots[screen].root;
    Ok((connection, root))
}

#[cfg(target_os = "linux")]
pub fn property(
    connection: &impl x11rb::connection::Connection,
    window: u32,
    name: &str,
) -> Result<x11rb::protocol::xproto::GetPropertyReply, Error> {
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};

    let atom = connection
        .intern_atom(false, name.as_bytes())
        .map_err(failed)?
        .reply()
        .map_err(failed)?
        .atom;
    connection
        .get_property(false, window, atom, AtomEnum::ANY, 0, 1024)
        .map_err(failed)?
        .reply()
        .map_err(failed)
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
