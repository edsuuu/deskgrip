//! Desktop simulado: a mesma janela de `fixture/`, com retângulos no lugar dos
//! controles. Serve aos testes e a quem quer experimentar sem dar permissão.

use std::io::Write;
use std::time::{Duration, Instant};

use super::{
    AppInfo, Bitmap, Button, Capability, Chord, Desktop, Display, ElementAction, Found, Monitor,
    Node, Os, Permission, Point, Rect, Scope, Session, Support, WindowAction, WindowInfo,
    find_window,
};
use crate::error::{Code, Error};

const SCREEN: Rect = Rect {
    x: 0.0,
    y: 0.0,
    width: 1280.0,
    height: 800.0,
};
const LEFT_SCREEN: Rect = Rect {
    x: -1024.0,
    y: 0.0,
    width: 1024.0,
    height: 768.0,
};
/// O monitor da esquerda fica em 1x também com `scale2`: as escalas são diferentes.
const LEFT_SCALE: f64 = 1.0;
const APP: &str = "fixture";
const PID: u32 = 4242;
const MAIN: &str = "deskgrip Fixture";
const SECOND: &str = "Fixture 2";
const ITEMS: usize = 50;
const ROW: f64 = 24.0;
const LATE: Duration = Duration::from_secs(1);
const SLOW: Duration = Duration::from_millis(10);
const DRIFT: f64 = 10.0;
const SCENARIOS: [&str; 11] = [
    "headless",
    "locked",
    "noperm",
    "prompt",
    "scale2",
    "win150",
    "two_monitors",
    "slow",
    "drift",
    "uslayout",
    "unplaced",
];

/// Nome, posição e tamanho dos controles dentro da janela, que a janela de teste
/// de verdade também usa.
#[rustfmt::skip]
const LAYOUT: [(&str, [f64; 4]); 21] = [
    ("Contagem", [40.0, 16.0, 160.0, 20.0]),
    ("Somar", [210.0, 12.0, 80.0, 28.0]),
    ("Nome", [40.0, 52.0, 220.0, 26.0]),
    ("eco", [270.0, 52.0, 200.0, 26.0]),
    ("Aceito", [40.0, 90.0, 110.0, 22.0]),
    ("Mostrar depois", [160.0, 88.0, 130.0, 28.0]),
    ("Cheguei", [300.0, 90.0, 90.0, 22.0]),
    ("Volume", [40.0, 128.0, 240.0, 22.0]),
    ("volume", [290.0, 128.0, 100.0, 22.0]),
    ("Duplicado", [40.0, 164.0, 90.0, 28.0]),
    ("Duplicado 2", [140.0, 164.0, 90.0, 28.0]),
    ("Desligado", [240.0, 164.0, 90.0, 28.0]),
    ("Segunda janela", [340.0, 164.0, 130.0, 28.0]),
    ("mods", [40.0, 200.0, 200.0, 20.0]),
    ("Itens", [40.0, 262.0, 240.0, 186.0]),
    ("topo", [300.0, 262.0, 120.0, 20.0]),
    ("Alvo NO", [0.0, 0.0, 24.0, 24.0]),
    ("Alvo NE", [616.0, 0.0, 24.0, 24.0]),
    ("Alvo SO", [0.0, 456.0, 24.0, 24.0]),
    ("Alvo SE", [616.0, 456.0, 24.0, 24.0]),
    ("Alvo C", [308.0, 228.0, 24.0, 24.0]),
];
pub const TARGETS: [&str; 5] = ["Alvo NO", "Alvo NE", "Alvo SO", "Alvo SE", "Alvo C"];

struct Window {
    title: &'static str,
    bounds: Rect,
    minimized: bool,
    before_maximize: Option<Rect>,
}

struct Element {
    role: &'static str,
    name: String,
    value: String,
    states: Vec<&'static str>,
    /// `None` quando está fora da parte visível da lista.
    area: Option<Rect>,
    color: [u8; 3],
}

pub struct FakeDesktop {
    scenarios: Vec<String>,
    started: Instant,
    events: Box<dyn Write + Send>,
    pointer: Point,
    down: Option<Button>,
    /// A última é a da frente.
    windows: Vec<Window>,
    count: u32,
    name: String,
    name_focused: bool,
    name_selected: bool,
    accepted: bool,
    late_since: Option<Instant>,
    late_shown: bool,
    top: usize,
    volume: u32,
    target_clicks: u32,
    clipboard: String,
}

