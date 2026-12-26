//! Mouse e teclado por pixel, contra a janela de teste. Só roda com `DESKGRIP_E2E=1`.

mod common;

use common::{Fixture, Server, Shown, require_a_test_machine};
use serde_json::{Value, json};

const TEXT: &str = "olá, mundo ✓ 日本";

struct Desk {
    server: Server,
    fixture: Fixture,
    shown: Shown,
}

impl Desk {
    fn open() -> Self {
        require_a_test_machine();
        let server = Server::real();
        let fixture = Fixture::open();
        let screen = server.call("screen", json!({}));
        assert!(!screen.failed, "{}", screen.text);
        Self {
            shown: Shown::read(&screen.text),
            server,
            fixture,
        }
    }

    fn at(&self, name: &str) -> Value {
        let (x, y) = self.shown.pixel(self.fixture.rect(name));
        json!({"x": x, "y": y})
    }

    fn act(&self, tool: &str, args: Value) {
        let answer = self.server.call(tool, args);
        println!("{}", answer.text);
        assert!(!answer.failed, "{tool}: {}", answer.text);
    }
}

#[test]
#[ignore = "move o ponteiro; rode com DESKGRIP_E2E=1"]
fn clicks_with_every_button_and_count() {
    let mut desk = Desk::open();
    for (name, button, count) in [
        ("Alvo NO", "left", 1),
        ("Alvo NE", "right", 1),
        ("Alvo SO", "middle", 1),
        ("Alvo SE", "left", 2),
        ("Alvo C", "left", 3),
    ] {
        let mut args = desk.at(name);
        args["button"] = json!(button);
        args["count"] = json!(count);
        desk.act("click", args);
        desk.fixture
            .wait_for(&format!("fixture: click {name} {button} {count}"));
    }
    let mut args = desk.at("Alvo NO");
    args["held"] = json!(["shift"]);
    desk.act("click", args);
    desk.fixture.wait_for("fixture: click Alvo NO left 1 shift");
}

#[test]
#[ignore = "move o ponteiro; rode com DESKGRIP_E2E=1"]
fn drags_the_volume_and_scrolls_the_list() {
    let mut desk = Desk::open();
    let mut to = desk.at("Volume");
    let from = to.clone();
    to["x"] = json!(to["x"].as_u64().unwrap() + 40);
    desk.act("drag", json!({"from": from, "to": to}));
    let mut volume = 0;
    while volume <= 50 {
        volume = desk
            .fixture
            .wait_for("fixture: drag Volume ")
            .parse()
            .unwrap();
    }

    let mut args = desk.at("Itens");
    args["dy"] = json!(5);
    desk.act("scroll", args);
    let top: u32 = desk.fixture.wait_for("fixture: scroll ").parse().unwrap();
    assert!(top > 1, "{top}");
}

#[test]
#[ignore = "digita; rode com DESKGRIP_E2E=1"]
fn types_what_the_layout_lacks_and_shortcuts_still_work() {
    let mut desk = Desk::open();
    let field = desk.at("Nome");
    desk.act("click", field);
    desk.act("type", json!({"text": TEXT}));
    desk.fixture.wait_for(&format!("fixture: text {TEXT}"));

    let command = if cfg!(target_os = "macos") {
        "meta"
    } else {
        "ctrl"
    };
    desk.act("key", json!({"combo": format!("{command}+a")}));
    desk.fixture.wait_for(&format!("fixture: key {command}+a"));
    // Com tudo selecionado, o texto novo toma o lugar do antigo.
    desk.act("type", json!({"text": "x"}));
    desk.fixture.wait_for("fixture: text x");
    // Sem modificadora no nome: nenhuma ficou presa.
    desk.act("key", json!({"combo": "f5"}));
    desk.fixture.wait_for("fixture: key f5");
}
