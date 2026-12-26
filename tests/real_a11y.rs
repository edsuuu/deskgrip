//! A árvore e os elementos pelo nome, contra a janela de teste. Só roda com
//! `DESKGRIP_E2E=1`.

mod common;

use common::{Answer, Fixture, Server, Shown, require_a_test_machine};
use serde_json::{Value, json};

const TITLE: &str = "deskgrip Fixture";

/// A janela de teste em foco, com um clique num alvo.
fn open() -> (Server, Fixture) {
    require_a_test_machine();
    let server = Server::real();
    let mut fixture = Fixture::open();
    let screen = server.call("screen", json!({}));
    let (x, y) = Shown::read(&screen.text).pixel(fixture.rect("Alvo C"));
    server.call("click", json!({"x": x, "y": y}));
    fixture.wait_for("fixture: click Alvo C left 1");
    (server, fixture)
}

fn call(server: &Server, tool: &str, mut args: Value) -> Answer {
    args["window"] = json!(TITLE);
    server.call(tool, args)
}

#[test]
#[ignore = "lê e aperta controles; rode com DESKGRIP_E2E=1"]
fn reads_the_tree_and_presses_by_name() {
    let (server, mut fixture) = open();
    // Sem escopo: a janela em foco.
    let tree = server.call("tree", json!({}));
    println!("{}", tree.text);
    assert!(tree.text.contains("Contagem: 0"));
    let disabled = tree
        .text
        .lines()
        .find(|line| line.contains("\"Desligado\""))
        .unwrap();
    assert!(disabled.contains("disabled"), "{disabled}");

    let somar = json!({"target": "button[name='Somar']", "action": "press"});
    let press = call(&server, "element", somar);
    assert!(!press.failed, "{}", press.text);
    let counted = call(
        &server,
        "wait",
        json!({"for": "text", "text": "Contagem: 1"}),
    );
    assert!(!counted.failed, "{}", counted.text);

    let click = call(&server, "click", json!({"target": "button[name='Somar']"}));
    assert!(!click.failed, "{}", click.text);
    fixture.wait_for("fixture: click Somar left 1");

    let twins = json!({"target": "button[name='Duplicado']"});
    let twins = call(&server, "click", twins).text;
    println!("{twins}");
    assert!(
        twins.starts_with("ambiguous: ") && twins.matches("\"Duplicado\" @").count() == 2,
        "{twins}"
    );
    let missing = json!({"target": "button[name='Nenhum']"});
    let missing = call(&server, "click", missing).text;
    assert!(missing.starts_with("not_found: "), "{missing}");
}

#[test]
#[ignore = "digita; rode com DESKGRIP_E2E=1"]
fn types_into_a_field_by_name() {
    let (server, mut fixture) = open();
    let args = json!({"text": "olá", "target": "text_field[name='Nome']"});
    let typed = call(&server, "type", args);
    assert!(!typed.failed, "{}", typed.text);
    fixture.wait_for("fixture: text olá");
}

#[test]
#[ignore = "muda um controle; rode com DESKGRIP_E2E=1"]
fn sets_the_value_of_a_slider() {
    let (server, mut fixture) = open();
    let args = json!({"target": "slider[name='Volume']", "action": "set_value", "value": "40"});
    let set = call(&server, "element", args);
    assert!(!set.failed, "{}", set.text);
    fixture.wait_for("fixture: drag Volume 40");
}
