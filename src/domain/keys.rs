//! Nomes de tecla, atalhos e o corte do texto em pedaços.

use unicode_segmentation::UnicodeSegmentation;

use crate::error::Error;

/// Caracteres por chamada ao sistema: a parada só cabe entre dois pedaços, e tem
/// de chegar em até 200 ms. No Windows a `xa11y` espera uns 15 ms por caractere.
pub const TYPE_CHUNK: usize = if cfg!(windows) { 8 } else { 20 };

/// O atalho da parada de emergência, se quem instala não escolher outro.
pub const STOP_COMBO: &str = "ctrl+alt+shift+escape";

/// Outros nomes aceitos para a mesma tecla.
const ALIASES: [(&str, &str); 18] = [
    ("return", "enter"),
    ("esc", "escape"),
    ("del", "delete"),
    ("ins", "insert"),
    ("spacebar", "space"),
    ("arrowup", "up"),
    ("arrowdown", "down"),
    ("arrowleft", "left"),
    ("arrowright", "right"),
    ("pgup", "pageup"),
    ("page_up", "pageup"),
    ("pgdn", "pagedown"),
    ("pgdown", "pagedown"),
    ("page_down", "pagedown"),
    ("plus", "+"),
    ("minus", "-"),
    ("comma", ","),
    ("period", "."),
];
const NAMED: [&str; 15] = [
    "enter",
    "escape",
    "backspace",
    "tab",
    "space",
    "delete",
    "insert",
    "up",
    "down",
    "left",
    "right",
    "home",
    "end",
    "pageup",
    "pagedown",
];
const FUNCTION_KEYS: std::ops::RangeInclusive<u8> = 1..=24;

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

impl std::fmt::Display for Chord {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for held in &self.held {
            write!(formatter, "{held}+")?;
        }
        formatter.write_str(&self.key)
    }
}

/// O atalho de emergência escolhido. Uma letra sozinha pararia tudo a cada uso.
pub fn stop_chord(combo: &str) -> Result<Chord, Error> {
    let chord = chord(combo)?;
    let is_function = chord.key.len() > 1 && chord.key.starts_with('f');
    if modifier(&chord.key).is_ok() || (chord.held.is_empty() && !is_function) {
        return Err(Error::invalid(format!(
            "`{combo}` não serve de tecla de emergência; use uma modificadora e uma tecla, como {STOP_COMBO}, ou de f1 a f24"
        )));
    }
    Ok(chord)
}

/// `key` não aperta o atalho de emergência, nem com modificadora a mais.
pub fn refuse_stop(chord: &Chord, stop: &Chord) -> Result<(), Error> {
    if chord.key == stop.key && stop.held.iter().all(|held| chord.held.contains(held)) {
        return Err(Error::invalid(
            "este é o atalho da parada de emergência: só a pessoa o aperta",
        ));
    }
    Ok(())
}

/// Lê `ctrl+shift+t`, `cmd+a`, `enter` ou `f5`.
pub fn chord(combo: &str) -> Result<Chord, Error> {
    let combo = combo.trim();
    // A tecla `+` também separa: em `ctrl++` a última é a tecla.
    let (held, name) = match combo.strip_suffix("++") {
        Some(held) => (Some(held), "+"),
        None if combo == "+" => (None, combo),
        None => combo
            .rsplit_once('+')
            .map_or((None, combo), |(held, name)| (Some(held), name)),
    };
    let mut names = Vec::new();
    for name in held.into_iter().flat_map(|held| held.split('+')) {
        let name = modifier(name.trim())?;
        if !names.contains(&name) {
            names.push(name);
        }
    }
    Ok(Chord {
        held: names,
        key: key(name.trim())?,
    })
}

