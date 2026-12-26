//! O que o compositor do Wayland conta sem pedir permissão.

use serde_json::Value;
use wayland_client::protocol::{wl_output, wl_registry};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum};

use crate::platform::Rect;

#[derive(Default)]
struct Outputs {
    count: usize,
    mode: Option<(i32, i32)>,
    is_sideways: bool,
}

impl Outputs {
    fn only_size(&self) -> Option<(u32, u32)> {
        let (width, height) = self.mode.filter(|_| self.count == 1)?;
        let (width, height) = (u32::try_from(width).ok()?, u32::try_from(height).ok()?);
        Some(if self.is_sideways {
            (height, width)
        } else {
            (width, height)
        })
    }
}

/// Largura e altura em pixels da única tela ligada. `None` com mais de uma: não dá
/// para saber daqui como o portal as junta na captura.
pub fn only_output_size() -> Option<(u32, u32)> {
    let connection = Connection::connect_to_env().ok()?;
    let mut queue = connection.new_event_queue();
    connection.display().get_registry(&queue.handle(), ());
    let mut outputs = Outputs::default();
    // A primeira volta traz a lista de telas; a segunda, o que cada uma diz.
    queue.roundtrip(&mut outputs).ok()?;
    queue.roundtrip(&mut outputs).ok()?;
    outputs.only_size()
}

impl Dispatch<wl_registry::WlRegistry, ()> for Outputs {
    fn event(
        outputs: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        (): &(),
        _connection: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name, interface, ..
        } = event
            && interface == wl_output::WlOutput::interface().name
        {
            outputs.count += 1;
            registry.bind::<wl_output::WlOutput, (), Self>(name, 1, queue, ());
        }
    }
}

impl Dispatch<wl_output::WlOutput, ()> for Outputs {
    fn event(
        outputs: &mut Self,
        _output: &wl_output::WlOutput,
        event: wl_output::Event,
        (): &(),
        _connection: &Connection,
        _queue: &QueueHandle<Self>,
    ) {
        use wl_output::{Mode, Transform};

        match event {
            wl_output::Event::Mode {
                flags: WEnum::Value(flags),
                width,
                height,
                ..
            } if flags.contains(Mode::Current) => outputs.mode = Some((width, height)),
            wl_output::Event::Geometry {
                transform: WEnum::Value(transform),
                ..
            } => {
                outputs.is_sideways = matches!(
                    transform,
                    Transform::_90 | Transform::_270 | Transform::Flipped90 | Transform::Flipped270
                );
            }
            _ => {}
        }
    }
}

/// Uma janela como o Sway a conhece, na unidade do desktop.
#[derive(Debug, PartialEq)]
pub struct SwayWindow {
    pub pid: u32,
    pub title: String,
    /// Com a borda que o Sway desenha.
    pub frame: Rect,
    /// Só o que o programa desenha.
    pub content: Rect,
}

/// `None` se o Sway não responde.
pub fn sway_windows() -> Option<Vec<SwayWindow>> {
    let output = std::process::Command::new("swaymsg")
        .args(["-t", "get_tree", "-r"])
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    Some(windows(&serde_json::from_slice(&output.stdout).ok()?))
}

/// Só a janela tem processo: saída, área de trabalho e divisão ficam de fora.
fn windows(node: &Value) -> Vec<SwayWindow> {
    let area = |name: &str| {
        let side = |side: &str| node[name][side].as_f64();
        Some(Rect::new(
            side("x")?,
            side("y")?,
            side("width")?,
            side("height")?,
        ))
    };
    let window = || {
        let frame = area("rect")?;
        // Este vem contado do canto do outro.
        let content = area("window_rect")?;
        Some(SwayWindow {
            pid: u32::try_from(node["pid"].as_u64()?).ok()?,
            title: node["name"].as_str().unwrap_or_default().to_owned(),
            frame,
            content: Rect {
                x: frame.x + content.x,
                y: frame.y + content.y,
                ..content
            },
        })
    };
    let children = ["nodes", "floating_nodes"]
        .into_iter()
        .filter_map(|name| node[name].as_array())
        .flatten()
        .flat_map(windows);
    window().into_iter().chain(children).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn finds_tiled_and_floating_windows_in_the_sway_tree() {
        let rect = json!({"x": 0, "y": 25, "width": 1280, "height": 695});
        let inside = json!({"x": 2, "y": 0, "width": 1276, "height": 693});
        let window = |pid: u32, name: &str| json!({"pid": pid, "name": name, "rect": rect, "window_rect": inside});
        let tree = json!({"name": "root", "rect": rect, "nodes": [{
            "name": "1",
            "rect": rect,
            "nodes": [window(7, "Uma")],
            "floating_nodes": [window(8, "Outra")]
        }]});
        let found = |pid: u32, title: &str| SwayWindow {
            pid,
            title: title.to_owned(),
            frame: Rect::new(0.0, 25.0, 1280.0, 695.0),
            content: Rect::new(2.0, 25.0, 1276.0, 693.0),
        };
        assert_eq!(windows(&tree), [found(7, "Uma"), found(8, "Outra")]);
    }

    #[test]
    fn knows_the_size_only_with_one_output() {
        let size = |count, is_sideways| {
            Outputs {
                count,
                mode: Some((1920, 1080)),
                is_sideways,
            }
            .only_size()
        };
        assert_eq!(size(1, false), Some((1920, 1080)));
        assert_eq!(size(1, true), Some((1080, 1920)));
        assert_eq!(size(2, false), None);
        assert_eq!(Outputs::default().only_size(), None);
    }
}
