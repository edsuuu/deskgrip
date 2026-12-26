use super::{RealDesktop, translate};
use crate::error::{Code, Error};
use crate::platform::{Button, Chord, Point};
use xa11y::input::{Key, MouseButton, ScrollDelta};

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
        .button(native_button(button))
        .count(u32::from(count))
        .held(held);
    let at_native = native(at)?;
    desktop.holding = true;
    simulator(desktop)?
        .mouse()
        .click_with(xa11y::input::ClickTarget::Point(at_native), options)
        .map_err(translate)?;
    desktop.holding = false;
    desktop.last_sent = Some(at);
    Ok(())
}

pub fn button_down(desktop: &mut RealDesktop, button: Button) -> Result<(), Error> {
    // Antes de apertar: se a chamada falhar no meio, `release_all` ainda solta.
    desktop.down = Some(button);
    simulator(desktop)?
        .mouse()
        .down(native_button(button))
        .map_err(translate)
}

pub fn button_up(desktop: &mut RealDesktop, button: Button) -> Result<(), Error> {
    simulator(desktop)?
        .mouse()
        .up(native_button(button))
        .map_err(translate)?;
    desktop.down = None;
    Ok(())
}

/// Uma linha é um passo da roda; quantas linhas de texto ele anda é de cada programa.
pub fn scroll(desktop: &mut RealDesktop, at: Point, dx: f64, dy: f64) -> Result<(), Error> {
    let target = native(at)?;
    simulator(desktop)?
        .mouse()
        .scroll(target, ScrollDelta::new(dx as i32, dy as i32))
        .map_err(translate)?;
    desktop.last_sent = Some(at);
    Ok(())
}

pub fn type_text(desktop: &mut RealDesktop, text: &str) -> Result<(), Error> {
    let sent = simulator(desktop)?.keyboard().type_text(text);
    // A `xa11y` confere o pedaço inteiro antes da primeira tecla: aqui nada saiu.
    #[cfg(target_os = "linux")]
    if matches!(sent, Err(xa11y::Error::Unsupported { .. }))
        && super::session::display() == crate::platform::Display::X11
    {
        return remapped::type_text(text);
    }
    sent.map_err(|error| {
        let error = translate(error);
        if error.code != Code::Unsupported {
            return error;
        }
        Error::new(
            error.code,
            format!(
                "{}; o que o teclado não tem entra por `element` com `set_value`",
                error.message
            ),
        )
    })
}

pub fn key(desktop: &mut RealDesktop, chord: &Chord) -> Result<(), Error> {
    let held = chord
        .held
        .iter()
        .map(|name| modifier(name))
        .collect::<Result<Vec<_>, _>>()?;
    let key = named_key(&chord.key)?;
    desktop.holding = true;
    simulator(desktop)?
        .keyboard()
        .chord(key, &held)
        .map_err(translate)?;
    desktop.holding = false;
    Ok(())
}

/// Só solta o que este servidor pode ter deixado apertado: a pessoa pode estar
/// segurando uma modificadora dela.
pub fn release_all(desktop: &mut RealDesktop) {
    let Some(simulator) = &desktop.input else {
        return;
    };
    // Não há o que fazer se soltar falhar, e o erro que trouxe aqui vale mais.
    if let Some(button) = desktop.down.take() {
        let _ = simulator.mouse().up(native_button(button));
    }
    if std::mem::take(&mut desktop.holding) {
        for key in [Key::Ctrl, Key::Shift, Key::Alt, Key::Meta] {
            let _ = simulator.keyboard().up(key);
        }
    }
}

fn native_button(button: Button) -> MouseButton {
    match button {
        Button::Left => MouseButton::Left,
        Button::Right => MouseButton::Right,
        Button::Middle => MouseButton::Middle,
    }
}

/// Os nomes chegam normalizados por `domain/keys.rs`.
fn modifier(name: &str) -> Result<Key, Error> {
    match name {
        "ctrl" => Ok(Key::Ctrl),
        "shift" => Ok(Key::Shift),
        "alt" => Ok(Key::Alt),
        "meta" => Ok(Key::Meta),
        _ => Err(Error::invalid(format!("`{name}` não é modificadora"))),
    }
}

fn named_key(name: &str) -> Result<Key, Error> {
    let key = match name {
        "enter" => Key::Enter,
        "escape" => Key::Escape,
        "backspace" => Key::Backspace,
        "tab" => Key::Tab,
        "space" => Key::Space,
        "delete" => Key::Delete,
        "insert" => Key::Insert,
        "up" => Key::ArrowUp,
        "down" => Key::ArrowDown,
        "left" => Key::ArrowLeft,
        "right" => Key::ArrowRight,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        _ => {
            let mut characters = name.chars();
            return match (characters.next(), characters.as_str()) {
                (Some(character), "") => Ok(Key::Char(character)),
                (Some('f'), number) if number.parse::<u8>().is_ok() => {
                    Ok(Key::F(number.parse().unwrap_or_default()))
                }
                _ => modifier(name),
            };
        }
    };
    Ok(key)
}

