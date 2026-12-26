//! Nomes de tecla. O atalho completo e o corte do texto entram com `key` e `type`.

use crate::error::Error;

/// Atalho com os nomes já normalizados.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chord {
    pub held: Vec<String>,
    pub key: String,
}

/// Modificadora no nome que o resto do projeto usa: `ctrl`, `shift`, `alt` ou `meta`.
pub fn modifier(name: &str) -> Result<String, Error> {
    let normalized = match name.to_lowercase().as_str() {
        "ctrl" | "control" => "ctrl",
        "shift" => "shift",
        "alt" | "option" => "alt",
        "meta" | "cmd" | "command" | "super" | "win" => "meta",
        _ => {
            return Err(Error::invalid(format!(
                "`{name}` não é modificadora; use ctrl, shift, alt ou cmd"
            )));
        }
    };
    Ok(normalized.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifiers_have_one_name_each() {
        for (name, expected) in [
            ("Ctrl", "ctrl"),
            ("option", "alt"),
            ("cmd", "meta"),
            ("WIN", "meta"),
        ] {
            assert_eq!(modifier(name).unwrap(), expected);
        }
        assert!(modifier("enter").is_err());
    }
}
