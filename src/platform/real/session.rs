//! O que esta sessão é e o que ela deixa fazer.

use crate::platform::{Capability, Display, Os, Permission, Session, Support};
use crate::tools::TOOLS;

pub fn read() -> Session {
    let display = display();
    Session {
        os: Os::current(),
        display,
        locked: is_locked(),
        // A detecção entra com janelas e sessão.
        blocker: None,
        permissions: permissions(),
        capabilities: TOOLS
            .iter()
            .map(|tool| {
                let (support, note) = match (tool.name, display) {
                    ("status", _) => (Support::Ok, ""),
                    (_, Display::None) => (Support::Unavailable, "esta sessão não tem tela"),
                    ("type", Display::Wayland) => (
                        Support::Partial,
                        "só o que o layout ativo tem; para o resto, `element` com `set_value`",
                    ),
                    _ => (Support::Ok, ""),
                };
                Capability {
                    tool: tool.name,
                    support,
                    note: note.to_owned(),
                }
            })
            .collect(),
    }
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

/// A leitura pelo `loginctl` entra com janelas e sessão.
#[cfg(target_os = "linux")]
fn is_locked() -> bool {
    false
}

/// Só pergunta se já foi liberado: nada aqui abre o pedido do sistema.
#[cfg(target_os = "macos")]
fn permissions() -> Vec<Permission> {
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
            how: how("Acessibilidade"),
        },
        Permission {
            name: "Gravação de Tela".to_owned(),
            granted: objc2_core_graphics::CGPreflightScreenCaptureAccess(),
            how: how("Gravação de Tela"),
        },
    ]
}

#[cfg(not(target_os = "macos"))]
fn permissions() -> Vec<Permission> {
    Vec::new()
}
