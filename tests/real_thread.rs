//! O mesmo fio, contra a janela de teste. Move o ponteiro de verdade: só roda com
//! `DESKGRIP_E2E=1`, e o lugar dele são as máquinas do GitHub Actions.

mod common;

use common::{Fixture, Server, Shown, magenta_near, require_a_test_machine};
use serde_json::json;

#[test]
#[ignore = "move o ponteiro; rode com DESKGRIP_E2E=1"]
fn sees_clicks_and_receives_the_new_screen() {
    require_a_test_machine();
    let server = Server::real();
    println!("{}", server.call("status", json!({})).text);
    let mut fixture = Fixture::open();
    let button = fixture.rect("Somar");
    let targets = ["Alvo NO", "Alvo NE", "Alvo SO", "Alvo SE", "Alvo C"]
        .map(|name| (name, fixture.rect(name)));

    let screen = server.call("screen", json!({}));
    assert!(!screen.failed, "{}", screen.text);
    println!("{}", screen.text);
    let shown = Shown::read(&screen.text);
    let image = screen.image.unwrap();
    assert_eq!(
        (f64::from(image.width()), f64::from(image.height())),
        (shown.width, shown.height)
    );

    let (x, y) = shown.pixel(button);
    let click = server.call("click", json!({"x": x, "y": y, "view": 1}));
    println!("{}", click.text);
    assert!(!click.failed, "{}", click.text);
    fixture.wait_for("fixture: click Somar left 1");
    assert!(
        magenta_near(&click.image.unwrap(), x, y) > 30,
        "cursor no alvo"
    );

    for (name, rect) in targets {
        let (x, y) = shown.pixel(rect);
        let click = server.call("click", json!({"x": x, "y": y, "screen": false}));
        assert!(!click.failed, "{name}: {}", click.text);
        fixture.wait_for(&format!("fixture: click {name} left 1"));
    }

    let step = json!({"tool": "click", "args": {"x": x, "y": y}});
    let batch = server.call("batch", json!({"actions": vec![step; 5]}));
    assert!(!batch.failed && batch.image.is_some(), "{}", batch.text);
}
