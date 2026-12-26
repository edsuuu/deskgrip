use crate::dispatch::Ctx;
use crate::domain::outline;
use crate::error::{Code, Error};
use crate::platform::ElementAction;
use crate::tools::{Args, Output, number, scope, text};

const DEFAULT_DEPTH: usize = 12;
const DEFAULT_NODES: usize = 400;

pub fn tree(ctx: &mut Ctx, args: &Args) -> Result<Output, Error> {
    let limit =
        |name: &str, default: usize| number(args, name).map_or(default, |limit| limit as usize);
    let selector = text(args, "selector");
    let nodes = ctx.desktop.tree(
        &scope(args),
        selector,
        limit("depth", DEFAULT_DEPTH),
        limit("max_nodes", DEFAULT_NODES),
    )?;
    if let Some(selector) = selector.filter(|_| nodes.is_empty()) {
        return Err(Error::new(
            Code::NotFound,
            format!("nenhum elemento em `{selector}`"),
        ));
    }
    let view = ctx.view()?;
    Ok(format!(
        "{}\n{}",
        ctx.describe_view()?,
        outline::write(&nodes, &view)
    )
    .into())
}

/// Confere que o seletor serve a um elemento só antes de agir.
pub fn element(ctx: &mut Ctx, args: &Args) -> Result<Output, Error> {
    let target = text(args, "target").unwrap_or_default();
    let name = text(args, "action").unwrap_or_default();
    let action = match name {
        "focus" => ElementAction::Focus,
        "set_value" => ElementAction::SetValue(text(args, "value").unwrap_or_default().to_owned()),
        "toggle" => ElementAction::Toggle,
        "expand" => ElementAction::Expand,
        "collapse" => ElementAction::Collapse,
        "select" => ElementAction::Select,
        "show_menu" => ElementAction::ShowMenu,
        "scroll_into_view" => ElementAction::ScrollIntoView,
        _ => ElementAction::Press,
    };
    let scope = scope(args);
    let found = ctx.only(&scope, target)?;
    ctx.desktop.perform(&scope, target, action)?;
    Ok(format!("{name} em {} \"{}\"", found.role, found.name).into())
}
