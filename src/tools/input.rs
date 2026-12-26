use serde_json::Value;

use crate::dispatch::Ctx;
use crate::domain::keys;
use crate::error::Error;
use crate::platform::Button;
use crate::tools::{Args, Output, list, number, text};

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
    let at = ctx.point(args)?;
    ctx.with_cursor_hidden(|ctx| {
        ctx.check_stop()?;
        ctx.desktop.click(at, button, count, &held)
    })?;
    Ok(format!("clique em {}", ctx.describe_point(at)?).into())
}

/// `move`, `drag`, `scroll`, `type` e `key` entram na etapa de mouse e teclado.
pub fn later(tool: &str) -> Result<Output, Error> {
    Err(Error::not_implemented(&format!("`{tool}`")))
}