impl FakeDesktop {
    /// Cada evento recebido vira uma linha em `events`: milissegundos e texto.
    pub fn new(scenarios: &str, events: Box<dyn Write + Send>) -> Result<Self, Error> {
        let scenarios: Vec<String> = scenarios
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect();
        if let Some(unknown) = scenarios
            .iter()
            .find(|name| !SCENARIOS.contains(&name.as_str()))
        {
            return Err(Error::invalid(format!(
                "cenário `{unknown}` não existe em DESKGRIP_FAKE; há {}",
                SCENARIOS.join(", ")
            )));
        }
        Ok(Self {
            scenarios,
            started: Instant::now(),
            events,
            pointer: SCREEN.center(),
            down: None,
            windows: vec![main_window()],
            count: 0,
            name: String::new(),
            name_focused: false,
            name_selected: false,
            accepted: false,
            late_since: None,
            late_shown: false,
            top: 0,
            volume: 0,
            target_clicks: 0,
            clipboard: String::new(),
        })
    }

    fn is(&self, scenario: &str) -> bool {
        self.scenarios.iter().any(|name| name == scenario)
    }

    fn placed(&self, area: Rect) -> Option<Rect> {
        (!self.is("unplaced")).then_some(area)
    }

    fn event(&mut self, text: &str) {
        let line = format!("{} {text}\n", self.started.elapsed().as_millis());
        // O registro de eventos é só do teste: sem ele a simulação continua.
        let _ = self.events.write_all(line.as_bytes());
    }

    fn permitted(&self) -> Result<(), Error> {
        if self.is("noperm") {
            return Err(Error::new(
                Code::PermissionDenied,
                "falta a permissão simulada; tire `noperm` de DESKGRIP_FAKE",
            ));
        }
        Ok(())
    }

    /// Começo de toda entrada: permissão e demora simuladas.
    fn input(&mut self) -> Result<(), Error> {
        self.permitted()?;
        if self.is("slow") {
            std::thread::sleep(SLOW);
        }
        self.tick();
        Ok(())
    }

    /// O rótulo atrasado aparece quando alguém olha depois do prazo.
    fn tick(&mut self) {
        if !self.late_shown && self.late_since.is_some_and(|since| since.elapsed() >= LATE) {
            self.late_shown = true;
            self.event("fixture: late");
        }
    }

    fn elements(&self, window: &Window) -> Vec<Element> {
        if window.title == SECOND {
            return vec![self.element(window, "static_text", "Segunda", [20.0, 20.0, 120.0, 22.0])];
        }
        let mut elements = vec![
            Element {
                color: [
                    70,
                    (self.count * 37 % 200) as u8,
                    (120 + self.count * 11 % 120) as u8,
                ],
                ..self.element(
                    window,
                    "static_text",
                    &format!("Contagem: {}", self.count),
                    place("Contagem"),
                )
            },
            self.element(window, "button", "Somar", place("Somar")),
            Element {
                value: self.name.clone(),
                states: if self.name_focused {
                    vec!["focused"]
                } else {
                    vec![]
                },
                color: if self.name_focused {
                    [255, 255, 255]
                } else {
                    [214, 220, 228]
                },
                ..self.element(window, "text_field", "Nome", place("Nome"))
            },
            self.element(
                window,
                "static_text",
                &format!("eco: {}", self.name),
                place("eco"),
            ),
            Element {
                states: if self.accepted {
                    vec!["checked"]
                } else {
                    vec![]
                },
                color: if self.accepted {
                    [46, 125, 80]
                } else {
                    [170, 176, 186]
                },
                ..self.element(window, "check_box", "Aceito", place("Aceito"))
            },
            self.element(window, "button", "Mostrar depois", place("Mostrar depois")),
            Element {
                value: self.volume.to_string(),
                ..self.element(window, "slider", "Volume", place("Volume"))
            },
            Element {
                color: [60, 90, (80 + self.volume) as u8],
                ..self.element(
                    window,
                    "static_text",
                    &format!("volume: {}", self.volume),
                    place("volume"),
                )
            },
            self.element(window, "button", "Duplicado", place("Duplicado")),
            self.element(window, "button", "Duplicado", place("Duplicado 2")),
            Element {
                states: vec!["disabled"],
                color: [205, 207, 211],
                ..self.element(window, "button", "Desligado", place("Desligado"))
            },
            self.element(window, "button", "Segunda janela", place("Segunda janela")),
            self.element(window, "static_text", "mods: ", place("mods")),
            self.element(window, "list", "Itens", place("Itens")),
            self.element(
                window,
                "static_text",
                &format!("topo: Item {}", self.top + 1),
                place("topo"),
            ),
        ];
        if self.late_shown {
            elements.push(self.element(window, "static_text", "Cheguei", place("Cheguei")));
        }
        for index in 0..ITEMS {
            let offset = index as f64 - self.top as f64;
            let visible = (0.0..visible_rows() as f64).contains(&offset);
            let item = self.element(
                window,
                "list_item",
                &format!("Item {}", index + 1),
                [44.0, 266.0 + offset * ROW, 232.0, ROW - 4.0],
            );
            elements.push(Element {
                area: item.area.filter(|_| visible),
                states: if visible { vec![] } else { vec!["offscreen"] },
                color: [150, (90 + index * 3) as u8, 110],
                ..item
            });
        }
        for name in TARGETS {
            elements.push(Element {
                color: [214, (120 + self.target_clicks * 7 % 100) as u8, 40],
                ..self.element(window, "button", name, place(name))
            });
        }
        elements
    }