/// Texto que o layout do X11 não tem: cada caractere ganha por um instante uma
/// tecla vazia do mapa, que volta a ficar vazia no fim, também no erro.
#[cfg(target_os = "linux")]
mod remapped {
    use std::time::Duration;

    use x11rb::protocol::xproto::{ConnectionExt, KEY_PRESS_EVENT, KEY_RELEASE_EVENT};
    use x11rb::protocol::xtest::ConnectionExt as _;
    use x11rb::rust_connection::RustConnection;

    use super::super::monitors;
    use crate::error::{Code, Error};

    /// Tempo para os programas relerem o mapa antes das teclas, e para lerem as
    /// teclas antes de o mapa voltar.
    const SETTLE: Duration = Duration::from_millis(60);

    /// Teclas emprestadas, devolvidas no `Drop`.
    struct Borrowed<'a> {
        connection: &'a RustConnection,
        codes: &'a [u8],
        levels: u8,
    }

    impl Borrowed<'_> {
        fn assign(&self, code: u8, keysym: u32) -> Result<(), Error> {
            self.connection
                .change_keyboard_mapping(
                    1,
                    code,
                    self.levels,
                    &vec![keysym; usize::from(self.levels)],
                )
                .map_err(failed)?
                .check()
                .map_err(failed)
        }
    }

    impl Drop for Borrowed<'_> {
        fn drop(&mut self) {
            std::thread::sleep(SETTLE);
            for code in self.codes {
                // Um por um: a falha de um não impede a volta dos outros.
                let _ = self.assign(*code, 0);
            }
        }
    }

    pub fn type_text(text: &str) -> Result<(), Error> {
        let keysyms = text.chars().map(keysym).collect::<Result<Vec<_>, _>>()?;
        let (connection, root) = monitors::connect()?;
        let (free, levels) = free_codes(&connection)?;
        let mut rest = keysyms.as_slice();
        while !rest.is_empty() {
            let mut distinct: Vec<u32> = Vec::new();
            let mut taken = 0;
            for keysym in rest {
                if !distinct.contains(keysym) {
                    if distinct.len() == free.len() {
                        break;
                    }
                    distinct.push(*keysym);
                }
                taken += 1;
            }
            let borrowed = Borrowed {
                connection: &connection,
                codes: &free[..distinct.len()],
                levels,
            };
            for (code, keysym) in borrowed.codes.iter().zip(&distinct) {
                borrowed.assign(*code, *keysym)?;
            }
            std::thread::sleep(SETTLE);
            for keysym in &rest[..taken] {
                let index = distinct.iter().position(|known| known == keysym);
                let code = free[index.unwrap_or_default()];
                for kind in [KEY_PRESS_EVENT, KEY_RELEASE_EVENT] {
                    connection
                        .xtest_fake_input(kind, code, 0, root, 0, 0, 0)
                        .map_err(failed)?
                        .check()
                        .map_err(failed)?;
                }
            }
            rest = &rest[taken..];
        }
        Ok(())
    }

    /// As teclas sem nenhum símbolo, e quantos símbolos cada tecla tem.
    fn free_codes(connection: &RustConnection) -> Result<(Vec<u8>, u8), Error> {
        use x11rb::connection::Connection;

        let setup = connection.setup();
        let (first, last) = (setup.min_keycode, setup.max_keycode);
        let mapping = connection
            .get_keyboard_mapping(first, last - first + 1)
            .map_err(failed)?
            .reply()
            .map_err(failed)?;
        let levels = mapping.keysyms_per_keycode;
        let free: Vec<u8> = (first..=last)
            .zip(mapping.keysyms.chunks(usize::from(levels)))
            .filter(|(_, keysyms)| keysyms.iter().all(|keysym| *keysym == 0))
            .map(|(code, _)| code)
            .collect();
        if free.is_empty() {
            return Err(Error::new(
                Code::Unsupported,
                "o layout não tem este texto nem tecla vazia para emprestar; use `element` com `set_value`",
            ));
        }
        Ok((free, levels))
    }

    /// O número do caractere no X11: o próprio código até o Latin-1, e o de
    /// Unicode daí em diante.
    fn keysym(character: char) -> Result<u32, Error> {
        match character {
            '\n' => Ok(0xFF0D),
            '\t' => Ok(0xFF09),
            ' '..='~' | '\u{A0}'..='\u{FF}' => Ok(character.into()),
            _ if character.is_control() => Err(Error::new(
                Code::Unsupported,
                "o texto tem um caractere de controle que não é tecla",
            )),
            _ => Ok(0x0100_0000 | u32::from(character)),
        }
    }

    fn failed(error: impl std::fmt::Display) -> Error {
        Error::new(Code::Platform, format!("teclado do X11: {error}"))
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
