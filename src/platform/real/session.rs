//! O que esta sessão é e o que ela deixa fazer.

use crate::platform::{Capability, Display, Os, Permission, Session, Support};
use crate::tools::TOOLS;

pub fn read() -> Session {
    let display = display();
    Session {
        os: Os::current(),
        display,
        locked: is_locked(),
        blocker: blocker(display),
        permissions: permissions(display),
        capabilities: TOOLS
            .iter()
            .map(|tool| {
                let (support, note) = support(tool.name, display, has_sway());
                Capability {
                    tool: tool.name,
                    support,
                    note: note.to_owned(),
                }
            })
            .collect(),
    }
}

/// A tabela de `docs/arquitetura.md`, em Plataformas.
fn support(tool: &str, display: Display, has_sway: bool) -> (Support, &'static str) {
    match (tool, display) {
        ("status", _) => (Support::Ok, ""),
        (_, Display::None) => (Support::Unavailable, "esta sessão não tem tela"),
        (_, Display::Macos | Display::Windows | Display::X11) => (Support::Ok, ""),
        ("screen", _) => (
            Support::Partial,
            "um monitor só; o portal pode perguntar antes de capturar",
        ),
        ("type", _) => (
            Support::Partial,
            "só o que o layout ativo tem; para o resto, `element` com `set_value`",
        ),
        ("tree" | "element", _) if !has_sway => (
            Support::Partial,
            "o retângulo de cada elemento só é confiável no Sway",
        ),
        ("tree" | "element", _) => (
            Support::Partial,
            "programa em GTK 4, ou que desenha a própria moldura, vem sem retângulo",
        ),
        ("windows", _) if !has_sway => (
            Support::Unavailable,
            "no Wayland, só o Sway deixa mexer nas janelas",
        ),
        ("apps", _) if !has_sway => (Support::Partial, "`quit` só funciona no Sway"),
        ("move", _) => (
            Support::Partial,
            "a posição do ponteiro é a última enviada, não a lida",
        ),
        ("clipboard", _) => (
            Support::Partial,
            "só onde o compositor tem o protocolo `data-control`",
        ),
        _ => (Support::Ok, ""),
    }
}

pub fn has_sway() -> bool {
    cfg!(target_os = "linux") && std::env::var_os("SWAYSOCK").is_some()
}

#[cfg(target_os = "macos")]
pub fn display() -> Display {
    if objc2_core_graphics::CGSessionCopyCurrentDictionary().is_some() {
        Display::Macos
    } else {
        Display::None
    }
}

#[cfg(windows)]
pub fn display() -> Display {
    Display::Windows
}

/// Numa sessão Wayland há `DISPLAY` também, por causa do XWayland.
#[cfg(target_os = "linux")]
pub fn display() -> Display {
    let has = |name: &str| std::env::var_os(name).is_some_and(|value| !value.is_empty());
    if has("WAYLAND_DISPLAY") {
        Display::Wayland
    } else if has("DISPLAY") {
        Display::X11
    } else {
        Display::None
    }
}

#[cfg(target_os = "macos")]
fn is_locked() -> bool {
    use objc2_core_foundation::{CFBoolean, CFDictionary, CFString, CFType};

    objc2_core_graphics::CGSessionCopyCurrentDictionary().is_some_and(|session| {
        // SAFETY: o sistema documenta as chaves deste dicionário como texto.
        let session = unsafe { session.cast_unchecked::<CFString, CFType>() };
        let session: &CFDictionary<CFString, CFType> = session;
        session
            .get(&CFString::from_static_str("CGSSessionScreenIsLocked"))
            .and_then(|value| value.downcast::<CFBoolean>().ok())
            .is_some_and(|value| value.as_bool())
    })
}

/// Com a tela bloqueada, ou com o UAC na frente, a área que recebe a entrada é
/// de outro dono e não abre.
#[cfg(windows)]
fn is_locked() -> bool {
    use windows::Win32::System::StationsAndDesktops::{
        CloseDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS, OpenInputDesktop,
    };

    // SAFETY: a área aberta aqui é fechada logo em seguida e não sai da função.
    unsafe {
        match OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) {
            Ok(desktop) => {
                let _ = CloseDesktop(desktop);
                false
            }
            Err(_) => true,
        }
    }
}

/// Pelo `loginctl`, no máximo uma vez por segundo: cada ação pergunta. Sem
/// resposta, vale desbloqueada.
#[cfg(target_os = "linux")]
fn is_locked() -> bool {
    use std::sync::{Mutex, PoisonError};
    use std::time::{Duration, Instant};

    static LAST: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((read_at, locked)) = *last
        && read_at.elapsed() < Duration::from_secs(1)
    {
        return locked;
    }
    let session = std::env::var("XDG_SESSION_ID").unwrap_or_else(|_| "auto".to_owned());
    let locked = std::process::Command::new("loginctl")
        .args(["show-session", &session, "-p", "LockedHint", "--value"])
        .stdin(std::process::Stdio::null())
        .output()
        .is_ok_and(|output| output.stdout.trim_ascii() == b"yes");
    *last = Some((Instant::now(), locked));
    locked
}