    fn element(
        &self,
        window: &Window,
        role: &'static str,
        name: &str,
        [x, y, width, height]: [f64; 4],
    ) -> Element {
        Element {
            role,
            name: name.to_owned(),
            value: String::new(),
            states: vec![],
            area: self.placed(Rect::new(
                window.bounds.x + x,
                window.bounds.y + y,
                width,
                height,
            )),
            color: match role {
                "button" => [92, 107, 192],
                "static_text" => [90, 96, 108],
                _ => [176, 190, 197],
            },
        }
    }

    /// O elemento de cima no ponto, com o retângulo dele.
    fn hit(&self, point: Point) -> Option<(String, Rect)> {
        let window = self
            .windows
            .iter()
            .rev()
            .find(|window| !window.minimized && window.bounds.contains(point))?;
        self.elements(window)
            .into_iter()
            .rev()
            .filter(|element| element.role != "list_item" && !element.states.contains(&"disabled"))
            .find_map(|element| {
                let area = element.area.filter(|area| area.contains(point))?;
                Some((element.name, area))
            })
    }

    fn activate(&mut self, name: &str, button: Button, count: u8) {
        self.name_focused = name == "Nome";
        self.name_selected = false;
        if name.starts_with("Alvo") {
            self.target_clicks += u32::from(count);
        }
        if name.starts_with("Alvo") || name == "Duplicado" {
            self.event(&format!(
                "fixture: click {name} {} {count}",
                button.as_str()
            ));
            return;
        }
        if button != Button::Left {
            return;
        }
        match name {
            "Somar" => {
                self.count += u32::from(count);
                self.event(&format!("fixture: click Somar left {count}"));
            }
            "Aceito" => {
                self.accepted ^= count % 2 == 1;
                self.event(&format!("fixture: toggle Aceito {}", self.accepted));
            }
            "Mostrar depois" => self.late_since = Some(Instant::now()),
            "Segunda janela" => {
                self.windows.retain(|window| window.title != SECOND);
                self.windows.push(Window {
                    title: SECOND,
                    bounds: Rect::new(760.0, 120.0, 300.0, 200.0),
                    minimized: false,
                    before_maximize: None,
                });
                self.event("fixture: window 2");
            }
            _ => {}
        }
    }

    fn set_name(&mut self, name: String) {
        self.name = name;
        self.name_selected = false;
        let event = format!("fixture: text {}", self.name);
        self.event(&event);
    }

    fn set_volume(&mut self, area: Rect) {
        let along = (self.pointer.x - area.x) / area.width;
        self.volume = (along.clamp(0.0, 1.0) * 100.0).round() as u32;
        self.event(&format!("fixture: drag Volume {}", self.volume));
    }

    fn set_top(&mut self, top: f64) {
        self.top = top.clamp(0.0, (ITEMS - visible_rows()) as f64) as usize;
        self.event(&format!("fixture: scroll {}", self.top + 1));
    }