fn key(name: &str) -> Result<String, Error> {
    let lower = name.to_lowercase();
    let known = ALIASES
        .iter()
        .find(|(alias, _)| *alias == lower)
        .map_or(lower.as_str(), |(_, name)| *name);
    let is_function = known
        .strip_prefix('f')
        .and_then(|number| number.parse().ok())
        .is_some_and(|number| FUNCTION_KEYS.contains(&number));
    let mut characters = known.chars();
    let is_character =
        characters.next().is_some_and(|first| !first.is_control()) && characters.next().is_none();
    if is_function || is_character || NAMED.contains(&known) {
        return Ok(known.to_owned());
    }
    modifier(known).map_err(|_| {
        Error::invalid(format!(
            "a tecla `{name}` não existe; use um caractere, {}, f1 a f24 ou uma modificadora",
            NAMED.join(", ")
        ))
    })
}

/// O texto em pedaços de até `size` caracteres, sem partir grafema.
pub fn chunks(text: &str, size: usize) -> Vec<&str> {
    let mut pieces = Vec::new();
    let (mut start, mut count) = (0, 0);
    for (index, grapheme) in text.grapheme_indices(true) {
        let characters = grapheme.chars().count();
        if count > 0 && count + characters > size {
            pieces.push(&text[start..index]);
            (start, count) = (index, 0);
        }
        count += characters;
    }
    if start < text.len() {
        pieces.push(&text[start..]);
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::Code;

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

    #[test]
    fn reads_shortcuts() {
        for (combo, held, key) in [
            ("ctrl+shift+t", "ctrl shift", "t"),
            ("Cmd+A", "meta", "a"),
            ("super + Return", "meta", "enter"),
            ("option+pgdn", "alt", "pagedown"),
            ("ctrl+control+esc", "ctrl", "escape"),
            ("f5", "", "f5"),
            ("shift+F24", "shift", "f24"),
            ("ctrl++", "ctrl", "+"),
            ("+", "", "+"),
            ("f", "", "f"),
            ("ç", "", "ç"),
            ("win", "", "meta"),
        ] {
            let chord = chord(combo).unwrap_or_else(|error| panic!("{combo}: {error}"));
            assert_eq!(
                (chord.held.join(" ").as_str(), chord.key.as_str()),
                (held, key)
            );
        }
    }

    #[test]
    fn refuses_what_is_not_a_key() {
        for combo in ["", "entre", "f0", "f25", "ctrl+", "a+b", "+a"] {
            let error = chord(combo).expect_err(combo);
            assert_eq!(error.code, Code::InvalidArgument, "{combo}");
        }
    }

    #[test]
    fn the_emergency_shortcut_is_refused_with_any_extra_modifier() {
        let refused = |combo: &str, stop: &str| {
            refuse_stop(&chord(combo).unwrap(), &stop_chord(stop).unwrap()).is_err()
        };
        for combo in [
            "ctrl+alt+shift+esc",
            "Shift+Ctrl+Option+Escape",
            "cmd+ctrl+alt+shift+escape",
        ] {
            assert!(refused(combo, STOP_COMBO), "{combo}");
            assert!(!refused(combo, "ctrl+f9"), "{combo}");
        }
        assert!(refused("shift+f9", "f9") && !refused("escape", STOP_COMBO));
    }

    #[test]
    fn the_emergency_shortcut_needs_a_modifier_or_a_function_key() {
        assert_eq!(
            stop_chord("Ctrl+Alt+F9").unwrap().to_string(),
            "ctrl+alt+f9"
        );
        assert!(stop_chord("f12").is_ok());
        for combo in ["a", "f", "escape", "ctrl+shift", "nada"] {
            assert!(stop_chord(combo).is_err(), "{combo}");
        }
    }

    #[test]
    fn chunks_never_split_what_the_person_sees_as_one_character() {
        let family = "👨‍👩‍👧‍👦";
        let accent = "e\u{301}";
        let text = format!("{}{family}{accent}\r\nfim", "a".repeat(18));
        let pieces = chunks(&text, 20);
        assert_eq!(pieces.concat(), text);
        assert_eq!(pieces[0], "a".repeat(18));
        assert!(pieces[1].starts_with(family) && pieces[1].contains(accent));
        assert_eq!(chunks(family, 2), [family]);
        assert!(chunks("", 20).is_empty());
        assert_eq!(chunks(&"b".repeat(45), 20).len(), 3);
    }
}
