use std::time::{Duration, Instant};

use serde_json::Value;

use crate::dispatch::Ctx;
use crate::domain::keys;
use crate::domain::view::Point;
use crate::error::{Code, Error};
use crate::platform::{Button, Display, ElementAction, Scope};
use crate::tools::{Args, Output, list, number, object, scope, text};

/// Entre dois pontos do caminho do ponteiro.
const STEP: Duration = Duration::from_millis(16);
const DRAG_MS: u64 = 400;
/// Parado logo depois de apertar e logo antes de soltar: sem isso o macOS não
/// começa nem termina um arrasto entre programas.
const DRAG_HOLD_MS: u64 = 200;

pub fn click(ctx: &mut Ctx, args: &Args) -> Result<Output, Error> {
    let held = list(args, "held")
        .iter()
        .filter_map(Value::as_str)
        .map(keys::modifier)
        .collect::<Result<Vec<_>, _>>()?;
    let button = match text(args, "button") {
        Some("right") => Button::Right,
        Some("middle") => Button::Middle,
        _ => Button::Left,
    };
    let count = number(args, "count").map_or(1, |count| count as u8);
    let at = ctx.point(args, &scope(args))?;
    walk(ctx, at, ctx.options.cursor_ms)?;
    ctx.with_cursor_hidden(|ctx| {
        ctx.check_stop()?;
        ctx.desktop.click(at, button, count, &held)
    })?;
    Ok(format!("clique em {}", ctx.describe_point(at)?).into())
}

pub fn move_to(ctx: &mut Ctx, args: &Args) -> Result<Output, Error> {
    let to = ctx.point(args, &scope(args))?;
    walk(ctx, to, ctx.options.cursor_ms)?;
    Ok(format!("ponteiro em {}", ctx.describe_point(to)?).into())
}

/// Se parar ou falhar no meio, o `dispatch` solta o botão.
pub fn drag(ctx: &mut Ctx, args: &Args) -> Result<Output, Error> {
    let scope = scope(args);
    let from = ctx.point(object(args, "from"), &scope)?;
    let to = ctx.point(object(args, "to"), &scope)?;
    let duration = number(args, "duration_ms").map_or(DRAG_MS, |duration| duration as u64);
    walk(ctx, from, ctx.options.cursor_ms)?;
    ctx.with_cursor_hidden(|ctx| {
        ctx.check_stop()?;
        ctx.desktop.button_down(Button::Left)?;
        ctx.settle(DRAG_HOLD_MS)?;
        walk_from(ctx, from, to, duration)?;
        ctx.settle(DRAG_HOLD_MS)?;
        ctx.desktop.button_up(Button::Left)
    })?;
    Ok(format!(
        "arrasto de {} a {}",
        ctx.describe_point(from)?,
        ctx.describe_point(to)?
    )
    .into())
}

pub fn scroll(ctx: &mut Ctx, args: &Args) -> Result<Output, Error> {
    let lines = |name: &str| number(args, name).unwrap_or_default().round();
    let (dx, dy) = (lines("dx"), lines("dy"));
    if dx == 0.0 && dy == 0.0 {
        return Err(Error::invalid("diga quantas linhas rolar em `dx` ou `dy`"));
    }
    let at = ctx.point(args, &scope(args))?;
    walk(ctx, at, ctx.options.cursor_ms)?;
    ctx.with_cursor_hidden(|ctx| {
        ctx.check_stop()?;
        ctx.desktop.scroll(at, dx, dy)
    })?;
    Ok(format!("rolagem de {dx},{dy} linhas em {}", ctx.describe_point(at)?).into())
}

pub fn type_text(ctx: &mut Ctx, args: &Args) -> Result<Output, Error> {
    let typed = text(args, "text").unwrap_or_default().replace("\r\n", "\n");
    let scope = scope(args);
    if scope != Scope::default() {
        check_focused(ctx, &scope)?;
    }
    if let Some(target) = text(args, "target") {
        ctx.only(&scope, target)?;
        ctx.desktop.perform(&scope, target, ElementAction::Focus)?;
    }
    // No Wayland o texto vai inteiro: a `xa11y` confere o layout antes da primeira
    // tecla, e assim um caractere que falta não deixa o começo digitado.
    let size = if ctx.desktop.session().display == Display::Wayland {
        usize::MAX
    } else {
        keys::TYPE_CHUNK
    };
    let total = typed.chars().count();
    let mut sent = 0;
    for chunk in keys::chunks(&typed, size) {
        ctx.check_stop()
            .and_then(|()| ctx.desktop.type_text(chunk))
            .map_err(|error| partial(error, &format!("saíram {sent} de {total} caracteres")))?;
        sent += chunk.chars().count();
    }
    Ok(format!("digitei {sent} caracteres").into())
}

pub fn key(ctx: &mut Ctx, args: &Args) -> Result<Output, Error> {
    let chord = keys::chord(text(args, "combo").unwrap_or_default())?;
    let repeat = number(args, "repeat").map_or(1, |repeat| repeat as usize);
    for sent in 0..repeat {
        ctx.check_stop()
            .and_then(|()| ctx.desktop.key(&chord))
            .map_err(|error| partial(error, &format!("saíram {sent} de {repeat} vezes")))?;
    }
    let mut names = chord.held;
    names.push(chord.key);
    Ok(format!("tecla {}, {repeat} vez(es)", names.join("+")).into())
}

/// Quem lê o erro precisa saber o que já aconteceu, para não repetir.
fn partial(error: Error, sent: &str) -> Error {
    Error::new(error.code, format!("{}; {sent}", error.message))
}

/// O teclado vai para a janela em foco: com outra no pedido, o texto cairia no
/// lugar errado.
fn check_focused(ctx: &mut Ctx, scope: &Scope) -> Result<(), Error> {
    let has = |text: &str, wanted: &Option<String>| {
        wanted
            .as_ref()
            .is_none_or(|wanted| text.to_lowercase().contains(&wanted.to_lowercase()))
    };
    let is_focused = ctx.desktop.windows()?.iter().any(|window| {
        let named = has(&window.title, &scope.window) || scope.window.as_ref() == Some(&window.id);
        window.focused && named && has(&window.app, &scope.app)
    });
    if is_focused {
        return Ok(());
    }
    Err(Error::new(
        Code::Unsupported,
        "a janela pedida não está em foco, e o teclado só escreve na que está; ponha-a em foco antes, com um clique nela",
    ))
}

/// Leva o ponteiro de onde ele está até o ponto.
fn walk(ctx: &mut Ctx, to: Point, milliseconds: u64) -> Result<(), Error> {
    // Sem posição conhecida, como no Wayland antes da primeira ação, vai direto.
    let from = ctx.desktop.pointer().unwrap_or(to);
    walk_from(ctx, from, to, milliseconds)
}

/// O passo é medido pelo relógio: chamada lenta dá menos passos, não mais tempo.
fn walk_from(ctx: &mut Ctx, from: Point, to: Point, milliseconds: u64) -> Result<(), Error> {
    let started = Instant::now();
    let total = Duration::from_millis(if from == to { 0 } else { milliseconds });
    loop {
        ctx.check_stop()?;
        let elapsed = started.elapsed();
        if elapsed >= total {
            return ctx.move_pointer(to);
        }
        let done = elapsed.as_secs_f64() / total.as_secs_f64();
        ctx.move_pointer(Point {
            x: from.x + (to.x - from.x) * done,
            y: from.y + (to.y - from.y) * done,
        })?;
        std::thread::sleep(STEP.min(total - elapsed));
    }
}
