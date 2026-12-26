//! Janela de teste: escreve na saída padrão o que recebeu e onde estão os
//! controles. É a verdade independente contra a qual os testes conferem.

use std::time::{Duration, Instant};

use deskgrip::domain::view::{Point, egui_to_desktop};
use deskgrip::platform::Desktop;
use deskgrip::platform::fake::{TARGETS, place};
use deskgrip::platform::real::RealDesktop;
use egui::{Event, PointerButton, Rect, Response, Ui, ViewportBuilder, ViewportId, pos2, vec2};

const ITEMS: usize = 50;
const ROW: f32 = 20.0;
const REFRESH: Duration = Duration::from_millis(250);
const LATE: Duration = Duration::from_secs(1);
const BUTTONS: [(PointerButton, &str); 3] = [
    (PointerButton::Primary, "left"),
    (PointerButton::Secondary, "right"),
    (PointerButton::Middle, "middle"),
];

const TITLE: &str = "deskgrip Fixture";

fn main() -> eframe::Result {
    let capture_scale = RealDesktop::new()
        .monitors()
        .ok()
        .and_then(|monitors| Some(monitors.first()?.capture_scale))
        .unwrap_or(1.0);
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([640.0, 480.0])
            .with_position([40.0, 40.0])
            .with_resizable(true)
            .with_active(true),
        ..Default::default()
    };
    eframe::run_native(
        TITLE,
        options,
        Box::new(move |creation| {
            creation.egui_ctx.set_theme(egui::Theme::Light);
            Ok(Box::new(Fixture {
                capture_scale,
                ..Fixture::default()
            }))
        }),
    )
}

#[derive(Default)]
struct Fixture {
    capture_scale: f64,
    count: u32,
    name: String,
    accepted: bool,
    late_since: Option<Instant>,
    arrived: bool,
    top: usize,
    volume: u32,
    second_window: bool,
    rects: Vec<(String, Rect)>,
    printed: Vec<String>,
}

impl eframe::App for Fixture {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.rects.clear();
        egui::Frame::central_panel(ui.style())
            .inner_margin(0)
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                self.form(ui);
                self.items(ui);
                self.targets(ui);
            });
        self.second(ui.ctx());
        self.print_keys(ui);
        self.print_rects(ui);
        // Mudar a janela de lugar por fora nem sempre pede um quadro novo.
        ui.ctx().request_repaint_after(REFRESH);
    }
}

impl Fixture {
    fn put(&mut self, ui: &mut Ui, name: &str, widget: impl egui::Widget) -> Response {
        let [x, y, width, height] = place(name).map(|value| value as f32);
        let origin = ui.max_rect().min;
        let area = Rect::from_min_size(origin + vec2(x, y), vec2(width, height));
        self.rects.push((name.to_owned(), area));
        ui.put(area, widget)
    }

    fn form(&mut self, ui: &mut Ui) {
        self.put(
            ui,
            "Contagem",
            egui::Label::new(format!("Contagem: {}", self.count)),
        );
        let add = self.put(ui, "Somar", egui::Button::new("Somar"));
        if add.clicked() {
            self.count += 1;
        }
        print_clicks("Somar", &add);

        let mut name = std::mem::take(&mut self.name);
        let field = self.put(ui, "Nome", egui::TextEdit::singleline(&mut name));
        label(&field, "Nome");
        self.name = name;
        if field.changed() {
            println!("fixture: text {}", self.name);
        }
        self.put(ui, "eco", egui::Label::new(format!("eco: {}", self.name)));

        let mut accepted = self.accepted;
        if self
            .put(ui, "Aceito", egui::Checkbox::new(&mut accepted, "Aceito"))
            .changed()
        {
            println!("fixture: toggle Aceito {accepted}");
        }
        self.accepted = accepted;

        if self
            .put(ui, "Mostrar depois", egui::Button::new("Mostrar depois"))
            .clicked()
        {
            self.late_since = Some(Instant::now());
        }
        if let Some(since) = self.late_since.filter(|_| !self.arrived) {
            // O egui acorda um pouco antes do pedido: cada quadro pede o que falta.
            match LATE.checked_sub(since.elapsed()) {
                Some(left) => ui.ctx().request_repaint_after(left),
                None => {
                    self.arrived = true;
                    println!("fixture: late");
                }
            }
        }
        if self.arrived {
            self.put(ui, "Cheguei", egui::Label::new("Cheguei"));
        }

        let mut volume = self.volume;
        ui.spacing_mut().slider_width = place("Volume")[2] as f32;
        let slider = egui::Slider::new(&mut volume, 0..=100).show_value(false);
        let slider = self.put(ui, "Volume", slider);
        label(&slider, "Volume");
        self.volume = volume;
        if slider.changed() {
            println!("fixture: drag Volume {volume}");
        }
        self.put(ui, "volume", egui::Label::new(format!("volume: {volume}")));

        for place in ["Duplicado", "Duplicado 2"] {
            let twin = self.put(ui, place, egui::Button::new("Duplicado"));
            print_clicks("Duplicado", &twin);
        }
        let disabled = |ui: &mut Ui| ui.add_enabled(false, egui::Button::new("Desligado"));
        self.put(ui, "Desligado", disabled);
        if self
            .put(ui, "Segunda janela", egui::Button::new("Segunda janela"))
            .clicked()
        {
            self.second_window = true;
            println!("fixture: window 2");
        }
        let held = ui.input(|input| modifiers(input.modifiers).join("+"));
        self.put(ui, "mods", egui::Label::new(format!("mods: {held}")));
    }

