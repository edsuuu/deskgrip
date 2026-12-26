//! `windows`, `apps` e `clipboard`: entram na etapa de janelas e aplicativos.

use crate::error::Error;
use crate::tools::Output;

pub fn later(tool: &str) -> Result<Output, Error> {
    Err(Error::not_implemented(&format!("`{tool}`")))
}
