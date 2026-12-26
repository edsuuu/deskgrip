use arboard::Clipboard;

use super::RealDesktop;
use crate::error::{Code, Error};

/// Vazio quando não há texto, mesmo que haja imagem ou arquivo.
pub fn read(desktop: &mut RealDesktop) -> Result<String, Error> {
    match open(desktop)?.get_text() {
        Err(arboard::Error::ContentNotAvailable) => Ok(String::new()),
        read => read.map_err(failed),
    }
}

pub fn write(desktop: &mut RealDesktop, text: &str) -> Result<(), Error> {
    open(desktop)?.set_text(text).map_err(failed)
}

/// Fica aberta: no X11 o texto copiado é de quem copiou, e some se ele fechar.
fn open(desktop: &mut RealDesktop) -> Result<&mut Clipboard, Error> {
    if desktop.clipboard.is_none() {
        desktop.clipboard = Some(Clipboard::new().map_err(failed)?);
    }
    desktop
        .clipboard
        .as_mut()
        .ok_or_else(|| failed(arboard::Error::ClipboardNotSupported))
}

fn failed(error: arboard::Error) -> Error {
    let code = match error {
        arboard::Error::ClipboardNotSupported => Code::Unsupported,
        _ => Code::Platform,
    };
    Error::new(code, format!("área de transferência: {error}"))
}