    fn items(&mut self, ui: &mut Ui) {
        let mut offset = 0.0;
        let list = |ui: &mut Ui| {
            // O lugar que `put` dá centraliza e estica: sem isto o primeiro item
            // ocuparia a lista inteira.
            let scrolled = ui.vertical(|ui| {
                egui::ScrollArea::vertical().auto_shrink(false).show_rows(
                    ui,
                    ROW,
                    ITEMS,
                    |ui, rows| {
                        for row in rows {
                            let item = egui::Label::new(format!("Item {}", row + 1));
                            ui.add_sized([200.0, ROW], item);
                        }
                    },
                )
            });
            offset = scrolled.inner.state.clamped_offset().y;
            ui.response()
        };
        self.put(ui, "Itens", list);
        let top = (offset / (ROW + ui.spacing().item_spacing.y)).round() as usize;
        if top != self.top {
            self.top = top;
            println!("fixture: scroll {}", top + 1);
        }
        self.put(
            ui,
            "topo",
            egui::Label::new(format!("topo: Item {}", self.top + 1)),
        );
    }

    fn targets(&mut self, ui: &mut Ui) {
        for name in TARGETS {
            let button = egui::Button::new("")
                .fill(egui::Color32::from_rgb(214, 120, 40))
                .min_size(vec2(24.0, 24.0));
            let target = self.put(ui, name, button);
            label(&target, name);
            print_clicks(name, &target);
        }
    }

    fn second(&mut self, ctx: &egui::Context) {
        if !self.second_window {
            return;
        }
        let has_same_title = std::env::var_os("FIXTURE_TWINS").is_some();
        let builder = ViewportBuilder::default()
            .with_title(if has_same_title { TITLE } else { "Fixture 2" })
            .with_inner_size([300.0, 200.0])
            .with_position([760.0, 120.0]);
        let is_closed =
            ctx.show_viewport_immediate(ViewportId::from_hash_of("segunda"), builder, |ui, _| {
                egui::Frame::central_panel(ui.style()).show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    ui.label("Segunda");
                });
                ui.input(|input| input.viewport().close_requested())
            });
        self.second_window = !is_closed;
    }

    fn print_keys(&self, ui: &Ui) {
        let combos: Vec<String> = ui.input(|input| {
            input
                .events
                .iter()
                .filter_map(|event| match event {
                    Event::Key {
                        key,
                        pressed: true,
                        repeat: false,
                        modifiers: held,
                        ..
                    } => {
                        let mut names = modifiers(*held);
                        let key = key.name().to_lowercase();
                        names.push(&key);
                        Some(names.join("+"))
                    }
                    _ => None,
                })
                .collect()
        });
        for combo in combos {
            println!("fixture: key {combo}");
        }
    }

    /// Onde está cada controle, na unidade do desktop, ao abrir e quando muda.
    fn print_rects(&mut self, ui: &Ui) {
        let (window, pixels_per_point) = ui.input(|input| {
            (
                input.viewport().inner_rect,
                f64::from(input.pixels_per_point),
            )
        });
        let Some(window) = window else {
            // O Wayland não diz onde a janela está: a linha só avisa que ela abriu.
            if self.printed.is_empty() {
                let line = "fixture: no position".to_owned();
                println!("{line}");
                self.printed.push(line);
            }
            return;
        };
        let to_desktop = |x: f32, y: f32| {
            let point = Point {
                x: f64::from(x),
                y: f64::from(y),
            };
            egui_to_desktop(point, pixels_per_point, self.capture_scale)
        };
        let lines: Vec<String> = self
            .rects
            .iter()
            .map(|(name, rect)| {
                let corner = pos2(window.min.x + rect.min.x, window.min.y + rect.min.y);
                let corner = to_desktop(corner.x, corner.y);
                let size = to_desktop(rect.width(), rect.height());
                format!(
                    "fixture: rect {name} {:.1} {:.1} {:.1} {:.1}",
                    corner.x, corner.y, size.x, size.y
                )
            })
            .collect();
        if lines != self.printed {
            for line in &lines {
                println!("{line}");
            }
            self.printed = lines;
        }
    }
}

/// O nome que a árvore de acessibilidade mostra quando o controle não tem texto.
fn label(response: &Response, name: &str) {
    response
        .ctx
        .accesskit_node_builder(response.id, |node| node.set_label(name));
}

fn print_clicks(name: &str, response: &Response) {
    for (button, button_name) in BUTTONS {
        if !response.clicked_by(button) {
            continue;
        }
        let count = if response.triple_clicked_by(button) {
            3
        } else if response.double_clicked_by(button) {
            2
        } else {
            1
        };
        // As do momento do clique: no fim do quadro a tecla já pode ter subido.
        let held = response.ctx.input(|input| {
            input.events.iter().rev().find_map(|event| match event {
                Event::PointerButton {
                    button: clicked,
                    pressed: false,
                    modifiers: held,
                    ..
                } if *clicked == button => Some(modifiers(*held).join("+")),
                _ => None,
            })
        });
        let held = held.unwrap_or_default();
        let event = format!("fixture: click {name} {button_name} {count} {held}");
        println!("{}", event.trim_end());
    }
}

fn modifiers(held: egui::Modifiers) -> Vec<&'static str> {
    [
        (held.ctrl, "ctrl"),
        (held.shift, "shift"),
        (held.alt, "alt"),
        (held.mac_cmd, "meta"),
    ]
    .into_iter()
    .filter_map(|(is_held, name)| is_held.then_some(name))
    .collect()
}