    fn scoped(&self, scope: &Scope) -> Result<&Window, Error> {
        let missing = |what: &str| Error::new(Code::NotFound, format!("não achei {what}"));
        if let Some(app) = scope.app.as_ref().filter(|app| !APP.contains(app.as_str())) {
            return Err(missing(&format!("o aplicativo `{app}`")));
        }
        match &scope.window {
            None => self
                .windows
                .iter()
                .rev()
                .find(|window| !window.minimized)
                .ok_or_else(|| missing("janela em foco")),
            Some(title) => {
                find_window(&self.window_list(), title).map(|index| &self.windows[index])
            }
        }
    }

    fn window_list(&self) -> Vec<WindowInfo> {
        let front = self.windows.iter().rposition(|window| !window.minimized);
        self.windows
            .iter()
            .enumerate()
            .map(|(index, window)| WindowInfo {
                id: window_id(window.title).to_owned(),
                app: APP.to_owned(),
                pid: PID,
                title: window.title.to_owned(),
                bounds: self.placed(window.bounds),
                focused: front == Some(index),
                minimized: window.minimized,
            })
            .collect()
    }

    fn matching(&self, scope: &Scope, selector: &str) -> Result<Vec<Element>, Error> {
        let window = self.scoped(scope)?;
        let selector = Selector::parse(selector)?;
        let mut elements = self.elements(window);
        elements.retain(|element| selector.matches(element));
        Ok(elements)
    }

    fn capture_scale(&self) -> f64 {
        if self.is("scale2") { 2.0 } else { 1.0 }
    }
}

impl Desktop for FakeDesktop {
    fn session(&mut self) -> Session {
        self.tick();
        let (os, display) = if self.is("uslayout") {
            (Os::Linux, Display::Wayland)
        } else if self.is("win150") {
            (Os::Windows, Display::Windows)
        } else {
            match Os::current() {
                Os::Macos => (Os::Macos, Display::Macos),
                Os::Windows => (Os::Windows, Display::Windows),
                Os::Linux => (Os::Linux, Display::X11),
            }
        };
        let headless = self.is("headless");
        let display = if headless { Display::None } else { display };
        Session {
            os,
            display,
            locked: self.is("locked"),
            blocker: self.is("prompt").then(|| "SecurityAgent".to_owned()),
            permissions: vec![Permission {
                name: "Desktop simulado".to_owned(),
                granted: !self.is("noperm"),
                how: "tire `noperm` de DESKGRIP_FAKE".to_owned(),
            }],
            capabilities: crate::tools::TOOLS
                .iter()
                .map(|tool| {
                    let partial = tool.name == "type" && self.is("uslayout");
                    if headless && tool.name != "status" {
                        return Capability {
                            tool: tool.name,
                            support: Support::Unavailable,
                            note: "esta sessão não tem tela".to_owned(),
                        };
                    }
                    Capability {
                        tool: tool.name,
                        support: if partial {
                            Support::Partial
                        } else {
                            Support::Ok
                        },
                        note: if partial {
                            "só o que o layout ativo tem".to_owned()
                        } else {
                            String::new()
                        },
                    }
                })
                .collect(),
        }
    }

    fn monitors(&mut self) -> Result<Vec<Monitor>, Error> {
        if self.is("headless") {
            return Err(Error::new(Code::Unsupported, "esta sessão não tem tela"));
        }
        let mut monitors = vec![Monitor {
            index: 0,
            name: "Simulado".to_owned(),
            area: SCREEN,
            primary: true,
            capture_scale: self.capture_scale(),
            ui_scale: if self.is("win150") {
                1.5
            } else {
                self.capture_scale()
            },
        }];
        if self.is("two_monitors") {
            monitors.push(Monitor {
                index: 1,
                name: "Simulado à esquerda".to_owned(),
                area: LEFT_SCREEN,
                primary: false,
                capture_scale: LEFT_SCALE,
                ui_scale: LEFT_SCALE,
            });
        }
        Ok(monitors)
    }

