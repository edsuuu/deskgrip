//! Parada de emergência. O arquivo `STOP` vale para todos os servidores abertos.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::error::{Code, Error};

#[derive(Clone)]
pub struct Stop {
    file: PathBuf,
    /// Segura a parada enquanto o arquivo não existe, inclusive se ele não puder ser escrito.
    pending: Arc<AtomicBool>,
}

impl Stop {
    pub fn new(home: &Path) -> Self {
        Self {
            file: home.join("STOP"),
            pending: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Na dúvida, parado: se não der para ler a pasta, a resposta é `true`.
    pub fn is_set(&self) -> bool {
        self.pending.load(Ordering::SeqCst) || self.file.try_exists().unwrap_or(true)
    }

    /// Para tudo. Com a parada já ativa não muda nada.
    pub fn trigger(&self) -> Result<(), Error> {
        self.pending.store(true, Ordering::SeqCst);
        std::fs::write(&self.file, b"").map_err(|error| {
            Error::new(
                Code::Platform,
                format!("não consegui gravar a parada: {error}"),
            )
        })?;
        self.pending.store(false, Ordering::SeqCst);
        Ok(())
    }

    pub fn resume(&self) -> Result<(), Error> {
        if let Err(error) = std::fs::remove_file(&self.file)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            return Err(Error::new(
                Code::Platform,
                format!("não consegui retomar: {error}"),
            ));
        }
        self.pending.store(false, Ordering::SeqCst);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_stopped_when_the_file_cannot_be_written() {
        let stop = Stop::new(Path::new("/pasta/que/nao/existe"));
        assert!(!stop.is_set());
        assert!(stop.trigger().is_err());
        assert!(stop.is_set());
    }
}