/// O pedido de senha do sistema, pelo dono da janela.
#[cfg(target_os = "macos")]
fn blocker(_display: Display) -> Option<String> {
    super::windows::native_windows(true)
        .into_iter()
        .find(|window| {
            window.is_visible && ["SecurityAgent", "loginwindow"].contains(&window.owner.as_str())
        })
        .map(|window| window.owner)
}

/// O UAC troca a área de trabalho, e aí a tela já conta como bloqueada.
#[cfg(windows)]
fn blocker(_display: Display) -> Option<String> {
    None
}

/// O agente do polkit, pela classe da janela ativa. O embutido no GNOME Shell não
/// tem janela própria e não aparece.
#[cfg(target_os = "linux")]
fn blocker(display: Display) -> Option<String> {
    use super::monitors::{connect, property};

    if display != Display::X11 {
        return None;
    }
    let (connection, root) = connect().ok()?;
    let active = property(&connection, root, "_NET_ACTIVE_WINDOW")
        .ok()?
        .value32()?
        .next()?;
    let class = property(&connection, active, "WM_CLASS").ok()?.value;
    let class = String::from_utf8_lossy(&class).replace('\0', " ");
    let lower = class.to_lowercase();
    ["polkit", "policykit"]
        .iter()
        .any(|agent| lower.contains(agent))
        .then(|| class.trim().to_owned())
}

/// Se a tela mistura janelas transparentes. No X11 isso depende de um compositor,
/// que se anuncia numa seleção.
#[cfg(target_os = "linux")]
pub fn is_composited() -> bool {
    use x11rb::protocol::xproto::ConnectionExt;

    let owner = || {
        let (connection, screen) = x11rb::connect(None).ok()?;
        let name = format!("_NET_WM_CM_S{screen}");
        let atom = connection.intern_atom(false, name.as_bytes()).ok()?;
        let selection = atom.reply().ok()?.atom;
        let owner = connection.get_selection_owner(selection).ok()?;
        Some(owner.reply().ok()?.owner)
    };
    owner().is_some_and(|owner| owner != x11rb::NONE)
}

#[cfg(not(target_os = "linux"))]
pub fn is_composited() -> bool {
    true
}

/// Só pergunta se já foi liberado: nada aqui abre o pedido do sistema.
#[cfg(target_os = "macos")]
fn permissions(_display: Display) -> Vec<Permission> {
    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn AXIsProcessTrusted() -> u8;
    }

    let how = |panel: &str| {
        format!(
            "libere em Ajustes do Sistema > Privacidade e Segurança > {panel}, para o programa que abre o deskgrip, e abra-o de novo"
        )
    };
    vec![
        Permission {
            name: "Acessibilidade".to_owned(),
            // SAFETY: função sem argumentos, que só devolve um valor.
            granted: unsafe { AXIsProcessTrusted() } != 0,
            how: how("Controle do Dispositivo e Acesso a Dados (Acessibilidade, até o macOS 26)"),
        },
        Permission {
            name: "Gravação de Tela".to_owned(),
            granted: objc2_core_graphics::CGPreflightScreenCaptureAccess(),
            how: how("Gravação do Áudio do Sistema e da Tela"),
        },
    ]
}

#[cfg(windows)]
fn permissions(_display: Display) -> Vec<Permission> {
    Vec::new()
}

/// No X11 não há o que liberar. No Wayland, o teclado virtual do kernel e o
/// portal que captura; só confere, sem criar nem pedir nada.
#[cfg(target_os = "linux")]
fn permissions(display: Display) -> Vec<Permission> {
    if display != Display::Wayland {
        return Vec::new();
    }
    let uinput = std::fs::OpenOptions::new().write(true).open("/dev/uinput");
    let data = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|dirs| !dirs.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".to_owned());
    let has_portal = std::env::split_paths(&data).any(|dir| {
        dir.join("dbus-1/services/org.freedesktop.portal.Desktop.service")
            .exists()
    });
    vec![
        Permission {
            name: "Entrada (/dev/uinput)".to_owned(),
            granted: uinput.is_ok(),
            how: "dê à sua conta escrita em /dev/uinput, com uma regra do udev ou o grupo `input`, e entre de novo na sessão".to_owned(),
        },
        Permission {
            name: "Portal de captura".to_owned(),
            granted: has_portal,
            how: "instale o xdg-desktop-portal e o complemento do seu compositor, como o xdg-desktop-portal-wlr".to_owned(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_platform_table() {
        for tool in &TOOLS {
            for display in [Display::Macos, Display::Windows, Display::X11] {
                assert_eq!(support(tool.name, display, false), (Support::Ok, ""));
            }
            let (alone, note) = support(tool.name, Display::None, false);
            let works = tool.name == "status";
            assert_eq!(alone == Support::Ok, works, "{}", tool.name);
            assert_eq!(note.is_empty(), works, "{}", tool.name);
        }
        let wayland = |tool, has_sway| support(tool, Display::Wayland, has_sway).0;
        assert_eq!(wayland("windows", false), Support::Unavailable);
        assert_eq!(wayland("windows", true), Support::Ok);
        assert_eq!(wayland("apps", false), Support::Partial);
        for tool in ["screen", "move", "type", "clipboard", "tree", "element"] {
            assert_eq!(wayland(tool, true), Support::Partial, "{tool}");
        }
        assert_eq!(wayland("click", false), Support::Ok);
    }
}
