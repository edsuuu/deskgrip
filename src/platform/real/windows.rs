use std::rc::Rc;

use xa11y::AppExt;

#[cfg(not(windows))]
use super::place::Placer;
use super::{RealDesktop, translate};
use crate::error::{Code, Error};
#[cfg(not(windows))]
use crate::platform::Rect;
use crate::platform::{WindowAction, WindowInfo, find_window};

/// Quanto esperar o programa responder à acessibilidade.
#[cfg(windows)]
pub const ANSWER: std::time::Duration = std::time::Duration::from_secs(5);

/// Uma janela aberta, com o que é preciso para ler e agir nela.
pub struct Open {
    #[cfg(not(windows))]
    pub info: WindowInfo,
    pub app: Rc<xa11y::App>,
    pub element: xa11y::Element,
}

#[cfg(windows)]
pub use super::win32::list;

#[cfg(not(windows))]
pub fn list() -> Result<Vec<WindowInfo>, Error> {
    Ok(open()?.into_iter().map(|window| window.info).collect())
}

/// A janela pedida, deste aplicativo se ele vier; sem título, a que está em foco.
pub fn find(app: Option<&str>, wanted: Option<&str>) -> Result<Open, Error> {
    #[cfg(not(windows))]
    {
        let mut windows = open()?;
        let infos: Vec<WindowInfo> = windows.iter().map(|window| window.info.clone()).collect();
        Ok(windows.swap_remove(pick(&infos, app, wanted)?))
    }
    #[cfg(windows)]
    {
        let mut infos = list()?;
        let info = infos.swap_remove(pick(&infos, app, wanted)?);
        let app = xa11y::App::by_pid(info.pid, ANSWER).map_err(translate)?;
        let element = app
            .windows()
            .map_err(translate)?
            .into_iter()
            .find(|window| window.stable_id.as_ref() == Some(&info.id))
            .ok_or_else(|| {
                Error::new(
                    Code::Unsupported,
                    format!("`{}` não aparece na acessibilidade", info.title),
                )
            })?;
        Ok(Open {
            app: Rc::new(app),
            element,
        })
    }
}

fn pick(windows: &[WindowInfo], app: Option<&str>, wanted: Option<&str>) -> Result<usize, Error> {
    let app = app.map(str::to_lowercase).unwrap_or_default();
    let (places, infos): (Vec<usize>, Vec<WindowInfo>) = windows
        .iter()
        .cloned()
        .enumerate()
        .filter(|(_, window)| window.app.to_lowercase().contains(&app))
        .unzip();
    let chosen = match wanted {
        Some(wanted) => find_window(&infos, wanted)?,
        None => infos
            .iter()
            .position(|window| window.focused)
            .ok_or_else(|| Error::new(Code::NotFound, "nenhuma janela em foco"))?,
    };
    Ok(places[chosen])
}

#[cfg(not(windows))]
pub fn open() -> Result<Vec<Open>, Error> {
    let placer = Placer::new();
    let mut found = Vec::new();
    for app in xa11y::App::list().map_err(translate)? {
        // A janela do cursor é deste processo.
        if app.pid == Some(std::process::id()) {
            continue;
        }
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
                    bounds: placer.bounds(&element, placer.spot(&element)),
                    focused: app.is_foreground() && element.states.active,
                    minimized: element.states.minimized == Some(true),
                },
                app: Rc::clone(&app),
                element,
            });
        }
    }
    #[cfg(target_os = "linux")]
    complete(&mut found, &placer);
    #[cfg(target_os = "macos")]
    complete(&mut found);
    Ok(found)
}

