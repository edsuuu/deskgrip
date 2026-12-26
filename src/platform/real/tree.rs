use std::time::Duration;

use xa11y::{Capture, CaptureOptions, Toggled};

use super::place::{self, Placer, Spot};
use super::{element, translate};
use crate::error::{Code, Error};
use crate::platform::{Node, Scope};

/// Prazo da leitura: o que não couber vira corte.
const TIMEOUT: Duration = Duration::from_secs(5);

/// Ramo que some durante a leitura fica de fora: a `xa11y` já o tira da foto.
pub fn read(
    scope: &Scope,
    selector: Option<&str>,
    depth: usize,
    max_nodes: usize,
) -> Result<Vec<Node>, Error> {
    let options = |nodes: usize| {
        CaptureOptions::new()
            .max_depth(depth)
            .max_nodes(nodes)
            .timeout(TIMEOUT)
    };
    let placer = Placer::new();
    let Some(selector) = selector else {
        let place = element::resolve(scope)?;
        let capture = match &place.window {
            Some(window) => window.capture(&options(max_nodes)),
            None => place.app.capture(&options(max_nodes)),
        };
        return Ok(vec![root(&capture.map_err(translate)?, &placer)]);
    };
    let found = element::find(scope, selector)?;
    let mut waiting = found.len();
    let mut left = max_nodes;
    let mut nodes = Vec::new();
    for element in found {
        if left == 0 {
            break;
        }
        waiting -= 1;
        let capture = match element.capture(&options(left)).map_err(translate) {
            Err(error) if error.code == Code::NotFound => continue,
            capture => capture?,
        };
        left = left.saturating_sub(capture.nodes.len());
        nodes.push(root(&capture, &placer));
    }
    if let Some(last) = nodes.last_mut().filter(|_| waiting > 0) {
        last.cut = Some(waiting + last.cut.unwrap_or_default());
    }
    Ok(nodes)
}

fn root(capture: &Capture, placer: &Placer) -> Node {
    node(capture, 0, placer, placer.spot(capture.root()))
}

/// `spot` é a do pai: só uma janela tem a sua.
fn node(capture: &Capture, index: usize, placer: &Placer, spot: Option<Spot>) -> Node {
    let read = &capture.nodes[index];
    let spot = if place::is_window(read) {
        placer.spot(read)
    } else {
        spot
    };
    let left_out = read
        .children_count
        .map_or(0, |total| total.saturating_sub(read.children.len()));
    let value = if read.states.password {
        String::new()
    } else {
        read.value
            .clone()
            .or_else(|| read.numeric_value.map(|number| number.to_string()))
            // No Linux o texto de um rótulo vem nos dois campos.
            .filter(|value| read.name.as_ref() != Some(value))
            .unwrap_or_default()
    };
    Node {
        role: read.role.to_snake_case().to_owned(),
        name: read.name.clone().unwrap_or_default(),
        value,
        states: states(&read.states),
        bounds: placer.bounds(read, spot),
        cut: read.children_truncated.then_some(left_out),
        children: read
            .children
            .iter()
            .map(|child| node(capture, *child, placer, spot))
            .collect(),
    }
}

fn states(states: &xa11y::StateSet) -> Vec<String> {
    [
        (!states.enabled, "disabled"),
        (states.focused, "focused"),
        (states.checked == Some(Toggled::On), "checked"),
        (states.checked == Some(Toggled::Mixed), "mixed"),
        (states.expanded == Some(true), "expanded"),
        (states.expanded == Some(false), "collapsed"),
        (states.selected, "selected"),
        (!states.visible, "offscreen"),
    ]
    .into_iter()
    .filter(|(is_set, _)| *is_set)
    .map(|(_, name)| name.to_owned())
    .collect()
}
