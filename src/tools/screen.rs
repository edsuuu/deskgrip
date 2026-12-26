use std::time::{Duration, Instant};

use crate::dispatch::Ctx;
use crate::domain::frame::{Bitmap, Format};
use crate::domain::outline;
use crate::domain::view::{Rect, View};
use crate::domain::wait;
use crate::error::{Code, Error};
use crate::platform::{Monitor, Scope, WindowInfo, find_window};
use crate::tools::{Args, Output, Shot, flag, number, object, scope, text};

const DEFAULT_TIMEOUT_MS: u64 = 5000;
/// O alcance da leitura quando `wait` procura um texto.
const SEARCH_DEPTH: usize = 64;
const SEARCH_NODES: usize = 5000;

/// Define a vista e soma 1 no número dela. A imagem sai no `dispatch`.
pub fn screen(ctx: &mut Ctx, args: &Args) -> Result<Output, Error> {
    let monitors = ctx.desktop.monitors()?;
    let mut warning = None;
    let (area, monitor) = if let Some(wanted) = text(args, "window") {
        let windows = ctx.desktop.windows()?;
        let window = &windows[find_window(&windows, wanted)?];
        warning = covered_by(&windows, window);
        let bounds = window.bounds.ok_or_else(|| {
            Error::new(
                Code::Unsupported,
                "não pude determinar o lugar da janela na tela; peça `screen` do monitor",
            )
        })?;
        clip(bounds, &monitors, "a janela")?
    } else if args.contains_key("region") {
        let area = region(ctx.view()?, object(args, "region"))?;
        clip(area, &monitors, "a região")?
    } else {
        let wanted = number(args, "monitor").map(|index| index as usize);
        let monitor = monitors
            .iter()
            .find(|monitor| wanted.map_or(monitor.primary, |index| monitor.index == index))
            .ok_or_else(|| Error::new(Code::NotFound, "não achei este monitor; veja `status`"))?;
        (monitor.area, monitor)
    };
    let max_edge = number(args, "max_edge").map_or(ctx.options.max_edge, |edge| edge as u32);
    let view = View::fit(area, monitor.capture_scale, max_edge);
    ctx.set_view(view);
    let mut lines = format!(
        "{} = desktop {},{} {}x{}",
        ctx.describe_view()?,
        view.area.x,
        view.area.y,
        view.area.width,
        view.area.height
    );
    if let Some(warning) = warning {
        lines.push_str(&format!("\n{warning}"));
    }
    Ok(Output {
        text: lines,
        shot: Some(Shot {
            cursor: flag(args, "cursor").unwrap_or(true),
            format: match text(args, "format") {
                Some("png") => Format::Png,
                _ => Format::Jpeg,
            },
        }),
    })
}

/// O retângulo do desktop de um pedaço da última imagem.
fn region(view: View, region: &Args) -> Result<Rect, Error> {
    let side = |name: &str| number(region, name).unwrap_or_default();
    let (x, y) = (side("x"), side("y"));
    let (width, height) = (f64::from(view.width), f64::from(view.height));
    if x >= width || y >= height {
        return Err(Error::invalid(format!(
            "a região começa em {x},{y}, fora da imagem atual, de {width}x{height}"
        )));
    }
    let (right, bottom) = (
        (x + side("width")).min(width),
        (y + side("height")).min(height),
    );
    let (across, down) = (view.area.width / width, view.area.height / height);
    Ok(Rect::new(
        view.area.x + x * across,
        view.area.y + y * down,
        (right - x) * across,
        (bottom - y) * down,
    ))
}

/// A parte da área que cabe no monitor onde ela mais aparece, em pixels inteiros.
fn clip<'a>(area: Rect, monitors: &'a [Monitor], what: &str) -> Result<(Rect, &'a Monitor), Error> {
    let size = |rect: &Rect| rect.width * rect.height;
    let (part, monitor) = monitors
        .iter()
        .filter_map(|monitor| Some((overlap(area, monitor.area)?, monitor)))
        .max_by(|(first, _), (second, _)| size(first).total_cmp(&size(second)))
        .ok_or_else(|| Error::new(Code::NotFound, format!("{what} está fora dos monitores")))?;
    let scale = monitor.capture_scale;
    let down = |value: f64| (value * scale + 0.001).floor() / scale;
    let up = |value: f64| (value * scale - 0.001).ceil() / scale;
    let (left, top) = (down(part.x), down(part.y));
    let (right, bottom) = (up(part.x + part.width), up(part.y + part.height));
    Ok((Rect::new(left, top, right - left, bottom - top), monitor))
}