    fn capture(&mut self, area: Rect) -> Result<Bitmap, Error> {
        self.permitted()?;
        self.tick();
        let scale = if self.is("two_monitors") && LEFT_SCREEN.contains(area.center()) {
            LEFT_SCALE
        } else {
            self.capture_scale()
        };
        let mut canvas = Canvas::new(area, scale);
        canvas.fill(SCREEN, [38, 44, 54]);
        if self.is("two_monitors") {
            canvas.fill(LEFT_SCREEN, [54, 70, 60]);
        }
        for window in self.windows.iter().filter(|window| !window.minimized) {
            let bounds = window.bounds;
            canvas.fill(
                Rect::new(
                    bounds.x - 1.0,
                    bounds.y - 1.0,
                    bounds.width + 2.0,
                    bounds.height + 2.0,
                ),
                [12, 14, 18],
            );
            canvas.fill(bounds, [240, 241, 243]);
            for element in self.elements(window) {
                if let Some(area) = element.area {
                    canvas.fill(area, element.color);
                }
            }
        }
        Ok(canvas.bitmap)
    }

    fn pointer(&mut self) -> Result<Point, Error> {
        let drift = if self.is("drift") { DRIFT } else { 0.0 };
        Ok(Point {
            x: self.pointer.x + drift,
            y: self.pointer.y + drift,
        })
    }

    fn move_pointer(&mut self, to: Point) -> Result<(), Error> {
        self.input()?;
        self.pointer = to;
        if self.down == Some(Button::Left)
            && let Some((_, area)) = self.hit(to).filter(|(name, _)| name == "Volume")
        {
            self.set_volume(area);
        }
        Ok(())
    }

    fn click(
        &mut self,
        at: Point,
        button: Button,
        count: u8,
        held: &[String],
    ) -> Result<(), Error> {
        self.input()?;
        self.pointer = at;
        self.event(&format!(
            "input: click {:.1},{:.1} {} {count} {}",
            at.x,
            at.y,
            button.as_str(),
            held.join("+")
        ));
        let hit = self.hit(at);
        self.activate(hit.as_ref().map_or("", |(name, _)| name), button, count);
        if let Some((_, area)) = hit.filter(|(name, _)| name == "Volume") {
            self.set_volume(area);
        }
        Ok(())
    }

    fn button_down(&mut self, button: Button) -> Result<(), Error> {
        self.input()?;
        self.down = Some(button);
        self.event(&format!("input: down {}", button.as_str()));
        Ok(())
    }

    fn button_up(&mut self, button: Button) -> Result<(), Error> {
        self.input()?;
        self.down = None;
        self.event(&format!("input: up {}", button.as_str()));
        Ok(())
    }

    fn scroll(&mut self, at: Point, dx: f64, dy: f64) -> Result<(), Error> {
        self.input()?;
        self.pointer = at;
        self.event(&format!("input: scroll {dx} {dy}"));
        if self.hit(at).is_some_and(|(name, _)| name == "Itens") {
            self.set_top(self.top as f64 + dy);
        }
        Ok(())
    }

    fn type_text(&mut self, text: &str) -> Result<(), Error> {
        self.input()?;
        if self.is("uslayout")
            && let Some(position) = text.chars().position(|character| !character.is_ascii())
        {
            return Err(Error::new(
                Code::Unsupported,
                format!(
                    "o caractere {} não existe no layout ativo; use `element` com `set_value`",
                    position + 1
                ),
            ));
        }
        if self.name_focused {
            let mut name = if self.name_selected {
                String::new()
            } else {
                self.name.clone()
            };
            name.extend(text.chars().filter(|character| *character != '\n'));
            self.set_name(name);
        }
        for _ in text.matches('\n') {
            self.event("fixture: key enter");
        }
        Ok(())
    }

    fn key(&mut self, chord: &Chord) -> Result<(), Error> {
        self.input()?;
        let mut names = chord.held.clone();
        names.push(chord.key.clone());
        let combo = names.join("+");
        self.event(&format!("fixture: key {combo}"));
        if !self.name_focused {
            return Ok(());
        }
        match combo.as_str() {
            "ctrl+a" | "meta+a" => self.name_selected = true,
            "backspace" if self.name_selected => self.set_name(String::new()),
            "backspace" => {
                let mut name = self.name.clone();
                name.pop();
                self.set_name(name);
            }
            _ => {}
        }
        Ok(())
    }

    fn release_all(&mut self) {
        self.down = None;
        self.event("input: release");
    }

