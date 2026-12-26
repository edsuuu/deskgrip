use crate::error::Error;
use crate::platform::AppInfo;

pub fn list() -> Result<Vec<AppInfo>, Error> {
    Err(Error::not_implemented("listar aplicativos"))
}

pub fn open() -> Result<AppInfo, Error> {
    Err(Error::not_implemented("abrir um aplicativo"))
}

pub fn quit() -> Result<(), Error> {
    Err(Error::not_implemented("encerrar um aplicativo"))
}