fn overlap(first: Rect, second: Rect) -> Option<Rect> {
    let (left, top) = (first.x.max(second.x), first.y.max(second.y));
    let right = (first.x + first.width).min(second.x + second.width);
    let bottom = (first.y + first.height).min(second.y + second.height);
    (left < right && top < bottom).then(|| Rect::new(left, top, right - left, bottom - top))
}

/// O sistema não diz a ordem das janelas: só a que está em foco com certeza não
/// está coberta.
fn covered_by(windows: &[WindowInfo], window: &WindowInfo) -> Option<String> {
    if window.minimized {
        return Some(
            "aviso: a janela está minimizada; a imagem mostra o que há no lugar dela".to_owned(),
        );
    }
    if window.focused {
        return None;
    }
    let others: Vec<String> = windows
        .iter()
        .filter(|other| other.id != window.id && !other.minimized)
        .filter(|other| {
            let areas = other.bounds.zip(window.bounds);
            areas.is_some_and(|(other, area)| overlap(other, area).is_some())
        })
        .map(|other| format!("\"{}\"", other.title))
        .collect();
    (!others.is_empty()).then(|| {
        format!(
            "aviso: a janela pode estar coberta por {}; a imagem mostra o que está na tela neste retângulo",
            others.join(", ")
        )
    })
}

pub fn wait(ctx: &mut Ctx, args: &Args) -> Result<Output, Error> {
    let started = Instant::now();
    let mode = text(args, "for").unwrap_or_default();
    if mode == "ms" {
        ctx.settle(number(args, "ms").unwrap_or_default() as u64)?;
    } else {
        let limit = number(args, "timeout_ms").map_or(DEFAULT_TIMEOUT_MS, |limit| limit as u64);
        let scope = scope(args);
        let mut before = if mode == "change" {
            Some(ctx.last_seen()?)
        } else {
            None
        };
        wait::until(
            Duration::from_millis(limit),
            || started.elapsed(),
            std::thread::sleep,
            || {
                ctx.check_stop()?;
                happened(ctx, mode, args, &scope, &mut before)
            },
        )
        .map_err(|error| {
            if error.code != Code::Timeout {
                return error;
            }
            Error::new(
                Code::Timeout,
                format!("{} e `{mode}` não aconteceu", error.message),
            )
        })?;
    }
    Ok(Output {
        text: format!(
            "esperei {} ms · {}",
            started.elapsed().as_millis(),
            ctx.describe_view()?
        ),
        shot: Some(Shot {
            cursor: true,
            format: Format::Jpeg,
        }),
    })
}

/// Uma olhada. Janela ou aplicativo que ainda não existe conta como nada achado.
fn happened(
    ctx: &mut Ctx,
    mode: &str,
    args: &Args,
    scope: &Scope,
    before: &mut Option<Bitmap>,
) -> Result<bool, Error> {
    if matches!(mode, "change" | "stable") {
        let now = ctx.glance()?;
        if mode == "change" {
            return Ok(before.as_ref().is_some_and(|before| before.differs(&now)));
        }
        let is_stable = before.as_ref().is_some_and(|before| !before.differs(&now));
        *before = Some(now);
        return Ok(is_stable);
    }
    let found = if mode == "text" {
        let wanted = text(args, "text").unwrap_or_default().to_lowercase();
        ctx.desktop
            .tree(scope, None, SEARCH_DEPTH, SEARCH_NODES)
            .map(|nodes| outline::contains(&nodes, &wanted))
    } else {
        ctx.desktop
            .locate(scope, text(args, "target").unwrap_or_default())
            .map(|found| !found.is_empty())
    };
    match found {
        Err(error) if error.code == Code::NotFound => Ok(mode == "gone"),
        found => found.map(|found| found != (mode == "gone")),
    }
}
