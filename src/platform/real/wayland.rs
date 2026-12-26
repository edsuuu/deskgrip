//! O que o compositor do Wayland conta sem pedir permissão.

use wayland_client::protocol::{wl_output, wl_registry};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum};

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

#[cfg(test)]
mod tests {
    use super::*;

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
