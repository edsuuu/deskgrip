use crate::error::Error;
use crate::platform::WindowInfo;

pub fn list() -> Result<Vec<WindowInfo>, Error> {
    Err(Error::not_implemented("listar janelas"))
}

pub fn act() -> Result<(), Error> {
    Err(Error::not_implemented("agir numa janela"))
}