/// A acessibilidade do macOS numera as janelas pela ordem, que muda a cada foco,
/// e às vezes não diz qual aplicativo tem o foco. As duas coisas vêm da lista do
/// sistema: o número da janela, e a janela comum mais à frente.
#[cfg(target_os = "macos")]
fn complete(windows: &mut [Open]) {
    let mut native = native_windows(false);
    for window in windows.iter_mut() {
        let info = &mut window.info;
        let same = |other: &Native| {
            other.pid == info.pid && other.layer == 0 && is_at(info.bounds, &other.area)
        };
        if let Some(index) = native.iter().position(same) {
            info.id = format!("{}:{}", info.pid, native.remove(index).number);
        }
    }
    if windows.iter().any(|window| window.info.focused) {
        return;
    }
    let Some((pid, area)) = front_window() else {
        return;
    };
    for window in windows {
        window.info.focused = window.info.pid == pid && is_at(window.info.bounds, &area);
    }
}

#[cfg(target_os = "macos")]
fn is_at(one: Option<Rect>, other: &Rect) -> bool {
    one.is_some_and(|one| (one.x - other.x).abs() < 1.0 && (one.y - other.y).abs() < 1.0)
}

/// O processo e o retângulo da janela mais à frente, sem contar menus e painéis
/// do sistema.
#[cfg(target_os = "macos")]
pub fn front_window() -> Option<(u32, Rect)> {
    native_windows(true)
        .into_iter()
        .find(|window| window.layer == 0)
        .map(|window| (window.pid, window.area))
}

/// Uma janela como o macOS a conhece, sem passar pela acessibilidade.
#[cfg(target_os = "macos")]
pub struct Native {
    pub owner: String,
    pub is_visible: bool,
    number: i64,
    layer: i64,
    pid: u32,
    area: Rect,
}

/// Da frente para trás. Sem `on_screen`, também as minimizadas.
#[cfg(target_os = "macos")]
pub fn native_windows(on_screen: bool) -> Vec<Native> {
    use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFString, CFType, CGRect};
    use objc2_core_graphics::{
        CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption,
    };

    let options = if on_screen {
        CGWindowListOption::OptionOnScreenOnly
    } else {
        CGWindowListOption::OptionAll
    } | CGWindowListOption::ExcludeDesktopElements;
    let Some(list) = CGWindowListCopyWindowInfo(options, 0) else {
        return Vec::new();
    };
    // SAFETY: o sistema documenta a lista como dicionários com chaves de texto.
    let list = unsafe { list.cast_unchecked::<CFDictionary<CFString, CFType>>() };
    let list: &CFArray<CFDictionary<CFString, CFType>> = list;
    let read = |window: &CFDictionary<CFString, CFType>| {
        let value = |name: &'static str| window.get(&CFString::from_static_str(name));
        let number = |name: &'static str| value(name)?.downcast::<CFNumber>().ok();
        let bounds = value("kCGWindowBounds")?.downcast::<CFDictionary>().ok()?;
        let mut area = CGRect::default();
        // SAFETY: `area` vive até o fim da chamada, que só escreve nela.
        if !unsafe { CGRectMakeWithDictionaryRepresentation(Some(&bounds), &mut area) } {
            return None;
        }
        Some(Native {
            owner: value("kCGWindowOwnerName")
                .and_then(|name| name.downcast::<CFString>().ok())
                .map(|name| name.to_string())
                .unwrap_or_default(),
            is_visible: number("kCGWindowAlpha")?.as_f64()? > 0.0,
            number: number("kCGWindowNumber")?.as_i64()?,
            layer: number("kCGWindowLayer")?.as_i64()?,
            pid: u32::try_from(number("kCGWindowOwnerPID")?.as_i64()?).ok()?,
            area: Rect::new(
                area.origin.x,
                area.origin.y,
                area.size.width,
                area.size.height,
            ),
        })
    };
    list.iter().filter_map(|window| read(&window)).collect()
}