    fn tree(
        &mut self,
        scope: &Scope,
        selector: Option<&str>,
        depth: usize,
        max_nodes: usize,
    ) -> Result<Vec<Node>, Error> {
        self.permitted()?;
        self.tick();
        if let Some(selector) = selector {
            let found = self.matching(scope, selector)?;
            let left_out = found.len().saturating_sub(max_nodes);
            let mut nodes: Vec<Node> = found.into_iter().take(max_nodes).map(node).collect();
            if let Some(last) = nodes.last_mut().filter(|_| left_out > 0) {
                last.cut = Some(left_out);
            }
            return Ok(nodes);
        }
        let window = self.scoped(scope)?;
        let mut children = self.elements(window);
        let total = children.len();
        children.truncate(if depth == 0 { 0 } else { max_nodes - 1 });
        Ok(vec![Node {
            role: "window".to_owned(),
            name: window.title.to_owned(),
            value: String::new(),
            states: vec![],
            bounds: self.placed(window.bounds),
            cut: Some(total - children.len()).filter(|left_out| *left_out > 0),
            children: children.into_iter().map(node).collect(),
        }])
    }

    fn locate(&mut self, scope: &Scope, selector: &str) -> Result<Vec<Found>, Error> {
        self.permitted()?;
        self.tick();
        Ok(self
            .matching(scope, selector)?
            .into_iter()
            .map(|element| Found {
                is_offscreen: element.states.contains(&"offscreen"),
                role: element.role.to_owned(),
                name: element.name,
                bounds: element.area,
            })
            .collect())
    }

    fn perform(
        &mut self,
        scope: &Scope,
        selector: &str,
        action: ElementAction,
    ) -> Result<(), Error> {
        self.input()?;
        let mut found = self.matching(scope, selector)?;
        if found.len() > 1 {
            return Err(Error::new(
                Code::Ambiguous,
                format!("`{selector}` serve a {} elementos", found.len()),
            ));
        }
        let element = found.pop().ok_or_else(|| {
            Error::new(Code::NotFound, format!("nenhum elemento em `{selector}`"))
        })?;
        let refused = || {
            Error::new(
                Code::Unsupported,
                format!("`{selector}` não aceita esta ação"),
            )
        };
        if element.states.contains(&"disabled") {
            return Err(refused());
        }
        match (action, element.role) {
            (ElementAction::Press, "button" | "check_box")
            | (ElementAction::Toggle, "check_box") => {
                self.activate(&element.name, Button::Left, 1);
            }
            (ElementAction::Focus, "text_field") => self.name_focused = true,
            (ElementAction::SetValue(value), "text_field") => self.set_name(value),
            (ElementAction::SetValue(value), "slider") => {
                self.volume = value.parse::<u32>().map_err(|_| refused())?.min(100);
                self.event(&format!("fixture: drag Volume {}", self.volume));
            }
            (ElementAction::ScrollIntoView | ElementAction::Select, "list_item") => {
                let item = element.name.trim_start_matches("Item ").parse::<f64>();
                self.set_top(item.map_err(|_| refused())? - 1.0);
            }
            _ => return Err(refused()),
        }
        Ok(())
    }

    fn windows(&mut self) -> Result<Vec<WindowInfo>, Error> {
        self.permitted()?;
        Ok(self.window_list())
    }

    fn window(&mut self, id_or_title: &str, action: WindowAction) -> Result<(), Error> {
        self.input()?;
        let index = find_window(&self.window_list(), id_or_title)?;
        let mut window = self.windows.remove(index);
        match action {
            WindowAction::Close => return Ok(()),
            WindowAction::Focus => window.minimized = false,
            WindowAction::Move(to) => (window.bounds.x, window.bounds.y) = (to.x, to.y),
            WindowAction::Resize(size) => {
                (window.bounds.width, window.bounds.height) = (size.width, size.height);
            }
            WindowAction::Minimize => window.minimized = true,
            WindowAction::Maximize => {
                window.before_maximize.get_or_insert(window.bounds);
                window.bounds = SCREEN;
            }
            WindowAction::Restore => {
                window.minimized = false;
                window.bounds = window.before_maximize.take().unwrap_or(window.bounds);
            }
        }
        let place = if action == WindowAction::Focus {
            self.windows.len()
        } else {
            index
        };
        self.windows.insert(place, window);
        Ok(())
    }

    fn apps(&mut self) -> Result<Vec<AppInfo>, Error> {
        self.permitted()?;
        Ok(if self.windows.is_empty() {
            vec![]
        } else {
            vec![app_info()]
        })
    }

