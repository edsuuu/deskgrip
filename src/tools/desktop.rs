//! `windows`, `apps` e `clipboard`.

use std::time::{Duration, Instant};

use serde_json::Value;

use crate::dispatch::Ctx;
use crate::domain::outline::UNKNOWN_PLACE;
use crate::domain::view::{Point, Rect, Size, View};
use crate::domain::wait;
use crate::error::{Code, Error};
use crate::platform::{WindowAction, WindowInfo, find_app};
use crate::tools::{Args, Output, list, number, text};

/// Quanto esperar um aplicativo sair depois do pedido.
const QUIT_LIMIT: Duration = Duration::from_secs(3);

pub fn windows(ctx: &mut Ctx, args: &Args) -> Result<Output, Error> {
    let action = text(args, "action").unwrap_or_default();
    let view = ctx.view()?;
    if action == "list" {
        let windows = ctx.desktop.windows()?;
        let mut lines = vec![ctx.describe_view()?];
        lines.extend(windows.iter().map(|window| window_line(window, &view)));
        return Ok(lines.join("\n").into());
    }
    let wanted = text(args, "window").unwrap_or_default();
    let side = |name: &str| number(args, name).unwrap_or_default();
    let (action, done) = match action {
        "focus" => (WindowAction::Focus, "em foco"),
        "move" => (
            WindowAction::Move(corner(&view, side("x"), side("y"))),
            "movida",
        ),
        "resize" => (
            WindowAction::Resize(size(&view, side("width"), side("height"))),
            "redimensionada",
        ),
        "minimize" => (WindowAction::Minimize, "minimizada"),
        "maximize" => (WindowAction::Maximize, "maximizada"),
        "restore" => (WindowAction::Restore, "restaurada"),
        _ => (WindowAction::Close, "recebeu o pedido de fechar"),
    };
    ctx.desktop.window(wanted, action)?;
    Ok(format!("janela `{wanted}` {done}").into())
}

/// O canto pode ficar fora da imagem: é assim que a janela vai a outro monitor.
fn corner(view: &View, x: f64, y: f64) -> Point {
    let point = view.to_desktop(x, y);
    Point {
        x: point.x.floor(),
        y: point.y.floor(),
    }
}

fn size(view: &View, width: f64, height: f64) -> Size {
    Size {
        width: (width * view.area.width / f64::from(view.width)).round(),
        height: (height * view.area.height / f64::from(view.height)).round(),
    }
}

/// O retângulo sai inteiro, mesmo fora da imagem: é o que `move` recebe de volta.
fn window_place(area: Rect, view: &View) -> String {
    let (left, top) = view.scaled(Point {
        x: area.x,
        y: area.y,
    });
    let (right, bottom) = view.scaled(Point {
        x: area.x + area.width,
        y: area.y + area.height,
    });
    format!(
        "@{left:.0},{top:.0} {:.0}x{:.0}",
        right - left,
        bottom - top
    )
}

fn window_line(window: &WindowInfo, view: &View) -> String {
    let place = window.bounds.map_or_else(
        || UNKNOWN_PLACE.to_owned(),
        |bounds| window_place(bounds, view),
    );
    format!(
        "{} \"{}\" · {} ({}) · {place}{}{}",
        window.id,
        window.title,
        window.app,
        window.pid,
        if window.focused { " · em foco" } else { "" },
        if window.minimized {
            " · minimizada"
        } else {
            ""
        },
    )
}

pub fn apps(ctx: &mut Ctx, args: &Args) -> Result<Output, Error> {
    let name = text(args, "name").unwrap_or_default();
    match text(args, "action") {
        Some("open") => {
            let options: Vec<String> = list(args, "args")
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();
            let app = ctx.desktop.open_app(name, &options)?;
            Ok(format!("abri {} ({})", app.name, app.pid).into())
        }
        Some("quit") => quit(ctx, name),
        _ => {
            let apps = ctx.desktop.apps()?;
            let lines: Vec<String> = apps
                .iter()
                .map(|app| {
                    let front = if app.foreground { " · na frente" } else { "" };
                    format!("{} ({}){front}", app.name, app.pid)
                })
                .collect();
            Ok(lines.join("\n").into())
        }
    }
}

/// O aplicativo pode perguntar algo antes de sair: a resposta diz se ele saiu.
fn quit(ctx: &mut Ctx, name: &str) -> Result<Output, Error> {
    let mut apps = ctx.desktop.apps()?;
    let app = apps.swap_remove(find_app(&apps, name)?);
    ctx.desktop.quit_app(&app)?;
    let asked = Instant::now();
    let gone = wait::until(
        QUIT_LIMIT,
        || asked.elapsed(),
        std::thread::sleep,
        || {
            ctx.check_stop()?;
            let apps = ctx.desktop.apps()?;
            Ok(!apps.iter().any(|open| open.pid == app.pid))
        },
    );
    match gone {
        Ok(_) => Ok(format!("{} ({}) encerrado", app.name, app.pid).into()),
        Err(error) if error.code == Code::Timeout => Ok(format!(
            "{} ({}) recebeu o pedido e continua aberto; pode estar perguntando algo na tela",
            app.name, app.pid
        )
        .into()),
        Err(error) => Err(error),
    }
}

pub fn clipboard(ctx: &mut Ctx, args: &Args) -> Result<Output, Error> {
    if text(args, "action") == Some("set") {
        let copied = text(args, "text").unwrap_or_default();
        ctx.desktop.set_clipboard_text(copied)?;
        let total = copied.chars().count();
        return Ok(format!("{total} caracteres na área de transferência").into());
    }
    let copied = ctx.desktop.clipboard_text()?;
    Ok(if copied.is_empty() {
        "a área de transferência não tem texto".to_owned().into()
    } else {
        copied.into()
    })
}
