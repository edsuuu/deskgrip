//! HTTP local com chave. Por enquanto só o esqueleto.

use crate::error::Error;

pub fn serve(_address: &str) -> Result<(), Error> {
    Err(Error::not_implemented("o servidor HTTP"))
}