    fn open_app(&mut self, name_or_path: &str, _args: &[String]) -> Result<AppInfo, Error> {
        self.input()?;
        let name = name_or_path.rsplit(['/', '\\']).next().unwrap_or_default();
        if name.trim_end_matches(".exe") != APP {
            return Err(Error::new(
                Code::NotFound,
                format!("não achei o aplicativo `{name_or_path}`; o simulado só tem `{APP}`"),
            ));
        }
        if self.windows.is_empty() {
            self.windows.push(main_window());
        }
        Ok(app_info())
    }

    fn quit_app(&mut self, _app: &AppInfo) -> Result<(), Error> {
        self.input()?;
        self.windows.clear();
        Ok(())
    }

    fn clipboard_text(&mut self) -> Result<String, Error> {
        Ok(self.clipboard.clone())
    }

    fn set_clipboard_text(&mut self, text: &str) -> Result<(), Error> {
        text.clone_into(&mut self.clipboard);
        Ok(())
    }
}

/// Esquerda, topo, largura e altura do controle na janela. Vazio se ele não existe.
pub fn place(name: &str) -> [f64; 4] {
    LAYOUT
        .iter()
        .find(|(known, _)| *known == name)
        .map_or([0.0; 4], |(_, place)| *place)
}

fn main_window() -> Window {
    Window {
        title: MAIN,
        bounds: Rect::new(40.0, 40.0, 640.0, 480.0),
        minimized: false,
        before_maximize: None,
    }
}

fn node(element: Element) -> Node {
    Node {
        role: element.role.to_owned(),
        name: element.name,
        value: element.value,
        states: element.states.into_iter().map(str::to_owned).collect(),
        bounds: element.area,
        cut: None,
        children: vec![],
    }
}

fn window_id(title: &str) -> &'static str {
    if title == MAIN { "1" } else { "2" }
}

fn app_info() -> AppInfo {
    AppInfo {
        name: APP.to_owned(),
        pid: PID,
        foreground: true,
    }
}

fn visible_rows() -> usize {
    7
}

/// ponytail: só `papel[atributo op 'valor']`, e de `window button` vale o
/// último trecho. O seletor completo é o da xa11y, no desktop real.
struct Selector {
    role: String,
    filters: Vec<(String, char, String)>,
}

impl Selector {
    fn parse(text: &str) -> Result<Self, Error> {
        let broken = || Error::invalid(format!("seletor `{text}` inválido"));
        let mut quoted = None;
        let mut start = 0;
        for (index, character) in text.trim_end().char_indices() {
            match (quoted, character) {
                (None, '\'' | '"') => quoted = Some(character),
                (Some(quote), _) if quote == character => quoted = None,
                (None, ' ' | '>') => start = index + 1,
                _ => {}
            }
        }
        let mut parts = text[start..].trim_end().split('[');
        let role = parts.next().unwrap_or_default().to_owned();
        let filters = parts
            .map(|part| {
                let (name, value) = part.strip_suffix(']')?.split_once('=')?;
                let operator = name.chars().last().filter(|last| "^*$".contains(*last));
                let quote = value
                    .chars()
                    .next()
                    .filter(|first| "'\"".contains(*first))?;
                Some((
                    name.trim_end_matches(['^', '*', '$']).to_owned(),
                    operator.unwrap_or('='),
                    value.strip_prefix(quote)?.strip_suffix(quote)?.to_owned(),
                ))
            })
            .collect::<Option<Vec<_>>>()
            .ok_or_else(broken)?;
        if quoted.is_some() || role.is_empty() && filters.is_empty() {
            return Err(broken());
        }
        Ok(Self { role, filters })
    }

    fn matches(&self, element: &Element) -> bool {
        let role = self.role.is_empty() || self.role == "*" || self.role == element.role;
        role && self.filters.iter().all(|(name, operator, wanted)| {
            let actual = match name.as_str() {
                "name" => element.name.as_str(),
                "value" => element.value.as_str(),
                _ => return false,
            };
            match operator {
                '^' => actual.starts_with(wanted.as_str()),
                '*' => actual.contains(wanted.as_str()),
                '$' => actual.ends_with(wanted.as_str()),
                _ => actual == wanted,
            }
        })
    }
}

struct Canvas {
    area: Rect,
    scale: f64,
    bitmap: Bitmap,
}

