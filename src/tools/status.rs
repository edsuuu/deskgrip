use crate::dispatch::Ctx;
use crate::error::Error;
use crate::platform::{Desktop, Display, Os, Support};
use crate::tools::{self, Output};

pub fn status(ctx: &mut Ctx) -> Result<Output, Error> {
    let stopped = ctx.stop.is_set();
    let (mut text, _) = report(ctx.desktop.as_mut(), stopped);
    text.push_str(&format!(
        "\nsó leitura: {}\nvista atual: {}",
        yes_or_no(ctx.options.read_only),
        ctx.describe_view()
            .unwrap_or_else(|error| error.to_string())
    ));
    Ok(text.into())
}

/// O estado da sessão em texto, e se ver e agir estão liberados.
pub fn report(desktop: &mut dyn Desktop, stopped: bool) -> (String, bool) {
    let session = desktop.session();
    let monitors = desktop.monitors();
    let works = |tool: &str| {
        session
            .capabilities
            .iter()
            .any(|capability| capability.tool == tool && capability.support != Support::Unavailable)
    };
    let ready = !stopped
        && !session.locked
        && session.blocker.is_none()
        && session
            .permissions
            .iter()
            .all(|permission| permission.granted)
        && monitors.as_ref().is_ok_and(|monitors| !monitors.is_empty())
        && works("screen")
        && works("click");

    let mut lines = vec![
        format!("deskgrip {}", env!("CARGO_PKG_VERSION")),
        format!(
            "sistema: {} · sessão: {}",
            match session.os {
                Os::Macos => "macos",
                Os::Windows => "windows",
                Os::Linux => "linux",
            },
            match session.display {
                Display::Macos => "macos",
                Display::Windows => "windows",
                Display::X11 => "x11",
                Display::Wayland => "wayland",
                Display::None => "sem tela",
            }
        ),
        format!("tela bloqueada: {}", yes_or_no(session.locked)),
        format!(
            "pedido de senha na frente: {}",
            session.blocker.as_deref().unwrap_or("não")
        ),
        format!(
            "parada de emergência: {}",
            if stopped {
                "ativa; retome com `deskgrip resume`"
            } else {
                "não"
            }
        ),
        "permissões:".to_owned(),
    ];
    if session.permissions.is_empty() {
        lines.push("  nenhuma a pedir".to_owned());
    }
    lines.extend(session.permissions.iter().map(|permission| {
        if permission.granted {
            format!("  {}: liberada", permission.name)
        } else {
            format!("  {}: falta; {}", permission.name, permission.how)
        }
    }));
    lines.push("monitores:".to_owned());
    match monitors {
        Ok(monitors) => lines.extend(monitors.iter().map(|monitor| {
            format!(
                "  {}{} {} · {},{} {}x{} · captura {}x · interface {}x",
                monitor.index,
                if monitor.primary { " (principal)" } else { "" },
                monitor.name,
                monitor.area.x,
                monitor.area.y,
                monitor.area.width,
                monitor.area.height,
                monitor.capture_scale,
                monitor.ui_scale
            )
        })),
        Err(error) => lines.push(format!("  {error}")),
    }
    lines.push("ferramentas:".to_owned());
    lines.extend(session.capabilities.iter().map(|capability| {
        if !tools::READY.contains(&capability.tool) {
            return format!("  {}: ainda não existe nesta versão", capability.tool);
        }
        let support = match capability.support {
            Support::Ok => "ok",
            Support::Partial => "parcial",
            Support::Unavailable => "indisponível",
        };
        if capability.note.is_empty() {
            format!("  {}: {support}", capability.tool)
        } else {
            format!("  {}: {support}; {}", capability.tool, capability.note)
        }
    }));
    (lines.join("\n"), ready)
}

fn yes_or_no(value: bool) -> &'static str {
    if value { "sim" } else { "não" }
}