/// Há programas que publicam a janela sem nome na árvore; no X11 o título está
/// na própria janela, e no Sway ele sabe.
#[cfg(target_os = "linux")]
fn complete(windows: &mut [Open], placer: &Placer) {
    use super::session;
    use crate::platform::{Display, Point};

    let is_nameless = |window: &Open| window.info.title.is_empty();
    if !windows.iter().any(is_nameless) {
        return;
    }
    if session::display() == Display::Wayland {
        let spots: Vec<_> = windows
            .iter()
            .map(|window| placer.spot(&window.element))
            .collect();
        for (window, title) in windows.iter_mut().zip(placer.titles(&spots)) {
            if is_nameless(window) {
                window.info.title = title.unwrap_or_default().to_owned();
            }
        }
        return;
    }
    // Sem a lista do gerenciador de janelas, a janela só fica sem título.
    let titles = x11_titles().unwrap_or_default();
    for window in windows.iter_mut().filter(|window| is_nameless(window)) {
        let center = window
            .info
            .bounds
            .map_or(Point { x: 0.0, y: 0.0 }, Rect::center);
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
    use super::monitors::{connect, failed, property, scales};
    use x11rb::protocol::xproto::ConnectionExt;

    let (connection, root) = connect()?;
    let (scale, _) = scales(&connection);
    let read = |window: u32, name: &str| property(&connection, window, name);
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

#[cfg(windows)]
pub fn act(_desktop: &mut RealDesktop, wanted: &str, action: WindowAction) -> Result<(), Error> {
    let windows = list()?;
    super::win32::act(&windows[find_window(&windows, wanted)?], action)
}

#[cfg(not(windows))]
pub fn act(desktop: &mut RealDesktop, wanted: &str, action: WindowAction) -> Result<(), Error> {
    let window = find(None, Some(wanted))?;
    #[cfg(target_os = "macos")]
    match action {
        WindowAction::Maximize => return fill(desktop, &window),
        WindowAction::Restore if !window.info.minimized => {
            if let Some(before) = desktop.before_maximize.remove(&window.info.id) {
                return place(&window.element, before);
            }
        }
        _ => {}
    }
    #[cfg(target_os = "linux")]
    let _ = desktop;
    let element = &window.element;
    match action {
        WindowAction::Focus => element.activate(),
        WindowAction::Move(to) => element.move_to(to.x as i32, to.y as i32),
        WindowAction::Resize(size) => element.resize_to(size.width as u32, size.height as u32),
        WindowAction::Minimize => element.minimize(),
        WindowAction::Maximize => element.maximize(),
        WindowAction::Restore => element.restore(),
        WindowAction::Close => element.close(),
    }
    .map_err(translate)
}

/// A acessibilidade do macOS não tem "maximizar": a janela vai para o canto da área
/// livre do monitor e cresce até o fim dela.
#[cfg(target_os = "macos")]
fn fill(desktop: &mut RealDesktop, window: &Open) -> Result<(), Error> {
    let bounds = window.info.bounds;
    let free = &desktop.free_areas;
    let area = free
        .iter()
        .find(|area| bounds.is_some_and(|bounds| area.contains(bounds.center())))
        .or(free.first())
        .copied()
        .ok_or_else(|| Error::new(Code::Platform, "o macOS não disse a área livre da tela"))?;
    if let Some(bounds) = bounds {
        desktop
            .before_maximize
            .entry(window.info.id.clone())
            .or_insert(bounds);
    }
    place(&window.element, area)
}

#[cfg(target_os = "macos")]
fn place(element: &xa11y::Element, area: Rect) -> Result<(), Error> {
    element
        .move_to(area.x as i32, area.y as i32)
        .and_then(|()| element.resize_to(area.width as u32, area.height as u32))
        .map_err(translate)
}

/// Pede para fechar cada janela do processo; `false` se não há nenhuma.
#[cfg(windows)]
pub fn close_all(pid: u32) -> Result<bool, Error> {
    let mut windows = list()?;
    windows.retain(|window| window.pid == pid);
    for window in &windows {
        super::win32::act(window, WindowAction::Close)?;
    }
    Ok(!windows.is_empty())
}

#[cfg(target_os = "linux")]
pub fn close_all(pid: u32) -> Result<bool, Error> {
    let mut windows = open()?;
    windows.retain(|window| window.info.pid == pid);
    for window in &windows {
        window.element.close().map_err(translate)?;
    }
    Ok(!windows.is_empty())
}