impl Canvas {
    fn new(area: Rect, scale: f64) -> Self {
        let width = (area.width * scale).round().max(1.0) as u32;
        let height = (area.height * scale).round().max(1.0) as u32;
        Self {
            area,
            scale,
            bitmap: Bitmap {
                width,
                height,
                rgba: [0, 0, 0, 255].repeat(width as usize * height as usize),
            },
        }
    }

    fn fill(&mut self, rect: Rect, color: [u8; 3]) {
        let pixel = |value: f64, limit: u32| {
            (value * self.scale).round().clamp(0.0, f64::from(limit)) as usize
        };
        let left = pixel(rect.x - self.area.x, self.bitmap.width);
        let right = pixel(rect.x + rect.width - self.area.x, self.bitmap.width);
        let top = pixel(rect.y - self.area.y, self.bitmap.height);
        let bottom = pixel(rect.y + rect.height - self.area.y, self.bitmap.height);
        let stride = self.bitmap.width as usize * 4;
        for row in top..bottom {
            for chunk in self.bitmap.rgba[row * stride + left * 4..row * stride + right * 4]
                .chunks_exact_mut(4)
            {
                chunk[..3].copy_from_slice(&color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desktop(scenarios: &str) -> FakeDesktop {
        FakeDesktop::new(scenarios, Box::new(std::io::sink())).unwrap()
    }

    fn center(desktop: &mut FakeDesktop, selector: &str) -> Point {
        let found = desktop.locate(&Scope::default(), selector).unwrap();
        found[0].bounds.unwrap().center()
    }

    #[test]
    fn typing_reaches_the_focused_field_only() {
        let mut desktop = desktop("");
        desktop.type_text("perdido").unwrap();
        let field = center(&mut desktop, "text_field[name='Nome']");
        desktop.click(field, Button::Left, 1, &[]).unwrap();
        desktop.type_text("olá, ").unwrap();
        desktop.type_text("mundo").unwrap();
        let echo = desktop
            .locate(&Scope::default(), "static_text[name='eco: olá, mundo']")
            .unwrap();
        assert_eq!(echo.len(), 1);
    }

    #[test]
    fn drags_scrolls_and_opens_the_second_window() {
        let mut desktop = desktop("");
        let volume = center(&mut desktop, "slider");
        desktop.move_pointer(volume).unwrap();
        desktop.button_down(Button::Left).unwrap();
        desktop
            .move_pointer(Point {
                x: volume.x + 60.0,
                ..volume
            })
            .unwrap();
        desktop.button_up(Button::Left).unwrap();
        assert_eq!(desktop.volume, 75);

        let list = center(&mut desktop, "list");
        desktop.scroll(list, 0.0, 5.0).unwrap();
        assert_eq!(desktop.top, 5);

        desktop
            .perform(
                &Scope::default(),
                "window button[name='Segunda janela']",
                ElementAction::Press,
            )
            .unwrap();
        assert_eq!(desktop.windows().unwrap().len(), 2);
        assert!(desktop.windows().unwrap()[1].focused);
    }

    #[test]
    fn repeated_button_is_ambiguous_and_disabled_refuses() {
        let mut desktop = desktop("");
        let mut press = |selector: &str| {
            desktop
                .perform(&Scope::default(), selector, ElementAction::Press)
                .unwrap_err()
                .code
        };
        assert_eq!(press("button[name='Duplicado']"), Code::Ambiguous);
        assert_eq!(press("button[name='Desligado']"), Code::Unsupported);
        assert_eq!(press("button[name='Nenhum']"), Code::NotFound);
        assert_eq!(press("button[name=Somar]"), Code::InvalidArgument);
    }

    #[test]
    fn capture_covers_the_area_in_physical_pixels() {
        let mut desktop = desktop("scale2,two_monitors");
        let left = desktop.monitors().unwrap()[1].clone();
        let bitmap = desktop.capture(left.area).unwrap();
        assert_eq!((bitmap.width, bitmap.height), (1024, 768));
        assert_eq!(&bitmap.rgba[..3], &[54, 70, 60]);
        let main = desktop.capture(SCREEN).unwrap();
        assert_eq!((main.width, main.height), (2560, 1600));
        assert!(FakeDesktop::new("inventado", Box::new(std::io::sink())).is_err());
    }
}
