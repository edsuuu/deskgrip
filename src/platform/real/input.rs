use super::{RealDesktop, translate};
use crate::error::{Code, Error};
use crate::platform::{Button, Point};

fn simulator(desktop: &mut RealDesktop) -> Result<&xa11y::InputSim, Error> {
    if desktop.input.is_none() {
        desktop.input = Some(xa11y::input_sim().map_err(translate)?);
    }
    desktop
        .input
        .as_ref()
        .ok_or_else(|| Error::new(Code::Platform, "a entrada não abriu"))
}

fn native(point: Point) -> Result<xa11y::input::Point, Error> {
    xa11y::input::Point::try_from_f64(point.x, point.y).map_err(translate)
}

pub fn move_pointer(desktop: &mut RealDesktop, to: Point) -> Result<(), Error> {
    simulator(desktop)?
        .mouse()
        .move_to(native(to)?)
        .map_err(translate)?;
    desktop.last_sent = Some(to);
    Ok(())
}

pub fn click(
    desktop: &mut RealDesktop,
    at: Point,
    button: Button,
    count: u8,
    held: &[String],
) -> Result<(), Error> {
    let held = held
        .iter()
        .map(|name| modifier(name))
        .collect::<Result<Vec<_>, _>>()?;
    let options = xa11y::input::ClickOptions::new()
        .button(match button {
            Button::Left => xa11y::input::MouseButton::Left,
            Button::Right => xa11y::input::MouseButton::Right,
            Button::Middle => xa11y::input::MouseButton::Middle,
        })
        .count(u32::from(count))
        .held(held);
    simulator(desktop)?
        .mouse()
        .click_with(xa11y::input::ClickTarget::Point(native(at)?), options)
        .map_err(translate)?;
    desktop.last_sent = Some(at);
    Ok(())
}

/// Os nomes chegam normalizados por `domain/keys.rs`.
fn modifier(name: &str) -> Result<xa11y::input::Key, Error> {
    match name {
        "ctrl" => Ok(xa11y::input::Key::Ctrl),
        "shift" => Ok(xa11y::input::Key::Shift),
        "alt" => Ok(xa11y::input::Key::Alt),
        "meta" => Ok(xa11y::input::Key::Meta),
        _ => Err(Error::invalid(format!("`{name}` não é modificadora"))),
    }
}

#[cfg(target_os = "macos")]
pub fn pointer(_last_sent: Option<Point>) -> Result<Point, Error> {
    use objc2_core_graphics::CGEvent;

    let event = CGEvent::new(None)
        .ok_or_else(|| Error::new(Code::Platform, "o sistema não deu a posição do ponteiro"))?;
    let location = CGEvent::location(Some(&event));
    Ok(Point {
        x: location.x,
        y: location.y,
    })
}

#[cfg(windows)]
pub fn pointer(_last_sent: Option<Point>) -> Result<Point, Error> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

    let mut position = POINT::default();
    // SAFETY: `position` vive até o fim da chamada, que só escreve nela.
    unsafe { GetCursorPos(&mut position) }
        .map_err(|error| Error::new(Code::Platform, format!("posição do ponteiro: {error}")))?;
    Ok(Point {
        x: f64::from(position.x),
        y: f64::from(position.y),
    })
}

#[cfg(target_os = "linux")]
pub fn pointer(last_sent: Option<Point>) -> Result<Point, Error> {
    use super::{monitors, session};
    use crate::platform::Display;
    use x11rb::protocol::xproto::ConnectionExt;

    if session::display() == Display::Wayland {
        return last_sent.ok_or_else(|| {
            Error::new(
                Code::Unsupported,
                "o Wayland não diz onde o ponteiro está antes da primeira ação",
            )
        });
    }
    let (connection, root) = monitors::connect()?;
    let position = connection
        .query_pointer(root)
        .map_err(monitors::failed)?
        .reply()
        .map_err(monitors::failed)?;
    let (scale, _) = monitors::scales(&connection);
    Ok(Point {
        x: f64::from(position.root_x) / scale,
        y: f64::from(position.root_y) / scale,
    })
}
