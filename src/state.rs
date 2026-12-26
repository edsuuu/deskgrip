//! Pasta de estado: guarda o registro, a marca de parada e a chave do HTTP.

use std::path::PathBuf;

use crate::error::{Code, Error};

/// Devolve a pasta de estado, criada com acesso só para a pessoa.
pub fn home() -> Result<PathBuf, Error> {
    let folder = locate().ok_or_else(|| {
        Error::new(
            Code::Platform,
            "não achei a pasta da pessoa; defina DESKGRIP_HOME",
        )
    })?;
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(&folder).map_err(|error| {
        Error::new(
            Code::Platform,
            format!("não consegui criar {}: {error}", folder.display()),
        )
    })?;
    Ok(folder)
}

fn locate() -> Option<PathBuf> {
    if let Some(folder) = variable("DESKGRIP_HOME") {
        return Some(folder);
    }
    if cfg!(windows) {
        return variable("LOCALAPPDATA").map(|folder| folder.join("deskgrip"));
    }
    if cfg!(target_os = "macos") {
        return variable("HOME").map(|folder| folder.join("Library/Application Support/deskgrip"));
    }
    variable("XDG_STATE_HOME")
        .or_else(|| variable("HOME").map(|folder| folder.join(".local/state")))
        .map(|folder| folder.join("deskgrip"))
}

fn variable(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}
