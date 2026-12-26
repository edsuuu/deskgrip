//! `tree` e `element`: entram na etapa da árvore de acessibilidade.

use crate::error::Error;
use crate::tools::Output;

pub fn later(tool: &str) -> Result<Output, Error> {
    Err(Error::not_implemented(&format!("`{tool}`")))
}
