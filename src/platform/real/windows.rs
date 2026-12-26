use std::rc::Rc;

use xa11y::AppExt;

use super::{rect, translate};
use crate::error::Error;
use crate::platform::{Rect, WindowInfo};

/// Uma janela aberta, com o que é preciso para ler e agir nela.
pub struct Open {
    pub info: WindowInfo,
    pub app: Rc<xa11y::App>,
    pub element: xa11y::Element,
}

pub fn list() -> Result<Vec<WindowInfo>, Error> {
    Ok(open()?.into_iter().map(|window| window.info).collect())
}

pub fn open() -> Result<Vec<Open>, Error> {
    let mut found = Vec::new();
    for app in xa11y::App::list().map_err(translate)? {
        // Um programa que não responde não esconde as janelas dos outros.
        let Ok(windows) = app.windows() else {
            continue;
        };
        let app = Rc::new(app);
        for (index, element) in windows.into_iter().enumerate() {
            let pid = app.pid.unwrap_or_default();
            let place = element.stable_id.clone().unwrap_or(index.to_string());
            found.push(Open {
                info: WindowInfo {
                    id: format!("{pid}:{place}"),
                    app: app.name.clone(),
                    pid,
                    title: element.name.clone().unwrap_or_default(),
                    bounds: element.bounds.map_or(Rect::new(0.0, 0.0, 0.0, 0.0), rect),
                    focused: app.is_foreground() && element.states.active,
                    minimized: element.states.minimized == Some(true),
                },
                app: Rc::clone(&app),
                element,
            });
        }
    }
    complete(&mut found);
    Ok(found)
}

#[cfg(windows)]
fn complete(_windows: &mut [Open]) {}

/// O macOS às vezes não diz qual aplicativo tem o foco. Aí vale a janela comum
/// mais à frente.
#[cfg(target_os = "macos")]
fn complete(windows: &mut [Open]) {
    if windows.iter().any(|window| window.info.focused) {
        return;
    }
    let Some((pid, area)) = front_window() else {
        return;
    };
    for window in windows {
        window.info.focused = window.info.pid == pid
            && (window.info.bounds.x - area.x).abs() < 1.0
            && (window.info.bounds.y - area.y).abs() < 1.0;
    }
}

/// O processo e o retângulo da janela mais à frente, sem contar menus e painéis
/// do sistema.
#[cfg(target_os = "macos")]
fn front_window() -> Option<(u32, Rect)> {
    use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFString, CFType, CGRect};
    use objc2_core_graphics::{
        CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption,
    };

    let options =
        CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
    let list = CGWindowListCopyWindowInfo(options, 0)?;
    // SAFETY: o sistema documenta a lista como dicionários com chaves de texto.
    let list = unsafe { list.cast_unchecked::<CFDictionary<CFString, CFType>>() };
    let list: &CFArray<CFDictionary<CFString, CFType>> = list;
    for window in list {
        let value = |name: &'static str| window.get(&CFString::from_static_str(name));
        let number = |name: &'static str| value(name)?.downcast::<CFNumber>().ok()?.as_i64();
        if number("kCGWindowLayer") != Some(0) {
            continue;
        }
        let bounds = value("kCGWindowBounds")?.downcast::<CFDictionary>().ok()?;
        let mut area = CGRect::default();
        // SAFETY: `area` vive até o fim da chamada, que só escreve nela.
        if !unsafe { CGRectMakeWithDictionaryRepresentation(Some(&bounds), &mut area) } {
            return None;
        }
        let pid = u32::try_from(number("kCGWindowOwnerPID")?).ok()?;
        return Some((
            pid,
            Rect::new(
                area.origin.x,
                area.origin.y,
                area.size.width,
                area.size.height,
            ),
        ));
    }
    None
}

/// Há programas que publicam a janela sem nome na árvore; no X11 o título está
/// na própria janela.
#[cfg(target_os = "linux")]
fn complete(windows: &mut [Open]) {
    use super::session;
    use crate::platform::Display;

    let is_nameless = |window: &Open| window.info.title.is_empty();
    if session::display() != Display::X11 || !windows.iter().any(is_nameless) {
        return;
    }
    // Sem a lista do gerenciador de janelas, a janela só fica sem título.
    let titles = x11_titles().unwrap_or_default();
    for window in windows.iter_mut().filter(|window| is_nameless(window)) {
        let center = window.info.bounds.center();
        let distance = |area: &Rect| {
            let other = area.center();
            (other.x - center.x).hypot(other.y - center.y)
        };
        let closest = titles
            .iter()
            .filter(|(pid, ..)| *pid == window.info.pid)
            .min_by(|(_, one, _), (_, other, _)| distance(one).total_cmp(&distance(other)));
        if let Some((.., title)) = closest {
            window.info.title.clone_from(title);
        }
    }
}

/// Processo, retângulo e título de cada janela que o gerenciador conhece.
#[cfg(target_os = "linux")]
fn x11_titles() -> Result<Vec<(u32, Rect, String)>, Error> {
    use super::monitors::{connect, failed, scales};
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};

    let (connection, root) = connect()?;
    let (scale, _) = scales(&connection);
    let read = |window: u32, name: &str| {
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
    };
    let clients: Vec<u32> = read(root, "_NET_CLIENT_LIST")?
        .value32()
        .map(Iterator::collect)
        .unwrap_or_default();
    let mut found = Vec::new();
    for client in clients {
        // A janela pode fechar no meio da leitura.
        let (Ok(pid), Ok(title)) = (read(client, "_NET_WM_PID"), read(client, "_NET_WM_NAME"))
        else {
            continue;
        };
        let geometry = connection.get_geometry(client).map_err(failed)?.reply();
        let place = connection
            .translate_coordinates(client, root, 0, 0)
            .map_err(failed)?
            .reply();
        let (Ok(geometry), Ok(place)) = (geometry, place) else {
            continue;
        };
        let Some(pid) = pid.value32().and_then(|mut values| values.next()) else {
            continue;
        };
        let area = Rect::new(
            f64::from(place.dst_x) / scale,
            f64::from(place.dst_y) / scale,
            f64::from(geometry.width) / scale,
            f64::from(geometry.height) / scale,
        );
        found.push((
            pid,
            area,
            String::from_utf8_lossy(&title.value).into_owned(),
        ));
    }
    Ok(found)
}

pub fn act() -> Result<(), Error> {
    Err(Error::not_implemented("agir numa janela"))
}
