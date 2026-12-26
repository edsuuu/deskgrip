use crate::dispatch::Ctx;
use crate::domain::view::View;
use crate::error::{Code, Error};
use crate::tools::{Args, Output, Shot, flag, number, text};

/// Define a vista e soma 1 no número dela. A imagem sai no `dispatch`.
pub fn screen(ctx: &mut Ctx, args: &Args) -> Result<Output, Error> {
    if args.contains_key("window") || args.contains_key("region") {
        return Err(Error::not_implemented("`screen` com `window` ou `region`"));
    }
    if text(args, "format") == Some("png") {
        return Err(Error::not_implemented("`screen` em PNG"));
    }
    let wanted = number(args, "monitor").map(|index| index as usize);
    let monitors = ctx.desktop.monitors()?;
    let monitor = monitors
        .iter()
        .find(|monitor| wanted.map_or(monitor.primary, |index| monitor.index == index))
        .ok_or_else(|| Error::new(Code::NotFound, "não achei este monitor; veja `status`"))?;
    let max_edge = number(args, "max_edge").map_or(ctx.options.max_edge, |edge| edge as u32);
    let view = View::fit(monitor.area, monitor.capture_scale, max_edge);
    ctx.set_view(view);
    Ok(Output {
        text: format!(
            "{} = desktop {},{} {}x{}",
            ctx.describe_view()?,
            view.area.x,
            view.area.y,
            view.area.width,
            view.area.height
        ),
        shot: Some(Shot {
            cursor: flag(args, "cursor").unwrap_or(true),
        }),
    })
}

pub fn wait(_ctx: &mut Ctx, _args: &Args) -> Result<Output, Error> {
    Err(Error::not_implemented("`wait`"))
}
